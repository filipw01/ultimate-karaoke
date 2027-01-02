//! The files behind the sources: fetched from the engine, decoded when they are needed. A song of four minutes takes some
//! 140 MB decoded, so only the one that is heard and one more are kept.

use std::fs::File;
use std::io;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use uk_audio::editor::{Song, Stem, decode_at, length_sec};

use super::{Addresses, Source};
use crate::{Answer, lock};

/// Puts what is at an address into a file. The error is a text for the user.
pub type Fetch = Arc<dyn Fn(&str, &Path) -> Answer<()> + Send + Sync>;

/// The engine's: plain HTTP, from this computer only.
pub fn fetch_from_engine() -> Fetch {
    let config = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_global(Some(Duration::from_secs(60)))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    Arc::new(move |address, file| {
        if !is_here(address) {
            return Err(format!("{address}: not an address of this computer"));
        }
        let failed = |e: &dyn std::fmt::Display| format!("{address}: {e}");
        let mut response = agent.get(address).call().map_err(|e| failed(&e))?;
        let mut to = File::create(file).map_err(|e| failed(&e))?;
        io::copy(&mut response.body_mut().as_reader(), &mut to).map(drop).map_err(|e| failed(&e))
    })
}

fn is_here(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.contains('@') {
        return false;
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.rsplit_once(':').map_or(authority, |(host, _)| host),
    };
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// A source of the open song. Another file for it is another one of these.
pub struct SourceFile {
    pub source: Source,
    path: PathBuf,
    /// Held while it is decoded, so that nobody does it twice.
    decoding: Mutex<()>,
}

impl SourceFile {
    pub fn fetch(source: Source, address: &str, path: PathBuf, fetch: &Fetch) -> Answer<Arc<Self>> {
        fetch(address, &path)?;
        Ok(Arc::new(Self { source, path, decoding: Mutex::new(()) }))
    }

    pub fn length_sec(&self) -> Answer<f64> {
        length_sec(&self.path)
    }

    /// `loaded`: asked once nobody else is at it any more.
    pub fn decode(&self, rate: u32, loaded: impl FnOnce() -> Option<Arc<Song>>) -> Answer<Arc<Song>> {
        let _one_at_a_time = lock(&self.decoding);
        if let Some(song) = loaded() {
            return Ok(song);
        }
        let audio = decode_at(&self.path, rate)?;
        Ok(Arc::new(Song::new(rate, vec![Stem::new(audio.channels)])))
    }
}

impl Drop for SourceFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Addresses {
    /// In the order in which the first one that can be read is loaded.
    pub fn each(&self) -> impl Iterator<Item = (Source, &str)> {
        let all = [
            (Source::Vocals, &self.vocals),
            (Source::Edited, &self.edited),
            (Source::Original, &self.original),
            (Source::Instrumental, &self.instrumental),
        ];
        all.into_iter().filter_map(|(source, address)| Some((source, address.as_deref()?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_is_asked() {
        for here in ["http://127.0.0.1:8000/a?b", "http://localhost:1/", "http://[::1]:80/x", "http://127.0.0.1"] {
            assert!(is_here(here), "{here}");
        }
        for away in [
            "https://127.0.0.1/",
            "http://example.com/127.0.0.1",
            "http://127.0.0.1@example.com/",
            "http://127.0.0.1:80@example.com/",
            "http://192.168.0.1/",
            "file:///etc/passwd",
            "http://127.0.0.1.example.com/",
        ] {
            assert!(!is_here(away), "{away}");
        }
    }
}
