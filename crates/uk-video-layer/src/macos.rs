//! AppKit views live on the main thread. The decoder only replaces a pending frame.
use super::*;
use std::ffi::c_void;
use std::sync::Mutex;

type View = *mut c_void;
unsafe extern "C" {
    fn uk_backing(web: View) -> View;
    fn uk_picture(backing: View) -> View;
    fn uk_remove(view: View);
    fn uk_rect(view: View, x: i32, y: i32, width: i32, height: i32);
    fn uk_schedule(draw: extern "C" fn(*const c_void), context: *const c_void);
    fn uk_draw(view: View, bytes: *const u8, width: usize, height: usize, stride: usize);
}

pub struct VideoLayer(View);
pub struct VideoPicture(View, Arc<Queue>);

impl VideoLayer {
    /// # Safety
    /// Pass a live WKWebView on the main thread.
    pub unsafe fn attach(web: View, _: Option<LayerKind>) -> Result<Self, LayerError> {
        let view = unsafe { uk_backing(web) };
        if view.is_null() {
            return Err(LayerError("the web view has no parent".into()));
        }
        Ok(Self(view))
    }

    pub fn kind(&self) -> LayerKind {
        LayerKind::CoreAnimation
    }

    pub fn picture(&self) -> VideoPicture {
        // SAFETY: the retained view belongs to this non-Send layer.
        let view = unsafe { uk_picture(self.0) };
        VideoPicture(view, Arc::new(Queue(Mutex::new(State { view: view as usize, ..State::default() }))))
    }
}

impl Drop for VideoLayer {
    fn drop(&mut self) {
        unsafe { uk_remove(self.0) }
    }
}

impl VideoPicture {
    pub fn sink(&self) -> VideoSink {
        VideoSink(Arc::new(Sender(Arc::downgrade(&self.1))))
    }

    pub fn set_rect(&self, hole: Option<Rect>) {
        let r = hole.unwrap_or_default();
        unsafe { uk_rect(self.0, r.x, r.y, r.width, r.height) }
    }

    pub fn stats(&self) -> LayerStats {
        self.1.0.lock().unwrap().stats
    }
}

impl Drop for VideoPicture {
    fn drop(&mut self) {
        // Invalidate queued draws before releasing the view, both on the main thread.
        self.1.0.lock().unwrap().view = 0;
        unsafe { uk_remove(self.0) }
    }
}

#[derive(Default)]
struct State {
    view: usize,
    scheduled: bool,
    frame: Option<Arc<dyn Frame>>,
    stats: LayerStats,
}

impl State {
    fn replace(&mut self, frame: Option<Arc<dyn Frame>>) -> bool {
        self.stats.received += u64::from(frame.is_some());
        self.stats.discarded += u64::from(self.frame.is_some());
        self.frame = frame;
        !std::mem::replace(&mut self.scheduled, true)
    }
}

struct Queue(Mutex<State>);
struct Sender(std::sync::Weak<Queue>);

impl Sender {
    fn send(&self, frame: Option<Arc<dyn Frame>>) {
        let Some(queue) = self.0.upgrade() else { return };
        let schedule = queue.0.lock().unwrap().replace(frame);
        if schedule {
            // dispatch_async_f runs draw exactly once, consuming this reference.
            unsafe { uk_schedule(draw, Arc::into_raw(queue).cast()) }
        }
    }
}

impl Target for Sender {
    fn show(&self, frame: Arc<dyn Frame>) {
        self.send(Some(frame));
    }
    fn clear(&self) {
        self.send(None);
    }
}

extern "C" fn draw(context: *const c_void) {
    let queue = unsafe { Arc::from_raw(context.cast::<Queue>()) };
    let (view, frame) = {
        let mut state = queue.0.lock().unwrap();
        state.scheduled = false;
        (state.view as View, state.frame.take())
    };
    if view.is_null() {
        return;
    }
    // SAFETY: only the main thread can remove the view. uk_draw copies the bytes.
    if let Some(frame) = frame {
        let (w, h) = frame.size();
        let stride = frame.stride();
        let bytes = frame.bytes();
        if w > 0 && h > 0 && w <= stride / 4 && h <= bytes.len() / stride {
            unsafe { uk_draw(view, bytes.as_ptr(), w, h, stride) }
            queue.0.lock().unwrap().stats.shown += 1;
        }
    } else {
        unsafe { uk_draw(view, std::ptr::null(), 0, 0, 0) }
    }
}

#[test]
fn only_one_callback_for_a_burst_and_clear_cancels_the_picture() {
    struct Pixel;
    impl Frame for Pixel {
        fn size(&self) -> (usize, usize) {
            (1, 1)
        }
        fn stride(&self) -> usize {
            4
        }
        fn seq(&self) -> u64 {
            1
        }
        fn bytes(&self) -> &[u8] {
            &[0; 4]
        }
    }
    let mut state = State::default();
    assert!(state.replace(Some(Arc::new(Pixel))));
    assert!(!state.replace(Some(Arc::new(Pixel))));
    assert!(!state.replace(None));
    assert!(state.frame.is_none());
    assert_eq!(state.stats, LayerStats { received: 2, discarded: 2, shown: 0 });
}
