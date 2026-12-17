//! Wayland: two surfaces below the window's own one. The web view stays where it is; where it is transparent the
//! compositor shows them. The frames go from mpv's thread straight to the compositor, which reads them where they are
//! and scales them. GTK and WebKit repaint nothing.

use std::collections::HashMap;
use std::ffi::c_void;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock};

use gtk::glib::translate::ToGlibPtr;
use gtk::{glib, prelude::*};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{BindError, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_region, wl_registry, wl_shm, wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};

use super::{Counters, Latest, count, lock};
use crate::{Frame, LayerError, LayerStats, Rect, SharedMemory, Target, VideoSink};

unsafe extern "C" {
    fn gdk_wayland_display_get_wl_display(display: *mut gtk::gdk::ffi::GdkDisplay) -> *mut c_void;
    fn gdk_wayland_window_get_wl_surface(window: *mut gtk::gdk::ffi::GdkWindow) -> *mut c_void;
}

struct State;

/// GTK's own connection, with a queue of ours.
struct Wayland {
    connection: Connection,
    queue: QueueHandle<State>,
    compositor: wl_compositor::WlCompositor,
    subcompositor: wl_subcompositor::WlSubcompositor,
    viewporter: wp_viewporter::WpViewporter,
    shm: wl_shm::WlShm,
    presentation: Option<wp_presentation::WpPresentation>,
    /// One black pixel, stretched by the compositor.
    black: wl_buffer::WlBuffer,
}

fn wayland(display: &gtk::gdk::Display) -> Result<&'static Wayland, LayerError> {
    static WAYLAND: OnceLock<Result<Wayland, String>> = OnceLock::new();
    WAYLAND.get_or_init(|| Wayland::connect(display)).as_ref().map_err(|e| LayerError(e.clone()))
}

impl Wayland {
    fn connect(display: &gtk::gdk::Display) -> Result<Self, String> {
        // SAFETY: the caller looked that this is a Wayland display. GTK keeps it open as long as the program runs.
        let backend =
            unsafe { Backend::from_foreign_display(gdk_wayland_display_get_wl_display(display.to_glib_none().0).cast()) };
        let connection = Connection::from_backend(backend);
        let (globals, mut events) = registry_queue_init::<State>(&connection).map_err(|e| e.to_string())?;
        let queue = events.handle();
        let missing = |what: &'static str| move |e: BindError| format!("{what}: {e}");
        let shm: wl_shm::WlShm = globals.bind(&queue, 1..=1, ()).map_err(missing("wl_shm"))?;
        let black = {
            let pixel = one_black_pixel().map_err(|e| format!("shared memory: {e}"))?;
            let pool = shm.create_pool(pixel.as_fd(), 4, &queue, ());
            let black = pool.create_buffer(0, 1, 1, 4, wl_shm::Format::Xrgb8888, &queue, Release::default());
            pool.destroy();
            black
        };
        let wayland = Self {
            compositor: globals.bind(&queue, 4..=5, ()).map_err(missing("wl_compositor"))?,
            subcompositor: globals.bind(&queue, 1..=1, ()).map_err(missing("wl_subcompositor"))?,
            viewporter: globals.bind(&queue, 1..=1, ()).map_err(missing("wp_viewporter"))?,
            presentation: globals.bind(&queue, 1..=1, ()).ok(),
            shm,
            black,
            connection,
            queue,
        };
        // Ends when GTK closes the connection.
        std::thread::Builder::new()
            .name("wayland-video".into())
            .spawn(move || while events.blocking_dispatch(&mut State).is_ok() {})
            .map_err(|e| e.to_string())?;
        Ok(wayland)
    }

    fn flush(&self) {
        // A failure means that the window system is gone; GTK ends the program then.
        let _ = self.connection.flush();
    }
}

fn one_black_pixel() -> rustix::io::Result<OwnedFd> {
    let file = rustix::fs::memfd_create("uk-black", rustix::fs::MemfdFlags::CLOEXEC)?;
    rustix::fs::ftruncate(&file, 4)?;
    Ok(file)
}

/// In the window's coordinates.
type Place = (i32, i32, i32, i32);

struct Surface {
    surface: wl_surface::WlSurface,
    subsurface: wl_subsurface::WlSubsurface,
    viewport: wp_viewport::WpViewport,
    position: Option<(i32, i32)>,
}

impl Surface {
    /// Directly below `parent`, above what was put there before. Never a target for the mouse: clicks belong to the web
    /// view even where it is transparent.
    fn below(wayland: &Wayland, parent: &wl_surface::WlSurface) -> Self {
        let surface = wayland.compositor.create_surface(&wayland.queue, ());
        let subsurface = wayland.subcompositor.get_subsurface(&surface, parent, &wayland.queue, ());
        subsurface.place_below(parent);
        let nothing = wayland.compositor.create_region(&wayland.queue, ());
        surface.set_input_region(Some(&nothing));
        nothing.destroy();
        let viewport = wayland.viewporter.get_viewport(&surface, &wayland.queue, ());
        Self { surface, subsurface, viewport, position: None }
    }

    /// The position counts from the window's own next commit, so the caller queues a draw.
    fn place(&mut self, (x, y, width, height): Place) {
        // Only when it moved: frames sent before that commit would wait for it.
        if self.position.replace((x, y)) != Some((x, y)) {
            self.subsurface.set_position(x, y);
        }
        self.viewport.set_destination(width.max(1), height.max(1));
        self.surface.commit();
    }

    fn destroy(&self) {
        self.viewport.destroy();
        self.subsurface.destroy();
        self.surface.destroy();
    }
}

/// The frames the compositor still reads, by their place in the file.
type Held = Arc<Mutex<HashMap<usize, Arc<dyn Frame>>>>;

/// Goes with each buffer: what to let go when the compositor is done with it.
#[derive(Default)]
struct Release {
    held: Held,
    offset: usize,
}

/// The frames' file as the compositor knows it. One buffer per window and slot: with a shared one nobody could say which
/// window has let go.
struct Pool {
    file: (u64, u64),
    pool: wl_shm_pool::WlShmPool,
    buffers: HashMap<usize, ((usize, usize), wl_buffer::WlBuffer)>,
}

impl Pool {
    fn new(wayland: &Wayland, memory: &SharedMemory<'_>, file: (u64, u64)) -> Self {
        let pool = wayland.shm.create_pool(memory.file, memory.len as i32, &wayland.queue, ());
        Self { file, pool, buffers: HashMap::new() }
    }

    fn destroy(&mut self) {
        for (_, (_, buffer)) in self.buffers.drain() {
            buffer.destroy();
        }
        self.pool.destroy();
    }
}

/// The surfaces of a window that is on the screen.
struct Shown {
    wayland: &'static Wayland,
    /// As large as the web view. It changes together with the window, so nothing of it sticks out of a window that gets
    /// smaller, and while the hole and the video are apart for a moment it shows instead of the desktop.
    backdrop: Surface,
    video: Surface,
    pool: Option<Pool>,
    held: Held,
    counters: Arc<Counters>,
}

impl Shown {
    fn new(window: &gtk::ApplicationWindow, counters: Arc<Counters>) -> Result<Self, LayerError> {
        let wayland = wayland(&window.display())?;
        let no_surface = || LayerError("the window has no surface".into());
        let gdk_window = window.window().ok_or_else(no_surface)?;
        // SAFETY: a mapped window of a Wayland display has a surface, and it lives until `unmap`, where this ends.
        let parent = unsafe {
            let surface = gdk_wayland_window_get_wl_surface(gdk_window.to_glib_none().0);
            if surface.is_null() {
                return Err(no_surface());
            }
            ObjectId::from_ptr(wl_surface::WlSurface::interface(), surface.cast())
        };
        let parent = parent.map_err(|_| no_surface())?;
        let parent = wl_surface::WlSurface::from_id(&wayland.connection, parent).map_err(|_| no_surface())?;

        let backdrop = Surface::below(wayland, &parent);
        backdrop.subsurface.set_sync();
        backdrop.surface.attach(Some(&wayland.black), 0, 0);
        backdrop.surface.damage_buffer(0, 0, 1, 1);
        backdrop.surface.commit();
        let video = Surface::below(wayland, &parent);
        video.subsurface.set_desync();
        Ok(Self { wayland, backdrop, video, pool: None, held: Held::default(), counters })
    }

    fn show(&mut self, frame: &Arc<dyn Frame>) {
        let memory = frame.shared_memory();
        // By what it is, not by its number: a closed file's number is given to another one.
        let Ok(stat) = rustix::fs::fstat(memory.file) else { return };
        #[allow(clippy::useless_conversion)] // other widths on other architectures
        let file = (u64::from(stat.st_dev), u64::from(stat.st_ino));
        if self.pool.as_ref().is_some_and(|pool| pool.file != file) {
            self.forget_pool();
        }
        let pool = self.pool.get_or_insert_with(|| Pool::new(self.wayland, &memory, file));

        let size = frame.size();
        let (width, height) = (size.0 as i32, size.1 as i32);
        if pool.buffers.get(&memory.offset).is_none_or(|(known, _)| *known != size) {
            let release = Release { held: self.held.clone(), offset: memory.offset };
            let (at, stride) = (memory.offset as i32, frame.stride() as i32);
            let format = wl_shm::Format::Xrgb8888;
            let buffer = pool.pool.create_buffer(at, width, height, stride, format, &self.wayland.queue, release);
            if let Some((_, old)) = pool.buffers.insert(memory.offset, (size, buffer)) {
                old.destroy();
            }
        }
        lock(&self.held).insert(memory.offset, frame.clone());
        let surface = &self.video.surface;
        surface.attach(Some(&pool.buffers[&memory.offset].1), 0, 0);
        surface.damage_buffer(0, 0, width, height);
        if let Some(presentation) = &self.wayland.presentation {
            presentation.feedback(surface, &self.wayland.queue, self.counters.clone());
        }
        surface.commit();
        self.wayland.flush();
    }

    /// Takes the picture away; the backdrop stays.
    fn clear(&self) {
        self.video.surface.attach(None, 0, 0);
        self.video.surface.commit();
        self.wayland.flush();
    }

    fn forget_pool(&mut self) {
        if let Some(mut pool) = self.pool.take() {
            pool.destroy();
        }
        lock(&self.held).clear();
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        self.video.destroy();
        self.backdrop.destroy();
        self.forget_pool();
        self.wayland.flush();
    }
}

/// Locked in the order of the fields.
#[derive(Default)]
struct Shared {
    /// `None` while the window is hidden: GTK ends its surface then and makes a new one later. Locked while drawing, so
    /// that nothing ends in the middle of it.
    shown: Mutex<Option<Shown>>,
    places: Mutex<Places>,
    latest: Latest,
    counters: Arc<Counters>,
}

#[derive(Default, Clone, Copy)]
struct Places {
    view: Place,
    hole: Option<Rect>,
}

impl Places {
    fn video(&self) -> Option<Place> {
        let hole = self.hole.filter(|hole| hole.width > 0 && hole.height > 0)?;
        Some((self.view.0 + hole.x, self.view.1 + hole.y, hole.width, hole.height))
    }
}

impl Shared {
    fn show_latest(&self, shown: &mut Shown) {
        match &*lock(&self.latest) {
            Some(frame) => shown.show(frame),
            None => shown.clear(),
        }
    }

    fn map(&self, window: &gtk::ApplicationWindow) -> Result<(), LayerError> {
        let mut shown = lock(&self.shown);
        if shown.is_some() {
            return Ok(());
        }
        let mut new = Shown::new(window, self.counters.clone())?;
        let places = *lock(&self.places);
        new.backdrop.place(places.view);
        if let Some(place) = places.video() {
            new.video.place(place);
            self.show_latest(&mut new);
        }
        *shown = Some(new);
        window.queue_draw();
        Ok(())
    }

    /// The web view got another place in the window.
    fn view_moved(&self, view: Place) {
        let mut shown = lock(&self.shown);
        let mut places = lock(&self.places);
        if places.view == view {
            return;
        }
        let moved = (places.view.0, places.view.1) != (view.0, view.1);
        places.view = view;
        if let Some(shown) = &mut *shown {
            shown.backdrop.place(view);
            if let Some(place) = places.video().filter(|_| moved) {
                shown.video.place(place);
            }
            shown.wayland.flush();
        }
    }

    fn set_hole(&self, hole: Option<Rect>) {
        let mut shown = lock(&self.shown);
        let mut places = lock(&self.places);
        let was_seen = places.video().is_some();
        places.hole = hole;
        if let Some(shown) = &mut *shown {
            let place = places.video();
            match place {
                Some(place) => {
                    shown.video.place(place);
                    if !was_seen {
                        self.show_latest(shown);
                    }
                }
                None => shown.clear(),
            }
            shown.wayland.flush();
        }
    }
}

impl Target for Shared {
    fn show(&self, frame: Arc<dyn Frame>) {
        count(&self.counters.received);
        let mut shown = lock(&self.shown);
        let seen = lock(&self.places).video().is_some();
        if let Some(shown) = shown.as_mut().filter(|_| seen) {
            shown.show(&frame);
        }
        *lock(&self.latest) = Some(frame);
    }

    fn clear(&self) {
        let shown = lock(&self.shown);
        *lock(&self.latest) = None;
        if let Some(shown) = &*shown {
            shown.clear();
        }
    }
}

pub struct SubsurfaceLayer {
    shared: Arc<Shared>,
    window: gtk::ApplicationWindow,
    web_view: gtk::Widget,
    on_window: Vec<glib::SignalHandlerId>,
    on_web_view: Option<glib::SignalHandlerId>,
}

impl SubsurfaceLayer {
    pub fn attach(window: &gtk::ApplicationWindow, web_view: &gtk::Widget) -> Result<Self, LayerError> {
        let shared = Arc::new(Shared::default());
        // Asked now, so that the caller can choose another layer.
        wayland(&window.display())?;

        // The surface also holds GTK's title bar and shadow, so GTK says where the web view is in it.
        let top = window.downgrade();
        let follow = {
            let shared = shared.clone();
            move |view: &gtk::Widget| {
                let Some(top) = top.upgrade() else { return };
                let (x, y) = view.translate_coordinates(&top, 0, 0).unwrap_or((0, 0));
                shared.view_moved((x, y, view.allocated_width(), view.allocated_height()));
            }
        };
        follow(web_view);
        if window.is_mapped() {
            shared.map(window)?;
        }
        let on_web_view = Some(web_view.connect_size_allocate(move |view, _| follow(view)));
        let (mapped, unmapped) = (shared.clone(), shared.clone());
        let on_window = vec![
            window.connect_map(move |window| {
                if let Err(error) = mapped.map(window) {
                    log::error!("{error}");
                }
            }),
            window.connect_unmap(move |_| drop(lock(&unmapped.shown).take())),
        ];
        Ok(Self { shared, window: window.clone(), web_view: web_view.clone(), on_window, on_web_view })
    }

    pub fn sink(&self) -> VideoSink {
        VideoSink(self.shared.clone())
    }

    pub fn set_rect(&self, hole: Option<Rect>) {
        self.shared.set_hole(hole);
    }

    pub fn stats(&self) -> LayerStats {
        self.shared.counters.read()
    }
}

impl Drop for SubsurfaceLayer {
    fn drop(&mut self) {
        for handler in self.on_window.drain(..) {
            self.window.disconnect(handler);
        }
        if let Some(handler) = self.on_web_view.take() {
            self.web_view.disconnect(handler);
        }
        // A sink that is still somewhere has no surface to draw to from now on.
        lock(&self.shared.shown).take();
        lock(&self.shared.latest).take();
    }
}

// ── The compositor's events, on their own thread ────────────────────────────

impl Dispatch<wl_buffer::WlBuffer, Release> for State {
    fn event(
        _: &mut Self,
        _: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        release: &Release,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            let gone = lock(&release.held).remove(&release.offset);
            drop(gone);
        }
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, Arc<Counters>> for State {
    fn event(
        _: &mut Self,
        _: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        counters: &Arc<Counters>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wp_presentation_feedback::Event::Presented { .. } => {
                counters.shown.fetch_add(1, Ordering::Relaxed);
            }
            wp_presentation_feedback::Event::Discarded => count(&counters.discarded),
            _ => {}
        }
    }
}

macro_rules! nothing_to_hear {
    ($($object:ty: $data:ty),* $(,)?) => {
        $(impl Dispatch<$object, $data> for State {
            fn event(
                _: &mut Self,
                _: &$object,
                _: <$object as Proxy>::Event,
                _: &$data,
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        })*
    };
}

nothing_to_hear! {
    wl_compositor::WlCompositor: (),
    wl_region::WlRegion: (),
    wl_registry::WlRegistry: GlobalListContents,
    wl_shm::WlShm: (),
    wl_shm_pool::WlShmPool: (),
    wl_subcompositor::WlSubcompositor: (),
    wl_subsurface::WlSubsurface: (),
    wl_surface::WlSurface: (),
    wp_presentation::WpPresentation: (),
    wp_viewport::WpViewport: (),
    wp_viewporter::WpViewporter: (),
}
