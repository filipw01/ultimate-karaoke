use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use super::BOT_MARKER;
use super::streams::{YouTubeInfo, parse};
use crate::lock;
use crate::player::TOO_SLOW;
use crate::types::{Cancel, MediaError};

/// How long yt-dlp may take before the lookup gives up (the load itself gives up later).
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(45);

/// After YouTube's "not a bot" check, how long no song is looked up. Asking again with every song keeps the pause going;
/// it passes on its own (minutes to a few hours). The first lookup after this asks again.
pub const BOT_PAUSE: Duration = Duration::from_secs(5 * 60);

/// A JavaScript runtime for yt-dlp, by yt-dlp's name for it (`quickjs`, `node`, `deno`, `bun`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsRuntime {
    pub name: String,
    pub path: PathBuf,
}

/// The yt-dlp to run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YtDlp {
    pub path: Option<PathBuf>,
    /// The runtime the app ships, never one found on the computer: with it yt-dlp reaches YouTube another way, so every
    /// computer has to have the same. `None` also works today, but yt-dlp calls that deprecated.
    pub js_runtime: Option<JsRuntime>,
}

#[derive(Debug, Clone, Default)]
pub struct YtDlpAnswer {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs yt-dlp with these arguments. A test answers itself.
pub type RunYtDlp = Arc<dyn Fn(&[String]) -> Result<YtDlpAnswer, MediaError> + Send + Sync>;
type Now = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// Looks a video up with yt-dlp once and keeps the answer: preview, game and a song sung again all play from the same
/// lookup while its addresses are valid. YouTube counts these lookups, and after too many it pauses ("confirm you're
/// not a bot"), so a party costs about one per song instead of two or three. A lookup is shared by everyone waiting for
/// it and runs to its end even if one of them gives up; a failed one is not kept. Clones are the same resolver.
#[derive(Clone)]
pub struct YouTubeResolver(Arc<Inner>);

struct Inner {
    yt_dlp: Box<dyn Fn() -> YtDlp + Send + Sync>,
    run: Option<RunYtDlp>,
    now: Now,
    lookups: Mutex<HashMap<String, Arc<Lookup>>>,
    paused_until: Mutex<Option<SystemTime>>,
    count: AtomicU32,
}

#[derive(Default)]
struct Lookup {
    answer: Mutex<Option<Result<Arc<YouTubeInfo>, MediaError>>>,
    done: Condvar,
}

impl YouTubeResolver {
    /// `yt_dlp` is asked at the start of every lookup, so an update or another setting counts from the next one on.
    pub fn new(yt_dlp: impl Fn() -> YtDlp + Send + Sync + 'static) -> Self {
        Self::build(Box::new(yt_dlp), None, Arc::new(SystemTime::now))
    }

    /// With another way to run yt-dlp and another clock, for tests.
    pub fn with(run: RunYtDlp, now: impl Fn() -> SystemTime + Send + Sync + 'static) -> Self {
        Self::build(Box::new(YtDlp::default), Some(run), Arc::new(now))
    }

    fn build(yt_dlp: Box<dyn Fn() -> YtDlp + Send + Sync>, run: Option<RunYtDlp>, now: Now) -> Self {
        Self(Arc::new(Inner {
            yt_dlp,
            run,
            now,
            lookups: Mutex::default(),
            paused_until: Mutex::default(),
            count: AtomicU32::new(0),
        }))
    }

    /// How often YouTube was really asked (kept answers and refusals during a pause do not count), for the logs.
    pub fn lookup_count(&self) -> u32 {
        self.0.count.load(Ordering::Relaxed)
    }

    /// YouTube answered "not a bot" less than [`BOT_PAUSE`] ago: lookups fail at once without asking.
    pub fn is_paused(&self) -> bool {
        lock(&self.0.paused_until).is_some_and(|until| (self.0.now)() < until)
    }

    /// [`resolve`](Self::resolve) would answer at once, without asking YouTube.
    pub fn has_answer(&self, video_id: &str) -> bool {
        let lookup = lock(&self.0.lookups).get(video_id).cloned();
        lookup.is_some_and(|lookup| matches!(&*lock(&lookup.answer), Some(Ok(info)) if info.expires > (self.0.now)()))
    }

    /// Blocks until the answer is there. One that is kept is given also while YouTube pauses: it asks for nothing.
    pub fn resolve(&self, video_id: &str, cancel: &Cancel) -> Result<Arc<YouTubeInfo>, MediaError> {
        cancel.check()?;
        if self.is_paused() && !self.has_answer(video_id) {
            // Worded like yt-dlp's own line, so `PlaybackError` explains it as the same pause.
            return Err(MediaError::new(format!(
                "YouTube paused (\"{BOT_MARKER}\" check) — the app waits a few minutes before asking again"
            )));
        }

        loop {
            let (lookup, fresh) = self.join_or_start(video_id);
            let mut answer = lock(&lookup.answer);
            let result = loop {
                if let Some(result) = &*answer {
                    break result.clone();
                }
                cancel.check()?;
                let wait = lookup.done.wait_timeout(answer, Duration::from_millis(50));
                answer = wait.unwrap_or_else(PoisonError::into_inner).0;
            };
            drop(answer);
            match result {
                // A fresh answer is used as it is, even if the computer's clock calls it expired: never loop.
                Ok(info) if fresh || info.expires > (self.0.now)() => return Ok(info),
                Ok(_) => self.remove(video_id, &lookup),
                Err(error) => {
                    self.remove(video_id, &lookup);
                    return Err(error);
                }
            }
        }
    }

    /// YouTube refused a kept address (expired early, or the internet address changed): the next load looks it up again.
    pub fn forget(&self, video_id: &str) {
        lock(&self.0.lookups).remove(video_id);
    }

    /// As [`YouTubeResolver::forget`], but only while `refused` is still the kept answer. Two streams of a video that are
    /// refused at the same time cost one new lookup.
    pub fn forget_answer(&self, refused: &Arc<YouTubeInfo>) {
        let mut lookups = lock(&self.0.lookups);
        let is_kept = |l: &Arc<Lookup>| matches!(&*lock(&l.answer), Some(Ok(kept)) if Arc::ptr_eq(kept, refused));
        if lookups.get(&refused.video_id).is_some_and(is_kept) {
            lookups.remove(&refused.video_id);
        }
    }

    fn remove(&self, video_id: &str, lookup: &Arc<Lookup>) {
        let mut lookups = lock(&self.0.lookups);
        if lookups.get(video_id).is_some_and(|kept| Arc::ptr_eq(kept, lookup)) {
            lookups.remove(video_id);
        }
    }

    fn join_or_start(&self, video_id: &str) -> (Arc<Lookup>, bool) {
        let mut lookups = lock(&self.0.lookups);
        if let Some(lookup) = lookups.get(video_id) {
            return (lookup.clone(), false);
        }
        let lookup = Arc::new(Lookup::default());
        lookups.insert(video_id.to_owned(), lookup.clone());
        drop(lookups);
        // A thread of its own: the lookup ends even if the load that asked for it does not wait.
        let (inner, waiting, id) = (self.0.clone(), lookup.clone(), video_id.to_owned());
        let started = std::thread::Builder::new().name("yt-dlp".into()).spawn(move || {
            let answer = inner.look_up(&id);
            *lock(&waiting.answer) = Some(answer.map(Arc::new));
            waiting.done.notify_all();
        });
        if let Err(error) = started {
            *lock(&lookup.answer) = Some(Err(MediaError::new(format!("the lookup could not start: {error}"))));
        }
        (lookup, true)
    }
}

impl Inner {
    fn look_up(&self, video_id: &str) -> Result<YouTubeInfo, MediaError> {
        let yt_dlp = (self.yt_dlp)();
        // -f: any choice that exists, so yt-dlp lists the streams instead of failing: without ffmpeg it would insist on
        // one file with video and audio together, which many videos lack. The app picks the streams itself.
        let mut args = ["-J", "--no-playlist", "--no-js-runtimes"].map(String::from).to_vec();
        if let Some(js) = &yt_dlp.js_runtime {
            args.extend(["--js-runtimes".into(), format!("{}:{}", js.name, js.path.display())]);
        }
        args.extend(["-f".into(), "bv*+ba/b/ba/bv*".into(), format!("https://www.youtube.com/watch?v={video_id}")]);

        let start = Instant::now();
        self.count.fetch_add(1, Ordering::Relaxed);
        let answer = match &self.run {
            Some(run) => run(&args)?,
            None => run_yt_dlp(yt_dlp.path, &args)?,
        };
        let took = start.elapsed().as_millis();
        if answer.success && !answer.stdout.trim().is_empty() {
            let info = parse(video_id, &answer.stdout, (self.now)())
                .map_err(|e| MediaError::new(format!("yt-dlp's answer could not be read: {e}")))?;
            log::info!("YouTube lookup {video_id}: {} streams in {took} ms", info.formats.len());
            return Ok(info);
        }

        // yt-dlp's own ERROR line first (`PlaybackError` explains it), then the rest for the details.
        let lines: Vec<&str> = answer.stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let error = lines.iter().find(|l| l.starts_with("ERROR:")).or(lines.last()).copied();
        let error = error.unwrap_or("yt-dlp ended without an answer");
        log::warn!("YouTube lookup {video_id} failed after {took} ms: {error}");
        if error.to_lowercase().contains(BOT_MARKER) {
            *lock(&self.paused_until) = Some((self.now)() + BOT_PAUSE);
            log::warn!("YouTube paused (\"{BOT_MARKER}\"): no lookups for {} minutes", BOT_PAUSE.as_secs() / 60);
        }
        let rest: Vec<&str> = lines.iter().copied().filter(|l| *l != error).collect();
        let rest = &rest[rest.len().saturating_sub(15)..];
        Err(MediaError::new([&[error], rest].concat().join("\n")))
    }
}

fn run_yt_dlp(path: Option<PathBuf>, args: &[String]) -> Result<YtDlpAnswer, MediaError> {
    let missing = || MediaError::new("youtube-dl failed: not found or not enough permissions");
    let mut command = Command::new(path.ok_or_else(missing)?);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own group, so that a runtime it started ends with it.
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|_| missing())?;
    let read_all = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = vec![];
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let stdout = read_all(child.stdout.take().map(|p| Box::new(p) as _));
    let stderr = read_all(child.stderr.take().map(|p| Box::new(p) as _));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < LOOKUP_TIMEOUT => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                #[cfg(unix)]
                // SAFETY: only a signal, to the group made above.
                unsafe {
                    libc::kill(-(child.id() as i32), libc::SIGKILL);
                }
                let _ = child.kill();
                let _ = child.wait();
                return Err(MediaError::new(TOO_SLOW));
            }
        }
    };
    Ok(YtDlpAnswer {
        success: status.success(),
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}
