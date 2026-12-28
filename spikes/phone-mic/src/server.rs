//! HTTPS for the phones: the page, the samples by WebSocket or POST, and what the page shows.

use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::serve::Listener;
use rustls::ServerConfig;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::server::TlsStream;
use uk_audio::clock;

use crate::backend::{Phone, PhoneBackend};
use crate::protocol::{LONGEST_MESSAGE, read};
use crate::random::Random;

/// What a phone's voice is read as, for its page.
pub type Heard = Arc<Mutex<std::collections::BTreeMap<String, Value>>>;

#[derive(Clone)]
pub struct Served {
    pub backend: Arc<PhoneBackend>,
    pub heard: Heard,
    /// For tests: this share of the blocks is thrown away on arrival.
    pub lose: f64,
    /// For tests: a browser that takes the page but not the WebSocket.
    pub refuse_socket: bool,
    /// Told when a phone begins to send.
    pub began: mpsc::UnboundedSender<String>,
}

#[derive(Deserialize)]
struct Who {
    phone: String,
    #[serde(default = "usual_rate")]
    rate: f64,
}

fn usual_rate() -> f64 {
    48_000.0
}

impl Who {
    fn is_good(&self) -> bool {
        (8_000.0..=192_000.0).contains(&self.rate) && (1..=40).contains(&self.phone.len())
    }
}

pub fn router(served: Served) -> Router {
    let file = |kind: &'static str, text: &'static str| {
        get(move || async move { ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "no-store")], text) })
    };
    Router::new()
        .route("/", file("text/html; charset=utf-8", include_str!("../page/index.html")))
        .route("/page.js", file("text/javascript", include_str!("../page/page.js")))
        .route("/worklet.js", file("text/javascript", include_str!("../page/worklet.js")))
        .route("/sender.js", file("text/javascript", include_str!("../page/sender.js")))
        .route("/mic", get(by_socket))
        .route("/mic/post", post(by_post))
        .route("/mic/says", post(says))
        .route("/mic/state", get(state))
        .layer(DefaultBodyLimit::max(LONGEST_MESSAGE))
        .with_state(served)
}

fn now_ms() -> f64 {
    clock::now_us() / 1e3
}

fn take(served: &Served, phone: &Phone, bytes: &[u8], random: &mut Random) -> Option<Vec<u8>> {
    let now_ms = now_ms();
    phone.heard();
    let mut answer = vec![];
    read(bytes, now_ms, &mut phone.placer(), &mut answer, || served.lose > 0.0 && random.unit() < served.lose).then_some(answer)
}

async fn by_socket(State(served): State<Served>, Query(who): Query<Who>, upgrade: WebSocketUpgrade) -> Response {
    if !who.is_good() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if served.refuse_socket {
        return StatusCode::FORBIDDEN.into_response();
    }
    upgrade.max_message_size(LONGEST_MESSAGE).on_upgrade(move |socket| listen(served, who, socket))
}

async fn listen(served: Served, who: Who, mut socket: WebSocket) {
    let phone = served.backend.phone(&who.phone, who.rate);
    let _ = served.began.send(who.phone);
    let mut random = Random(7);
    while let Some(Ok(message)) = socket.recv().await {
        let Message::Binary(bytes) = message else { continue };
        match take(&served, &phone, &bytes, &mut random) {
            Some(answer) if answer.is_empty() => {}
            Some(answer) => {
                if socket.send(Message::Binary(answer.into())).await.is_err() {
                    return;
                }
            }
            None => return,
        }
    }
}

async fn by_post(State(served): State<Served>, Query(who): Query<Who>, bytes: Bytes) -> Response {
    if !who.is_good() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if served.backend.known(&who.phone).is_none() {
        let _ = served.began.send(who.phone.clone());
    }
    let phone = served.backend.phone(&who.phone, who.rate);
    let mut random = Random(now_ms().to_bits());
    match take(&served, &phone, &bytes, &mut random) {
        Some(answer) => ([(header::CONTENT_TYPE, "application/octet-stream")], answer).into_response(),
        None => StatusCode::BAD_REQUEST.into_response(),
    }
}

async fn says(State(served): State<Served>, Query(who): Query<Who>, Json(says): Json<Value>) -> StatusCode {
    let Some(phone) = served.backend.known(&who.phone) else { return StatusCode::NOT_FOUND };
    *phone.says.lock().unwrap() = says;
    StatusCode::NO_CONTENT
}

async fn state(State(served): State<Served>, Query(who): Query<Who>) -> Response {
    let Some(phone) = served.backend.known(&who.phone) else { return StatusCode::NOT_FOUND.into_response() };
    let heard = served.heard.lock().unwrap().get(&who.phone).cloned();
    Json(json!({ "delayMs": served.backend.delay_ms, "placer": phone.stats(), "heard": heard })).into_response()
}

/// Connections whose handshake is done. One that hangs in it holds up nobody.
pub struct Tls {
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    address: SocketAddr,
}

impl Tls {
    pub fn new(listener: TcpListener, config: Arc<ServerConfig>) -> io::Result<Self> {
        let (send, ready) = mpsc::channel(16);
        let (acceptor, address) = (TlsAcceptor::from(config), listener.local_addr()?);
        tokio::spawn(async move {
            while !send.is_closed() {
                let Ok((stream, from)) = listener.accept().await else {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                };
                // Else a block waits for the answer to the one before.
                let _ = stream.set_nodelay(true);
                let (send, acceptor) = (send.clone(), acceptor.clone());
                tokio::spawn(async move {
                    if let Ok(Ok(stream)) = tokio::time::timeout(Duration::from_secs(10), acceptor.accept(stream)).await {
                        let _ = send.send((stream, from)).await;
                    }
                });
            }
        });
        Ok(Self { ready, address })
    }
}

impl Listener for Tls {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(ready) => ready,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        Ok(self.address)
    }
}
