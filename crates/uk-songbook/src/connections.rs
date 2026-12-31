//! The phones' connections. A phone that slept or went out of reach may take a connection for alive that is
//! not, and ask on it into nowhere. So the server ends each one that has been quiet for a while: the phone hears of that and
//! opens a new one.

use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::extract::connect_info::Connected;
use axum::serve::{IncomingStream, Listener};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, Sleep, sleep};

/// Longer than an open page's pause between two questions (three seconds).
const QUIET: Duration = Duration::from_secs(15);

/// Where a phone's connection comes from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Phone(pub SocketAddr);

impl<L: Listener<Addr = SocketAddr>> Connected<IncomingStream<'_, Phones<L>>> for Phone
where
    L::Io: Unpin + Delayed,
{
    fn connect_info(stream: IncomingStream<'_, Phones<L>>) -> Self {
        Self(*stream.remote_addr())
    }
}

/// A connection that may hold back the end of an answer until the phone has confirmed what came before it.
pub(crate) trait Delayed {
    fn do_not_delay(&self) {}
}

impl Delayed for TcpStream {
    fn do_not_delay(&self) {
        if let Err(e) = self.set_nodelay(true) {
            log::debug!("A phone's connection stays with Nagle's delay: {e}");
        }
    }
}

/// The phones' port does it as it accepts.
impl Delayed for tokio_rustls::server::TlsStream<TcpStream> {}

/// The songbook's listener.
pub(crate) struct Phones<L = TcpListener> {
    listener: L,
    quiet: Duration,
}

impl<L> Phones<L> {
    pub fn new(listener: L) -> Self {
        Self { listener, quiet: QUIET }
    }
}

impl<L: Listener<Addr = SocketAddr>> Listener for Phones<L>
where
    L::Io: Unpin + Delayed,
{
    type Io = EndsQuiet<L::Io>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, SocketAddr) {
        let (stream, address) = self.listener.accept().await;
        stream.do_not_delay();
        (EndsQuiet::new(stream, self.quiet), address)
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }
}

/// A connection that reads as ended once nothing was asked for `quiet` after the last answer, or after it was opened. A
/// question still waiting for its answer, and an answer the phone takes slowly, are never cut off.
pub(crate) struct EndsQuiet<S> {
    stream: S,
    quiet: Duration,
    /// Runs only between an answer and the next question.
    timer: Pin<Box<Sleep>>,
    /// Something was asked and nothing answered yet, or an answer is on its way out.
    busy: bool,
}

impl<S> EndsQuiet<S> {
    pub fn new(stream: S, quiet: Duration) -> Self {
        Self { stream, quiet, timer: Box::pin(sleep(quiet)), busy: false }
    }

    fn wrote(&mut self, written: &Poll<io::Result<usize>>, cx: &mut Context<'_>) {
        self.busy = written.is_pending();
        if !self.busy {
            self.timer.as_mut().reset(Instant::now() + self.quiet);
            // The server may already be waiting for the next question and not look again by itself: the timer wakes it.
            let _ = self.timer.as_mut().poll(cx);
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for EndsQuiet<S> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let had = buf.filled().len();
        if let Poll::Ready(read) = Pin::new(&mut this.stream).poll_read(cx, buf) {
            this.busy |= buf.filled().len() > had;
            return Poll::Ready(read);
        }
        if this.busy {
            return Poll::Pending;
        }
        ready!(this.timer.as_mut().poll(cx));
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for EndsQuiet<S> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let written = Pin::new(&mut this.stream).poll_write(cx, buf);
        this.wrote(&written, cx);
        written
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let written = Pin::new(&mut this.stream).poll_write_vectored(cx, bufs);
        this.wrote(&written, cx);
        written
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
    use tokio::time::timeout;

    use super::*;

    const SEC: Duration = Duration::from_secs(1);

    async fn read(server: &mut (impl AsyncRead + Unpin)) -> usize {
        server.read(&mut [0; 64]).await.unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn a_connection_nobody_asks_on_ends_and_each_answer_gives_it_time_again() {
        let (mut phone, server) = duplex(64);
        let mut server = EndsQuiet::new(server, 15 * SEC);
        for _ in 0..3 {
            assert!(timeout(14 * SEC, read(&mut server)).await.is_err(), "not yet");
            phone.write_all(b"question").await.unwrap();
            assert_eq!(8, read(&mut server).await);
            server.write_all(b"answer").await.unwrap();
            phone.read_exact(&mut [0; 6]).await.unwrap();
        }
        let since = Instant::now();
        assert_eq!(0, read(&mut server).await);
        assert_eq!(15, since.elapsed().as_secs());
    }

    #[tokio::test]
    async fn the_server_ends_a_connection_after_its_answer_was_followed_by_nothing() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let routes = axum::Router::new().route("/", axum::routing::get(async || "here"));
        let phones = Phones { listener, quiet: Duration::from_millis(300) };
        let server = tokio::spawn(axum::serve(phones, routes).into_future());

        let mut phone = TcpStream::connect(address).await.unwrap();
        let since = std::time::Instant::now();
        for _ in 0..3 {
            phone.write_all(b"GET / HTTP/1.1\r\nHost: tv\r\n\r\n").await.unwrap();
            assert!(phone.read(&mut [0; 1024]).await.unwrap() > 0);
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        let ended = timeout(10 * SEC, phone.read(&mut [0; 1024])).await.expect("the connection stays open");
        assert_eq!(0, ended.unwrap());
        assert!(since.elapsed() >= Duration::from_millis(600), "each question keeps it open");
        server.abort();
    }

    /// It gets its answer, or the phone hears that the connection has ended and asks on another.
    #[tokio::test]
    async fn a_question_sent_just_when_its_connection_ends_is_never_left_hanging() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let routes = axum::Router::new().route("/", axum::routing::get(async || "here"));
        let phones = Phones { listener, quiet: Duration::from_millis(300) };
        let server = tokio::spawn(axum::serve(phones, routes).into_future());

        let ask = |after: Duration| async move {
            let mut phone = TcpStream::connect(address).await.unwrap();
            phone.write_all(b"GET / HTTP/1.1\r\nHost: tv\r\n\r\n").await.unwrap();
            assert!(phone.read(&mut [0; 1024]).await.unwrap() > 0);
            tokio::time::sleep(after).await;
            let _ = phone.write_all(b"GET / HTTP/1.1\r\nHost: tv\r\n\r\n").await;
            let heard = timeout(5 * SEC, phone.read(&mut [0; 1024])).await.expect("neither answered nor ended");
            matches!(heard, Ok(1..))
        };
        // A burst of 200 exceeds the macOS listen backlog before the first request.
        let mut answered = 0;
        for batch in 0..4 {
            let asked: Vec<_> = (0..50)
                .map(|i| tokio::spawn(ask(Duration::from_micros(290_000 + 100 * (4 * i + batch)))))
                .collect();
            for one in asked {
                answered += usize::from(one.await.unwrap());
            }
        }
        println!("{answered} of 200 answered, the others ended");
        server.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn a_question_that_waits_and_an_answer_taken_slowly_are_not_cut_off() {
        let (mut phone, server) = duplex(4);
        let mut server = EndsQuiet::new(server, 15 * SEC);
        phone.write_all(b"ask").await.unwrap();
        assert_eq!(3, read(&mut server).await);
        assert!(timeout(100 * SEC, read(&mut server)).await.is_err(), "the answer takes its time");

        assert!(timeout(SEC, server.write_all(b"a long answer")).await.is_err(), "the phone does not take it all");
        assert!(timeout(100 * SEC, read(&mut server)).await.is_err());
    }
}
