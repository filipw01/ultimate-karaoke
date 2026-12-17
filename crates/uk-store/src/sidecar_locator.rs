use std::env;
use std::path::{Path, PathBuf};

use crate::AppPaths;

/// Finds the programs the app runs (yt-dlp, ffmpeg, cloudflared): first updates in the data folder, then next to the app
/// in `natives/` (in a macOS .app: `Contents/Resources/natives/`), then a `natives/<system>/` folder above it during
/// development, then `PATH`. In each folder a folder build (`yt-dlp/yt-dlp` beside its `_internal/`) wins over a single
/// file: it starts in about 0.2 s, while single files unpack themselves on every run (about 9 s on macOS).
#[derive(Debug, Clone)]
pub struct SidecarLocator {
    folders: Vec<PathBuf>,
}

impl SidecarLocator {
    pub fn new(paths: &AppPaths) -> Self {
        let app = env::current_exe().ok().and_then(|program| program.parent().map(Path::to_owned));
        let mut folders = vec![paths.sidecars()];
        if let Some(app) = app {
            // In a macOS .app code signing allows only code in Contents/MacOS.
            folders.extend([app.join("natives"), app.join("../Resources/natives"), app.clone()]);
            folders.extend(app.ancestors().take(8).map(|above| above.join("natives").join(system())).find(|f| f.is_dir()));
        }

        Self { folders }
    }

    /// Searches `folders` in this order, then `PATH`.
    pub fn in_folders(folders: impl IntoIterator<Item = PathBuf>) -> Self {
        Self { folders: folders.into_iter().collect() }
    }

    pub fn yt_dlp(&self) -> Option<PathBuf> {
        self.find("yt-dlp")
    }

    pub fn ffmpeg(&self) -> Option<PathBuf> {
        self.find("ffmpeg")
    }

    /// Cloudflare's tunnel client — the songbook's public link for guests not on the Wi-Fi.
    pub fn cloudflared(&self) -> Option<PathBuf> {
        self.find("cloudflared")
    }

    /// The JavaScript runtime for yt-dlp (QuickJS, `quickjs` to yt-dlp), only where the app brings it: with a runtime
    /// yt-dlp reaches YouTube another way, so one that happens to be on this computer would make it behave differently
    /// from the others. `None` is fine, yt-dlp works without. Open: nobody has tried a lookup with QuickJS yet.
    pub fn js_runtime(&self) -> Option<PathBuf> {
        self.find_own("qjs")
    }

    pub fn find(&self, name: &str) -> Option<PathBuf> {
        self.find_own(name).or_else(|| {
            let path = env::var_os("PATH")?;
            let folders = env::split_paths(&path).filter(|folder| !folder.as_os_str().is_empty());
            folders.map(|folder| folder.join(file_name(name))).find(|candidate| candidate.is_file())
        })
    }

    fn find_own(&self, name: &str) -> Option<PathBuf> {
        let file = file_name(name);
        let mut candidates = self.folders.iter().flat_map(|folder| [folder.join(name).join(&file), folder.join(&file)]);
        candidates.find(|candidate| candidate.is_file())
    }
}

fn file_name(program: &str) -> String {
    format!("{program}{}", env::consts::EXE_SUFFIX)
}

/// .NET's name of this system ("linux-x64", "osx-arm64"), which the folders in `natives/` have.
fn system() -> String {
    let os = match env::consts::OS {
        "macos" => "osx",
        "windows" => "win",
        other => other,
    };
    let processor = match env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("{os}-{processor}")
}
