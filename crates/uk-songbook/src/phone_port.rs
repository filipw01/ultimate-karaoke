//! Phones as microphones. A browser gives a page the microphone only over HTTPS, so there is a second port with a
//! certificate of our own, for this alone: the same page and routes as on the songbook's port, and the sound. It opens on
//! the first wish. The rest of the songbook stays as it was, without a warning.
//!
//! A phone gets a secret of its own from the page on the songbook's port, so that nobody can send as another phone.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::{DefaultBodyLimit, FromRequestParts, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::serve::Listener;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::server::TlsStream;
use tokio_util::sync::CancellationToken;
use uk_core::songbook::best_address;
use uk_store::documents::{Document, PhoneKeysDocument};

use crate::server::{Door, Guest, Server};
use crate::{SongbookBackend, browser, certificate, local_addresses};

/// The port as it is usually.
pub(crate) const USUAL_PORT: u16 = 4849;
/// The longest message of the sound: a few seconds, with their headers.
const LONGEST_MESSAGE: usize = 512 * 1024;
/// A token stands for the person who asked for it on the songbook's port, this long and once.
const TOKEN_GOOD: Duration = Duration::from_secs(30 * 60);
/// How often a socket looks whether the state is another one.
const STATE_LOOK: Duration = Duration::from_millis(200);
/// Socket close codes: this phone is no microphone any more; the key or PIN is wrong.
const STOPPED: u16 = 4001;
const WRONG_KEY: u16 = 4003;

/// What the app does with the phones' sound. Called for every message of every phone, so it must return at once.
pub trait PhoneMicrophones: Send + Sync + 'static {
    /// The records of one message of `phone`, which records at `rate`; the records to answer with. `None`: not our records.
    fn take(&self, phone: &str, rate: f64, bytes: &[u8]) -> Option<Vec<u8>>;
    /// The state record as it is now, for a socket to say when it changes.
    fn state(&self, phone: &str) -> Option<Vec<u8>>;
    /// It is no microphone any more.
    fn stop(&self, phone: &str);
    /// Every place is taken and this phone has none.
    fn is_full(&self, phone: &str) -> bool;
    /// The app took its place back: its person holds another microphone now. It asks again to be one.
    fn is_stopped(&self, _phone: &str) -> bool {
        false
    }
    /// It asked to be a microphone again.
    fn start(&self, _phone: &str) {}
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

struct Token {
    client: String,
    lang: String,
    at: Instant,
}

struct Running {
    server: Server,
}

/// The phone port while it runs, and what it keeps in memory.
pub(crate) struct PhonePort {
    running: tokio::sync::Mutex<Option<Running>>,
    tokens: Mutex<HashMap<String, Token>>,
    /// Stopped since the app started: they ask again to be a microphone again.
    stopped: Mutex<HashSet<String>>,
    /// Which way each sends its sound, so that the log says it once.
    ways: Mutex<BTreeMap<String, &'static str>>,
    /// Only for tests: the port listens and is named here, and picks its number.
    test_address: Option<Ipv4Addr>,
}

impl PhonePort {
    pub fn new(test_address: Option<Ipv4Addr>) -> Self {
        Self {
            running: tokio::sync::Mutex::default(),
            tokens: Mutex::default(),
            stopped: Mutex::default(),
            ways: Mutex::default(),
            test_address,
        }
    }

    /// The port it listens on; it starts if it does not run yet.
    pub async fn open<B: SongbookBackend>(self: &Arc<Self>, door: &Door<B>) -> Result<u16, String> {
        let mut running = self.running.lock().await;
        if let Some(running) = running.as_ref() {
            return Ok(running.server.port);
        }
        let (bind, port) = match self.test_address {
            Some(address) => (address, 0),
            None => (Ipv4Addr::UNSPECIFIED, door.songbook.phone_port()),
        };
        let listener = TcpListener::bind((bind, port)).await.map_err(|e| format!("port {port}: {e}"))?;
        let folder = door.songbook.folder().join("phone-mic-certificates");
        let listener = Tls::new(listener, folder).map_err(|e| e.to_string())?;
        let stopping = CancellationToken::new();
        let routes = routes(door.secure(stopping.clone()), Arc::downgrade(self));
        let server = Server::serve(listener, routes, stopping).map_err(|e| e.to_string())?;
        let port = server.port;
        log::info!("Phone microphones: listening on port {port}");
        *running = Some(Running { server });
        Ok(port)
    }

    /// The address a phone is sent to: the one it opened the songbook by, so that the secure page is reached the same way.
    fn address(&self, headers: &HeaderMap) -> Option<IpAddr> {
        let host = headers.get(header::HOST).and_then(|host| host.to_str().ok());
        match self.test_address {
            Some(address) => Some(address.into()),
            None => {
                let local = local_addresses();
                let mine: Vec<&str> = local.iter().map(|address| address.ip.as_str()).collect();
                address_for(host, &mine, best_address(&local))
            }
        }
    }

    pub async fn stop(&self) {
        if let Some(running) = self.running.lock().await.take() {
            running.server.stop().await;
            log::info!("Phone microphones: port closed");
        }
    }

    fn token(&self, client: String, lang: String) -> String {
        let token = random_hex();
        let mut tokens = lock(&self.tokens);
        tokens.retain(|_, kept| kept.at.elapsed() < TOKEN_GOOD);
        tokens.insert(token.clone(), Token { client, lang, at: Instant::now() });
        token
    }
}

/// `host` as the browser says it, with or without a port; `mine`: this computer's addresses. A name, or an address that is
/// not this computer's, is answered with `best`.
fn address_for(host: Option<&str>, mine: &[&str], best: Option<&str>) -> Option<IpAddr> {
    let opened = host.map(|host| host.split(':').next().unwrap_or(host)).filter(|host| mine.contains(host));
    opened.or(best).and_then(|ip| ip.parse().ok())
}

fn random_hex() -> String {
    let mut bytes = [0u8; 16];
    // Without random numbers there is no secret to give; all zeros is refused below.
    if getrandom::fill(&mut bytes).is_err() {
        bytes = [0; 16];
    }
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The secret of a phone: the one it has, else a new one, kept.
fn key_of<B>(door: &Door<B>, client: &str) -> Option<String> {
    let mut document = PhoneKeysDocument::load(door.songbook.settings());
    if let Some(key) = document.keys.get(client) {
        return Some(key.clone());
    }
    let key = random_hex();
    if key.bytes().all(|b| b == b'0') {
        return None;
    }
    document.keys.insert(client.to_owned(), key.clone());
    if let Err(e) = document.save(door.songbook.settings()) {
        log::warn!("Phone microphones: a key could not be kept: {e}");
    }
    Some(key)
}

fn browser_of(headers: &HeaderMap) -> String {
    browser::name(headers.get(header::USER_AGENT).and_then(|value| value.to_str().ok()).unwrap_or_default())
}

#[derive(Deserialize)]
pub(crate) struct Wish {
    action: String,
    #[serde(default)]
    client: String,
    #[serde(default)]
    lang: String,
    #[serde(default)]
    token: String,
    #[serde(default)]
    browser: String,
    #[serde(default)]
    what: String,
    #[serde(default)]
    detail: String,
}

/// What a page may report, for the log.
const REPORTS: [&str; 14] = [
    "no_secure_context",
    "mic_ok",
    "mic_refused",
    "mic_failed",
    "worklet",
    "direct",
    "socket_ok",
    "socket_refused",
    "post",
    "wake_lock_failed",
    "sound_ended",
    "hidden",
    "shown",
    "ready_failed",
];

/// An error's name and the like, never a text somebody typed.
fn plain(detail: &str) -> String {
    let allowed = |c: &char| c.is_ascii_alphanumeric() || " _.:-".contains(*c);
    detail.chars().filter(allowed).take(80).collect()
}

/// `POST /api/phone-mic`. "enter" only on the phone port, and without the PIN: the token stands for the person who had it.
pub(crate) async fn wish<B: SongbookBackend>(State(door): State<Door<B>>, request: Request) -> Response {
    let (mut parts, body) = request.into_parts();
    let guest = Guest::from_request_parts(&mut parts, &door).await;
    let headers = parts.headers.clone();
    let bytes = match axum::body::to_bytes(body, 4096).await {
        Ok(bytes) => bytes,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let Some(wish) = headers
        .get(header::CONTENT_TYPE)
        .and_then(|kind| kind.to_str().ok())
        .filter(|kind| kind.starts_with("application/json"))
        .and_then(|_| serde_json::from_slice::<Wish>(&bytes).ok())
    else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(port) = door.phones() else { return StatusCode::NOT_FOUND.into_response() };
    let agent = browser_of(&headers);
    if wish.action == "enter" {
        return enter(&door, &port, &wish.token, &agent).await;
    }
    if let Err(refused) = guest.map(|_| ()) {
        log::info!("Phone microphones: {agent} refused: wrong PIN");
        return refused.into_response();
    }
    if !crate::server::is_client(&wish.client) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Some(phones) = door.songbook.app.phone_mics() else {
        log::info!("Phone microphones: {agent} refused: this computer has no sound");
        return (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "message": "phone_mic.port" }))).into_response();
    };
    match wish.action.as_str() {
        "use" => {
            if phones.is_full(&wish.client) {
                log::info!("Phone microphones: {agent} refused: every place is taken");
                return (StatusCode::CONFLICT, Json(json!({ "message": "phone_mic.full" }))).into_response();
            }
            let opened = match port.address(&headers) {
                Some(address) => port.open(&door).await.map(|number| (address, number)),
                None => Err("no address in a network".to_owned()),
            };
            match opened {
                Ok((address, number)) => {
                    lock(&port.stopped).remove(&wish.client);
                    phones.start(&wish.client);
                    let token = port.token(wish.client, plain(&wish.lang));
                    let base = format!("https://{address}:{number}");
                    log::info!("Phone microphones: {agent} asks to be one");
                    Json(json!({
                        "url": format!("{base}/#mic={token}"),
                        "ready": format!("{base}/ready"),
                        "address": address.to_string(),
                    }))
                    .into_response()
                }
                Err(why) => {
                    log::warn!("Phone microphones: the port does not open: {why}");
                    (StatusCode::SERVICE_UNAVAILABLE, Json(json!({ "message": "phone_mic.port" }))).into_response()
                }
            }
        }
        "stop" => {
            lock(&port.stopped).insert(wish.client.clone());
            phones.stop(&wish.client);
            door.songbook.app.phone_warning(&wish.client, None).await;
            log::info!("Phone microphones: {agent} stops being one");
            StatusCode::OK.into_response()
        }
        "warning" | "back" => {
            let shown = (wish.action == "warning").then(|| plain(&wish.browser));
            log::info!("Phone microphones: {agent} {}", if shown.is_some() { "goes to the warning" } else { "came back" });
            let address = port.address(&headers).map(|address| address.to_string()).unwrap_or_default();
            let warning = shown.as_deref().map(|browser| (browser, address.as_str()));
            door.songbook.app.phone_warning(&wish.client, warning).await;
            StatusCode::OK.into_response()
        }
        "report" => {
            let Some(what) = REPORTS.iter().find(|what| **what == wish.what) else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            log::info!("Phone microphones: {agent} reports {what} {}", plain(&wish.detail));
            StatusCode::NO_CONTENT.into_response()
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}

async fn enter<B: SongbookBackend>(door: &Door<B>, port: &PhonePort, token: &str, agent: &str) -> Response {
    if !door.is_secure() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let kept = lock(&port.tokens).remove(token).filter(|kept| kept.at.elapsed() < TOKEN_GOOD);
    let Some(Token { client, lang, .. }) = kept else {
        log::info!("Phone microphones: {agent} refused: its token is used or old");
        return StatusCode::GONE.into_response();
    };
    let Some(key) = key_of(door, &client) else { return StatusCode::INTERNAL_SERVER_ERROR.into_response() };
    lock(&port.ways).remove(&client);
    log::info!("Phone microphones: {agent} is behind the warning");
    door.songbook.app.phone_warning(&client, None).await;
    Json(json!({ "client": client, "lang": lang, "pin": door.songbook.pin(), "key": key })).into_response()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Who {
    client: String,
    key: String,
    rate: Option<f64>,
}

impl Who {
    fn rate(&self) -> f64 {
        self.rate.filter(|rate| (8_000.0..=192_000.0).contains(rate)).unwrap_or(48_000.0)
    }
}

/// Why a phone's sound is not taken.
enum Refusal {
    WrongKey,
    Stopped,
}

fn check_key<B: SongbookBackend>(door: &Door<B>, port: &PhonePort, who: &Who) -> Result<(), Refusal> {
    let keys = PhoneKeysDocument::load(door.songbook.settings()).keys;
    if !crate::server::is_client(&who.client) || keys.get(&who.client) != Some(&who.key) {
        return Err(Refusal::WrongKey);
    }
    let app_stopped = door.songbook.app.phone_mics().is_some_and(|phones| phones.is_stopped(&who.client));
    if app_stopped || lock(&port.stopped).contains(&who.client) {
        return Err(Refusal::Stopped);
    }
    Ok(())
}

/// Says once per phone and way which way its sound comes.
fn told_way(port: &PhonePort, client: &str, way: &'static str, agent: &str) {
    if lock(&port.ways).insert(client.to_owned(), way) != Some(way) {
        log::info!("Phone microphones: {agent} sends by {way}");
    }
}

async fn by_socket<B: SongbookBackend>(
    State(door): State<Door<B>>,
    guest: Result<Guest, crate::server::Refused>,
    Query(who): Query<Who>,
    headers: HeaderMap,
    upgrade: WebSocketUpgrade,
) -> Response {
    let agent = browser_of(&headers);
    let Some(port) = door.phones() else { return StatusCode::NOT_FOUND.into_response() };
    let refused = match (guest.is_ok(), check_key(&door, &port, &who)) {
        (false, _) => Some((WRONG_KEY, "wrong PIN")),
        (true, Err(Refusal::WrongKey)) => Some((WRONG_KEY, "wrong key")),
        (true, Err(Refusal::Stopped)) => Some((STOPPED, "it is no microphone any more")),
        (true, Ok(())) => None,
    };
    let Some(phones) = door.songbook.app.phone_mics() else { return StatusCode::SERVICE_UNAVAILABLE.into_response() };
    let upgrade = upgrade.max_message_size(LONGEST_MESSAGE);
    // A page sees why only from a close code, not from a refused upgrade.
    if let Some((code, why)) = refused {
        log::info!("Phone microphones: {agent} refused: {why}");
        return upgrade.on_upgrade(move |socket| close(socket, code));
    }
    told_way(&port, &who.client, "WebSocket", &agent);
    let stopping = door.stopping.clone();
    let port = Arc::downgrade(&port);
    upgrade.on_upgrade(move |socket| async move {
        tokio::select! {
            () = listen(phones, port, who, socket) => {}
            () = stopping.cancelled() => {}
        }
    })
}

async fn close(mut socket: WebSocket, code: u16) {
    drop(socket.send(Message::Close(Some(CloseFrame { code, reason: "".into() }))).await);
}

async fn listen(phones: Arc<dyn PhoneMicrophones>, port: Weak<PhonePort>, who: Who, mut socket: WebSocket) {
    let mut said = vec![];
    let mut look = tokio::time::interval(STATE_LOOK);
    loop {
        tokio::select! {
            message = socket.recv() => {
                let Some(Ok(message)) = message else { return };
                let Message::Binary(bytes) = message else { continue };
                if phones.is_stopped(&who.client) || port.upgrade().is_none_or(|port| lock(&port.stopped).contains(&who.client)) {
                    return close(socket, STOPPED).await;
                }
                let Some(answer) = phones.take(&who.client, who.rate(), &bytes) else {
                    log::info!("Phone microphones: refused: not our records");
                    return;
                };
                if let Some(state) = phones.state(&who.client) {
                    said = state;
                }
                if !answer.is_empty() && socket.send(Message::Binary(answer.into())).await.is_err() {
                    return;
                }
            }
            _ = look.tick() => {
                if phones.is_stopped(&who.client) || port.upgrade().is_none_or(|port| lock(&port.stopped).contains(&who.client)) {
                    return close(socket, STOPPED).await;
                }
                if let Some(state) = phones.state(&who.client).filter(|state| *state != said) {
                    said = state.clone();
                    if socket.send(Message::Binary(state.into())).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
}

async fn by_post<B: SongbookBackend>(
    State(door): State<Door<B>>,
    guest: Result<Guest, crate::server::Refused>,
    Query(who): Query<Who>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Response {
    let agent = browser_of(&headers);
    let Some(port) = door.phones() else { return StatusCode::NOT_FOUND.into_response() };
    if let Err(refused) = guest.map(|_| ()) {
        log::info!("Phone microphones: {agent} refused: wrong PIN");
        return (StatusCode::FORBIDDEN, Body::from(refused.why())).into_response();
    }
    match check_key(&door, &port, &who) {
        Err(Refusal::WrongKey) => {
            log::info!("Phone microphones: {agent} refused: wrong key");
            return StatusCode::FORBIDDEN.into_response();
        }
        Err(Refusal::Stopped) => return StatusCode::GONE.into_response(),
        Ok(()) => {}
    }
    let Some(phones) = door.songbook.app.phone_mics() else { return StatusCode::SERVICE_UNAVAILABLE.into_response() };
    told_way(&port, &who.client, "POST", &agent);
    match phones.take(&who.client, who.rate(), &bytes) {
        Some(answer) => ([(header::CONTENT_TYPE, "application/octet-stream")], answer).into_response(),
        None => {
            log::info!("Phone microphones: {agent} refused: not our records");
            StatusCode::BAD_REQUEST.into_response()
        }
    }
}

/// Every route of the songbook, and the phone port's own.
fn routes<B: SongbookBackend>(door: Door<B>, port: Weak<PhonePort>) -> Router {
    let ready = || async { ([(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], StatusCode::NO_CONTENT) };
    let own = Router::new()
        .route("/ready", get(ready))
        .route("/mic", get(by_socket))
        .route("/mic/post", post(by_post))
        .layer(DefaultBodyLimit::max(LONGEST_MESSAGE))
        .with_state(door.with_phones(port));
    crate::server::routes(door).merge(own)
}

/// Connections whose handshake is done. One that hangs in it holds up nobody.
pub(crate) struct Tls {
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    address: SocketAddr,
}

impl Tls {
    /// Every connection gets the certificate of the address it came to: a computer can have two, a cable and Wi-Fi.
    fn new(listener: TcpListener, folder: PathBuf) -> io::Result<Self> {
        let (send, ready) = mpsc::channel(16);
        let address = listener.local_addr()?;
        tokio::spawn(async move {
            let mut certificates: HashMap<IpAddr, Arc<ServerConfig>> = HashMap::new();
            // Ends with the server: it takes the receiver with it, and the port is free again.
            loop {
                let accepted = tokio::select! {
                    accepted = listener.accept() => accepted,
                    () = send.closed() => return,
                };
                let Ok((stream, from)) = accepted else {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                };
                let Ok(to) = stream.local_addr().map(|to| to.ip()) else { continue };
                let config = match certificates.get(&to) {
                    Some(config) => config.clone(),
                    None => match certificate::server_config(&folder, to) {
                        Ok(config) => certificates.entry(to).or_insert(config).clone(),
                        Err(e) => {
                            log::warn!("Phone microphones: no certificate: {e}");
                            continue;
                        }
                    },
                };
                // Else a block waits for the answer to the one before.
                let _ = stream.set_nodelay(true);
                let (send, acceptor) = (send.clone(), TlsAcceptor::from(config));
                tokio::spawn(async move {
                    match tokio::time::timeout(Duration::from_secs(10), acceptor.accept(stream)).await {
                        Ok(Ok(stream)) => drop(send.send((stream, from)).await),
                        // A browser that does not take the certificate (yet) says so here.
                        Ok(Err(e)) => log::info!("Phone microphones: a secure connection failed: {e}"),
                        Err(_) => log::debug!("Phone microphones: a secure connection took too long"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_is_sent_to_the_address_it_opened_the_songbook_by() {
        let mine = ["192.0.2.7", "192.0.2.8"];
        let sent = |host| address_for(host, &mine, Some("192.0.2.7")).map(|ip| ip.to_string());
        assert_eq!(sent(Some("192.0.2.8:4747")), Some("192.0.2.8".to_owned()));
        assert_eq!(sent(Some("192.0.2.8")), Some("192.0.2.8".to_owned()));
        // A name, somebody else's address and nothing at all: the best one.
        for host in [Some("karaoke.local:4747"), Some("203.0.113.1:4747"), None] {
            assert_eq!(sent(host), Some("192.0.2.7".to_owned()));
        }
        assert_eq!(address_for(None, &[], None), None);
    }
}
