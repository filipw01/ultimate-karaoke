use std::ffi::OsStr;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, ReadBuf};
use tokio::process::{Child, ChildStdout};
use tokio::sync::OwnedSemaphorePermit;
use tokio_util::sync::{CancellationToken, WaitForCancellationFutureOwned};

use crate::process::hidden;

/// A song's sound for one phone, as an MP3 stream. The original file, its tags and the addresses and headers of online
/// videos stay on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneAudioSource {
    ffmpeg: PathBuf,
    input: Input,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Input {
    File(PathBuf),
    Online { url: String, headers: Vec<(String, String)> },
}

impl PhoneAudioSource {
    /// A song's audio or video file. `None` unless it is a file inside `root`, its source's folder, and no link leads to
    /// it: guests must never get at anything else.
    pub fn local(ffmpeg: impl Into<PathBuf>, root: &Path, path: &Path) -> Option<Self> {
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

        Some(Self { ffmpeg: ffmpeg.into(), input: Input::File(file) })
    }

    /// The stream of an online video, as yt-dlp resolved it.
    pub fn online(
        ffmpeg: impl Into<PathBuf>,
        url: impl Into<String>,
        headers: impl IntoIterator<Item = (String, String)>,
    ) -> Self {
        Self { ffmpeg: ffmpeg.into(), input: Input::Online { url: url.into(), headers: headers.into_iter().collect() } }
    }

    /// For a file: where it is.
    pub fn file(&self) -> Option<&Path> {
        match &self.input {
            Input::File(path) => Some(path),
            Input::Online { .. } => None,
        }
    }

    /// Ends early when `stop` is cancelled, and ffmpeg with it when the stream is dropped (the phone went away).
    pub(crate) fn stream(&self, stop: CancellationToken, slot: OwnedSemaphorePermit) -> io::Result<PhoneAudio> {
        let mut command = hidden(&self.ffmpeg);
        command.args(["-nostdin", "-loglevel", "quiet", "-protocol_whitelist"]);
        let input = match &self.input {
            Input::File(path) => {
                command.args(["file", "-threads", "1"]);
                path.as_os_str()
            }
            Input::Online { url, headers } => {
                command.args(["https,http,tls,tcp", "-threads", "1"]);
                if !headers.is_empty() {
                    let lines = headers.iter().map(|(name, value)| format!("{name}: {value}\r\n"));
                    command.args(["-headers", &lines.collect::<String>()]);
                }
                OsStr::new(url)
            }
        };
        command.arg("-i").arg(input);
        command.args(["-map", "0:a:0", "-map_metadata", "-1", "-ac", "2", "-c:a", "libmp3lame", "-b:a", "128k"]);
        command.args(["-f", "mp3", "pipe:1"]);

        let mut ffmpeg = command.spawn()?;
        let sound = ffmpeg.stdout.take().ok_or_else(|| io::Error::other("ffmpeg has no output"))?;
        Ok(PhoneAudio { sound, stopped: Box::pin(stop.cancelled_owned()), _ffmpeg: ffmpeg, _slot: slot })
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

/// What ffmpeg writes.
pub(crate) struct PhoneAudio {
    sound: ChildStdout,
    stopped: Pin<Box<WaitForCancellationFutureOwned>>,
    _ffmpeg: Child,
    _slot: OwnedSemaphorePermit,
}

impl AsyncRead for PhoneAudio {
    fn poll_read(mut self: Pin<&mut Self>, context: &mut Context<'_>, buffer: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        if self.stopped.as_mut().poll(context).is_ready() {
            return Poll::Ready(Ok(()));
        }

        Pin::new(&mut self.sound).poll_read(context, buffer)
    }
}
