use std::sync::Arc;

use uk_media::{Frame, FrameBus, FrameEvent, MediaChannel, Subscription};
use uk_video_layer::VideoSink;

/// A place in the window for a song's picture. Called on the player's thread: take it and return.
pub trait Screen: Send + Sync + 'static {
    fn show(&self, frame: &Arc<Frame>);
    /// Another song, or none.
    fn clear(&self);
}

impl Screen for VideoSink {
    fn show(&self, frame: &Arc<Frame>) {
        VideoSink::show(self, Arc::new(Picture(frame.clone())));
    }

    fn clear(&self) {
        VideoSink::clear(self);
    }
}

/// Keeps a place supplied. Dropping it ends that; do it before the window's layer goes.
#[must_use = "the screen gets no pictures once this is dropped"]
pub struct ScreenPass(#[allow(dead_code)] Subscription);

impl ScreenPass {
    pub(super) fn new(channel: &MediaChannel, screen: impl Screen) -> Self {
        let frames: &FrameBus = channel.frames();
        // One that comes in mid-song, perhaps while it is paused, has the picture at once.
        if let Some(frame) = frames.latest() {
            screen.show(&frame);
        }
        Self(frames.subscribe(move |event| match event {
            FrameEvent::Frame(frame) => screen.show(frame),
            FrameEvent::SourceChanged => screen.clear(),
        }))
    }
}

/// `uk-media`'s frame for `uk-video-layer`; the two do not know each other.
struct Picture(Arc<Frame>);

impl uk_video_layer::Frame for Picture {
    fn size(&self) -> (usize, usize) {
        (self.0.width, self.0.height)
    }

    fn stride(&self) -> usize {
        self.0.stride
    }

    fn seq(&self) -> u64 {
        self.0.seq
    }

    fn bytes(&self) -> &[u8] {
        self.0.bytes()
    }

    #[cfg(target_os = "linux")]
    fn shared_memory(&self) -> uk_video_layer::SharedMemory<'_> {
        let (file, len) = self.0.shared_memory();
        uk_video_layer::SharedMemory { file, len, offset: self.0.offset() }
    }
}
