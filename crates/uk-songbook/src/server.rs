use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::extract::{FromRequest, FromRequestParts, Query, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_util::io::ReaderStream;
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::dj_command::not_understood;
use crate::songbook::Shared;
use crate::{BackgroundAction, DjAction, DjCommand, DjState, GuestRefusal, GuestState, SongbookBackend, pages};

/// Phones get this long to finish what they ask for when the songbook stops.
const TIME_TO_STOP: Duration = Duration::from_secs(5);

/// The web server while it runs; it stops when this is dropped.
pub(crate) struct Server {
    pub port: u16,
    stop: DropGuard,
    task: JoinHandle<()>,
}

impl Server {
    /// With port 0 the system picks a free one.
    pub async fn start<B: SongbookBackend>(songbook: Arc<Shared<B>>, address: SocketAddr, is_dj_open: bool) -> io::Result<Self> {
        let listener = TcpListener::bind(address).await?;
        let port = listener.local_addr()?.port();
        let stop = CancellationToken::new();
        let routes = routes(Door { songbook, is_dj_open, stopping: stop.clone() });
        let server = axum::serve(listener, routes).with_graceful_shutdown(stop.clone().cancelled_owned());
        let task = tokio::spawn(async move {
            if let Err(e) = server.await {
                log::warn!("The songbook's server failed: {e}");
            }
        });
        Ok(Self { port, stop: stop.drop_guard(), task })
    }

    pub async fn stop(self) {
        drop(self.stop);
        let task = self.task.abort_handle();
        if tokio::time::timeout(TIME_TO_STOP, self.task).await.is_err() {
            log::warn!("The songbook stopped while a phone was still waiting for an answer");
            task.abort();
        }
    }
}

struct Door<B> {
    songbook: Arc<Shared<B>>,
    /// Not through the public link: that would put the DJ's page on the internet.
    is_dj_open: bool,
    stopping: CancellationToken,
}

impl<B> Clone for Door<B> {
    fn clone(&self) -> Self {
        Self { songbook: self.songbook.clone(), is_dj_open: self.is_dj_open, stopping: self.stopping.clone() }
    }
}

fn routes<B: SongbookBackend>(door: Door<B>) -> Router {
    Router::new()
        .route("/", get(async || Html(pages::GUESTS)))
        .route("/dj", get(dj_page))
        .route("/phone.js", get(async || ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], pages::SCRIPT)))
        .route("/api/texts", get(texts))
        .route("/api/verify-pin", get(async |_: Guest| StatusCode::OK))
        .route("/api/library", get(library))
        .route("/api/state", get(guest_state))
        .route("/api/request", post(request))
        .route("/api/cancel", post(cancel))
        .route("/api/audio", get(audio))
        .route("/api/background", post(background))
        .route("/api/dj/verify-pin", get(verify_dj_pin))
        .route("/api/dj/state", get(dj_state))
        .route("/api/dj/action", post(dj_action))
        .with_state(door)
}

/// What the pages put into addresses.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Params {
    pin: Option<String>,
    lang: Option<String>,
    client: Option<String>,
    id: Option<String>,
}

/// Proof that the phone sent the party PIN, or that none is needed.
struct Guest;

impl<B: SongbookBackend> FromRequestParts<Door<B>> for Guest {
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, door: &Door<B>) -> Result<Self, StatusCode> {
        let Some(pin) = door.songbook.pin() else { return Ok(Self) };
        let params = Query::<Params>::try_from_uri(&parts.uri).map(|query| query.0).unwrap_or_default();
        let given = params.pin.or_else(|| Some(parts.headers.get("X-Pin")?.to_str().ok()?.to_owned()));
        if given.is_some_and(|given| given.trim() == pin) { Ok(Self) } else { Err(StatusCode::UNAUTHORIZED) }
    }
}

/// Like [`Guest`], on the Wi-Fi: the party PIN is the DJ's too.
struct Dj;

impl<B: SongbookBackend> FromRequestParts<Door<B>> for Dj {
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, door: &Door<B>) -> Result<Self, StatusCode> {
        Guest::from_request_parts(parts, door).await?;
        if door.is_dj_open { Ok(Self) } else { Err(StatusCode::UNAUTHORIZED) }
    }
}

/// A JSON body. Other sites cannot send one from a guest's browser.
struct Sent<T>(T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Sent<T> {
    type Rejection = StatusCode;

    async fn from_request(request: Request, state: &S) -> Result<Self, StatusCode> {
        let body = Json::from_request(request, state).await;
        body.map(|Json(body)| Self(body)).map_err(|_| StatusCode::BAD_REQUEST)
    }
}

async fn dj_page<B: SongbookBackend>(State(door): State<Door<B>>) -> Response {
    if door.is_dj_open { Html(pages::DJ).into_response() } else { StatusCode::NOT_FOUND.into_response() }
}

async fn verify_dj_pin<B: SongbookBackend>(State(door): State<Door<B>>, pin: Result<Guest, StatusCode>) -> StatusCode {
    if door.is_dj_open { pin.err().unwrap_or(StatusCode::OK) } else { StatusCode::NOT_FOUND }
}

/// Without the PIN, as the page that asks for it needs its words too.
async fn texts<B: SongbookBackend>(State(door): State<Door<B>>, Query(params): Query<Params>) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/json; charset=utf-8")], door.songbook.texts.answer(params.lang.as_deref()))
}

async fn library<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest) -> Response {
    let catalog = door.songbook.catalog.get(&door.songbook.app).await;
    // The address carries the version, so a phone may keep the answer forever: a new library has a new address.
    let headers = [
        (header::CONTENT_TYPE, "application/json"),
        (header::CONTENT_ENCODING, "gzip"),
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
    ];
    catalog.map(|catalog| (headers, catalog)).map_err(failed).into_response()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GuestAnswer<'a> {
    #[serde(flatten)]
    state: GuestState,
    library_version: u64,
    requests_open: bool,
    /// New after each start of the app: a phone that sees another one tells its guest that earlier requests are still
    /// with the DJ but no longer shown.
    session: &'a str,
    dj_available: bool,
}

async fn guest_state<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
) -> impl IntoResponse {
    let songbook = &door.songbook;
    // Read first: a change in between is then seen by the next check.
    let library_version = songbook.app.library_version();
    let client = params.client.filter(|client| is_client(client));
    Json(GuestAnswer {
        state: songbook.app.guest_state(client.as_deref()).await,
        library_version,
        requests_open: songbook.requests_open(),
        session: &songbook.session,
        dj_available: door.is_dj_open,
    })
    .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SongRequest {
    song_id: String,
    guest: String,
    client: String,
}

async fn request<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(sent): Sent<SongRequest>) -> Response {
    const LONGEST_NAME: usize = 40;
    let guest = sent.guest.trim();
    // As the page's input field counts.
    let is_name = (1..=LONGEST_NAME).contains(&guest.encode_utf16().count());
    if sent.song_id.is_empty() || !is_name || !is_client(&sent.client) {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let taken = if door.songbook.requests_open() {
        door.songbook.app.request(&sent.song_id, guest, &sent.client).await
    } else {
        Err(GuestRefusal::Closed)
    };
    match taken {
        Ok(()) => StatusCode::OK.into_response(),
        Err(GuestRefusal::UnknownSong) => StatusCode::NOT_FOUND.into_response(),
        Err(refusal) => {
            let reason = serde_json::json!({ "message": refusal.to_string() });
            (StatusCode::CONFLICT, Json(reason)).into_response()
        }
    }
}

#[derive(Deserialize)]
struct Cancel {
    id: String,
    client: String,
}

async fn cancel<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(sent): Sent<Cancel>) -> StatusCode {
    if sent.id.is_empty() || !is_client(&sent.client) {
        StatusCode::BAD_REQUEST
    } else if door.songbook.app.cancel(&sent.id, &sent.client).await {
        StatusCode::OK
    } else {
        StatusCode::CONFLICT
    }
}

async fn audio<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
) -> Result<Response, StatusCode> {
    let song_id = params.id.ok_or(StatusCode::BAD_REQUEST)?;
    let slots = door.songbook.audio_slots.clone();
    let slot = tokio::select! {
        slot = slots.acquire_owned() => slot.map_err(failed)?,
        () = door.stopping.cancelled() => return Err(StatusCode::SERVICE_UNAVAILABLE),
    };
    let source = tokio::select! {
        source = door.songbook.app.phone_audio(&song_id) => source.ok_or(StatusCode::NOT_FOUND)?,
        () = door.stopping.cancelled() => return Err(StatusCode::SERVICE_UNAVAILABLE),
    };
    let sound = source.stream(door.stopping, slot).map_err(failed)?;
    let headers = [(header::CONTENT_TYPE, "audio/mpeg"), (header::CACHE_CONTROL, "private, no-store")];
    Ok((headers, Body::from_stream(ReaderStream::new(sound))).into_response())
}

#[derive(Deserialize)]
struct Background {
    action: String,
}

async fn background<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(sent): Sent<Background>) -> StatusCode {
    let action = match sent.action.as_str() {
        "enable" => BackgroundAction::Enable,
        "disable" => BackgroundAction::Disable,
        "skip" => BackgroundAction::Skip,
        _ => return StatusCode::BAD_REQUEST,
    };
    door.songbook.app.change_background(action).await;
    StatusCode::NO_CONTENT
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DjAnswer {
    #[serde(flatten)]
    state: DjState,
    library_version: u64,
    requests_open: bool,
}

async fn dj_state<B: SongbookBackend>(State(door): State<Door<B>>, _: Dj) -> impl IntoResponse {
    let library_version = door.songbook.app.library_version();
    let state = door.songbook.app.dj_state().await;
    let answer = DjAnswer { state, library_version, requests_open: door.songbook.requests_open() };
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, header::HeaderValue::from_static("no-store"));
    (headers, Json(answer))
}

#[derive(Serialize)]
struct DjResult {
    ok: bool,
    message: Option<String>,
}

async fn dj_action<B: SongbookBackend>(State(door): State<Door<B>>, _: Dj, Sent(sent): Sent<DjAction>) -> Response {
    let done = match sent.requests_open() {
        Some(open) => open.map(|open| door.songbook.set_requests_open(open)).ok_or_else(not_understood),
        None => match DjCommand::try_from(sent) {
            Ok(command) => door.songbook.app.dj_command(command).await,
            Err(refused) => Err(refused),
        },
    };
    match done {
        Ok(()) => Json(DjResult { ok: true, message: None }).into_response(),
        Err(refused) => (StatusCode::CONFLICT, Json(DjResult { ok: false, message: Some(refused.0) })).into_response(),
    }
}

/// A phone's random id: only a key, never shown.
fn is_client(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn failed(error: impl std::fmt::Display) -> StatusCode {
    log::warn!("The songbook could not answer: {error}");
    StatusCode::INTERNAL_SERVER_ERROR
}
