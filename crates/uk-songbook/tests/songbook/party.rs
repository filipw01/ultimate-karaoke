use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::Value;
use tempfile::TempDir;
use uk_http::reqwest::{self, RequestBuilder, Response, StatusCode};
use uk_songbook::{PhoneTexts, Songbook};
use uk_store::JsonSettingsStore;
use uk_store::documents::{Document, SongbookDocument};

use crate::fake_app::FakeApp;

pub const CLIENT: &str = "0123456789abcdef";

pub fn languages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../languages")
}

/// A songbook with its own settings folder.
pub struct Party {
    pub app: Arc<FakeApp>,
    pub songbook: Songbook<FakeApp>,
    /// How often it said that something is another one now.
    pub changes: Arc<AtomicUsize>,
    /// How far its clock is ahead, in seconds.
    pub later_sec: Arc<AtomicU64>,
    pub settings: JsonSettingsStore,
    pub folder: TempDir,
    pub http: reqwest::Client,
}

impl Party {
    /// On the Wi-Fi, without a PIN, not started.
    pub fn new() -> Self {
        Self::with(|_| {})
    }

    pub fn with(change: impl FnOnce(&mut SongbookDocument)) -> Self {
        Self::in_folder(|settings| {
            // Port 0: the system picks one that is free.
            let mut document = SongbookDocument { port: 0, pin: "1234".to_owned(), ..SongbookDocument::default() };
            change(&mut document);
            document.save(settings).unwrap();
        })
    }

    /// As on a computer the app was never started on, but for the port.
    pub fn new_install() -> Self {
        Self::in_folder(|settings| SongbookDocument { port: 0, ..SongbookDocument::first_start() }.save(settings).unwrap())
    }

    fn in_folder(prepare: impl FnOnce(&JsonSettingsStore)) -> Self {
        let folder = TempDir::new().unwrap();
        let settings = JsonSettingsStore::new(folder.path());
        prepare(&settings);

        Self::with_app(folder, settings, FakeApp::new())
    }

    pub fn private_session(app: FakeApp) -> Self {
        let folder = TempDir::new().unwrap();
        let settings = JsonSettingsStore::new(folder.path());
        SongbookDocument { port: 0, pin_enabled: false, ..Default::default() }.save(&settings).unwrap();
        Self::with_app(folder, settings, app)
    }

    fn with_app(folder: TempDir, settings: JsonSettingsStore, app: FakeApp) -> Self {
        let app = Arc::new(app);
        let changes = Arc::new(AtomicUsize::new(0));
        let later_sec = Arc::new(AtomicU64::new(0));
        let (began, later) = (Instant::now(), later_sec.clone());
        let songbook = Songbook::with_clock(
            app.clone(),
            PhoneTexts::read(&languages()),
            settings.clone(),
            Box::new({
                let changes = changes.clone();
                move || _ = changes.fetch_add(1, Ordering::Relaxed)
            }),
            move || began + Duration::from_secs(later.load(Ordering::Relaxed)),
        )
        .with_phone_address(std::net::Ipv4Addr::LOCALHOST);
        let http = http_client();
        Self { app, songbook, changes, later_sec, settings, folder, http }
    }

    pub async fn started() -> Self {
        Self::new().start().await
    }

    pub async fn start(self) -> Self {
        self.songbook.start().await;
        let status = self.songbook.status();
        assert!(status.is_running, "{:?}", status.error);
        self
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.songbook.status().port)
    }

    pub async fn get(&self, path: &str) -> Response {
        self.http.get(self.url(path)).send().await.unwrap()
    }

    pub async fn status_of(&self, path: &str) -> StatusCode {
        self.get(path).await.status()
    }

    pub async fn json(&self, path: &str) -> Value {
        let response = self.get(path).await;
        assert_eq!(StatusCode::OK, response.status(), "{path}");
        response.json().await.unwrap()
    }

    pub fn post(&self, path: &str, body: &Value) -> RequestBuilder {
        self.http.post(self.url(path)).json(body)
    }

    /// A gzipped answer, as the browser unpacks it.
    pub async fn unpacked(&self, path: &str) -> Value {
        let packed = self.get(path).await.bytes().await.unwrap();
        serde_json::from_reader(flate2::read::GzDecoder::new(&packed[..])).unwrap()
    }

    pub fn saved(&self) -> SongbookDocument {
        SongbookDocument::load(&self.settings)
    }

    pub fn changes(&self) -> usize {
        self.changes.load(Ordering::Relaxed)
    }

    /// Puts one of `programs/` where the songbook looks for `name`. A link, as a file just written may still be "busy".
    #[cfg(unix)]
    pub fn program(&self, name: &str, script: &str) -> PathBuf {
        let program = self.folder.path().join(name);
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/songbook/programs").join(script);
        std::os::unix::fs::symlink(script, &program).unwrap();
        program
    }

    pub async fn until(&self, what: &str, mut is_so: impl FnMut() -> bool) {
        for _ in 0..5000 {
            if is_so() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("waited in vain until {what}");
    }

    pub async fn sent(&self, path: &str, body: Value) -> StatusCode {
        self.post(path, &body).send().await.unwrap().status()
    }
}

/// A phone that shows what really comes: not unpacked, and never through a proxy.
pub fn http_client() -> reqwest::Client {
    uk_http::client().no_proxy().no_gzip().build().unwrap()
}
