mod subsurface;
mod widget;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gtk::{glib, prelude::*};

use crate::{LayerError, LayerKind, LayerStats, Rect, VideoSink};

/// The video layer of one window. It and its pictures are made, moved and dropped on the main thread; the frames come
/// through [`VideoPicture::sink`].
pub struct VideoLayer {
    kind: LayerKind,
    layer: Layer,
}

/// One hole of the page and what is seen in it. One made later lies above.
pub struct VideoPicture(Picture);

enum Picture {
    Subsurface(subsurface::SubsurfacePicture),
    Widget(widget::WidgetPicture),
}

enum Layer {
    Subsurface(subsurface::SubsurfaceLayer),
    Widget(widget::WidgetLayer),
}

impl VideoLayer {
    /// Puts the layer below `web_view`, which has to be transparent where the video is to be seen. `setting` overrides
    /// the choice for this system; one that does not work here is replaced, and the log says so.
    pub fn attach(
        window: &gtk::ApplicationWindow,
        web_view: &gtk::Widget,
        setting: Option<LayerKind>,
    ) -> Result<Self, LayerError> {
        let wayland = window.display().type_().name() == "GdkWaylandDisplay";
        let mut kind = match setting {
            Some(LayerKind::Subsurface) if !wayland => {
                log::warn!("the video layer `subsurface` needs Wayland");
                LayerKind::Cairo
            }
            Some(kind) => kind,
            None if wayland => LayerKind::Subsurface,
            None => LayerKind::Cairo,
        };
        let mut layer = None;
        if kind == LayerKind::Subsurface {
            match subsurface::SubsurfaceLayer::attach(window, web_view) {
                Ok(made) => layer = Some(Layer::Subsurface(made)),
                Err(LayerError(why)) => {
                    log::warn!("no subsurface ({why}), so OpenGL");
                    kind = LayerKind::Gl;
                }
            }
        }
        let layer = match layer {
            Some(layer) => layer,
            None => Layer::Widget(widget::WidgetLayer::attach(web_view, kind == LayerKind::Gl)?),
        };
        log::info!("video layer: {kind}");
        Ok(Self { kind, layer })
    }

    pub fn kind(&self) -> LayerKind {
        self.kind
    }

    pub fn picture(&self) -> VideoPicture {
        VideoPicture(match &self.layer {
            Layer::Subsurface(layer) => Picture::Subsurface(layer.picture()),
            Layer::Widget(layer) => Picture::Widget(layer.picture()),
        })
    }
}

impl VideoPicture {
    pub fn sink(&self) -> VideoSink {
        match &self.0 {
            Picture::Subsurface(picture) => picture.sink(),
            Picture::Widget(picture) => picture.sink(),
        }
    }

    /// Where the page has its hole now; `None` takes the video away while the page shows something else. The picture is
    /// as large as it can be in there with its own proportions; the rest of the hole is black.
    pub fn set_rect(&self, hole: Option<Rect>) {
        let hole = hole.filter(|hole| !hole.is_empty());
        match &self.0 {
            Picture::Subsurface(picture) => picture.set_rect(hole),
            Picture::Widget(picture) => picture.set_rect(hole),
        }
    }

    pub fn stats(&self) -> LayerStats {
        match &self.0 {
            Picture::Subsurface(picture) => picture.stats(),
            Picture::Widget(picture) => picture.stats(),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Has a widget drawn again, asked from any thread. One redraw waits for the main thread, however often it is asked.
struct Redraw {
    widget: glib::SendWeakRef<gtk::Widget>,
    queued: AtomicBool,
}

impl Redraw {
    fn of(widget: &impl IsA<gtk::Widget>) -> Arc<Self> {
        let widget = glib::SendWeakRef::from(widget.upcast_ref::<gtk::Widget>().downgrade());
        Arc::new(Self { widget, queued: AtomicBool::new(false) })
    }

    fn queue(self: &Arc<Self>) {
        if self.queued.swap(true, Ordering::AcqRel) {
            return;
        }
        let this = self.clone();
        glib::MainContext::default().invoke_with_priority(glib::Priority::HIGH, move || {
            this.queued.store(false, Ordering::Release);
            if let Some(widget) = this.widget.upgrade() {
                widget.queue_draw();
            }
        });
    }
}

/// The newest picture, for a window that has to show it again.
type Latest = Mutex<Option<Arc<dyn crate::Frame>>>;

#[derive(Default)]
struct Counters {
    received: AtomicU64,
    shown: AtomicU64,
    discarded: AtomicU64,
}

fn count(counter: &AtomicU64) {
    counter.fetch_add(1, Ordering::Relaxed);
}

impl Counters {
    fn read(&self) -> LayerStats {
        let get = |counter: &AtomicU64| counter.load(Ordering::Relaxed);
        LayerStats { received: get(&self.received), shown: get(&self.shown), discarded: get(&self.discarded) }
    }
}
