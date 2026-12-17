//! Wayland: surfaces below the window's own one, a black one and one for each picture. The web view stays where it is; where it is transparent the
//! compositor shows them. The frames go from mpv's thread straight to the compositor, which reads them where they are
//! and scales them. GTK and WebKit repaint nothing.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::os::fd::{AsFd, OwnedFd};
use std::rc::Rc;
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

use super::{Counters, Latest, Redraw, count, lock};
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

    /// In the window's coordinates. It counts from the surface's next commit; `true`: a new position, which counts from
    /// the window's own next commit, so the caller has the window drawn.
    fn place(&mut self, at: Rect) -> bool {
        self.viewport.set_destination(at.width.max(1), at.height.max(1));
        // Only when it moved: frames sent before that commit would wait for it.
        let moved = self.position.replace((at.x, at.y)) != Some((at.x, at.y));
        if moved {
            self.subsurface.set_position(at.x, at.y);
        }
        moved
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

/// The frames' file as the compositor knows it. One buffer per picture and slot: with a shared one nobody could say which
/// picture has let go.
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

/// The window's own surface, while it has one.
fn surface_of(window: &gtk::ApplicationWindow, wayland: &Wayland) -> Result<wl_surface::WlSurface, LayerError> {
    let no_surface = || LayerError("the window has no surface".into());
    let gdk_window = window.window().ok_or_else(no_surface)?;
    // SAFETY: a mapped window of a Wayland display has a surface, and it lives until `unmap`, where all of ours end.
    let id = unsafe {
        let surface = gdk_wayland_window_get_wl_surface(gdk_window.to_glib_none().0);
        if surface.is_null() {
            return Err(no_surface());
        }
        ObjectId::from_ptr(wl_surface::WlSurface::interface(), surface.cast())
    };
    let id = id.map_err(|_| no_surface())?;
    wl_surface::WlSurface::from_id(&wayland.connection, id).map_err(|_| no_surface())
}

/// As large as the web view. It changes together with the window, so nothing of it sticks out of a window that gets
/// smaller, and while a hole and its video are apart for a moment it shows instead of the desktop.
struct Backdrop(&'static Wayland, Surface);

impl Backdrop {
    fn new(wayland: &'static Wayland, parent: &wl_surface::WlSurface, view: Rect) -> Self {
        let mut backdrop = Surface::below(wayland, parent);
        backdrop.subsurface.set_sync();
        backdrop.surface.attach(Some(&wayland.black), 0, 0);
        backdrop.surface.damage_buffer(0, 0, 1, 1);
        backdrop.place(view);
        backdrop.surface.commit();
        Self(wayland, backdrop)
    }

    fn place(&mut self, view: Rect) {
        self.1.place(view);
        self.1.surface.commit();
        self.0.flush();
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        self.1.destroy();
        self.0.flush();
    }
}

/// A picture's surface in a window that is on the screen.
struct Shown {
    wayland: &'static Wayland,
    video: Surface,
    pool: Option<Pool>,
    held: Held,
    counters: Arc<Counters>,
}

impl Shown {
    fn new(wayland: &'static Wayland, parent: &wl_surface::WlSurface, counters: Arc<Counters>) -> Self {
        let video = Surface::below(wayland, parent);
        video.subsurface.set_desync();
        Self { wayland, video, pool: None, held: Held::default(), counters }
    }

    /// `hole`: in the window's coordinates. `true`: the window has to be drawn.
    fn show(&mut self, frame: &Arc<dyn Frame>, hole: Rect) -> bool {
        let memory = frame.shared_memory();
        // By what it is, not by its number: a closed file's number is given to another one.
        let Ok(stat) = rustix::fs::fstat(memory.file) else { return false };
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
        let moved = self.video.place(hole.fit(size));
        let surface = &self.video.surface;
        surface.attach(Some(&pool.buffers[&memory.offset].1), 0, 0);
        surface.damage_buffer(0, 0, width, height);
        if let Some(presentation) = &self.wayland.presentation {
            presentation.feedback(surface, &self.wayland.queue, self.counters.clone());
        }
        surface.commit();
        self.wayland.flush();
        moved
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
        self.forget_pool();
        self.wayland.flush();
    }
}

/// Locked in the order of the fields.
struct Shared {
    /// `None` while the window is hidden: GTK ends its surface then and makes a new one later. Locked while drawing, so
    /// that nothing ends in the middle of it.
    shown: Mutex<Option<Shown>>,
    places: Mutex<Places>,
    latest: Latest,
    counters: Arc<Counters>,
    window: Arc<Redraw>,
}

#[derive(Default, Clone, Copy)]
struct Places {
    /// The web view in the window.
    view: Rect,
    /// In the web view.
    hole: Option<Rect>,
}

impl Places {
    fn hole_in_window(&self) -> Option<Rect> {
        self.hole.map(|hole| Rect { x: self.view.x + hole.x, y: self.view.y + hole.y, ..hole })
    }
}

impl Shared {
    fn map(&self, mut new: Shown) {
        let mut shown = lock(&self.shown);
        self.show_latest(&mut new);
        *shown = Some(new);
    }

    /// Where it belongs now, or nowhere.
    fn show_latest(&self, shown: &mut Shown) {
        let hole = lock(&self.places).hole_in_window();
        match (&*lock(&self.latest), hole) {
            (Some(frame), Some(hole)) => _ = shown.show(frame, hole),
            _ => shown.clear(),
        }
    }

    fn change_places(&self, change: impl FnOnce(&mut Places)) {
        let mut shown = lock(&self.shown);
        let (before, now) = {
            let mut places = lock(&self.places);
            let before = places.hole_in_window();
            change(&mut places);
            (before, places.hole_in_window())
        };
        if let Some(shown) = shown.as_mut().filter(|_| before != now) {
            self.show_latest(shown);
            self.window.queue();
        }
    }
}

impl Target for Shared {
    fn show(&self, frame: Arc<dyn Frame>) {
        count(&self.counters.received);
        let mut shown = lock(&self.shown);
        let hole = lock(&self.places).hole_in_window();
        if let (Some(shown), Some(hole)) = (&mut *shown, hole)
            && shown.show(&frame, hole)
        {
            // A picture of other proportions than the last one
            self.window.queue();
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

/// On the main thread.
struct Window {
    window: gtk::ApplicationWindow,
    wayland: &'static Wayland,
    view: Cell<Rect>,
    backdrop: RefCell<Option<Backdrop>>,
    pictures: RefCell<Vec<Arc<Shared>>>,
}

impl Window {
    fn map(&self) -> Result<(), LayerError> {
        if self.backdrop.borrow().is_some() {
            return Ok(());
        }
        let parent = surface_of(&self.window, self.wayland)?;
        *self.backdrop.borrow_mut() = Some(Backdrop::new(self.wayland, &parent, self.view.get()));
        for picture in &*self.pictures.borrow() {
            picture.map(Shown::new(self.wayland, &parent, picture.counters.clone()));
        }
        self.window.queue_draw();
        Ok(())
    }

    fn unmap(&self) {
        for picture in &*self.pictures.borrow() {
            drop(lock(&picture.shown).take());
        }
        drop(self.backdrop.borrow_mut().take());
    }

    /// The web view got another place in the window.
    fn view_moved(&self, view: Rect) {
        if self.view.replace(view) == view {
            return;
        }
        if let Some(backdrop) = &mut *self.backdrop.borrow_mut() {
            backdrop.place(view);
        }
        for picture in &*self.pictures.borrow() {
            picture.change_places(|places| places.view = view);
        }
    }
}

pub struct SubsurfaceLayer {
    inner: Rc<Window>,
    web_view: gtk::Widget,
    on_window: Vec<glib::SignalHandlerId>,
    on_web_view: Option<glib::SignalHandlerId>,
}

impl SubsurfaceLayer {
    pub fn attach(window: &gtk::ApplicationWindow, web_view: &gtk::Widget) -> Result<Self, LayerError> {
        let inner = Rc::new(Window {
            window: window.clone(),
            // Asked now, so that the caller can choose another layer.
            wayland: wayland(&window.display())?,
            view: Cell::default(),
            backdrop: RefCell::default(),
            pictures: RefCell::default(),
        });
        // The surface also holds GTK's title bar and shadow, so GTK says where the web view is in it.
        let follow = {
            let inner = inner.clone();
            move |view: &gtk::Widget| {
                let (x, y) = view.translate_coordinates(&inner.window, 0, 0).unwrap_or((0, 0));
                inner.view_moved(Rect { x, y, width: view.allocated_width(), height: view.allocated_height() });
            }
        };
        follow(web_view);
        if window.is_mapped() {
            inner.map()?;
        }
        let on_web_view = Some(web_view.connect_size_allocate(move |view, _| follow(view)));
        let (mapped, unmapped) = (inner.clone(), inner.clone());
        let on_window = vec![
            window.connect_map(move |_| {
                if let Err(error) = mapped.map() {
                    log::error!("{error}");
                }
            }),
            window.connect_unmap(move |_| unmapped.unmap()),
        ];
        Ok(Self { inner, web_view: web_view.clone(), on_window, on_web_view })
    }

    pub fn picture(&self) -> SubsurfacePicture {
        let inner = &self.inner;
        let shared = Arc::new(Shared {
            shown: Mutex::default(),
            places: Mutex::new(Places { view: inner.view.get(), hole: None }),
            latest: Latest::default(),
            counters: Arc::default(),
            window: Redraw::of(&inner.window),
        });
        if inner.backdrop.borrow().is_some()
            && let Ok(parent) = surface_of(&inner.window, inner.wayland)
        {
            shared.map(Shown::new(inner.wayland, &parent, shared.counters.clone()));
        }
        inner.pictures.borrow_mut().push(shared.clone());
        SubsurfacePicture { shared, window: inner.clone() }
    }
}

/// A widget that was destroyed has let go of its handlers already.
fn disconnect(object: &impl IsA<glib::Object>, handler: glib::SignalHandlerId) {
    let object = object.upcast_ref::<glib::Object>();
    // SAFETY: the object is alive, this holds it; the number is only looked up.
    let is_connected = unsafe { glib::gobject_ffi::g_signal_handler_is_connected(object.as_ptr(), handler.as_raw()) };
    if is_connected != 0 {
        object.disconnect(handler);
    }
}

impl Drop for SubsurfaceLayer {
    fn drop(&mut self) {
        for handler in self.on_window.drain(..) {
            disconnect(&self.inner.window, handler);
        }
        if let Some(handler) = self.on_web_view.take() {
            disconnect(&self.web_view, handler);
        }
        // A sink that is still somewhere has no surface to draw to from now on.
        self.inner.unmap();
        for picture in self.inner.pictures.take() {
            lock(&picture.latest).take();
        }
    }
}

pub struct SubsurfacePicture {
    shared: Arc<Shared>,
    window: Rc<Window>,
}

impl SubsurfacePicture {
    pub fn sink(&self) -> VideoSink {
        VideoSink(self.shared.clone())
    }

    pub fn set_rect(&self, hole: Option<Rect>) {
        self.shared.change_places(|places| places.hole = hole);
    }

    pub fn stats(&self) -> LayerStats {
        self.shared.counters.read()
    }
}

impl Drop for SubsurfacePicture {
    fn drop(&mut self) {
        self.window.pictures.borrow_mut().retain(|picture| !Arc::ptr_eq(picture, &self.shared));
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
