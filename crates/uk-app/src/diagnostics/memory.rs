use std::collections::HashMap;
use std::fmt;
use std::io;
use std::thread;
use std::time::Duration;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

const INTERVAL: Duration = Duration::from_secs(30);

/// What the app takes now, in bytes: for a computer that ran full. Ultrastar DJ has this line since macOS ended it at 23 GB.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Memory {
    pub app: u64,
    /// The pages' own programs, where they are children of the app: not on macOS.
    pub pages: u64,
    /// What else it has started: the engine, ffmpeg, yt-dlp, cloudflared.
    pub helpers: u64,
}

impl Memory {
    /// `processes`: every one's id, its parent's, its name and its bytes.
    pub fn of<'a>(app: u32, processes: impl IntoIterator<Item = (u32, Option<u32>, &'a str, u64)>) -> Self {
        let all: HashMap<u32, _> = processes.into_iter().map(|(id, parent, name, bytes)| (id, (parent, name, bytes))).collect();
        let is_child = |mut id: u32| {
            // A circle is possible where ids are given away again.
            for _ in 0..32 {
                match all.get(&id) {
                    Some((Some(parent), ..)) if *parent == app => return true,
                    Some((Some(parent), ..)) => id = *parent,
                    _ => return false,
                }
            }
            false
        };
        let mut memory = Self { app: all.get(&app).map_or(0, |(.., bytes)| *bytes), ..Self::default() };
        for (_, (_, name, bytes)) in all.iter().filter(|(id, _)| **id != app && is_child(**id)) {
            let name = name.to_lowercase();
            let is_page = ["webkit", "webview2"].iter().any(|engine| name.contains(engine));
            *(if is_page { &mut memory.pages } else { &mut memory.helpers }) += bytes;
        }
        memory
    }

    pub fn now() -> io::Result<Self> {
        Ok(Self::with(&mut System::new().map_err(io::Error::other)?))
    }

    fn with(system: &mut System) -> Self {
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_memory().without_tasks(),
        );
        let processes = system.processes().iter().map(|(id, process)| {
            let name = process.name().to_str().unwrap_or_default();
            (id.as_u32(), process.parent().map(Pid::as_u32), name, process.memory())
        });
        Self::of(std::process::id(), processes)
    }
}

impl fmt::Display for Memory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mb = |bytes: u64| bytes / (1 << 20);
        write!(f, "app {} MB, pages {} MB, helpers {} MB", mb(self.app), mb(self.pages), mb(self.helpers))
    }
}

/// A line in the log every 30 seconds, until the app closes.
pub fn watch_memory() -> io::Result<()> {
    let mut system = System::new().map_err(io::Error::other)?;
    let watch = move || {
        loop {
            thread::sleep(INTERVAL);
            log::info!("Memory: {}", Memory::with(&mut system));
        }
    };
    thread::Builder::new().name("memory log".into()).spawn(watch).map(drop)
}
