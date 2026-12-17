use std::ffi::OsString;
use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use crate::preview_clips::{ClipInput, mix};
use crate::process::{hidden, start_idle};

/// A file answers at once; an address may never.
const PROBE_LIMIT: Duration = Duration::from_secs(20);

/// What a phone gets to hear.
#[derive(Debug, Clone)]
pub enum PhoneAudio {
    Track(PhoneTrack),
    /// There is no sound.
    None,
    /// Not right now: YouTube is busy or pauses, or USDB is away.
    Later,
}

/// A whole song for a phone: a file sent as it is, or one encoded from any place on, from a file, an address, or a vocal
/// and an instrumental stem that are mixed.
#[derive(Clone)]
pub struct PhoneTrack {
    pub ffmpeg: PathBuf,
    /// Files, or one stream.
    pub inputs: Vec<ClipInput>,
    pub duration_sec: f64,
    /// Its ETag, with the quotation marks: another one when a file has changed.
    pub tag: String,
    /// The content type when every phone can play the one file as it is.
    pub direct_type: Option<&'static str>,
    /// Called when it gave no sound at all: a kept address may have expired.
    pub on_no_sound: Option<Arc<dyn Fn() + Send + Sync>>,
}

/// Without the addresses, which are nobody's business.
impl fmt::Debug for PhoneTrack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PhoneTrack").field("duration_sec", &self.duration_sec).field("tag", &self.tag).finish_non_exhaustive()
    }
}

impl PhoneTrack {
    pub fn is_online(&self) -> bool {
        self.inputs.iter().any(ClipInput::is_stream)
    }

    /// The content type of a file every phone's browser plays as it is. `codec`: see [`AudioProbe`].
    pub fn direct_type_of(path: &Path, codec: &str) -> Option<&'static str> {
        match (path.extension()?.to_str()?.to_ascii_lowercase().as_str(), codec) {
            ("mp3", "mp3") => Some("audio/mpeg"),
            ("m4a", "aac") => Some("audio/mp4"),
            _ => None,
        }
    }

    /// A song's audio or video file. `None` unless it is a file inside `root`, its source's folder, and no link leads to
    /// it: guests must never get at anything else.
    pub fn local(root: &Path, path: &Path) -> Option<ClipInput> {
        if !path.is_absolute() || !path.is_file() {
            return None;
        }

        let inside = without_dots(path).strip_prefix(without_dots(root)).ok()?.to_owned();
        let mut file = root.to_owned();
        for part in inside.components() {
            file.push(part);
            if file.symlink_metadata().ok()?.is_symlink() {
                return None;
            }
        }

        Some(ClipInput::File(file))
    }

    /// For ffmpeg: the song from `start_sec` on as the frames of [`phone_mp3`](uk_core::songbook::phone_mp3). Constant bit
    /// rate, no tags, each frame on its own (no bit reservoir), so any two ranges fit together.
    pub fn arguments(&self, start_sec: f64) -> Vec<OsString> {
        let given = ["-nostdin", "-loglevel", "quiet", "-filter_threads", "1", "-filter_complex_threads", "1"];
        let mut arguments: Vec<OsString> = given.map(OsString::from).to_vec();
        for input in &self.inputs {
            arguments.extend(only_its_protocols(input));
            arguments.extend(input.arguments((start_sec > 0.0).then_some(start_sec)));
        }

        match self.inputs.len() {
            1 => arguments.extend(["-map", "0:a:0"].map(OsString::from)),
            count => {
                let mixed = format!("{}[song]", mix(count));
                arguments.extend(["-filter_complex", mixed.as_str(), "-map", "[song]"].map(OsString::from));
            }
        }
        let frames = ["-map_metadata", "-1", "-ac", "2", "-ar", "48000", "-c:a", "libmp3lame", "-b:a", "128k", "-reservoir", "0"];
        let untagged = ["-write_xing", "0", "-id3v2_version", "0", "-write_id3v1", "0", "-threads", "1", "-flush_packets", "1"];
        arguments.extend(frames.into_iter().chain(untagged).chain(["-f", "mp3", "pipe:1"]).map(OsString::from));
        arguments
    }
}

fn only_its_protocols(input: &ClipInput) -> [OsString; 2] {
    ["-protocol_whitelist".into(), if input.is_stream() { "https,http,tls,tcp" } else { "file" }.into()]
}

/// What ffmpeg found in a file or a stream.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioProbe {
    pub duration_sec: f64,
    /// As ffmpeg calls it: "mp3", "aac", "vorbis".
    pub codec: String,
}

impl AudioProbe {
    /// Reads the first second of its sound. `None`: there is none, or it cannot be read.
    pub async fn of(ffmpeg: &Path, input: &ClipInput) -> Option<Self> {
        let mut command = hidden(ffmpeg);
        command.args(["-hide_banner", "-nostdin"]).args(only_its_protocols(input)).args(input.arguments(None));
        command.args(["-map", "0:a:0", "-t", "1", "-f", "s16le", "pipe:1"]).stderr(Stdio::piped());
        let reading = async { start_idle(&mut command)?.wait_with_output().await };
        match tokio::time::timeout(PROBE_LIMIT, reading).await.ok()? {
            Ok(read) if read.stdout.is_empty() => None,
            Ok(read) => Self::parse(&String::from_utf8_lossy(&read.stderr)),
            Err(e) => {
                log::warn!("ffmpeg could not be started: {e}");
                None
            }
        }
    }

    /// From what ffmpeg says about its input.
    pub fn parse(words: &str) -> Option<Self> {
        let length = words.split("Duration: ").nth(1)?.split([',', '\n']).next()?;
        let mut duration_sec = 0.0;
        let mut parts = 0;
        for part in length.trim().split(':') {
            duration_sec = duration_sec * 60.0 + part.parse::<f64>().ok()?;
            parts += 1;
        }
        let is_audio = |line: &&str| line.trim_start().starts_with("Stream #0") && line.contains(": Audio: ");
        let codec = words.lines().find(is_audio)?.split(": Audio: ").nth(1)?;
        let codec = codec.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next()?.to_owned();
        (parts == 3 && duration_sec > 0.0 && !codec.is_empty()).then_some(Self { duration_sec, codec })
    }
}

/// The path without `.` and `..`, whether it exists or not.
fn without_dots(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => drop(plain.pop()),
            part => plain.push(part),
        }
    }

    plain
}
