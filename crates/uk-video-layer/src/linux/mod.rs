mod subsurface;
mod widget;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gtk::prelude::*;

use crate::{LayerError, LayerKind, LayerStats, Rect, VideoSink};

/// The video layer of one window. Made, moved and dropped on the main thread; the pictures come through
/// [`VideoLayer::sink`].
pub struct VideoLayer {
    kind: LayerKind,
    window: gtk::ApplicationWindow,
    layer: Layer,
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
        Ok(Self { kind, window: window.clone(), layer })
    }

    pub fn kind(&self) -> LayerKind {
        self.kind
    }

    pub fn sink(&self) -> VideoSink {
        match &self.layer {
            Layer::Subsurface(layer) => layer.sink(),
            Layer::Widget(layer) => layer.sink(),
        }
    }

    /// Where the page has its hole now; `None` takes the video away while the page shows something else. The picture
    /// fills it, so the page gives the hole the video's proportions.
    pub fn set_rect(&self, hole: Option<Rect>) {
        match &self.layer {
            Layer::Subsurface(layer) => layer.set_rect(hole),
            Layer::Widget(layer) => layer.set_rect(hole),
        }
        self.window.queue_draw();
    }

    pub fn stats(&self) -> LayerStats {
        match &self.layer {
            Layer::Subsurface(layer) => layer.stats(),
            Layer::Widget(layer) => layer.stats(),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
