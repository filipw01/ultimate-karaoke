use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use tempfile::TempDir;
use uk_http::reqwest::{self, RequestBuilder, Response, StatusCode};
use uk_songbook::{PhoneTexts, Songbook, SongbookEvent};
use uk_store::documents::{Document, SongbookDocument};
use uk_store::{JsonSettingsStore, SidecarLocator};

use crate::fake_app::FakeApp;

pub const CLIENT: &str = "0123456789abcdef";

pub fn languages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../languages")
}

/// A songbook with its own settings folder.
pub struct Party {
    pub app: Arc<FakeApp>,
    pub songbook: Songbook<FakeApp>,
    pub events: Arc<Mutex<Vec<SongbookEvent>>>,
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
    #[cfg(unix)]
    pub fn new_install() -> Self {
        Self::in_folder(|settings| SongbookDocument { port: 0, ..SongbookDocument::first_start() }.save(settings).unwrap())
    }

    fn in_folder(prepare: impl FnOnce(&JsonSettingsStore)) -> Self {
        let folder = TempDir::new().unwrap();
        let settings = JsonSettingsStore::new(folder.path());
        prepare(&settings);

        let app = Arc::new(FakeApp::new());
        let events = Arc::new(Mutex::new(Vec::new()));
        let songbook = Songbook::new(
            app.clone(),
            PhoneTexts::read(&languages()),
            settings.clone(),
            SidecarLocator::in_folders([folder.path().to_owned()]),
            Box::new({
                let events = events.clone();
                move |event| events.lock().unwrap().push(event)
            }),
        );
        let http = http_client();
        Self { app, songbook, events, settings, folder, http }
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

    pub fn events(&self) -> Vec<SongbookEvent> {
        self.events.lock().unwrap().clone()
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
        // Long enough for the 40 s a link may take, in a test with its own time.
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
