/// Where a song is whose player shows the picture too. With a picture mpv's own time is that of the one about to be shown:
/// one or two pictures, 33–42 ms, ahead of what is heard. The song's clock goes by the sound. Pure.
#[derive(Debug, Clone, Copy, Default)]
pub struct SoundPosition {
    /// How far mpv's time was ahead of the sound when both were known last.
    ahead_sec: f64,
}

impl SoundPosition {
    /// `time_pos_sec`: mpv's own time. `sound_sec`: where the sound is. mpv does not know that before it begins, nor for
    /// its last 0.4 s and after it; then the distance stays as it was, so that the position goes on evenly. Before any
    /// sound (and for a video without one) it is mpv's time.
    pub fn at(&mut self, time_pos_sec: f64, sound_sec: Option<f64>) -> f64 {
        if let Some(sound_sec) = sound_sec {
            self.ahead_sec = time_pos_sec - sound_sec;
        }
        time_pos_sec - self.ahead_sec
    }
}
