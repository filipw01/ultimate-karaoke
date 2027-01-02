//! Only a packaged desktop app is replaceable. The signed release tag distinguishes two previews
//! with the same Cargo version. The web view never supplies URLs, keys or package bytes.
use crate::commands::Answer;
use tauri::AppHandle;

#[derive(Clone, serde::Serialize, specta::Type)]
pub struct Offer {
    version: String,
    notes: Vec<String>,
}

/// The version in the package this program runs from. None: started from a build folder or a source installation.
#[allow(clippy::needless_return)] // The other platforms have a line after it
fn stamped() -> Option<semver::Version> {
    #[cfg(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).ok()?;
        if config["plugins"]["updater"]["pubkey"].as_str()?.is_empty() {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        #[cfg(not(windows))]
        let root = exe.parent()?.parent()?.parent()?;
        #[cfg(target_os = "macos")]
        let path = {
            if root.extension()? != "app" || !exe.ends_with("Contents/MacOS/ultimate-karaoke") {
                return None;
            }
            root.join("Contents/Resources/VERSION")
        };
        #[cfg(target_os = "linux")]
        let path = {
            let image = std::path::PathBuf::from(std::env::var_os("APPIMAGE")?);
            let dir = std::path::PathBuf::from(std::env::var_os("APPDIR")?);
            if !image.is_absolute()
                || !image.is_file()
                || dir.canonicalize().ok()? != root
                || !exe.ends_with("usr/bin/ultimate-karaoke")
            {
                return None;
            }
            root.join("usr/VERSION")
        };
        #[cfg(windows)]
        let path = {
            let dir = exe.parent()?;
            if !dir.join("unins000.exe").is_file() {
                return None;
            }
            dir.join("VERSION")
        };
        let stamp = std::fs::read_to_string(path).ok()?;
        let version = stamp.split_whitespace().next()?.strip_prefix('v')?;
        return semver::Version::parse(version).ok();
    }
    #[cfg(not(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64"))))]
    None
}

fn is_release(version: &semver::Version) -> bool {
    version.pre.split('.').next() != Some("dev")
}

/// The release that is installed, which updates may replace. A development version never is one.
pub fn installed() -> Option<String> {
    stamped().filter(is_release).map(|version| version.to_string())
}

pub fn is_development() -> bool {
    installed().is_none()
}

pub fn version() -> String {
    stamped().map_or_else(|| concat!(env!("CARGO_PKG_VERSION"), "-dev").into(), |version| version.to_string())
}

/// The window's title: it tells a development version from the installed release.
pub fn window_title() -> String {
    if is_development() { format!("Ultimate Karaoke Dev · {}", version()) } else { "Ultimate Karaoke".into() }
}

#[test]
fn a_development_version_is_no_release() {
    let is = |version| is_release(&semver::Version::parse(version).unwrap());
    assert!(is("0.1.0") && is("0.1.0-macos.3") && is("0.1.0-preview.1"));
    assert!(!is("0.1.0-dev") && !is("0.1.0-dev.g0a41e4b"));
    // The tests run from a build folder
    assert!(is_development());
    assert_eq!(window_title(), format!("Ultimate Karaoke Dev · {}-dev", env!("CARGO_PKG_VERSION")));
}

#[tauri::command]
pub async fn check_app_update(app: AppHandle, previews: bool) -> Answer<Option<Offer>> {
    #[cfg(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    return packaged::check(app, previews).await.map_err(|e| e.to_string());
    #[cfg(not(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64"))))]
    {
        let _ = (app, previews);
        Ok(None)
    }
}

#[derive(serde::Serialize, specta::Type)]
pub enum UpdateResult {
    Blocked,
    Cancelled,
    Restarting,
}

#[tauri::command]
pub fn cancel_app_update(app: AppHandle) {
    #[cfg(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    {
        use tauri::Manager;
        app.state::<Pending>().cancel();
    }
    #[cfg(not(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64"))))]
    let _ = app;
}

#[tauri::command]
pub async fn install_app_update(app: AppHandle, version: String) -> Answer<UpdateResult> {
    #[cfg(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
    return packaged::install(app, version).await;
    #[cfg(not(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64"))))]
    {
        let _ = (app, version);
        Ok(UpdateResult::Blocked)
    }
}

#[cfg(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
pub use packaged::Pending;

#[cfg(any(target_os = "macos", all(any(windows, target_os = "linux"), target_arch = "x86_64")))]
mod packaged {
    use super::*;
    use crate::desktop::{Desktop, lock};
    use crate::engine::EngineState;
    use semver::Version;
    use serde::Deserialize;
    use std::sync::{Mutex, atomic::Ordering};
    use std::time::{Duration, Instant};
    use tauri::{Emitter, Manager};
    use tauri_plugin_updater::{Update, UpdaterExt};
    use tokio::sync::oneshot;

    const RELEASES: &str = "https://api.github.com/repos/filipw01/ultimate-karaoke/releases?per_page=100";
    const DOWNLOAD: &str = "https://github.com/filipw01/ultimate-karaoke/releases/download";
    #[cfg(target_os = "macos")]
    const MANIFEST: &str = "macos-arm64.json";
    #[cfg(target_os = "macos")]
    const ARCHIVE: &str = "Ultimate-Karaoke-arm64.app.tar.gz";

    #[cfg(target_os = "linux")]
    const MANIFEST: &str = "linux-x86_64.json";
    #[cfg(target_os = "linux")]
    const ARCHIVE: &str = "Ultimate-Karaoke-x86_64.AppImage";

    #[cfg(windows)]
    const MANIFEST: &str = "windows-x86_64.json";
    #[cfg(windows)]
    const ARCHIVE: &str = "Ultimate-Karaoke-x64-Setup.exe";

    #[derive(Default)]
    pub struct Pending {
        offer: Mutex<Option<Update>>,
        installing: tokio::sync::Mutex<()>,
        cancel: Mutex<Option<oneshot::Sender<()>>>,
    }

    impl Pending {
        pub fn cancel(&self) {
            if let Some(sender) = lock(&self.cancel).take() {
                let _ = sender.send(());
            }
        }

        // Taking the sender decides the race between the final chunk and a cancel click.
        // Dropping the download future closes the response and discards buffered bytes.
        async fn download<T>(&self, ready: impl FnOnce(), transfer: impl Future<Output = T>) -> Option<T> {
            let (sender, cancelled) = oneshot::channel();
            *lock(&self.cancel) = Some(sender);
            ready();
            let result = tokio::select! {
                biased;
                _ = cancelled => return None,
                result = transfer => result,
            };
            lock(&self.cancel).take().map(|_| result)
        }
    }

    #[derive(Clone, serde::Serialize)]
    struct Progress {
        downloaded: u64,
        total: Option<u64>,
        remaining_sec: Option<u64>,
    }

    fn progress(downloaded: u64, total: Option<u64>, elapsed: Duration) -> Progress {
        let total = total.filter(|&n| n > 0 && n >= downloaded);
        let remaining_sec = total
            .filter(|&n| n > downloaded && downloaded > 0 && elapsed.as_secs() >= 1)
            .map(|n| (elapsed.as_secs_f64() * (n - downloaded) as f64 / downloaded as f64).ceil() as u64);
        Progress { downloaded, total, remaining_sec }
    }

    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        draft: bool,
        prerelease: bool,
        body: Option<String>,
        assets: Vec<Asset>,
    }

    #[derive(Deserialize)]
    struct Asset {
        name: String,
    }

    #[derive(Deserialize)]
    struct Manifest {
        version: String,
        signature: String,
        #[cfg(target_os = "macos")]
        minimum: String,
    }

    fn candidate(release: &Release, current: &Version, previews: bool) -> Option<Version> {
        let v = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
        let complete = [MANIFEST, ARCHIVE].iter().all(|name| release.assets.iter().any(|a| a.name == *name));
        (complete
            && !release.draft
            && (previews || (!release.prerelease && v.pre.is_empty()))
            && v.cmp_precedence(current).is_gt())
        .then_some(v)
    }

    #[cfg(target_os = "macos")]
    fn os_version(text: &str) -> Option<[u32; 3]> {
        let mut parts = [0; 3];
        for (i, part) in text.split('.').enumerate() {
            *parts.get_mut(i)? = part.parse().ok()?;
        }
        Some(parts)
    }

    type Error = Box<dyn std::error::Error + Send + Sync>;

    impl Manifest {
        fn compatible(&self) -> Result<bool, Error> {
            #[cfg(target_os = "macos")]
            {
                let os = os_version(&sysinfo::System::os_version()?).ok_or("unknown macOS version")?;
                Ok(os >= os_version(&self.minimum).ok_or("invalid minimum macOS version")?)
            }
            #[cfg(not(target_os = "macos"))]
            Ok(true)
        }
    }

    pub async fn check(app: AppHandle, previews: bool) -> Result<Option<Offer>, Error> {
        let Some(current) = installed() else { return Ok(None) };
        let current = Version::parse(&current)?;
        let pending = app.state::<Pending>();
        *lock(&pending.offer) = None;
        let client = uk_http::client().user_agent("Ultimate-Karaoke").timeout(Duration::from_secs(15)).build()?;
        let list: Vec<Release> = client.get(RELEASES).send().await?.error_for_status()?.json().await?;
        let mut newer: Vec<_> = list.iter().filter_map(|r| Some((candidate(r, &current, previews)?, r))).collect();
        newer.sort_by(|a, b| b.0.cmp_precedence(&a.0));
        for (version, release) in newer {
            let base = format!("{DOWNLOAD}/v{version}");
            let endpoint = format!("{base}/{MANIFEST}");
            let manifest: Manifest = client.get(&endpoint).send().await?.error_for_status()?.json().await?;
            if manifest.version != version.to_string() {
                return Err("unexpected release version".into());
            }
            if !manifest.compatible()? {
                continue;
            }
            // restore_update requires the Minisign trusted comment to bind the version.
            let expected = version.clone();
            let builder = app.updater_builder();
            #[cfg(windows)]
            let builder = builder.restart_after_install(false).installer_args(["/SILENT", "/NORESTART", "/UKRESTART=1"]);
            let updater = builder
                .endpoints(vec![endpoint.parse()?])?
                .version_comparator(move |_, remote| remote.version == expected)
                .build()?;
            let update = updater
                .restore_update(serde_json::json!({
                    "version": manifest.version, "signature": manifest.signature, "url": format!("{base}/{ARCHIVE}")
                }))?
                .ok_or("unexpected update")?;
            *lock(&pending.offer) = Some(update);
            let body = release.body.as_deref().unwrap_or_default();
            let notes = uk_core::updates::release_note_lines(body.split("\n## Installation").next().unwrap_or_default());
            return Ok(Some(Offer { version: version.to_string(), notes }));
        }
        Ok(None)
    }

    fn busy(desktop: &Desktop) -> bool {
        desktop.unsaved_work.load(Ordering::Relaxed)
            || desktop.closing.load(Ordering::Relaxed)
            || desktop.scanning.load(Ordering::Relaxed)
            || desktop.books.history.open_session().is_some()
            || matches!(desktop.engine.status().state, EngineState::Busy | EngineState::Starting | EngineState::Stopping)
    }

    pub async fn install(app: AppHandle, version: String) -> Answer<UpdateResult> {
        let pending = app.state::<Pending>();
        let _install = pending.installing.try_lock().map_err(|_| "update in progress")?;
        let desktop = app.state::<Desktop>();
        if busy(&desktop) || lock(&desktop.party).update_blocked() {
            return Ok(UpdateResult::Blocked);
        }
        let mut update = lock(&pending.offer).as_ref().filter(|u| u.version == version).cloned().ok_or("check again")?;
        update.timeout = Some(Duration::from_secs(1800));
        let mut downloaded = 0;
        let start = Instant::now();
        let mut last = Duration::ZERO;
        let report = |value| {
            let _ = app.emit("app-update-progress", value);
        };
        let transfer = update.download(
            |chunk, total| {
                let elapsed = start.elapsed();
                let first = downloaded == 0;
                downloaded += chunk as u64;
                if first || elapsed - last >= Duration::from_millis(200) || total == Some(downloaded) {
                    report(Some(progress(downloaded, total, elapsed)));
                    last = elapsed;
                }
            },
            || {},
        );
        let Some(result) = pending.download(|| report(Some(progress(0, None, Duration::ZERO))), transfer).await else {
            return Ok(UpdateResult::Cancelled);
        };
        let bytes = result.map_err(|e| e.to_string())?;
        report(None);
        let handle = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let desktop = handle.state::<Desktop>();
            // No phone or UI load may slip between this check and the bundle swap.
            let party = lock(&desktop.party);
            if party.update_blocked() || busy(&desktop) {
                return Ok(UpdateResult::Blocked);
            }
            // Windows hands off to Setup and exits without the usual RunEvent::Exit.
            #[cfg(windows)]
            desktop.engine.stop_with_app();
            update.install(bytes).map_err(|e| e.to_string())?;
            desktop.closing.store(true, Ordering::Relaxed);
            drop(party);
            handle.request_restart();
            Ok(UpdateResult::Restarting)
        })
        .await
        .map_err(|e| e.to_string())?
    }

    #[test]
    fn estimate_needs_a_known_size_and_a_sample() {
        let elapsed = Duration::from_secs(2);
        assert_eq!(progress(30, Some(100), elapsed).remaining_sec, Some(5));
        assert_eq!(progress(30, Some(100), Duration::ZERO).remaining_sec, None);
        assert_eq!(progress(30, None, elapsed).remaining_sec, None);
        assert_eq!(progress(30, Some(0), elapsed).total, None);
        assert_eq!(progress(0, Some(100), elapsed).remaining_sec, None);
    }

    #[tokio::test]
    async fn cancellation_discards_even_a_completed_transfer_and_allows_retry() {
        let state = Pending::default();
        assert_eq!(state.download(|| state.cancel(), std::future::pending::<u8>()).await, None);
        assert_eq!(
            state
                .download(|| {}, async {
                    state.cancel();
                    1
                })
                .await,
            None
        );
        assert_eq!(state.download(|| {}, async { 2 }).await, Some(2));
        state.cancel();
        assert_eq!(state.download(|| {}, async { 3 }).await, Some(3));
    }

    /// Exercise Tauri's signature check and replacement in a disposable directory.
    #[test]
    #[ignore = "requires signed release assets in local/"]
    fn signed_package_replaces_only_the_test_bundle() {
        use std::fs;
        use tauri::test::{mock_builder, mock_context, noop_assets};
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../local");
        let manifest: Manifest = serde_json::from_slice(&fs::read(path.join(MANIFEST)).unwrap()).unwrap();
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let mut context = mock_context(noop_assets());
        context.config_mut().plugins = serde_json::from_value(config["plugins"].clone()).unwrap();
        #[cfg(not(target_os = "macos"))]
        if let Ok(key) = std::env::var("UK_TEST_PUBLIC_KEY") {
            context.config_mut().plugins.0.get_mut("updater").unwrap()["pubkey"] = key.into();
        }
        let app = mock_builder().plugin(tauri_plugin_updater::Builder::new().build()).build(context).unwrap();
        let temp = tempfile::tempdir().unwrap();
        #[cfg(not(target_os = "macos"))]
        let exe = temp.path().join(ARCHIVE);
        #[cfg(target_os = "macos")]
        let bundle = temp.path().join("Test.app");
        #[cfg(target_os = "macos")]
        let exe = bundle.join("Contents/MacOS/ultimate-karaoke");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, "previous").unwrap();
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let updater = app
            .updater_builder()
            .executable_path(&exe)
            .endpoints(vec![RELEASES.parse().unwrap()])
            .unwrap()
            .version_comparator(|_, _| true)
            .build()
            .unwrap();
        let mut update = updater.restore_update(serde_json::json!({
            "version": manifest.version, "signature": manifest.signature, "url": format!("{DOWNLOAD}/v{}/{ARCHIVE}", manifest.version)
        })).unwrap().unwrap();
        let mut archive = fs::read(path.join(ARCHIVE)).unwrap();
        archive[0] ^= 1;
        assert!(update.install(&archive).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "previous");
        archive[0] ^= 1;
        update.version = "9999.0.0".into();
        assert!(update.verify(&archive).is_err());
        update.version = manifest.version;
        // Successful Windows installation exits the process. CI runs Setup separately.
        #[cfg(windows)]
        update.verify(&archive).unwrap();
        #[cfg(not(windows))]
        update.install(&archive).unwrap();
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&exe).unwrap().permissions().mode() & 0o777, 0o755);
            assert!(fs::read(&exe).unwrap() == archive);
        }
        #[cfg(target_os = "macos")]
        {
            use std::process::Command;
            let stamp = fs::read_to_string(bundle.join("Contents/Resources/VERSION")).unwrap();
            assert_eq!(stamp.split_whitespace().next().unwrap(), format!("v{}", update.version));
            assert!(Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(bundle).status().unwrap().success());
        }
    }

    #[test]
    fn channels_require_complete_newer_releases() {
        let current = Version::parse("0.1.0-macos.2").unwrap();
        let mut release = Release {
            tag_name: "v0.1.0-macos.10".into(),
            draft: false,
            prerelease: true,
            body: None,
            assets: [ARCHIVE, MANIFEST].map(|name| Asset { name: name.into() }).into(),
        };
        assert!(candidate(&release, &current, true).is_some());
        assert!(candidate(&release, &current, false).is_none());
        release.prerelease = false;
        assert!(candidate(&release, &current, false).is_none());
        release.tag_name = "v0.1.0".into();
        assert!(candidate(&release, &current, false).is_some());
        assert!(candidate(&release, &Version::parse("0.1.0").unwrap(), true).is_none());
        release.draft = true;
        assert!(candidate(&release, &current, true).is_none());
        release.draft = false;
        release.assets.pop();
        assert!(candidate(&release, &current, true).is_none());
        #[cfg(target_os = "macos")]
        assert!(os_version("27.10").unwrap() > os_version("27.2.1").unwrap());
    }
}
