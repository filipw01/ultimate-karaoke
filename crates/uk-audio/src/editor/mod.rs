//! The editor's sound: the song's stems with notes as tones and a metronome on top, at full or reduced speed, in a loop
//! or held while the playhead is dragged; and what the editor draws from a file.
//!
//! Whatever is scheduled starts on the sample the song has at that moment, at every speed ([`Mixer`], which needs no
//! device and is tested by rendering). [`EditorPlayback`] puts it on an output and says what is heard when.

mod decode;
mod mixer;
mod mp4_start;
mod peaks;
mod pitch_track;
mod plan;
mod playback;
mod resample;
mod song;
mod stretch;
mod timeline;

pub use decode::{StereoAudio, decode, decode_at, length_sec};
pub use mixer::{Command, LoneTone, MAX_STEMS, Mixer, Remote};
pub use peaks::{PEAKS_PER_SEC, peaks};
pub use pitch_track::{PITCH_LINE_HOP, PitchFrame, TRACE_STEP_SEC, TraceFrame, pitch_line, vocal_trace};
pub use plan::{Click, Metronome, Plan, Tone};
pub use playback::{EditorPlayback, PlaybackPosition};
pub use resample::resample;
pub use song::{Song, Stem};
pub use stretch::HOP;
