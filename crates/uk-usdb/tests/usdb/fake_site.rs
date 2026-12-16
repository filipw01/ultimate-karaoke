use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

pub type Fields = HashMap<String, String>;
type Answer = Box<dyn Fn(&Request) -> (StatusCode, String) + Send>;

#[derive(Debug, Clone)]
pub struct Request {
    /// With the query.
    pub path: String,
    pub form: Fields,
    pub cookie: Option<String>,
}

/// A web server on this computer that answers like USDB and remembers what it was asked. Each answer sets a cookie.
pub struct FakeSite {
    pub url: String,
    requests: Arc<Mutex<Vec<Request>>>,
}

struct Shared {
    requests: Arc<Mutex<Vec<Request>>>,
    answer: Mutex<Answer>,
}

impl FakeSite {
    pub async fn answering(answer: impl Fn(&Request) -> String + Send + 'static) -> Self {
        Self::with_status(move |request| (StatusCode::OK, answer(request))).await
    }

    pub async fn with_status(answer: impl Fn(&Request) -> (StatusCode, String) + Send + 'static) -> Self {
        let requests: Arc<Mutex<Vec<Request>>> = Arc::default();
        let shared = Arc::new(Shared { requests: requests.clone(), answer: Mutex::new(Box::new(answer)) });
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let app = Router::new().fallback(answer_request).with_state(shared);
        tokio::spawn(async move { axum::serve(listener, app).await });
        Self { url, requests }
    }

    pub fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }
}

async fn answer_request(State(shared): State<Arc<Shared>>, headers: HeaderMap, uri: Uri, Form(form): Form<Fields>) -> Response {
    let cookie = headers.get(header::COOKIE).map(|cookie| cookie.to_str().unwrap().to_owned());
    let request = Request { path: uri.to_string(), form, cookie };
    let (status, page) = (shared.answer.lock().unwrap())(&request);
    shared.requests.lock().unwrap().push(request);
    (status, [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::SET_COOKIE, "PHPSESSID=abc; path=/")], page)
        .into_response()
}

pub struct Row {
    pub id: i32,
    pub mtime: i64,
    pub artist: &'static str,
    pub title: &'static str,
    pub year: &'static str,
    pub golden: &'static str,
    pub views: &'static str,
}

impl Default for Row {
    fn default() -> Self {
        Self { id: 1, mtime: 1, artist: "Artist", title: "Title", year: "1999", golden: "yes", views: "1,234" }
    }
}

impl Row {
    pub fn with(id: i32, mtime: i64) -> String {
        Self { id, mtime, ..Self::default() }.html()
    }

    pub fn html(&self) -> String {
        let Self { id, mtime, artist, title, year, golden, views } = self;
        format!(
            r#"<tr data-songid="{id}" data-lastchange="{mtime}">
              <td>{id}</td><td><img src="/data/cover/{id}.jpg"></td><td>{artist}</td><td>{title}</td><td>Pop</td><td>{year}</td>
              <td>SingStar</td><td>{golden}</td><td>English</td><td>creator</td><td>4.5</td><td>{views}</td>
            </tr>"#
        )
    }
}

pub fn page(rows: impl IntoIterator<Item = String>) -> String {
    format!("<html><body><table>{}</table></body></html>", rows.into_iter().collect::<String>())
}
