use std::env;
use std::io;
use std::path::{Path, PathBuf};

/// The app's folders of this user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub data: PathBuf,
    pub settings: PathBuf,
    pub logs: PathBuf,
    pub cache: PathBuf,
}

impl AppPaths {
    pub const APP_FOLDER: &str = "UltimateKaraoke";
    const ULTRASTAR_DJ_FOLDER: &str = "UltrastarDJ";

    /// The folders in their usual place, created if missing.
    pub fn of_user() -> io::Result<Self> {
        Self::below(&user_data_folder()?.join(Self::APP_FOLDER))
    }

    /// The folders below `data`, created if missing.
    pub fn below(data: &Path) -> io::Result<Self> {
        let paths =
            Self { data: data.to_owned(), settings: data.join("settings"), logs: data.join("logs"), cache: data.join("cache") };
        for folder in [&paths.data, &paths.settings, &paths.logs, &paths.cache] {
            std::fs::create_dir_all(folder)?;
        }

        Ok(paths)
    }

    pub fn library_database(&self) -> PathBuf {
        self.data.join("library.db")
    }

    /// Updated copies of the sidecar programs, found before the ones that came with the app.
    pub fn sidecars(&self) -> PathBuf {
        self.data.join("sidecars")
    }

    /// Ultrastar DJ's data folder, if this user has one.
    pub fn ultrastar_dj() -> Option<PathBuf> {
        user_data_folder().ok().map(|folder| folder.join(Self::ULTRASTAR_DJ_FOLDER)).filter(|folder| folder.is_dir())
    }
}

/// Where .NET's `SpecialFolder.ApplicationData` is, and on macOS `~/Library/Application Support`.
fn user_data_folder() -> io::Result<PathBuf> {
    let home = |below: &str| env::home_dir().map(|home| home.join(below));
    let folder = if cfg!(windows) {
        absolute_path_in("APPDATA")
    } else if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else {
        absolute_path_in("XDG_CONFIG_HOME").or_else(|| home(".config"))
    };
    folder.ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "this user has no home folder"))
}

fn absolute_path_in(variable: &str) -> Option<PathBuf> {
    env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute())
}
