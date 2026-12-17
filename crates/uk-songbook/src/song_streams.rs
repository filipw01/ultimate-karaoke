use std::collections::{HashMap, VecDeque};
use std::io::{self, Read};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use axum::body::Body;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::io::{AsyncRead, AsyncReadExt, ReadBuf};
use tokio::sync::{Notify, Semaphore};
use tokio_util::io::ReaderStream;
use tokio_util::sync::{CancellationToken, DropGuard};
use uk_core::songbook::ByteRange;
use uk_core::songbook::phone_mp3::{self, FRAME_BYTES, FRAME_START, SILENT_FRAME};

use crate::PhoneTrack;
use crate::process::{hidden, start_idle};
use crate::ranges::Asked;

/// Songs encoded at once; others wait.
const AT_ONCE: usize = 8;
/// What a phone asks for when it only looks at the file (its first bytes, a tag at its end): that neither stops the song
/// nor is stopped.
const A_LOOK: u64 = 64 * 1024;
/// About 20 minutes of song. Longer ones are encoded as the phone takes them.
const AHEAD_BYTES: usize = 20_000_000;

/// Sends whole songs as ordinary files, encoded from the place a range asks for ([`phone_mp3`]). An encoder runs ahead into
/// memory and is done in a few seconds, so a phone that listens or pauses keeps nobody waiting. Each player has one: a
/// jump stops the one before it, however slowly the phone hangs up.
pub(crate) struct SongStreams(Arc<Inner>);

struct Inner {
    places: Semaphore,
    /// What each player hears now, with a number to know it again.
    players: Mutex<Players>,
}

#[derive(Default)]
struct Players {
    now: HashMap<String, (u64, CancellationToken)>,
    count: u64,
}

impl Default for SongStreams {
    fn default() -> Self {
        Self(Arc::new(Inner { places: Semaphore::new(AT_ONCE), players: Mutex::default() }))
    }
}

impl SongStreams {
    /// - `track`: one to be encoded.
    /// - `player`: the page's random id. `None`: it cannot be told apart, so a jump stops nothing.
    /// - `stopping`: the songbook stops.
    pub async fn send(
        &self,
        method: &Method,
        request: &HeaderMap,
        track: PhoneTrack,
        player: Option<String>,
        stopping: &CancellationToken,
    ) -> io::Result<Response> {
        let length = phone_mp3::length(track.duration_sec);
        let asked = match Asked::new(request, length, "audio/mpeg", Some(&track.tag)) {
            Ok(asked) => asked,
            Err(none) => return Ok(*none),
        };
        let range = asked.range;
        if method == Method::HEAD {
            return Ok(asked.answer(Body::empty()));
        }
        // iOS asks for "bytes=0-1" first, to see whether the server knows ranges.
        if range.from == 0 && range.count() <= FRAME_START.len() as u64 {
            return Ok(asked.answer(Body::from(&FRAME_START[..range.count() as usize])));
        }

        let stop = stopping.child_token();
        let place = player.filter(|_| range.count() > A_LOOK).map(|player| self.0.take_over(player, stop.clone()));
        let ahead = Arc::new(Ahead::default());
        let mut sound = Sound { ahead: ahead.clone(), _hang_up: stop.clone().drop_guard() };
        let (is_online, on_no_sound) = (track.is_online(), track.on_no_sound.clone());
        let inner = self.0.clone();
        tokio::spawn(async move {
            let encoded = tokio::select! {
                encoded = encode(&inner.places, &track, range, &ahead) => encoded,
                () = stop.cancelled() => Err(io::ErrorKind::ConnectionAborted.into()),
            };
            ahead.end(encoded);
            // Sent, jumped elsewhere, or the songbook stops: a phone that does not read any more keeps no memory.
            stop.cancelled().await;
            ahead.give_up();
            if let Some((player, number)) = place {
                inner.leave(&player, number);
            }
        });

        // Nothing is answered before there is sound: a source that gives none is an error, not a silent song.
        if sound.starts().await? {
            return Ok(asked.answer(Body::from_stream(ReaderStream::with_capacity(sound, 16 * 1024))));
        }
        if let Some(tell) = on_no_sound {
            tell();
        }
        Ok(if is_online { StatusCode::SERVICE_UNAVAILABLE } else { StatusCode::NOT_FOUND }.into_response())
    }
}

impl Inner {
    /// Stops what this player heard before.
    fn take_over(&self, player: String, stop: CancellationToken) -> (String, u64) {
        let mut players = lock(&self.players);
        players.count += 1;
        let number = players.count;
        let before = players.now.insert(player.clone(), (number, stop));
        drop(players);
        if let Some((_, before)) = before {
            before.cancel();
        }
        (player, number)
    }

    fn leave(&self, player: &str, number: u64) {
        let mut players = lock(&self.players);
        if players.now.get(player).is_some_and(|(now, _)| *now == number) {
            players.now.remove(player);
        }
    }
}

/// Exactly the range's bytes, or none: the encoder's from its frame on, then silence where the source ended early.
async fn encode(places: &Semaphore, track: &PhoneTrack, range: ByteRange, ahead: &Ahead) -> io::Result<()> {
    let (start_sec, mut skip) = phone_mp3::at(range.from);
    let mut left = range.count();
    let mut has_sound = false;
    let _place = places.acquire().await.map_err(io::Error::other)?;
    {
        let mut ffmpeg = start_idle(hidden(&track.ffmpeg).args(track.arguments(start_sec)))?;
        let mut mp3 = ffmpeg.stdout.take().ok_or_else(|| io::Error::other("ffmpeg has no output"))?;
        let mut buffer = vec![0; 16 * 1024];
        while left > 0 {
            let read = mp3.read(&mut buffer).await?;
            if read == 0 {
                break;
            }
            has_sound = true;
            let from = skip.min(read);
            skip -= from;
            let count = left.min((read - from) as u64);
            left -= count;
            ahead.add(&buffer[from..from + count as usize]).await;
        }
    }

    // Past a file's real end there is only silence; an address that gives nothing has failed.
    if has_sound || (start_sec > 0.0 && !track.is_online()) {
        let mut at = (range.end - left) % FRAME_BYTES;
        while left > 0 {
            let count = left.min(FRAME_BYTES - at);
            ahead.add(&SILENT_FRAME[at as usize..(at + count) as usize]).await;
            left -= count;
            at = 0;
        }
    }
    Ok(())
}

/// What is encoded and not sent yet.
#[derive(Default)]
struct Ahead {
    state: Mutex<AheadState>,
    /// There is room again.
    room: Notify,
}

#[derive(Default)]
struct AheadState {
    bytes: VecDeque<u8>,
    end: Option<io::Result<()>>,
    reader: Option<Waker>,
}

impl Ahead {
    async fn add(&self, bytes: &[u8]) {
        let is_full = {
            let mut state = lock(&self.state);
            state.bytes.extend(bytes);
            wake(state)
        };
        if is_full {
            self.room.notified().await;
        }
    }

    fn end(&self, end: io::Result<()>) {
        let mut state = lock(&self.state);
        state.end = Some(end);
        wake(state);
    }

    /// What is still to be sent does not come any more.
    fn give_up(&self) {
        let mut state = lock(&self.state);
        state.bytes = VecDeque::new();
        state.end = Some(Err(io::ErrorKind::ConnectionAborted.into()));
        wake(state);
    }
}

/// Tells who waits for bytes. Returns whether there are enough of them for now.
fn wake(mut state: MutexGuard<'_, AheadState>) -> bool {
    let (is_full, reader) = (state.bytes.len() >= AHEAD_BYTES, state.reader.take());
    drop(state);
    if let Some(reader) = reader {
        reader.wake();
    }
    is_full
}

/// The body of the answer. Dropped when the phone has it all or hangs up, which ends the encoder too.
struct Sound {
    ahead: Arc<Ahead>,
    _hang_up: DropGuard,
}

impl Sound {
    /// Waits for the first bytes. `false`: there are none.
    async fn starts(&mut self) -> io::Result<bool> {
        std::future::poll_fn(|context| {
            let mut state = lock(&self.ahead.state);
            if !state.bytes.is_empty() {
                return Poll::Ready(Ok(true));
            }
            match state.end.take_if(|end| end.is_err()) {
                Some(Err(e)) => Poll::Ready(Err(e)),
                _ if state.end.is_some() => Poll::Ready(Ok(false)),
                _ => {
                    state.reader = Some(context.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await
    }
}

impl AsyncRead for Sound {
    fn poll_read(self: Pin<&mut Self>, context: &mut Context<'_>, buffer: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let mut state = lock(&self.ahead.state);
        if state.bytes.is_empty() {
            return match &state.end {
                Some(Ok(())) => Poll::Ready(Ok(())),
                Some(Err(e)) => Poll::Ready(Err(e.kind().into())),
                None => {
                    state.reader = Some(context.waker().clone());
                    Poll::Pending
                }
            };
        }
        let read = state.bytes.read(buffer.initialize_unfilled())?;
        let has_room = state.bytes.len() <= AHEAD_BYTES / 2;
        drop(state);
        buffer.advance(read);
        if has_room {
            self.ahead.room.notify_one();
        }
        Poll::Ready(Ok(()))
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
