//! yt-dlp's updates and YouTube's pictures over real HTTP, from a server on this computer: no test asks GitHub or YouTube.
//! Not from C#: these services have no tests there. `YtDlpVersionTests` are in `uk-core`.

mod errors_tests;
mod server;
mod thumbnails_tests;
// The release holds a shell script as yt-dlp, and there is a build for this system.
#[cfg(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64")))]
mod updater_tests;
#[cfg(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64")))]
mod yt_dlp_tests;
