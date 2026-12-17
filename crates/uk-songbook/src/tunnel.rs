use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use std::{fmt, io};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Child;
use tokio::sync::mpsc;
use uk_core::localization::text;

use crate::process::hidden;

const TIME_FOR_A_LINK: Duration = Duration::from_secs(40);

/// The songbook's public link: a Cloudflare Quick Tunnel, free and without an account. `cloudflared` announces a fresh
/// `https://….trycloudflare.com` address and passes on to this computer what comes there, so guests on mobile data reach
/// the songbook too. It ends when this is dropped.
#[derive(Debug)]
pub struct Tunnel {
    url: String,
    cloudflared: Child,
}

impl Tunnel {
    /// Starts `cloudflared` for a server on this computer's `port` and waits for the address.
    pub async fn open(cloudflared: &Path, port: u16) -> Result<Self, TunnelError> {
        let mut command = hidden(cloudflared);
        command.args(["tunnel", "--no-autoupdate", "--url", &format!("http://127.0.0.1:{port}")]);
        let mut cloudflared = command.stderr(Stdio::piped()).spawn().map_err(TunnelError::NotStarted)?;

        let (found, mut urls) = mpsc::channel(1);
        tokio::spawn(read_log(cloudflared.stdout.take(), found.clone()));
        tokio::spawn(read_log(cloudflared.stderr.take(), found));
        match tokio::time::timeout(TIME_FOR_A_LINK, urls.recv()).await {
            Ok(Some(url)) => {
                log::info!("Public link: {url}");
                Ok(Self { url, cloudflared })
            }
            // It closed its output, so it has ended.
            Ok(None) => Err(TunnelError::Stopped),
            Err(_) => Err(TunnelError::NoLinkInTime),
        }
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Waits until `cloudflared` ends by itself (a crash, or the network is gone for good).
    pub async fn ended(&mut self) {
        match self.cloudflared.wait().await {
            Ok(status) => log::warn!("Public link: cloudflared ended ({status})"),
            Err(e) => log::warn!("Public link: cloudflared is gone: {e}"),
        }
    }
}

/// Reads on after the link is found: `cloudflared` would stand still with a full pipe.
async fn read_log(output: Option<impl AsyncRead + Unpin>, found: mpsc::Sender<String>) {
    let Some(output) = output else { return };
    let mut lines = BufReader::new(output).split(b'\n');
    while let Ok(Some(line)) = lines.next_segment().await {
        let line = String::from_utf8_lossy(&line);
        if let Some(url) = find_url(&line) {
            // Only the first is waited for.
            let _ = found.try_send(url.to_owned());
        } else if line.contains(" ERR ") {
            log::warn!("cloudflared: {}", line.trim_end());
        }
    }
}

/// The address in a line of `cloudflared`'s log.
pub fn find_url(line: &str) -> Option<&str> {
    const SCHEME: &str = "https://";
    const DOMAIN: &str = ".trycloudflare.com";
    // Offsets stay the same: only ASCII letters change.
    let lower = line.to_ascii_lowercase();
    lower.match_indices(SCHEME).find_map(|(at, _)| {
        let host = &lower[at + SCHEME.len()..];
        let name = &host[..host.find(|c: char| !c.is_ascii_alphanumeric() && c != '-')?];
        // "api" is cloudflared's own, seen in its errors.
        let is_link = !name.is_empty() && name != "api" && host[name.len()..].starts_with(DOMAIN);
        is_link.then(|| &line[at..at + SCHEME.len() + name.len() + DOMAIN.len()])
    })
}

#[derive(Debug)]
pub enum TunnelError {
    NotStarted(io::Error),
    Stopped,
    NoLinkInTime,
}

impl fmt::Display for TunnelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotStarted(e) => e.fmt(f),
            Self::Stopped => f.write_str(&text::get("tunnel.stopped", "cloudflared stopped before the link was ready.")),
            Self::NoLinkInTime => {
                f.write_str(&text::get("tunnel.timeout", "Cloudflare did not hand out a link in time — is this computer online?"))
            }
        }
    }
}

impl std::error::Error for TunnelError {}
