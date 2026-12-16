//! Wayland: a `wl_subsurface` placed *below* the GTK window's own surface. The web view stays where it is; where it is
//! transparent the compositor shows the video. Frames go from mpv's render thread straight to the compositor (the
//! buffers are the pool's slots), scaled by the compositor (wp_viewport). GTK and WebKit do not repaint for a frame.
use crate::frames::{now_ns, Frame, FrameBus, BACKDROP_OFFSET, POOL_BYTES, SLOT_BYTES};
use crate::stats::WindowStats;
use gtk::glib::translate::ToGlibPtr;
use gtk::prelude::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_buffer, wl_compositor, wl_region, wl_registry, wl_shm, wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};

extern "C" {
    fn gdk_wayland_display_get_wl_display(d: *mut gtk::gdk::ffi::GdkDisplay) -> *mut c_void;
    fn gdk_wayland_window_get_wl_surface(w: *mut gtk::gdk::ffi::GdkWindow) -> *mut c_void;
}

struct State;

/// The frames a window's buffers still hold, until the compositor releases them.
type Held = Arc<Mutex<HashMap<usize, Arc<Frame>>>>;

struct Wl {
    conn: Connection,
    qh: QueueHandle<State>,
    compositor: wl_compositor::WlCompositor,
    sub: wl_subcompositor::WlSubcompositor,
    viewporter: wp_viewporter::WpViewporter,
    presentation: Option<wp_presentation::WpPresentation>,
    pool: wl_shm_pool::WlShmPool,
}

fn wl(bus: &FrameBus) -> &'static Wl {
    static WL: OnceLock<Wl> = OnceLock::new();
    WL.get_or_init(|| {
        let display = gtk::gdk::Display::default().unwrap();
        let backend = unsafe { wayland_backend::client::Backend::from_foreign_display(gdk_wayland_display_get_wl_display(display.to_glib_none().0).cast()) };
        let conn = Connection::from_backend(backend);
        let (globals, mut queue) = registry_queue_init::<State>(&conn).expect("registry");
        let qh = queue.handle();
        let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).expect("wl_shm");
        let wl = Wl {
            compositor: globals.bind(&qh, 4..=5, ()).expect("wl_compositor"),
            sub: globals.bind(&qh, 1..=1, ()).expect("wl_subcompositor"),
            viewporter: globals.bind(&qh, 1..=1, ()).expect("wp_viewporter"),
            presentation: globals.bind(&qh, 1..=1, ()).ok(),
            pool: shm.create_pool(bus.pool.fd(), POOL_BYTES as i32, &qh, ()),
            conn,
            qh,
        };
        std::thread::Builder::new().name("wl-video".into()).spawn(move || while queue.blocking_dispatch(&mut State).is_ok() {}).unwrap();
        wl
    })
}

/// A surface below the window's own one, never a target for the mouse: clicks belong to the web view even where it
/// is transparent.
struct Below {
    surface: wl_surface::WlSurface,
    subsurface: wl_subsurface::WlSubsurface,
    viewport: wp_viewport::WpViewport,
    at: Mutex<Option<(i32, i32)>>,
}

impl Below {
    fn new(wl: &Wl, parent: &wl_surface::WlSurface) -> Self {
        let surface = wl.compositor.create_surface(&wl.qh, ());
        let subsurface = wl.sub.get_subsurface(&surface, parent, &wl.qh, ());
        subsurface.place_below(parent);
        subsurface.set_desync();
        let region = wl.compositor.create_region(&wl.qh, ());
        surface.set_input_region(Some(&region));
        region.destroy();
        let viewport = wl.viewporter.get_viewport(&surface, &wl.qh, ());
        Self { surface, subsurface, viewport, at: Default::default() }
    }
    fn set_rect(&self, (x, y, w, h): Rect) {
        // Only when it moved: a new position waits for the window's own commit, and frames sent meanwhile are dropped.
        if self.at.lock().unwrap().replace((x, y)) != Some((x, y)) {
            self.subsurface.set_position(x, y);
        }
        self.viewport.set_destination(w.max(1), h.max(1));
        self.surface.commit();
    }
    fn destroy(&self) {
        self.viewport.destroy();
        self.subsurface.destroy();
        self.surface.destroy();
    }
}

type Rect = (i32, i32, i32, i32);

struct Layer {
    wl: &'static Wl,
    video: Below,
    /// Dark and as large as the web view, below the video: when the hole and the video are apart for a frame
    /// (resizing), this shows and not the desktop.
    backdrop: Below,
    buffers: Mutex<HashMap<usize, (usize, usize, wl_buffer::WlBuffer)>>,
    held: Held,
    stats: Arc<WindowStats>,
}

impl Layer {
    /// Main thread, window mapped.
    fn new(window: &gtk::ApplicationWindow, bus: &FrameBus, stats: Arc<WindowStats>) -> Arc<Self> {
        let wl = wl(bus);
        let parent = unsafe {
            let ptr = gdk_wayland_window_get_wl_surface(window.window().expect("realized").to_glib_none().0);
            let id = wayland_backend::client::ObjectId::from_ptr(wl_surface::WlSurface::interface(), ptr.cast()).expect("parent surface");
            wl_surface::WlSurface::from_id(&wl.conn, id).unwrap()
        };
        // `place_below(parent)` puts each new one directly under the window: the backdrop first, then the video above it.
        let (backdrop, video) = (Below::new(wl, &parent), Below::new(wl, &parent));
        let dark = wl.pool.create_buffer(BACKDROP_OFFSET as i32, 1, 1, 4, wl_shm::Format::Xrgb8888, &wl.qh, (usize::MAX, Held::default()));
        backdrop.surface.attach(Some(&dark), 0, 0);
        backdrop.surface.damage_buffer(0, 0, 1, 1);
        backdrop.surface.commit();
        Arc::new(Self { wl, video, backdrop, buffers: Default::default(), held: Default::default(), stats })
    }

    /// Main thread. Window coordinates (logical pixels from the surface's corner). The position is applied with the
    /// window's next own commit, so the caller queues a draw.
    fn set_rect(&self, r: Rect) {
        self.video.set_rect(r);
        let _ = self.wl.conn.flush();
    }
    fn set_view(&self, r: Rect) {
        self.backdrop.set_rect(r);
        let _ = self.wl.conn.flush();
    }

    /// Any thread (mpv's render thread).
    fn show(&self, f: &Arc<Frame>) {
        let mut bufs = self.buffers.lock().unwrap();
        if bufs.get(&f.slot).is_none_or(|b| (b.0, b.1) != (f.w, f.h)) {
            if let Some(old) = bufs.remove(&f.slot) {
                old.2.destroy();
            }
            // One wl_buffer per window over the same memory: with a shared one, `release` would be undefined.
            let b = self.wl.pool.create_buffer((f.slot * SLOT_BYTES) as i32, f.w as i32, f.h as i32, f.stride as i32, wl_shm::Format::Xrgb8888, &self.wl.qh, (f.slot, self.held.clone()));
            bufs.insert(f.slot, (f.w, f.h, b));
        }
        self.held.lock().unwrap().insert(f.slot, f.clone());
        self.video.surface.attach(Some(&bufs[&f.slot].2), 0, 0);
        self.video.surface.damage_buffer(0, 0, f.w as i32, f.h as i32);
        if let Some(p) = &self.wl.presentation {
            p.feedback(&self.video.surface, &self.wl.qh, (f.seq, f.published_ns, self.stats.clone()));
        }
        self.video.surface.commit();
        self.stats.sent();
        let _ = self.wl.conn.flush();
    }

    fn destroy(&self) {
        self.video.destroy();
        self.backdrop.destroy();
        for (_, b) in self.buffers.lock().unwrap().drain() {
            b.2.destroy();
        }
        self.held.lock().unwrap().clear();
        let _ = self.wl.conn.flush();
    }
}

/// The layer of one window for its whole life. GTK destroys the window's surface when the window is hidden and makes a
/// new one when it is shown again, so the subsurface is made and destroyed with it.
pub struct Slot {
    bus: Arc<FrameBus>,
    stats: Arc<WindowStats>,
    layer: Mutex<Option<Arc<Layer>>>,
    rect: Mutex<Rect>,
    view: Mutex<Rect>,
}

impl Slot {
    pub fn new(window: &gtk::ApplicationWindow, web_view: &gtk::Widget, bus: &Arc<FrameBus>, stats: Arc<WindowStats>) -> Arc<Self> {
        let slot = Arc::new(Self { bus: bus.clone(), stats, layer: Default::default(), rect: Default::default(), view: Default::default() });
        // GTK lays the window out: the backdrop follows in the same commit, without asking the page.
        let (s, top) = (slot.clone(), window.clone());
        let follow = move |v: &gtk::Widget| {
            let (x, y) = v.translate_coordinates(&top, 0, 0).unwrap_or((0, 0));
            let r = (x, y, v.allocated_width(), v.allocated_height());
            *s.view.lock().unwrap() = r;
            if let Some(l) = &*s.layer.lock().unwrap() {
                l.set_view(r);
            }
        };
        follow(web_view);
        web_view.connect_size_allocate(move |v, _| follow(v));
        if window.is_mapped() {
            slot.attach(window);
        }
        let s = slot.clone();
        window.connect_map(move |w| s.attach(w));
        let s = slot.clone();
        window.connect_unmap(move |_| s.detach());
        let s = slot.clone();
        bus.subscribe(move |f| {
            // Held while drawing, so `detach` never destroys a surface in use.
            if let Some(l) = &*s.layer.lock().unwrap() {
                l.show(f);
            }
        });
        slot
    }
    fn attach(&self, window: &gtk::ApplicationWindow) {
        let mut l = self.layer.lock().unwrap();
        if l.is_some() {
            return;
        }
        let new = Layer::new(window, &self.bus, self.stats.clone());
        new.set_view(*self.view.lock().unwrap());
        let r = *self.rect.lock().unwrap();
        if r.2 > 0 {
            new.set_rect(r);
        }
        if let Some(f) = self.bus.latest() {
            new.show(&f);
        }
        *l = Some(new);
        window.queue_draw();
    }
    pub fn detach(&self) {
        if let Some(l) = self.layer.lock().unwrap().take() {
            l.destroy();
        }
    }
    pub fn set_rect(&self, r: Rect) {
        *self.rect.lock().unwrap() = r;
        if let Some(l) = &*self.layer.lock().unwrap() {
            l.set_rect(r);
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, (usize, Held)> for State {
    fn event(_: &mut Self, _: &wl_buffer::WlBuffer, e: wl_buffer::Event, (slot, held): &(usize, Held), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = e {
            held.lock().unwrap().remove(slot);
        }
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, (u64, u64, Arc<WindowStats>)> for State {
    fn event(_: &mut Self, _: &wp_presentation_feedback::WpPresentationFeedback, e: wp_presentation_feedback::Event, (seq, published, stats): &(u64, u64, Arc<WindowStats>), _: &Connection, _: &QueueHandle<Self>) {
        match e {
            wp_presentation_feedback::Event::Presented { tv_sec_hi, tv_sec_lo, tv_nsec, .. } => {
                let at = (((tv_sec_hi as u64) << 32) | tv_sec_lo as u64) * 1_000_000_000 + tv_nsec as u64;
                stats.shown(*seq, *published, if at == 0 { now_ns() } else { at });
            }
            wp_presentation_feedback::Event::Discarded => stats.discarded(),
            _ => {}
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<wp_presentation::WpPresentation, ()> for State {
    fn event(_: &mut Self, _: &wp_presentation::WpPresentation, e: wp_presentation::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wp_presentation::Event::ClockId { clk_id } = e {
            if clk_id != libc::CLOCK_MONOTONIC as u32 {
                eprintln!("presentation clock is {clk_id}, latencies are wrong");
            }
        }
    }
}
macro_rules! quiet {
    ($($t:ty),*) => { $(impl Dispatch<$t, ()> for State {
        fn event(_: &mut Self, _: &$t, _: <$t as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    })* };
}
quiet!(wl_compositor::WlCompositor, wl_region::WlRegion, wl_shm::WlShm, wl_shm_pool::WlShmPool, wl_subcompositor::WlSubcompositor,
    wl_subsurface::WlSubsurface, wl_surface::WlSurface, wp_viewporter::WpViewporter, wp_viewport::WpViewport);
