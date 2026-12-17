use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri, header};

#[derive(Default)]
struct Shared {
    files: HashMap<String, Vec<u8>>,
    /// Path and user agent.
    requests: Vec<(String, String)>,
}

/// Gives out files by their path, and 404 for all others.
pub struct Server {
    pub url: String,
    shared: Arc<Mutex<Shared>>,
}

impl Server {
    pub async fn start() -> Self {
        let shared = Arc::<Mutex<Shared>>::default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new().fallback(answer).with_state(shared.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        Self { url, shared }
    }

    pub fn put(&self, path: &str, content: impl Into<Vec<u8>>) {
        self.shared.lock().unwrap().files.insert(path.to_owned(), content.into());
    }

    pub fn remove(&self, path: &str) {
        self.shared.lock().unwrap().files.remove(path);
    }

    pub fn requests(&self) -> Vec<(String, String)> {
        self.shared.lock().unwrap().requests.clone()
    }

    pub fn paths(&self) -> Vec<String> {
        self.requests().into_iter().map(|(path, _)| path).collect()
    }
}

async fn answer(State(shared): State<Arc<Mutex<Shared>>>, uri: Uri, headers: HeaderMap) -> Result<Vec<u8>, StatusCode> {
    let mut shared = shared.lock().unwrap();
    let agent = headers.get(header::USER_AGENT).map(|agent| agent.to_str().unwrap()).unwrap_or_default();
    shared.requests.push((uri.path().to_owned(), agent.to_owned()));
    shared.files.get(uri.path()).cloned().ok_or(StatusCode::NOT_FOUND)
}
