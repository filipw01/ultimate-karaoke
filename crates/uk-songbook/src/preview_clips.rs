use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use uk_core::songbook::preview_clip::LENGTH_SEC;
use uk_core::songbook::preview_clip_cache::{CachedClip, to_delete};

use crate::process::{hidden, start_idle};

/// Two at once: a slow clip (a download from YouTube) does not hold up a quick one from a file.
const AT_ONCE: usize = 2;
/// Shorter clips are no preview: the start was past the end of the media (a wrong #PREVIEWSTART, a short file).
const MIN_BYTES: u64 = 5 * 96_000 / 8;
// What a clip is like; `preview_clip_cache` names the files after it, so change both together.
const BIT_RATE: &str = "96k";
const FADE_IN_SEC: f64 = 0.5;
const FADE_OUT_SEC: f64 = 2.0;
/// A clip of a file takes well under a second; a stream waits for the internet.
const FILE_TIME_LIMIT: Duration = Duration::from_secs(30);
const STREAM_TIME_LIMIT: Duration = Duration::from_secs(60);
/// A clip given to a phone counts as used again at most this often, so that not every play writes to the disk.
const TOUCH_EVERY: Duration = Duration::from_secs(10 * 60);

/// Sound for ffmpeg. Addresses and their headers stay on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipInput {
    File(PathBuf),
    Stream { url: String, headers: Vec<(String, String)> },
}

impl ClipInput {
    pub fn is_stream(&self) -> bool {
        matches!(self, Self::Stream { .. })
    }

    /// For ffmpeg, from `start_sec` on (`None`: from its beginning), with the headers of a stream.
    pub(crate) fn arguments(&self, start_sec: Option<f64>) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = Vec::new();
        if let Self::Stream { headers, .. } = self {
            let is_agent = |(name, _): &&(String, String)| name.eq_ignore_ascii_case("User-Agent");
            if let Some((_, agent)) = headers.iter().find(is_agent) {
                arguments.extend(["-user_agent".into(), agent.into()]);
            }
            let others: String = headers.iter().filter(|h| !is_agent(h)).map(|(k, v)| format!("{k}: {v}\r\n")).collect();
            if !others.is_empty() {
                arguments.extend(["-headers".into(), others.into()]);
            }
            // Microseconds: a download that stands still fails instead of holding a place until the time limit.
            arguments.extend(["-rw_timeout".into(), "15000000".into()]);
        }
        arguments.extend(["-threads".into(), "1".into()]);
        if let Some(start) = start_sec {
            arguments.extend(["-ss".into(), seconds(start).into()]);
        }
        arguments.push("-i".into());
        arguments.push(match self {
            Self::Stream { url, .. } => url.into(),
            // Otherwise a file named "AC:DC – …" would be read as an address with the protocol "AC".
            Self::File(path) => {
                let mut file = OsString::from("file:");
                file.push(path);
                file
            }
        });
        arguments
    }
}

/// One way to make a clip.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipChoice {
    /// One, or a vocal and an instrumental stem to be mixed.
    pub inputs: Vec<ClipInput>,
    pub start_sec: f64,
}

/// Makes the phones' previews with ffmpeg and keeps them in a folder: half a minute of MP3 at 96 kbit/s, which every
/// phone plays and which costs the Wi-Fi little. ffmpeg runs at idle priority on one thread, at most two at once, so the
/// party's sound never waits for it.
#[derive(Debug)]
pub struct PreviewClips {
    ffmpeg: Option<PathBuf>,
    folder: PathBuf,
    cap_bytes: u64,
    places: Semaphore,
}

impl PreviewClips {
    /// - `ffmpeg`: `None`: no clips.
    /// - `folder`: made if it is missing. What an earlier run did not finish is deleted.
    /// - `cap_bytes`: normally [`CAP_BYTES`](uk_core::songbook::preview_clip_cache::CAP_BYTES).
    pub fn open(ffmpeg: Option<PathBuf>, folder: PathBuf, cap_bytes: u64) -> Self {
        if let Err(e) = std::fs::create_dir_all(&folder) {
            log::warn!("The phones' previews cannot be kept: {e}");
        }
        for file in files_in(&folder).filter(|file| file.extension().is_some_and(|kind| kind == "part")) {
            delete(&file);
        }
        Self { ffmpeg, folder, cap_bytes, places: Semaphore::new(AT_ONCE) }
    }

    pub fn is_available(&self) -> bool {
        self.ffmpeg.is_some()
    }

    /// The clip, if it was made before. It then counts as used, so it is kept longer.
    pub fn cached(&self, name: &str) -> Option<PathBuf> {
        let path = self.folder.join(name);
        let about = path.metadata().ok().filter(|about| about.is_file() && about.len() >= MIN_BYTES)?;
        let age = about.modified().ok().and_then(|used| used.elapsed().ok()).unwrap_or_default();
        if age > TOUCH_EVERY {
            // Without it the clip is as good, and deleted a little earlier.
            let _ = std::fs::File::options().append(true).open(&path).and_then(|file| file.set_modified(SystemTime::now()));
        }
        Some(path)
    }

    /// Makes the clip `name` unless it is there, from the first of `choices` that works. A damaged file, or one that ends
    /// before the start, gives none. `None`: no choice worked; the log has ffmpeg's words.
    ///
    /// `given_up` ends only the wait for a free place: a clip being made is finished and kept for the next phone. So do
    /// not drop this before it is done.
    pub async fn make(&self, name: &str, choices: &[ClipChoice], given_up: &CancellationToken) -> Option<PathBuf> {
        let ffmpeg = self.ffmpeg.as_deref().filter(|_| !choices.is_empty())?;
        let _place = tokio::select! {
            biased;
            () = given_up.cancelled() => return None,
            place = self.places.acquire() => place.ok()?,
        };
        // Made by somebody else while this waited
        if let Some(made) = self.cached(name) {
            return Some(made);
        }
        for (i, choice) in choices.iter().enumerate() {
            match self.try_to_make(ffmpeg, name, choice).await {
                Ok(path) => {
                    if i > 0 {
                        let (from, at) = (described(choice), choice.start_sec);
                        log::info!("Phone preview {name}: made from {from} at {at:.1} s instead");
                    }
                    return Some(path);
                }
                Err(why) => {
                    let (from, at) = (described(choice), choice.start_sec);
                    log::info!("Phone preview {name}: no clip from {from} at {at:.1} s ({why})");
                }
            }
        }
        None
    }

    async fn try_to_make(&self, ffmpeg: &Path, name: &str, choice: &ClipChoice) -> Result<PathBuf, String> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let path = self.folder.join(name);
        let part = format!("{name}.{}-{}.part", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let part = self.folder.join(part);
        let limit = if choice.inputs.iter().any(ClipInput::is_stream) { STREAM_TIME_LIMIT } else { FILE_TIME_LIMIT };
        let arguments = clip_arguments(&choice.inputs, choice.start_sec, LENGTH_SEC, &part);
        let ran = run(ffmpeg, &arguments, limit).await;

        let bytes = part.metadata().map_or(0, |about| about.len());
        let kept = match ran {
            Ok(()) if bytes < MIN_BYTES => Err(format!("{bytes} bytes")),
            Ok(()) => std::fs::rename(&part, &path).or_else(|e| {
                // Another one is being sent to a phone (Windows keeps it locked): it is as good.
                delete(&part);
                if path.is_file() { Ok(()) } else { Err(e.to_string()) }
            }),
            Err(why) => Err(why),
        };
        if let Err(why) = kept {
            delete(&part);
            return Err(why);
        }
        self.tidy();
        Ok(path)
    }

    /// Deletes what was not used for longest until the folder is small enough.
    fn tidy(&self) {
        let clips: Vec<CachedClip> = files_in(&self.folder)
            .filter(|file| file.extension().is_some_and(|kind| kind == "mp3"))
            .filter_map(|file| {
                let about = file.metadata().ok()?;
                let name = file.file_name()?.to_str()?.to_owned();
                Some(CachedClip { name, bytes: about.len(), last_used: about.modified().ok()?.into() })
            })
            .collect();
        for name in to_delete(&clips, self.cap_bytes) {
            delete(&self.folder.join(name));
        }
    }
}

/// For half a minute of MP3 in `output` from `start_sec` of every input, faded in and out, on one thread everywhere.
pub fn clip_arguments(inputs: &[ClipInput], start_sec: f64, length_sec: f64, output: &Path) -> Vec<OsString> {
    let given = ["-hide_banner", "-nostdin", "-loglevel", "error", "-filter_threads", "1", "-filter_complex_threads", "1"];
    let mut arguments: Vec<OsString> = given.map(OsString::from).to_vec();
    arguments.extend(inputs.iter().flat_map(|input| input.arguments(Some(start_sec))));

    let out_at = seconds(length_sec - FADE_OUT_SEC);
    let fades = format!("afade=t=in:d={},afade=t=out:st={out_at}:d={}", seconds(FADE_IN_SEC), seconds(FADE_OUT_SEC));
    arguments.extend(match inputs.len() {
        1 => ["-map".into(), "0:a:0".into(), "-af".into(), fades.into()],
        count => ["-filter_complex".into(), format!("{},{fades}[clip]", mix(count)).into(), "-map".into(), "[clip]".into()],
    });
    arguments.extend(["-t".into(), seconds(length_sec).into()]);
    let as_mp3 = ["-ac", "2", "-ar", "44100", "-c:a", "libmp3lame", "-b:a", BIT_RATE, "-threads", "1", "-map_metadata", "-1"];
    arguments.extend(as_mp3.into_iter().chain(["-f", "mp3", "-y"]).map(OsString::from));
    arguments.push(output.into());
    arguments
}

/// ffmpeg's filter that adds stems at full level: they add up to the song.
pub(crate) fn mix(inputs: usize) -> String {
    let from: String = (0..inputs).map(|i| format!("[{i}:a:0]")).collect();
    format!("{from}amix=inputs={inputs}:duration=longest:normalize=0")
}

/// At most three places after the point.
fn seconds(sec: f64) -> String {
    ((sec * 1000.0).round() / 1000.0).to_string()
}

async fn run(ffmpeg: &Path, arguments: &[OsString], limit: Duration) -> Result<(), String> {
    let mut command = hidden(ffmpeg);
    command.args(arguments).stdout(Stdio::null()).stderr(Stdio::piped());
    let running = async { start_idle(&mut command)?.wait_with_output().await };
    let done: Result<io::Result<_>, _> = tokio::time::timeout(limit, running).await;
    let done = done.map_err(|_| format!("took longer than {} s", limit.as_secs()))?.map_err(|e| e.to_string())?;
    if done.status.success() { Ok(()) } else { Err(format!("ffmpeg: {}", last_words(&String::from_utf8_lossy(&done.stderr)))) }
}

/// Without addresses: they are long, signed, and nothing a bug report needs.
fn last_words(errors: &str) -> String {
    let lines: Vec<&str> = errors.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let last = lines[lines.len().saturating_sub(3)..].join(" | ");
    let without_address = |word: &str| match word.find("https://").or_else(|| word.find("http://")) {
        Some(at) => format!("{}<stream>", &word[..at]),
        None => word.to_owned(),
    };
    last.split(' ').map(without_address).collect::<Vec<_>>().join(" ")
}

/// File names alone: the folders are long, and an address says nothing.
fn described(choice: &ClipChoice) -> String {
    let name = |input: &ClipInput| match input {
        ClipInput::Stream { .. } => "<stream>".into(),
        ClipInput::File(path) => path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
    };
    choice.inputs.iter().map(name).collect::<Vec<String>>().join(" + ")
}

fn files_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
}

/// What cannot be deleted now (Windows keeps open what is being sent) goes the next time.
fn delete(file: &Path) {
    let _ = std::fs::remove_file(file);
}

#[cfg(test)]
mod tests {
    use super::last_words;

    /// Not from C#.
    #[test]
    fn ffmpegs_last_words_name_no_address() {
        let words = "one\ntwo\n\n  three \n[https @ 0x1] https://a.example/b?sig=c: 403 Forbidden\nError opening 'http://x/y'\n";
        assert_eq!("three | [https @ 0x1] <stream> 403 Forbidden | Error opening '<stream>", last_words(words));
        assert_eq!("", last_words(""));
    }
}
