use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Weak};
use std::time::Duration;

use axum::extract::{ConnectInfo, FromRequest, FromRequestParts, Path, Query, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::serve::Listener;
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};
use uk_core::songs::SongRating;

use crate::catalog::gzipped;
use crate::connections::{Delayed, Phone, Phones};
use crate::openings::{Openings, SILENT_AFTER, Told};
use crate::phone_port::PhonePort;
use crate::ranges::send_file;
use crate::songbook::Shared;
use crate::wrong_pins::PinCheck;
use crate::{
    AskMine, BackgroundAction, ClipInput, ControlAction, Cover, CoverWidth, EveningNotEnded, GameCommand, GameSwitches,
    GuestRefusal, GuestState, MicCommand, MicRefused, PhoneAudio, PhoneControls, PhoneMic, PhoneNamed, PhonePlan, PhoneRefused,
    PhoneSinger, PhoneStart, Preview, QueueAdd, QueueRefused, SingerChange, SingerRefused, SongWords, SongbookBackend,
    TonightScores, pages,
};
use uk_core::players::{NextSinger, Who};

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
    pub async fn start<B: SongbookBackend>(
        songbook: Arc<Shared<B>>,
        address: SocketAddr,
        phones: Weak<PhonePort>,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind(address).await?;
        let stop = CancellationToken::new();
        let door = Door { songbook, openings: Arc::default(), stopping: stop.clone(), phones, is_secure: false };
        Self::serve(listener, routes(door), stop)
    }

    /// Serves until the server is dropped or `stop` is cancelled.
    pub fn serve<L>(listener: L, routes: Router, stop: CancellationToken) -> io::Result<Self>
    where
        L: Listener<Addr = SocketAddr>,
        L::Io: Unpin + Delayed,
    {
        let port = listener.local_addr()?.port();
        let routes = routes.into_make_service_with_connect_info::<Phone>();
        let server = axum::serve(Phones::new(listener), routes).with_graceful_shutdown(stop.clone().cancelled_owned());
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

pub(crate) struct Door<B> {
    pub songbook: Arc<Shared<B>>,
    openings: Arc<Openings>,
    pub stopping: CancellationToken,
    /// The port of the phones that are microphones; it holds the servers, so they hold it only weakly.
    phones: Weak<PhonePort>,
    /// This is the phones' port.
    is_secure: bool,
}

impl<B> Clone for Door<B> {
    fn clone(&self) -> Self {
        Self {
            songbook: self.songbook.clone(),
            openings: self.openings.clone(),
            stopping: self.stopping.clone(),
            phones: self.phones.clone(),
            is_secure: self.is_secure,
        }
    }
}

impl<B> Door<B> {
    /// The same door for the phone port, which stops with `stopping`.
    pub fn secure(&self, stopping: CancellationToken) -> Self {
        Self { stopping, is_secure: true, ..self.clone() }
    }

    pub fn with_phones(&self, phones: Weak<PhonePort>) -> Self {
        Self { phones, ..self.clone() }
    }

    pub fn phones(&self) -> Option<Arc<PhonePort>> {
        self.phones.upgrade()
    }

    pub fn is_secure(&self) -> bool {
        self.is_secure
    }
}

pub(crate) fn routes<B: SongbookBackend>(door: Door<B>) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/sofa", get(page))
        .route("/sofa-eight.js", get(eight))
        .route("/sofa-phone.js", get(phone_script))
        .route("/sofa-phone-sender.js", get(async || script(pages::PHONE_SENDER)))
        .route("/sofa-phone-worklet.js", get(async || script(pages::PHONE_WORKLET)))
        .route("/api/phone-mic", post(crate::phone_port::wish))
        .route("/favicon.svg", get(async || icon("image/svg+xml", pages::ICON.as_bytes())))
        .route("/apple-touch-icon.png", get(async || icon("image/png", pages::TOUCH_ICON)))
        .route("/fonts/{name}", get(font))
        .route("/api/texts", get(texts))
        .route("/api/verify-pin", get(async |_: Guest| StatusCode::OK))
        .route("/api/library", get(library))
        .route("/api/numbers", get(numbers))
        .route("/api/words", get(words))
        .route("/api/chorus", get(chorus))
        .route("/api/cover", get(cover))
        .route("/api/cover-color", get(cover_color))
        .route("/api/state", get(guest_state))
        .route("/api/opened", post(opened))
        .route("/api/request", post(request))
        .route("/api/cancel", post(cancel))
        .route("/api/preview", get(preview))
        .route("/api/audio", get(audio))
        .route("/api/rate", post(rate))
        .route("/api/rating", get(rating))
        .route("/api/background", post(background))
        .route("/api/make", post(make))
        .route("/api/room", post(room))
        .route("/api/mic-check", post(mic_check))
        .route("/api/singers", post(singers))
        .route("/api/queue", post(queue))
        .route("/api/mics", post(mics))
        .route("/api/controls", get(controls))
        .route("/api/tonight", get(tonight))
        .route("/api/evening", post(evening))
        .route("/api/control", post(control))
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
    player: Option<String>,
    /// A cover's tag, as the catalog has it.
    v: Option<String>,
    /// A cover's width.
    w: Option<String>,
}

fn accepted_languages(headers: &HeaderMap) -> Option<&str> {
    headers.get(header::ACCEPT_LANGUAGE).and_then(|languages| languages.to_str().ok())
}

/// The phone keeps the page and asks each time whether it is still the same.
async fn page<B: SongbookBackend>(
    State(door): State<Door<B>>,
    ConnectInfo(Phone(phone)): ConnectInfo<Phone>,
    headers: HeaderMap,
) -> Response {
    let songbook = &door.songbook;
    let accepted = accepted_languages(&headers);
    let (page, loose) = match songbook.pages.get(&songbook.texts, accepted, songbook.app.library_version()) {
        Ok(found) => found,
        Err(e) => return failed(e).into_response(),
    };
    if let Some(loose) = loose {
        let songbook = songbook.clone();
        tokio::task::spawn_blocking(move || songbook.pages.pack(&loose));
    }

    let had = headers.get(header::IF_NONE_MATCH).is_some_and(|had| had.as_bytes() == page.tag.as_bytes());
    let phone = phone.ip();
    let (opening, before_silent) = door.openings.opened(phone);
    log::info!(
        "{phone} opens the songbook{}{}",
        if had { " again" } else { "" },
        if before_silent { "; the page it opened before never told that it had the songs" } else { "" }
    );
    tokio::spawn(async move {
        if door.stopping.run_until_cancelled(tokio::time::sleep(SILENT_AFTER)).await.is_some()
            && door.openings.still_silent(phone, opening)
        {
            let sec = SILENT_AFTER.as_secs();
            log::warn!("{phone} opened the songbook {sec} s ago and never told that it had the songs: not loaded, or closed");
        }
    });
    let kept = [(header::ETAG, page.tag.as_str()), (header::CACHE_CONTROL, "no-cache"), (header::VARY, "Accept-Language")];
    if had {
        return (StatusCode::NOT_MODIFIED, kept).into_response();
    }
    let packed = [(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CONTENT_ENCODING, "gzip")];
    (kept, packed, page.gzipped).into_response()
}

/// The phone asks for it once there are more than four microphones. Open like the page: a script's address cannot carry the PIN.
async fn eight<B: SongbookBackend>(State(door): State<Door<B>>, headers: HeaderMap) -> Response {
    let script = match door.songbook.pages.eight(&door.songbook.texts) {
        Ok(script) => script,
        Err(e) => return failed(e).into_response(),
    };
    let kept = [(header::ETAG, script.tag.as_str()), (header::CACHE_CONTROL, "no-cache")];
    if headers.get(header::IF_NONE_MATCH).is_some_and(|had| had.as_bytes() == script.tag.as_bytes()) {
        return (StatusCode::NOT_MODIFIED, kept).into_response();
    }
    let packed = [(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CONTENT_ENCODING, "gzip")];
    (kept, packed, script.gzipped).into_response()
}

/// Asked for when somebody wants their phone as a microphone.
async fn phone_script<B: SongbookBackend>(State(door): State<Door<B>>, headers: HeaderMap) -> Response {
    let script = match door.songbook.pages.phone(&door.songbook.texts) {
        Ok(script) => script,
        Err(e) => return failed(e).into_response(),
    };
    let kept = [(header::ETAG, script.tag.as_str()), (header::CACHE_CONTROL, "no-cache")];
    if headers.get(header::IF_NONE_MATCH).is_some_and(|had| had.as_bytes() == script.tag.as_bytes()) {
        return (StatusCode::NOT_MODIFIED, kept).into_response();
    }
    let packed = [(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CONTENT_ENCODING, "gzip")];
    (kept, packed, script.gzipped).into_response()
}

/// The two that run as threads of their own, as they are.
fn script(script: &'static str) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")], script)
}

/// Files of their own and not in the page: a phone asks for them when it has everything else, and then keeps them.
fn icon(kind: &'static str, picture: &'static [u8]) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, "max-age=604800")], picture)
}

/// Without the PIN, as the page that asks for it is written in them.
async fn font(Path(name): Path<String>) -> Result<impl IntoResponse, StatusCode> {
    let (_, font) = pages::FONTS.into_iter().find(|(known, _)| *known == name).ok_or(StatusCode::NOT_FOUND)?;
    let headers = [(header::CONTENT_TYPE, "font/woff2"), (header::CACHE_CONTROL, "public, max-age=31536000, immutable")];
    Ok((headers, font))
}

/// How the opening went, as the phone saw it: only for the log.
async fn opened<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    ConnectInfo(Phone(phone)): ConnectInfo<Phone>,
    Sent(told): Sent<Told>,
) -> StatusCode {
    door.openings.told(phone.ip());
    log::info!("{} {}", phone.ip(), told.line());
    StatusCode::OK
}

/// Why a phone does not get what it asks for.
pub(crate) enum Refused {
    /// The PIN is missing or wrong.
    Pin,
    /// Too many wrong ones came from its address.
    Wait(Duration),
}

impl Refused {
    pub fn why(&self) -> &'static str {
        match self {
            Self::Pin => "pin",
            Self::Wait(_) => "wait",
        }
    }
}

impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        match self {
            Self::Pin => StatusCode::UNAUTHORIZED.into_response(),
            Self::Wait(wait) => {
                let sec = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
                (StatusCode::TOO_MANY_REQUESTS, [(header::RETRY_AFTER, sec)]).into_response()
            }
        }
    }
}

/// Proof that the phone sent the party PIN, or that none is needed. The PIN is the host's too.
pub(crate) struct Guest;

impl<B: SongbookBackend> FromRequestParts<Door<B>> for Guest {
    type Rejection = Refused;

    async fn from_request_parts(parts: &mut Parts, door: &Door<B>) -> Result<Self, Refused> {
        check_pin(parts, door).map(|()| Self)
    }
}

fn check_pin<B>(parts: &Parts, door: &Door<B>) -> Result<(), Refused> {
    let params = Query::<Params>::try_from_uri(&parts.uri).map(|query| query.0).unwrap_or_default();
    let sent = params.pin.or_else(|| Some(parts.headers.get("X-Pin")?.to_str().ok()?.to_owned()));
    let address = parts.extensions.get::<ConnectInfo<Phone>>();
    let address = address.map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), |ConnectInfo(Phone(address))| address.ip());
    match door.songbook.check_pin(address, sent.as_deref()) {
        None | Some(PinCheck::Right) => Ok(()),
        Some(PinCheck::Wrong) => Err(Refused::Pin),
        Some(PinCheck::Wait(wait)) => Err(Refused::Wait(wait)),
    }
}

/// A JSON body. Other sites cannot send one from a guest's browser.
pub(crate) struct Sent<T>(T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Sent<T> {
    type Rejection = StatusCode;

    async fn from_request(request: Request, state: &S) -> Result<Self, StatusCode> {
        let body = Json::from_request(request, state).await;
        body.map(|Json(body)| Self(body)).map_err(|_| StatusCode::BAD_REQUEST)
    }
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

/// How often songs were sung and how they were rated. A phone asks again when `numbersVersion` of its state is another one.
async fn numbers<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest) -> Response {
    let app = &door.songbook.app;
    // Read first: a change in between is then seen by the next check.
    let version = app.numbers_version();
    let headers = [(header::CONTENT_TYPE, "application/json"), (header::CONTENT_ENCODING, "gzip"), NEVER_KEPT];
    let answer = gzipped(&serde_json::json!({ "v": version, "songs": app.numbers() }), flate2::Compression::default());
    answer.map(|answer| (headers, answer)).map_err(failed).into_response()
}

/// 404: the song has no chart that can be read. 503: not now.
async fn words<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
) -> Result<impl IntoResponse, StatusCode> {
    let song_id = params.id.filter(|id| !id.is_empty()).ok_or(StatusCode::BAD_REQUEST)?;
    match door.songbook.app.words(&song_id).await {
        SongWords::Lines(lines) => Ok(([NEVER_KEPT], Json(serde_json::json!({ "lines": lines })))),
        SongWords::None => Err(StatusCode::NOT_FOUND),
        SongWords::Later => Err(StatusCode::SERVICE_UNAVAILABLE),
    }
}

/// `{ "sec": null }`: nothing says where it is.
async fn chorus<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
) -> Result<impl IntoResponse, StatusCode> {
    let song_id = params.id.filter(|id| !id.is_empty()).ok_or(StatusCode::BAD_REQUEST)?;
    let sec = door.songbook.app.chorus_sec(&song_id).await;
    Ok(([NEVER_KEPT], Json(serde_json::json!({ "sec": sec }))))
}

/// 404: the song has none, or none that can be read. 503: not now.
async fn cover<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
    request: HeaderMap,
) -> Result<Response, StatusCode> {
    let song_id = params.id.filter(|id| !id.is_empty()).ok_or(StatusCode::BAD_REQUEST)?;
    let width = params.w.as_deref().and_then(CoverWidth::of).ok_or(StatusCode::BAD_REQUEST)?;
    let (tag, file) = ready(&door, door.songbook.app.cover(&song_id, width)).await?;
    let picture = send_file(&request, &file, "image/jpeg", None).await.map_err(failed)?;
    Ok(kept(picture, cover_kept(params.v, &tag)))
}

async fn cover_color<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
) -> Result<Response, StatusCode> {
    let song_id = params.id.filter(|id| !id.is_empty()).ok_or(StatusCode::BAD_REQUEST)?;
    let (tag, color) = ready(&door, door.songbook.app.cover_color(&song_id)).await?;
    Ok(kept(Json(serde_json::json!({ "color": color })).into_response(), cover_kept(params.v, &tag)))
}

async fn ready<B, T>(door: &Door<B>, cover: impl Future<Output = Cover<T>>) -> Result<(String, T), StatusCode> {
    let cover = tokio::select! {
        cover = cover => cover,
        () = door.stopping.cancelled() => Cover::Later,
    };
    match cover {
        Cover::Ready { tag, cover } => Ok((tag, cover)),
        Cover::None => Err(StatusCode::NOT_FOUND),
        Cover::Later => Err(StatusCode::SERVICE_UNAVAILABLE),
    }
}

/// For good under its own tag: another picture has another address. Under an old one the phone must ask again.
fn cover_kept(asked: Option<String>, tag: &str) -> &'static str {
    if asked.as_deref() == Some(tag) { "private, max-age=31536000, immutable" } else { "no-store" }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GuestAnswer<'a> {
    #[serde(flatten)]
    state: GuestState,
    library_version: u64,
    numbers_version: u64,
    requests_open: bool,
    /// New after each start of the app: a phone that sees another one tells its guest that earlier requests are still
    /// with the host but no longer shown.
    session: &'a str,
    /// Tonight's singers, in the order they came.
    singers: Vec<PhoneSinger>,
    /// Who is chosen for a song this phone opens.
    solo_defaults: Vec<PhoneNamed>,
    duet_defaults: Vec<PhoneNamed>,
    difficulty: uk_core::game::Difficulty,
    /// The name this phone joined with.
    me: Option<String>,
    /// The microphones.
    /// Phones can be microphones.
    phone_mics: bool,
    mics: Vec<PhoneMic>,
    /// The next song's plan while the TV listens.
    next: Option<PhonePlan>,
    /// While a song runs: the plan of the first song in the queue, as the microphones will be then.
    after_this: Option<PhonePlan>,
    start: Option<PhoneStart>,
    /// The TV swapped this phone's singer to another microphone: "Is this yours?".
    ask_mine: Option<AskMine>,
}

async fn guest_state<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
    request: HeaderMap,
) -> Response {
    let songbook = &door.songbook;
    // Read first: a change in between is then seen by the next check.
    let library_version = songbook.app.library_version();
    let client = params.client.filter(|client| is_client(client));
    let evening = songbook.app.evening().await;
    let me = client.as_deref().and_then(|client| evening.of_phone_own(client)).map(|own| own.name.clone());
    let mics = songbook.app.microphones().await;
    let everybody =
        |is_duet| crate::everybody(me.as_deref(), is_duet, &evening, &mics).iter().map(PhoneNamed::from).collect::<Vec<_>>();
    let answer = GuestAnswer {
        state: songbook.app.guest_state(client.as_deref()).await,
        library_version,
        numbers_version: songbook.app.numbers_version(),
        requests_open: songbook.requests_open(),
        session: &songbook.session,
        difficulty: songbook.app.difficulty(),
        singers: PhoneSinger::all(&evening),
        solo_defaults: everybody(false),
        duet_defaults: everybody(true),
        ask_mine: me.as_deref().and_then(|me| mics.ask_mine(me)),
        me,
        phone_mics: songbook.app.phone_mics().is_some(),
        mics: mics.phone_mics(client.as_deref()),
        next: mics.phone_plan(),
        after_this: mics.phone_plan_after(),
        start: songbook.app.start().await,
    };
    packed(&request, &answer)
}

/// JSON, gzipped for whoever takes that: phones ask for these every few seconds, over one Wi-Fi.
fn packed(request: &HeaderMap, answer: &impl Serialize) -> Response {
    let takes_gzip = request.get_all(header::ACCEPT_ENCODING).iter().filter_map(|value| value.to_str().ok()).any(|value| {
        value.split(',').any(|one| {
            let (name, weight) = one.split_once(';').unwrap_or((one, ""));
            let is_refused = weight.trim().strip_prefix("q=").and_then(|q| q.parse().ok()) == Some(0.0);
            name.trim().eq_ignore_ascii_case("gzip") && !is_refused
        })
    });
    if !takes_gzip {
        return Json(answer).into_response();
    }
    let headers = [(header::CONTENT_TYPE, "application/json"), (header::CONTENT_ENCODING, "gzip")];
    gzipped(answer, flate2::Compression::default()).map(|answer| (headers, answer)).map_err(failed).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Singers {
    difficulty: Option<uk_core::game::Difficulty>,
    action: String,
    #[serde(default)]
    client: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    new: String,
    /// "claim": also from the phone that has the name.
    #[serde(default)]
    from_phone: bool,
}

/// Tonight's singers. 409 with a code the page words: "empty", "taken", "mic_name", "unknown", "has_phone", "later".
async fn singers<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(sent): Sent<Singers>) -> Response {
    // Far more than a name keeps; only against nonsense.
    const LONGEST: usize = 200;
    let Singers { action, client, name, new, difficulty, from_phone } = sent;
    if name.len() > LONGEST || new.len() > LONGEST {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let change = match action.as_str() {
        "join" if is_client(&client) => SingerChange::Join { client_id: client, name },
        "claim" if is_client(&client) && !name.is_empty() => SingerChange::Claim { client_id: client, name, from_phone },
        "add" => SingerChange::Add { name },
        "rename" if !name.is_empty() => SingerChange::Rename { old: name, new },
        "difficulty" if !name.is_empty() => SingerChange::Difficulty { name, difficulty },
        "remove" if !name.is_empty() => SingerChange::Remove { name },
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    match door.songbook.app.change_singers(change).await {
        Ok(name) => Json(serde_json::json!({ "name": name })).into_response(),
        Err(refused @ SingerRefused::Later) => {
            (StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({ "message": refused.to_string() }))).into_response()
        }
        Err(refused) => (StatusCode::CONFLICT, Json(serde_json::json!({ "message": refused.to_string() }))).into_response(),
    }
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

/// 404: the song has none. 503: not now.
async fn preview<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
    request: HeaderMap,
) -> Result<Response, StatusCode> {
    let song_id = params.id.filter(|id| !id.is_empty()).ok_or(StatusCode::NOT_FOUND)?;
    let preview = tokio::select! {
        preview = door.songbook.app.preview(&song_id) => preview,
        () = door.stopping.cancelled() => Preview::Later,
    };
    match preview {
        Preview::Ready(clip) => {
            let clip = send_file(&request, &clip, "audio/mpeg", None).await.map_err(failed)?;
            Ok(kept(clip, "private, max-age=3600"))
        }
        Preview::None => Err(StatusCode::NOT_FOUND),
        Preview::Later => Err(StatusCode::SERVICE_UNAVAILABLE),
    }
}

/// A whole song as an ordinary file: a length, byte ranges, HEAD. "player" is the page's own id, so that a jump stops the
/// encoder before it.
async fn audio<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    method: Method,
    Query(params): Query<Params>,
    request: HeaderMap,
) -> Result<Response, StatusCode> {
    let song_id = params.id.filter(|id| !id.is_empty()).ok_or(StatusCode::NOT_FOUND)?;
    let audio = tokio::select! {
        audio = door.songbook.app.phone_audio(&song_id) => audio,
        () = door.stopping.cancelled() => PhoneAudio::Later,
    };
    let track = match audio {
        PhoneAudio::Track(track) => track,
        PhoneAudio::None => return Err(StatusCode::NOT_FOUND),
        PhoneAudio::Later => return Err(StatusCode::SERVICE_UNAVAILABLE),
    };
    let sent = match (track.direct_type, &track.inputs[..]) {
        (Some(kind), [ClipInput::File(file)]) => send_file(&request, file, kind, Some(&track.tag)).await,
        _ => {
            let player = params.player.filter(|player| is_client(player));
            door.songbook.songs.send(&method, &request, track, player, &door.stopping).await
        }
    };
    Ok(kept(sent.map_err(failed)?, "private, no-store"))
}

fn kept(mut answer: Response, how: &'static str) -> Response {
    answer.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(how));
    answer
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rating {
    song_id: String,
    client: String,
    liked: Option<i32>,
    accuracy: Option<i32>,
}

/// Whether or not the host takes requests.
async fn rate<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(sent): Sent<Rating>) -> Response {
    if sent.song_id.is_empty() || !is_client(&sent.client) || !SongRating::is_valid(sent.liked, sent.accuracy) {
        StatusCode::BAD_REQUEST.into_response()
    } else if door.songbook.app.rate(&sent.song_id, &sent.client, sent.liked, sent.accuracy).await {
        StatusCode::OK.into_response()
    } else {
        (StatusCode::CONFLICT, Json(serde_json::json!({ "message": "closed" }))).into_response()
    }
}

async fn rating<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Query(params): Query<Params>,
) -> Result<impl IntoResponse, StatusCode> {
    let song_id = params.id.filter(|id| !id.is_empty()).ok_or(StatusCode::BAD_REQUEST)?;
    Ok(Json(door.songbook.app.rating(&song_id).await))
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QueueChange {
    action: String,
    #[serde(default)]
    song_id: String,
    #[serde(default)]
    singers: Vec<PhoneNamed>,
    #[serde(default)]
    next: bool,
    #[serde(default)]
    client: String,
}

/// The queue: a song joins it, or a queued one (`songId` is its id in the queue) gets other singers or leaves. 404: the song is gone; 409 with a code the page words: "unknown_singer|Ania", "unknown_mic|3", "singers".
async fn queue<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(sent): Sent<QueueChange>) -> Response {
    let QueueChange { action, song_id, singers, next, client } = sent;
    let singers: Option<Vec<NextSinger>> = singers.into_iter().map(PhoneNamed::singer).collect();
    let Some(singers) = singers.filter(|_| !song_id.is_empty() && is_client(&client)) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let app = &door.songbook.app;
    let done = match action.as_str() {
        "add" => {
            let added = app.add_to_queue(QueueAdd { song_id, singers, next, client_id: client }).await;
            added.map(|id| Json(serde_json::json!({ "id": id })).into_response())
        }
        "singers" => app.name_queued(&song_id, singers).await.map(|()| StatusCode::OK.into_response()),
        // Undo: the entry may be gone, or be sung by now
        "remove" => Ok(Json(serde_json::json!({ "removed": app.remove_from_queue(&song_id).await })).into_response()),
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    match done {
        Ok(answer) => answer,
        Err(QueueRefused::UnknownSong) => StatusCode::NOT_FOUND.into_response(),
        Err(refused @ QueueRefused::Later) => {
            (StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({ "message": refused.to_string() }))).into_response()
        }
        Err(refused) => (StatusCode::CONFLICT, Json(serde_json::json!({ "message": refused.to_string() }))).into_response(),
    }
}

#[derive(Deserialize)]
struct MicChange {
    action: String,
    #[serde(default)]
    mic: i32,
    #[serde(default)]
    name: String,
    to: Option<PhoneNamed>,
}

/// Take, Pass, Give to somebody else, naming a voice, "Is this yours?". 409 with a code the page words: "unknown_mic|3", "unknown_singer|Ania",
/// "taken", "mic_name", "empty", "named", "no_swap".
async fn mics<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(sent): Sent<MicChange>) -> Response {
    let MicChange { action, mic, name, to } = sent;
    let named = (!name.is_empty() && name.len() <= 200).then(|| Who::Name(name.clone()));
    let command = match (action.as_str(), named) {
        ("take", Some(who)) => MicCommand::Take { mic, who },
        ("pass", _) => match to.and_then(PhoneNamed::singer) {
            Some(NextSinger { who, voice: None }) => MicCommand::Pass { mic, to: who },
            _ => return StatusCode::BAD_REQUEST.into_response(),
        },
        ("give", Some(_)) => MicCommand::Give { mic, name },
        ("name", Some(_)) => MicCommand::Name { mic, name },
        ("mine", Some(who)) => MicCommand::Mine { who },
        ("not_mine", Some(who)) => MicCommand::NotMine { who },
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    match door.songbook.app.mic_command(command).await {
        Ok(()) => StatusCode::OK.into_response(),
        Err(refused @ MicRefused::Later) => {
            (StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({ "message": refused.to_string() }))).into_response()
        }
        Err(refused) => (StatusCode::CONFLICT, Json(serde_json::json!({ "message": refused.to_string() }))).into_response(),
    }
}

const NEVER_KEPT: (header::HeaderName, &str) = (header::CACHE_CONTROL, "no-store");

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ControlsAnswer {
    tv_controls_visible: Option<bool>,
    #[serde(flatten)]
    state: PhoneControls,
    library_version: u64,
    switches: GameSwitches,
    /// By the queued song's id; a song nobody named is missing.
    singers: HashMap<String, Vec<PhoneNamed>>,
    start: Option<PhoneStart>,
}

async fn controls<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, request: HeaderMap) -> impl IntoResponse {
    let app = &door.songbook.app;
    let library_version = app.library_version();
    let state = app.controls().await;
    let singers = app.queue_singers().await.into_iter().map(|(id, singers)| (id, singers.iter().map(PhoneNamed::from).collect()));
    let answer = ControlsAnswer {
        tv_controls_visible: app.tv_controls_visible(),
        state,
        library_version,
        switches: app.game_switches().await,
        singers: singers.collect(),
        start: app.start().await,
    };
    ([NEVER_KEPT], packed(&request, &answer))
}

async fn mic_check<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    Sent(request): Sent<crate::room::MicCheck>,
) -> Response {
    match door.songbook.app.mic_check(request).await {
        Ok(answer) => Json(answer).into_response(),
        Err(code) => (StatusCode::CONFLICT, Json(serde_json::json!({"code":code}))).into_response(),
    }
}

async fn room<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(request): Sent<crate::room::Request>) -> Response {
    match door.songbook.app.room(request).await {
        Ok(answer) => Json(answer).into_response(),
        Err(code) => (StatusCode::CONFLICT, Json(serde_json::json!({"code":code}))).into_response(),
    }
}

async fn make<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(request): Sent<crate::making::Make>) -> Response {
    use crate::making::Make;
    let valid = |s: &str, max| !s.trim().is_empty() && s.len() <= max;
    let are_singers = |singers: &[PhoneNamed]| singers.iter().all(|one| one.clone().singer().is_some());
    if !match &request {
        Make::Search { query } => valid(query, 2048),
        Make::Start { source, client, words, singers } => {
            valid(source, 512) && is_client(client) && words.as_ref().is_none_or(|s| valid(s, 100_000)) && are_singers(singers)
        }
        Make::Singers { id, singers } => valid(id, 512) && are_singers(singers),
        Make::Status { id } | Make::Stop { id } => valid(id, 512),
        Make::Retry { id, words } => valid(id, 512) && words.as_ref().is_none_or(|s| valid(s, 100_000)),
    } {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match door.songbook.app.make(request).await {
        Ok(answer) => Json(answer).into_response(),
        Err(refused) => (StatusCode::CONFLICT, Json(refused.body())).into_response(),
    }
}

async fn tonight<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, request: HeaderMap) -> impl IntoResponse {
    ([NEVER_KEPT], packed(&request, &TonightScores::of(door.songbook.app.tonight().await)))
}

#[derive(Deserialize)]
struct Evening {
    action: String,
}

/// 409 with a code the page words: "in_song", "failed".
async fn evening<B: SongbookBackend>(State(door): State<Door<B>>, _: Guest, Sent(sent): Sent<Evening>) -> Response {
    if sent.action != "end" {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match door.songbook.app.end_evening().await {
        Ok(summary) => Json(summary).into_response(),
        Err(refused) => {
            let code = match refused {
                EveningNotEnded::InSong => "in_song",
                EveningNotEnded::Failed => "failed",
            };
            (StatusCode::CONFLICT, Json(serde_json::json!({ "code": code }))).into_response()
        }
    }
}

async fn control<B: SongbookBackend>(
    State(door): State<Door<B>>,
    _: Guest,
    headers: HeaderMap,
    Sent(sent): Sent<ControlAction>,
) -> Response {
    let app = &door.songbook.app;
    let (starts, done) = match GameCommand::try_from(sent) {
        Ok(command) => {
            let starts = matches!(command, GameCommand::Play | GameCommand::SingNow { .. });
            (starts, app.game_command(command).await)
        }
        Err(refused) => (false, Err(refused)),
    };
    match done {
        // What it needs to take the start back
        Ok(()) if starts => Json(serde_json::json!({"ok": true, "message": null, "start": app.start().await})).into_response(),
        Ok(()) => Json(serde_json::json!({"ok": true, "message": null})).into_response(),
        Err(PhoneRefused { code, message, reasons }) => {
            let accepted = accepted_languages(&headers).filter(|_| !reasons.is_empty());
            let message = accepted.map_or(message, |accepted| door.songbook.texts.say(accepted, &reasons));
            (StatusCode::CONFLICT, Json(serde_json::json!({ "ok": false, "code": code, "message": message }))).into_response()
        }
    }
}

/// A phone's random id: only a key, never shown.
pub(crate) fn is_client(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn failed(error: impl std::fmt::Display) -> StatusCode {
    log::warn!("The songbook could not answer: {error}");
    StatusCode::INTERNAL_SERVER_ERROR
}
