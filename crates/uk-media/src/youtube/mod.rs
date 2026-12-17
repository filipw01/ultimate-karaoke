//! YouTube without mpv's own yt-dlp hook: one lookup per song ([`YouTubeResolver`]), the choice of streams
//! ([`streams`]), and reading them in pieces ([`reader`]).

pub mod reader;
mod resolver;
pub mod streams;

pub use resolver::{BOT_PAUSE, JsRuntime, RunYtDlp, YouTubeResolver, YtDlp, YtDlpAnswer};
pub use streams::{YouTubeFormat, YouTubeInfo};

/// In yt-dlp's line when YouTube asks whether this is a robot.
pub(crate) const BOT_MARKER: &str = "not a bot";
/// In our own line when YouTube does not hand out a stream.
pub(crate) const REFUSED_MARKER: &str = "googlevideo.com";
