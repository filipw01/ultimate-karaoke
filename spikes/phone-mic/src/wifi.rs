//! Invented Wi-Fi. It stands between browser and server and passes bytes on late, in order, as a phone's TCP connection
//! does: a lost packet is not missing there, it holds up everything behind it until it was sent again.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::random::Random;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wifi {
    /// The way is there but costs nothing.
    None,
    /// One room, few devices: 2 ms and a bit, every 50th packet 20–80 ms, every 500th sent again (80–180 ms).
    Ordinary,
    /// Far from the router, neighbours, a download: 3 ms and 15 more on average, every 20th 30–150 ms, every 100th 200–400 ms.
    Bad,
}

impl Wifi {
    pub fn delay_ms(self, random: &mut Random) -> f64 {
        let luck = random.unit();
        match self {
            Self::None => 0.0,
            Self::Ordinary if luck < 0.002 => random.between(80.0, 180.0),
            Self::Ordinary if luck < 0.022 => random.between(20.0, 80.0),
            Self::Ordinary => 2.0 + random.exponential(4.0),
            Self::Bad if luck < 0.01 => random.between(200.0, 400.0),
            Self::Bad if luck < 0.06 => random.between(30.0, 150.0),
            Self::Bad => 3.0 + random.exponential(15.0),
        }
    }
}

/// When a packet that left at `sent_ms` arrives: not before the one ahead of it, and not during a pause (from, length).
pub fn arrives_ms(sent_ms: f64, delay_ms: f64, before_ms: f64, pauses: &[(f64, f64)]) -> f64 {
    let mut at = (sent_ms + delay_ms).max(before_ms);
    for (from, length) in pauses {
        if (*from..from + length).contains(&at) {
            at = from + length;
        }
    }
    at
}

/// Bytes that passed, TLS and HTTP included, IP and radio not: from the phones, to the phones.
pub static PASSED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// Every connection to the listener goes on to `to`. The pauses count from `began`.
pub async fn stand_between(listener: TcpListener, to: SocketAddr, wifi: Wifi, pauses: Vec<(f64, f64)>, began: Instant) {
    let mut seed = 1;
    while let Ok((phone, _)) = listener.accept().await {
        let Ok(server) = TcpStream::connect(to).await else { continue };
        let _ = (phone.set_nodelay(true), server.set_nodelay(true));
        let ((phone_in, phone_out), (server_in, server_out)) = (phone.into_split(), server.into_split());
        tokio::spawn(pass(phone_in, server_out, &PASSED[0], wifi, pauses.clone(), began, Random(seed)));
        tokio::spawn(pass(server_in, phone_out, &PASSED[1], wifi, pauses.clone(), began, Random(seed + 1)));
        seed += 2;
    }
}

async fn pass(
    mut from: impl AsyncReadExt + Unpin + Send + 'static,
    mut to: impl AsyncWriteExt + Unpin + Send + 'static,
    passed: &'static AtomicU64,
    wifi: Wifi,
    pauses: Vec<(f64, f64)>,
    began: Instant,
    mut random: Random,
) {
    let (late, mut due) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();
    tokio::spawn(async move {
        while let Some((at, bytes)) = due.recv().await {
            tokio::time::sleep_until(at).await;
            if to.write_all(&bytes).await.is_err() {
                return;
            }
        }
        let _ = to.shutdown().await;
    });
    let mut buffer = vec![0; 16 * 1024];
    let mut before_ms = 0.0;
    while let Ok(read) = from.read(&mut buffer).await {
        if read == 0 {
            break;
        }
        passed.fetch_add(read as u64, Relaxed);
        let now_ms = began.elapsed().as_secs_f64() * 1e3;
        before_ms = arrives_ms(now_ms, wifi.delay_ms(&mut random), before_ms, &pauses);
        if late.send((began + Duration::from_secs_f64(before_ms / 1e3), buffer[..read].to_vec())).is_err() {
            break;
        }
    }
}
