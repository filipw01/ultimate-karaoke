use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;
use tokio::io::AsyncWriteExt;
use uk_core::localization::text;
use uk_http::reqwest::{self, header};

use crate::innermost;

const RELEASE: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const DOWNLOADS: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";

/// Without any answer for this long, a request has failed. A slow download may take longer as a whole.
const SILENCE: Duration = Duration::from_secs(60);
/// macOS looks through a new program before it starts it for the first time, which takes about 9 s.
const FIRST_START: Duration = Duration::from_secs(60);

/// Keeps yt-dlp current without a terminal: asks GitHub for the newest release and installs its folder build as
/// `yt-dlp/` below the folder for updates, which `SidecarLocator` searches first. The app's own files stay as they are,
/// because a signed app may not change them. `yt-dlp -U` cannot update folder builds, so the folder itself is replaced.
pub struct YtDlpUpdater {
    http: reqwest::Client,
    release: String,
    downloads: String,
    folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub program: PathBuf,
    pub version: String,
}

/// Why it failed, in one line for the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateError(pub String);

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UpdateError {}

impl From<reqwest::Error> for UpdateError {
    fn from(error: reqwest::Error) -> Self {
        Self(innermost(&error))
    }
}

impl From<io::Error> for UpdateError {
    fn from(error: io::Error) -> Self {
        Self(error.to_string())
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

impl YtDlpUpdater {
    /// `folder`: where updates go (`AppPaths::sidecars`).
    pub fn new(folder: PathBuf) -> Result<Self, UpdateError> {
        Self::at(folder, RELEASE, DOWNLOADS)
    }

    /// Other addresses for the newest release's description and for the folder with its files. Tests use this: they must
    /// never ask GitHub.
    pub fn at(folder: PathBuf, release: &str, downloads: &str) -> Result<Self, UpdateError> {
        // GitHub refuses requests without a user agent.
        let http = uk_http::client()
            .connect_timeout(SILENCE)
            .read_timeout(SILENCE)
            .user_agent(concat!("UltimateKaraoke/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { http, release: release.to_owned(), downloads: downloads.to_owned(), folder })
    }

    /// The newest release's version ("2026.10.05").
    pub async fn latest_version(&self) -> Result<String, UpdateError> {
        let answer = self.http.get(&self.release).header(header::ACCEPT, "application/vnd.github+json").send().await?;
        Ok(answer.error_for_status()?.json::<Release>().await?.tag_name)
    }

    /// Downloads and installs the newest folder build. If anything fails, the one before stays. On Windows it fails
    /// while yt-dlp runs, because its files are in use then.
    pub async fn install_latest(&self) -> Result<Installed, UpdateError> {
        let Some((asset, inside)) = asset() else {
            let english = "yt-dlp updates are supported on macOS and Windows.";
            return Err(UpdateError(text::get("ytdlp.platform", english)));
        };

        // Next to the target, so that the last step is a rename.
        let stage = self.folder.join("yt-dlp.new");
        fs::create_dir_all(&self.folder)?;
        remove_folder(&stage)?;
        let installed = self.install(asset, inside, &stage).await;
        if installed.is_err() {
            let _ = remove_folder(&stage);
        }
        installed
    }

    async fn install(&self, asset: &str, inside: &'static str, stage: &Path) -> Result<Installed, UpdateError> {
        let archive = self.folder.join(asset);
        let unpacked = match self.download(asset, &archive).await {
            Ok(()) => unpack(archive.clone(), stage.to_owned(), inside).await,
            Err(error) => Err(error),
        };
        let _ = fs::remove_file(&archive);
        unpacked?;

        // Proves that the download runs, and macOS looks through it now instead of before the next song.
        let version = version_of(&stage.join(PROGRAM))
            .await
            .ok_or_else(|| UpdateError(text::get("ytdlp.does_not_start", "The downloaded yt-dlp does not start.")))?;

        let target = self.folder.join("yt-dlp");
        replace_folder(&target, stage, &self.folder.join("yt-dlp.old"))?;
        Ok(Installed { program: target.join(PROGRAM), version })
    }

    async fn download(&self, asset: &str, to: &Path) -> Result<(), UpdateError> {
        let mut answer = self.http.get(format!("{}/{asset}", self.downloads)).send().await?.error_for_status()?;
        let mut file = tokio::fs::File::create(to).await?;
        while let Some(bytes) = answer.chunk().await? {
            file.write_all(&bytes).await?;
        }
        file.flush().await?;
        Ok(())
    }
}

const PROGRAM: &str = if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" };

/// The release's file for this system, and what the program is called in it.
fn asset() -> Option<(&'static str, &'static str)> {
    if cfg!(windows) {
        Some(("yt-dlp_win.zip", "yt-dlp.exe"))
    } else if cfg!(target_os = "macos") {
        Some(("yt-dlp_macos.zip", "yt-dlp_macos"))
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some(("yt-dlp_linux.zip", "yt-dlp_linux"))
    } else {
        None
    }
}

async fn unpack(archive: PathBuf, folder: PathBuf, inside: &'static str) -> Result<(), UpdateError> {
    let unpacked = tokio::task::spawn_blocking(move || -> Result<(), UpdateError> {
        let unreadable = |error: zip::result::ZipError| UpdateError(error.to_string());
        zip::ZipArchive::new(fs::File::open(archive)?).map_err(unreadable)?.extract(&folder).map_err(unreadable)?;
        let program = folder.join(PROGRAM);
        if inside != PROGRAM {
            fs::rename(folder.join(inside), &program)?;
        }
        #[cfg(unix)]
        fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        Ok(())
    });
    unpacked.await.map_err(|error| UpdateError(error.to_string()))?
}

fn replace_folder(target: &Path, new: &Path, old: &Path) -> io::Result<()> {
    remove_folder(old)?;
    if target.exists() {
        fs::rename(target, old)?;
    }
    if let Err(error) = fs::rename(new, target) {
        let _ = fs::rename(old, target);
        return Err(error);
    }
    if let Err(error) = remove_folder(old) {
        log::warn!("The yt-dlp before the update could not be deleted: {error}");
    }
    Ok(())
}

fn remove_folder(folder: &Path) -> io::Result<()> {
    if folder.exists() { fs::remove_dir_all(folder) } else { Ok(()) }
}

/// What `yt-dlp --version` says; `None` if it does not start.
pub async fn version_of(program: &Path) -> Option<String> {
    let mut command = tokio::process::Command::new(program);
    command.arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let output = tokio::time::timeout(FIRST_START, async {
        loop {
            match command.output().await {
                // A program started elsewhere in the app at this moment still holds the file just written.
                Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy => {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                output => break output,
            }
        }
    });
    let output = output.await.ok()?.ok()?;
    let version = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (output.status.success() && !version.is_empty()).then_some(version)
}
