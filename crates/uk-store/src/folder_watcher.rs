use std::collections::{BTreeSet, HashMap};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use notify::event::{ModifyKind, RemoveKind};
use notify::{Config, Event, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};

use crate::chart_file::CREATOR_SESSION_FILES;
use crate::folder_scanner::{is_hidden_name, is_text_file};

/// How long to collect what happens in the song folders before acting on it: one save is many events (a temporary file,
/// several writes, a rename), and a copied album is many saves.
#[derive(Debug, Clone, Copy)]
pub struct BurstTiming {
    /// Act when nothing happened for this long …
    pub quiet: Duration,
    /// … or when the first event is this old.
    pub at_most: Duration,
}

impl Default for BurstTiming {
    fn default() -> Self {
        Self { quiet: Duration::from_millis(300), at_most: Duration::from_secs(2) }
    }
}

/// What an event in a song folder means for the library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FolderNews {
    /// Look at these charts and folders again. Other files are new: a chart beside them may have waited for one.
    Touched(BTreeSet<PathBuf>),
    /// The system lost events: look at everything again.
    Everything,
    /// The folder itself was removed, renamed or unmounted. Its watch is dead.
    RootGone,
}

/// Watches a song folder with its subfolders until dropped.
pub(crate) struct FolderWatcher {
    _watcher: RecommendedWatcher,
}

impl FolderWatcher {
    /// `on_news` is called on a thread of the watcher.
    pub fn start(folder: &Path, on_news: impl Fn(FolderNews) + Send + 'static) -> notify::Result<Self> {
        let root = folder.to_owned();
        let on_event = move |event: notify::Result<Event>| match event {
            Ok(event) => news_of(&event, &root).into_iter().for_each(&on_news),
            Err(e) => log::warn!("Watching {}: {e}", root.display()),
        };
        // Only changes: the app itself opens and reads these files all the time.
        let mut watcher = RecommendedWatcher::new(on_event, Config::default().with_event_kinds(EventKindMask::CORE))?;
        watcher.watch(folder, RecursiveMode::Recursive)?;
        Ok(Self { _watcher: watcher })
    }
}

fn news_of(event: &Event, root: &Path) -> Option<FolderNews> {
    if event.need_rescan() {
        return Some(FolderNews::Everything);
    }

    let disappears = matches!(event.kind, EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)));
    // The target of a rename is the root only if something was moved in its place: then the old one is gone, too.
    if disappears && event.paths.iter().any(|path| path == root) {
        return Some(FolderNews::RootGone);
    }

    let touched: BTreeSet<PathBuf> = event.paths.iter().filter_map(|path| to_look_at(path, &event.kind, root)).collect();
    (!touched.is_empty()).then_some(FolderNews::Touched(touched))
}

/// The chart, folder or new file the library has to look at because of an event at `path`.
fn to_look_at(path: &Path, kind: &EventKind, root: &Path) -> Option<PathBuf> {
    let inside = path.strip_prefix(root).ok()?;
    let name = inside.file_name()?;
    let is_hidden = |part: Component| matches!(part, Component::Normal(name) if is_hidden_name(name));
    if inside.parent().is_some_and(|folders| folders.components().any(is_hidden)) {
        return None;
    }

    if CREATOR_SESSION_FILES.iter().any(|file| name == OsStr::new(file)) {
        return path.parent().map(Path::to_owned);
    }

    if is_hidden_name(name) {
        return None;
    }

    let matters = match kind {
        _ if is_text_file(path) => true,
        EventKind::Remove(RemoveKind::File) => false,
        // A folder moved away does not exist any more, so it cannot be told from a file.
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) => true,
        _ => false,
    };
    matters.then(|| path.to_owned())
}

/// Everything that happened in the song folders since the library last acted on it.
pub(crate) struct Burst {
    timing: BurstTiming,
    first_and_last: Option<(Instant, Instant)>,
    /// By source; `None`: everything in it.
    touched: HashMap<String, Option<BTreeSet<PathBuf>>>,
}

impl Burst {
    pub fn new(timing: BurstTiming) -> Self {
        Self { timing, first_and_last: None, touched: HashMap::new() }
    }

    /// `paths` of `None`: everything in the source.
    pub fn add(&mut self, now: Instant, source_id: &str, paths: Option<BTreeSet<PathBuf>>) {
        self.first_and_last = Some((self.first_and_last.map_or(now, |(first, _)| first), now));
        match (self.touched.get_mut(source_id), paths) {
            (Some(Some(known)), Some(paths)) => known.extend(paths),
            (Some(None), _) => {}
            (_, paths) => {
                self.touched.insert(source_id.to_owned(), paths);
            }
        }
    }

    /// When to act; `None` if nothing happened.
    pub fn due_at(&self) -> Option<Instant> {
        self.first_and_last.map(|(first, last)| (first + self.timing.at_most).min(last + self.timing.quiet))
    }

    pub fn take(&mut self) -> HashMap<String, Option<BTreeSet<PathBuf>>> {
        self.first_and_last = None;
        std::mem::take(&mut self.touched)
    }
}

#[cfg(test)]
mod tests {
    use notify::event::{CreateKind, DataChange, Flag, RenameMode};

    use super::*;

    const ROOT: &str = "/songs";

    fn news(kind: EventKind, paths: &[&str]) -> Option<FolderNews> {
        let event = paths.iter().fold(Event::new(kind), |event, path| event.add_path(PathBuf::from(path)));
        news_of(&event, Path::new(ROOT))
    }

    fn touched(paths: &[&str]) -> Option<FolderNews> {
        Some(FolderNews::Touched(set(paths)))
    }

    fn set(paths: &[&str]) -> BTreeSet<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    const WRITTEN: EventKind = EventKind::Modify(ModifyKind::Data(DataChange::Any));
    const RENAMED: EventKind = EventKind::Modify(ModifyKind::Name(RenameMode::Both));

    #[test]
    fn written_charts_count_and_other_files_do_not() {
        assert_eq!(touched(&["/songs/a/a.TXT"]), news(WRITTEN, &["/songs/a/a.TXT"]));
        assert_eq!(None, news(WRITTEN, &["/songs/a/a.mp3"]));
        assert_eq!(None, news(WRITTEN, &["/songs/a"]));
        assert_eq!(None, news(WRITTEN, &["/elsewhere/a.txt"]));
    }

    #[test]
    fn new_files_count() {
        assert_eq!(touched(&["/songs/a/a.mp3"]), news(EventKind::Create(CreateKind::File), &["/songs/a/a.mp3"]));
        assert_eq!(touched(&["/songs/a/b.mp3", "/songs/a/a.mp3"]), news(RENAMED, &["/songs/a/b.mp3", "/songs/a/a.mp3"]));
    }

    #[test]
    fn hidden_files_and_folders_do_not_count() {
        assert_eq!(None, news(WRITTEN, &["/songs/.trash/a.txt"]));
        assert_eq!(None, news(WRITTEN, &["/songs/a/.a.txt.swp.txt"]));
        // The engine builds an export in a hidden folder and then gives it its name.
        assert_eq!(touched(&["/songs/a"]), news(RENAMED, &["/songs/.a.export-1234", "/songs/a"]));
    }

    #[test]
    fn creator_session_file_counts_for_its_folder() {
        for name in CREATOR_SESSION_FILES {
            assert_eq!(touched(&["/songs/a"]), news(WRITTEN, &[&format!("/songs/a/{name}")]));
        }
    }

    #[test]
    fn moved_folder_counts_at_both_places() {
        assert_eq!(touched(&["/songs/a", "/songs/b"]), news(RENAMED, &["/songs/a", "/songs/b"]));
        assert_eq!(touched(&["/songs/a"]), news(EventKind::Remove(RemoveKind::Folder), &["/songs/a"]));
        assert_eq!(None, news(EventKind::Remove(RemoveKind::File), &["/songs/a/a.mp3"]));
    }

    #[test]
    fn root_moved_removed_or_unmounted_is_gone() {
        let moved_away = EventKind::Modify(ModifyKind::Name(RenameMode::From));
        for kind in [moved_away, EventKind::Remove(RemoveKind::Folder), EventKind::Remove(RemoveKind::Other)] {
            assert_eq!(Some(FolderNews::RootGone), news(kind, &[ROOT]));
        }
    }

    #[test]
    fn lost_events_mean_everything() {
        let event = Event::new(EventKind::Other).set_flag(Flag::Rescan);
        assert_eq!(Some(FolderNews::Everything), news_of(&event, Path::new(ROOT)));
    }

    #[test]
    fn burst_waits_for_quiet_but_not_forever() {
        let ms = Duration::from_millis;
        let start = Instant::now();
        let mut burst = Burst::new(BurstTiming { quiet: ms(300), at_most: ms(1000) });
        assert_eq!(None, burst.due_at());

        burst.add(start, "s", Some(set(&["/songs/a.txt"])));
        assert_eq!(Some(start + ms(300)), burst.due_at());
        burst.add(start + ms(200), "s", Some(set(&["/songs/a.txt", "/songs/b.txt"])));
        assert_eq!(Some(start + ms(500)), burst.due_at());
        burst.add(start + ms(900), "other", None);
        assert_eq!(Some(start + ms(1000)), burst.due_at());

        let touched = burst.take();
        assert_eq!(Some(set(&["/songs/a.txt", "/songs/b.txt"])), touched["s"]);
        assert_eq!(None, touched["other"]);
        assert_eq!(None, burst.due_at());
    }

    #[test]
    fn everything_stays_everything() {
        let mut burst = Burst::new(BurstTiming::default());
        burst.add(Instant::now(), "s", Some(set(&["/songs/a.txt"])));
        burst.add(Instant::now(), "s", None);
        burst.add(Instant::now(), "s", Some(set(&["/songs/b.txt"])));

        assert_eq!(None, burst.take()["s"]);
    }
}
