//! What happens to the displays, without windows: which are open and where they belong, what an unplugged screen does,
//! when the game fills the DJ's window. After Ultrastar DJ's `DisplayService`, which has no tests of its own.

use uk_core::displays::{DisplayConfig, DisplayId, ScreenArea, WindowMode, WindowPlacement, single_screen};
use uk_core::localization::text;
use uk_core::playback::PlaybackState;
use uk_store::documents::DisplaysDocument;

use crate::desktop::{Notice, NoticeKind};

pub const BOTH: [DisplayId; 2] = [DisplayId::Beamer1, DisplayId::Beamer2];
/// Small enough to sit next to the DJ's window; the DJ drags it to the projector and goes fullscreen there.
pub const SIZE: (f64, f64) = (960.0, 540.0);
/// A window needs a moment to get where it was told to. Until it is there, where it is says nothing about where it belongs.
const LOOKS_TO_SETTLE: u8 = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    pub area: ScreenArea,
    /// All of it, in physical pixels.
    pub size: (u32, u32),
    pub is_main: bool,
}

impl Screen {
    fn name(&self) -> String {
        self.area.name.clone().unwrap_or_else(|| text::get("screen.unnamed", "Screen"))
    }

    /// "BenQ MX525 · 1920×1080"
    fn text(&self) -> String {
        let name = self.area.name.clone().unwrap_or_else(|| match self.is_main {
            true => text::get("screen.main", "Main screen"),
            false => text::get("screen.other", "Other screen"),
        });
        format!("{name} · {}×{}", self.size.0, self.size.1)
    }

    /// The same one, also if it was moved in the arrangement.
    fn is_in(&self, others: &[Self]) -> bool {
        others.iter().any(|other| other == self || self.area.name.is_some() && other.area.name == self.area.name)
    }
}

/// Where a window is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// Its top left corner. `None`: the system does not say (Wayland).
    pub position: Option<(i32, i32)>,
    /// In logical pixels.
    pub size: (f64, f64),
    pub mode: WindowMode,
    /// One of [`Look::screens`].
    pub screen: Option<usize>,
}

/// One look at everything, taken at one moment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    pub screens: Vec<Screen>,
    pub dj_screen: Option<usize>,
    pub windows: [Option<Seen>; 2],
}

/// What has to be done to the windows.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    Open(DisplayId, Option<WindowPlacement>),
    Close(DisplayId),
    /// Out of fullscreen, next to the DJ's window.
    Park(DisplayId),
    GoHome(DisplayId, WindowPlacement),
    /// For the stage: a song with singers there stops.
    ScreenLost(DisplayId, String),
    Tell(Notice),
    /// The game fills the DJ's window now: it comes to the front, the preview player pauses.
    Present,
    /// After the scores: back to the DJ in a while.
    ReturnLater,
    StayHere,
}

#[derive(Debug, Clone, PartialEq)]
struct Open {
    /// Where it belongs: its screen, its normal size and its mode.
    home: Option<WindowPlacement>,
    /// Its screen is unplugged; it is parked next to the DJ's window until that is back.
    is_lost: bool,
    /// On its way; looks that are left to it.
    settles: u8,
    is_fullscreen: bool,
    /// What fullscreen came from: leaving it goes back there, not to the small window.
    was_maximized: bool,
    screen: Option<String>,
}

pub struct Rules {
    document: DisplaysDocument,
    screens: Vec<Screen>,
    is_single: bool,
    /// The game fills the DJ's window.
    game_layer: bool,
    state: PlaybackState,
    open: [Option<Open>; 2],
}

fn index(id: DisplayId) -> usize {
    id as usize
}

fn notice(kind: NoticeKind, title: String, detail: String) -> Do {
    Do::Tell(Notice { kind, title, detail })
}

impl Rules {
    pub fn new(document: DisplaysDocument, screens: Vec<Screen>) -> Self {
        let is_single = single_screen::is_active(document.single_screen, screens.len());
        Self { document, screens, is_single, game_layer: false, state: PlaybackState::Idle, open: [None, None] }
    }

    pub fn document(&self) -> &DisplaysDocument {
        &self.document
    }

    pub fn screen_count(&self) -> usize {
        self.screens.len()
    }

    /// Changes only between songs, so it can differ from what the mode asks for.
    pub fn is_single(&self) -> bool {
        self.is_single
    }

    pub fn state(&self) -> PlaybackState {
        self.state
    }

    pub fn has_game_layer(&self) -> bool {
        self.game_layer
    }

    pub fn is_open(&self, id: DisplayId) -> bool {
        self.open[index(id)].is_some()
    }

    pub fn is_fullscreen(&self, id: DisplayId) -> bool {
        self.open[index(id)].as_ref().is_some_and(|open| open.is_fullscreen)
    }

    pub fn was_maximized(&self, id: DisplayId) -> bool {
        self.open[index(id)].as_ref().is_some_and(|open| open.was_maximized)
    }

    pub fn screen_text(&self, id: DisplayId) -> Option<String> {
        self.open[index(id)].as_ref()?.screen.clone()
    }

    /// As chosen, also while one screen shows everyone.
    pub fn assigned(&self, id: DisplayId) -> &[i32] {
        &self.config(id).player_ids
    }

    /// Who is on which display now.
    pub fn players(&self) -> Vec<(DisplayId, Vec<i32>)> {
        let DisplaysDocument { beamer1, beamer2, .. } = &self.document;
        BOTH.map(|id| (id, single_screen::players_on(id, beamer1, beamer2, self.is_single))).to_vec()
    }

    fn config(&self, id: DisplayId) -> &DisplayConfig {
        match id {
            DisplayId::Beamer1 => &self.document.beamer1,
            DisplayId::Beamer2 => &self.document.beamer2,
        }
    }

    fn config_mut(&mut self, id: DisplayId) -> &mut DisplayConfig {
        match id {
            DisplayId::Beamer1 => &mut self.document.beamer1,
            DisplayId::Beamer2 => &mut self.document.beamer2,
        }
    }

    fn areas(&self) -> Vec<ScreenArea> {
        self.screens.iter().map(|screen| screen.area.clone()).collect()
    }

    // ── What the DJ asks for ────────────────────────────────────────────

    /// Single-screen mode has no display windows.
    pub fn open(&mut self, id: DisplayId) -> Vec<Do> {
        if self.is_open(id) || self.is_single {
            return vec![];
        }
        let saved = self.config(id).placement.clone();
        let home = saved.and_then(|saved| saved.fit(&self.areas(), 0.0, 0.0));
        self.open[index(id)] = Some(Open {
            settles: LOOKS_TO_SETTLE,
            home: home.clone(),
            is_lost: false,
            is_fullscreen: false,
            was_maximized: false,
            screen: None,
        });
        vec![Do::Open(id, home)]
    }

    /// The window is gone, whoever closed it.
    pub fn closed(&mut self, id: DisplayId) {
        self.open[index(id)] = None;
    }

    pub fn set_mode(&mut self, mode: uk_core::displays::SingleScreenMode) -> Vec<Do> {
        self.document.single_screen = mode;
        self.update_single(false)
    }

    /// `None`: on no display. Nobody is on both.
    pub fn assign(&mut self, player_id: i32, to: Option<DisplayId>) {
        for id in BOTH {
            let players = &mut self.config_mut(id).player_ids;
            if to != Some(id) {
                players.retain(|player| *player != player_id);
            } else if !players.contains(&player_id) {
                players.push(player_id);
                players.sort_unstable();
            }
        }
    }

    /// A player without a microphone cannot sing. One whose microphone is unplugged still has it, and stays.
    pub fn keep_only(&mut self, with_mic: &[i32]) {
        for id in BOTH {
            self.config_mut(id).player_ids.retain(|player| with_mic.contains(player));
        }
    }

    // ── The song ────────────────────────────────────────────────────────

    fn is_in_song(&self) -> bool {
        use PlaybackState::{Countdown, Paused, Playing, Preview};
        matches!(self.state, Preview | Countdown | Playing | Paused)
    }

    pub fn state_changed(&mut self, state: PlaybackState) -> Vec<Do> {
        if std::mem::replace(&mut self.state, state) == state {
            return vec![];
        }
        if !self.is_single {
            return self.update_single(true);
        }
        match state {
            PlaybackState::Preview | PlaybackState::Countdown => {
                self.game_layer = true;
                vec![Do::StayHere, Do::Present]
            }
            PlaybackState::Score if self.game_layer => vec![Do::ReturnLater],
            PlaybackState::Idle | PlaybackState::Loaded => {
                self.game_layer = false;
                [vec![Do::StayHere], self.update_single(true)].concat()
            }
            _ => vec![Do::StayHere],
        }
    }

    /// The DJ has seen enough of the scores, or their time is over.
    pub fn back_to_dj(&mut self) {
        if !self.is_in_song() {
            self.game_layer = false;
        }
    }

    /// Only between songs: switching the displays under the singers would hide their notes.
    fn update_single(&mut self, by_screens: bool) -> Vec<Do> {
        let now = single_screen::is_active(self.document.single_screen, self.screens.len());
        if now == self.is_single || self.is_in_song() {
            return vec![];
        }
        self.is_single = now;
        self.game_layer = false;
        let mut todo = vec![Do::StayHere];
        if now {
            todo.extend(BOTH.into_iter().filter(|id| self.is_open(*id)).map(Do::Close));
        }
        if by_screens {
            let (title, detail) = if now {
                let english = "Only one screen is connected: the game fills the DJ window for each song, with every player.";
                (text::get("single.on_title", "Single-screen mode on"), text::get("single.on_detail", english))
            } else {
                let english = "A second screen is connected: both displays can be used again.";
                (text::get("single.off_title", "Single-screen mode off"), text::get("single.off_detail", english))
            };
            todo.push(notice(NoticeKind::Info, title, detail));
        }
        todo
    }

    // ── The screens ─────────────────────────────────────────────────────

    pub fn look(&mut self, look: &Look) -> Vec<Do> {
        // A moment without any happens while they are rearranged.
        if look.screens.is_empty() {
            return vec![];
        }
        // The system has moved windows away from a screen that is gone: where they are now is not where they belong.
        let todo = if look.screens == self.screens {
            vec![]
        } else {
            let before = std::mem::replace(&mut self.screens, look.screens.clone());
            self.screens_changed(&before)
        };
        let may_learn = todo.is_empty();
        for id in BOTH {
            let Some(seen) = &look.windows[index(id)] else { continue };
            self.saw(id, seen, look, may_learn);
        }
        todo
    }

    fn saw(&mut self, id: DisplayId, seen: &Seen, look: &Look, may_learn: bool) {
        let screen = seen.screen.and_then(|at| look.screens.get(at));
        let Some(open) = &mut self.open[index(id)] else { return };
        open.screen = screen.map(|screen| {
            let text = screen.text();
            let is_shared = seen.screen == look.dj_screen;
            if is_shared {
                text::format("screen.same_as_dj", "{0} — same screen as Ultrastar DJ", &[text.into()])
            } else {
                text
            }
        });
        open.is_fullscreen = seen.mode == WindowMode::FullScreen;
        if !open.is_fullscreen {
            open.was_maximized = seen.mode == WindowMode::Maximized;
        }
        if open.is_lost || !may_learn {
            return;
        }
        let Some(screen) = screen else { return };
        if open.settles > 0 {
            let is_there = open.home.as_ref().is_none_or(|home| home.mode == seen.mode && home.screen == screen.area.name);
            open.settles = if is_there { 0 } else { open.settles - 1 };
            if !is_there {
                return;
            }
        }
        // Only the normal size and place: those of a fullscreen window are not what it goes back to.
        let normal = open.home.as_ref().filter(|_| seen.mode != WindowMode::Normal);
        let (width, height) = normal.map_or(seen.size, |home| (home.width, home.height));
        let is_on_its_screen = normal.is_some_and(|home| home.screen == screen.area.name);
        let (x, y) = match (normal, seen.position) {
            (Some(home), _) if is_on_its_screen => (home.x, home.y),
            (None, Some(position)) => position,
            // Where it is on the screen is not known, but on which: at its corner.
            _ => (screen.area.x, screen.area.y),
        };
        let home = WindowPlacement {
            x,
            y,
            width: width.round(),
            height: height.round(),
            mode: seen.mode,
            screen: screen.area.name.clone(),
            screen_x: screen.area.x,
            screen_y: screen.area.y,
        };
        open.home = Some(home.clone());
        self.config_mut(id).placement = Some(home);
    }

    /// A display whose screen is gone leaves fullscreen and waits next to the DJ's window; when its screen is back it
    /// returns there, fullscreen again.
    fn screens_changed(&mut self, before: &[Screen]) -> Vec<Do> {
        let areas = self.areas();
        let mut todo = vec![];
        let mut homes = vec![];
        for id in BOTH {
            let Some(open) = &mut self.open[index(id)] else { continue };
            let Some(home) = &open.home else { continue };
            let name = home.screen.clone().unwrap_or_else(|| text::get("screen.unnamed", "Screen"));
            homes.push(name.clone());
            match home.fit(&areas, 0.0, 0.0) {
                None if !open.is_lost => {
                    open.is_lost = true;
                    log::warn!("Display {}: {name} is gone; it waits next to the DJ's window", id.number());
                    todo.extend([Do::Park(id), Do::ScreenLost(id, name)]);
                }
                Some(place) if open.is_lost => {
                    open.is_lost = false;
                    open.settles = LOOKS_TO_SETTLE;
                    log::info!("Display {}: {name} is back", id.number());
                    let title =
                        text::format("screen.display_back", "Display {0}: {1} connected", &[id.number().into(), name.into()]);
                    let detail = text::get("screen.display_back_detail", "The display is back on its screen.");
                    todo.extend([Do::GoHome(id, place), notice(NoticeKind::Success, title, detail)]);
                }
                _ => {}
            }
        }
        // Screens no display belongs to. Those of a display had their message above.
        let is_free = |screen: &&Screen| !homes.contains(&screen.name());
        for added in self.screens.iter().filter(|screen| !screen.is_in(before)).filter(is_free) {
            let title = text::format("screen.connected", "Screen connected: {0}", &[added.name().into()]);
            let detail = text::get("screen.connected_detail", "Open a display under Game Displays and drag it there.");
            todo.push(notice(NoticeKind::Info, title, detail));
        }
        for removed in before.iter().filter(|screen| !screen.is_in(&self.screens)).filter(is_free) {
            let title = text::format("screen.disconnected", "Screen disconnected: {0}", &[removed.name().into()]);
            todo.push(notice(NoticeKind::Info, title, String::new()));
        }
        todo.extend(self.update_single(true));
        todo
    }
}

#[cfg(test)]
mod tests {
    use uk_core::displays::SingleScreenMode;

    use super::*;
    use DisplayId::{Beamer1, Beamer2};

    fn screen(name: &str, x: i32) -> Screen {
        let area = ScreenArea { x, y: 0, width: 1920, height: 1080, scaling: 1.0, name: Some(name.into()) };
        Screen { area, size: (1920, 1080), is_main: x == 0 }
    }

    fn laptop_and(names: &[&str]) -> Vec<Screen> {
        let others = names.iter().enumerate().map(|(i, name)| screen(name, 1920 * (i as i32 + 1)));
        [screen("Laptop", 0)].into_iter().chain(others).collect()
    }

    fn rules(screens: Vec<Screen>) -> Rules {
        Rules::new(DisplaysDocument::default(), screens)
    }

    fn seen(screen: usize, mode: WindowMode) -> Option<Seen> {
        let position = (mode == WindowMode::Normal).then_some((1920 * screen as i32 + 100, 50));
        Some(Seen { position, size: (800.0, 450.0), mode, screen: Some(screen) })
    }

    fn look(screens: Vec<Screen>, windows: [Option<Seen>; 2]) -> Look {
        Look { screens, dj_screen: Some(0), windows }
    }

    fn titles(todo: &[Do]) -> Vec<&str> {
        todo.iter().filter_map(|d| if let Do::Tell(notice) = d { Some(notice.title.as_str()) } else { None }).collect()
    }

    #[test]
    fn a_display_opens_where_it_was() {
        let mut rules = rules(laptop_and(&["Projector"]));
        assert_eq!(rules.open(Beamer1), [Do::Open(Beamer1, None)]);
        assert!(rules.open(Beamer1).is_empty(), "it is open");
        let screens = laptop_and(&["Projector"]);
        assert!(rules.look(&look(screens.clone(), [seen(1, WindowMode::Normal), None])).is_empty());
        assert_eq!(rules.screen_text(Beamer1).as_deref(), Some("Projector · 1920×1080"));
        rules.look(&look(screens.clone(), [seen(1, WindowMode::FullScreen), None]));
        assert!(rules.is_fullscreen(Beamer1));
        rules.closed(Beamer1);
        assert_eq!(rules.screen_text(Beamer1), None);

        let mut next_day = Rules::new(rules.document().clone(), screens);
        let Do::Open(Beamer1, Some(place)) = &next_day.open(Beamer1)[0] else { panic!() };
        assert_eq!((place.x, place.y, place.width, place.height), (2020, 50, 800.0, 450.0), "its normal place and size");
        assert_eq!((place.mode, place.screen.as_deref()), (WindowMode::FullScreen, Some("Projector")));
        let mut without_projector = Rules::new(rules.document().clone(), laptop_and(&["Other"]).split_off(0));
        let Do::Open(Beamer1, place) = &without_projector.open(Beamer1)[0] else { panic!() };
        assert_eq!(place.as_ref().and_then(|p| p.screen.as_deref()), Some("Other"), "another screen at the same spot");
        let mut alone = Rules::new(rules.document().clone(), laptop_and(&[]));
        alone.set_mode(SingleScreenMode::Off);
        assert_eq!(alone.open(Beamer1), [Do::Open(Beamer1, None)]);
    }

    #[test]
    fn without_a_position_the_screen_is_still_known() {
        let screens = laptop_and(&["Projector"]);
        let mut rules = rules(screens.clone());
        rules.open(Beamer2);
        let window = Some(Seen { position: None, size: (960.0, 540.0), mode: WindowMode::Normal, screen: Some(1) });
        rules.look(&look(screens, [None, window]));
        let place = rules.document().beamer2.placement.clone().unwrap();
        assert_eq!((place.x, place.y), (1920, 0));
        assert!(!place.is_connected(&[screen("Laptop", 0).area]), "it is lost without the projector");
    }

    #[test]
    fn a_window_on_its_way_does_not_change_where_it_belongs() {
        let screens = laptop_and(&["Projector"]);
        let mut first = rules(screens.clone());
        first.open(Beamer1);
        first.look(&look(screens.clone(), [seen(1, WindowMode::FullScreen), None]));
        let saved = first.document().clone();
        let mut rules = Rules::new(saved.clone(), screens.clone());
        rules.open(Beamer1);
        rules.look(&look(screens.clone(), [seen(0, WindowMode::Normal), None]));
        assert_eq!(rules.document(), &saved);
        rules.look(&look(screens.clone(), [seen(1, WindowMode::FullScreen), None]));
        rules.look(&look(screens, [seen(0, WindowMode::Normal), None]));
        assert_eq!(rules.document().beamer1.placement.as_ref().unwrap().screen.as_deref(), Some("Laptop"), "the DJ moved it");
    }

    #[test]
    fn an_unplugged_screen_parks_its_display_until_it_is_back() {
        let both = laptop_and(&["Projector", "TV"]);
        let mut rules = rules(both.clone());
        rules.open(Beamer1);
        rules.look(&look(both.clone(), [seen(1, WindowMode::FullScreen), None]));
        let without = vec![both[0].clone(), both[2].clone()];
        // The system has put it on the laptop, still fullscreen
        let todo = rules.look(&look(without.clone(), [seen(0, WindowMode::FullScreen), None]));
        assert_eq!(todo, [Do::Park(Beamer1), Do::ScreenLost(Beamer1, "Projector".into())]);
        assert!(rules.look(&look(without, [seen(0, WindowMode::Normal), None])).is_empty());
        let todo = rules.look(&look(both.clone(), [seen(0, WindowMode::Normal), None]));
        let Do::GoHome(Beamer1, place) = &todo[0] else { panic!("{todo:?}") };
        assert_eq!((place.mode, place.screen.as_deref()), (WindowMode::FullScreen, Some("Projector")));
        assert_eq!(titles(&todo), ["Display 1: Projector connected"]);
        // On its way back
        rules.look(&look(both, [seen(0, WindowMode::Normal), None]));
        assert_eq!(rules.document().beamer1.placement.as_ref().unwrap().screen.as_deref(), Some("Projector"));
    }

    #[test]
    fn closed_while_its_screen_is_gone_it_opens_there_again() {
        let both = laptop_and(&["Projector"]);
        let mut rules = rules(both.clone());
        rules.set_mode(SingleScreenMode::Off);
        rules.open(Beamer1);
        rules.look(&look(both.clone(), [seen(1, WindowMode::FullScreen), None]));
        rules.look(&look(laptop_and(&[]), [seen(0, WindowMode::Normal), None]));
        rules.look(&look(laptop_and(&[]), [seen(0, WindowMode::Normal), None]));
        rules.closed(Beamer1);
        rules.look(&look(both, [None, None]));
        let Do::Open(Beamer1, Some(place)) = &rules.open(Beamer1)[0] else { panic!() };
        assert_eq!(place.screen.as_deref(), Some("Projector"));
    }

    #[test]
    fn screens_nobody_uses_are_told() {
        let mut rules = rules(laptop_and(&["TV"]));
        let todo = rules.look(&look(laptop_and(&["TV", "Projector"]), [None, None]));
        assert_eq!(titles(&todo), ["Screen connected: Projector"]);
        let todo = rules.look(&look(laptop_and(&["TV"]), [None, None]));
        assert_eq!(titles(&todo), ["Screen disconnected: Projector"]);
        // The arrangement changed, nothing else
        let moved = vec![screen("Laptop", 1920), screen("TV", 0)];
        assert!(rules.look(&look(moved, [None, None])).is_empty());
        assert!(rules.look(&Look::default()).is_empty(), "no screens at all: they are being rearranged");
    }

    #[test]
    fn one_screen_shows_everyone_in_the_djs_window() {
        let mut rules = rules(laptop_and(&["TV"]));
        rules.assign(1, Some(Beamer1));
        rules.assign(2, Some(Beamer2));
        rules.open(Beamer2);
        let todo = rules.look(&look(laptop_and(&[]), [None, None]));
        assert!(todo.contains(&Do::Close(Beamer2)));
        assert_eq!(titles(&todo), ["Screen disconnected: TV", "Single-screen mode on"]);
        rules.closed(Beamer2);
        assert!(rules.is_single() && rules.open(Beamer1).is_empty());
        assert_eq!(rules.players(), [(Beamer1, vec![1, 2]), (Beamer2, vec![])]);
        assert_eq!((rules.assigned(Beamer1), rules.assigned(Beamer2)), (&[1][..], &[2][..]), "as chosen");
    }

    #[test]
    fn the_game_layer_comes_with_the_song_and_goes_after_the_scores() {
        let mut rules = rules(laptop_and(&[]));
        assert!(rules.is_single());
        rules.state_changed(PlaybackState::Loaded);
        assert!(!rules.has_game_layer());
        assert_eq!(rules.state_changed(PlaybackState::Countdown), [Do::StayHere, Do::Present]);
        assert!(rules.state_changed(PlaybackState::Countdown).is_empty(), "no news");
        rules.state_changed(PlaybackState::Playing);
        rules.back_to_dj();
        assert!(rules.has_game_layer(), "not under the singers");
        // A second screen in mid-song changes nothing until the song is over
        assert_eq!(titles(&rules.look(&look(laptop_and(&["TV"]), [None, None]))), ["Screen connected: TV"]);
        assert!(rules.is_single() && rules.has_game_layer());
        assert_eq!(rules.state_changed(PlaybackState::Score), [Do::ReturnLater]);
        rules.back_to_dj();
        assert!(!rules.has_game_layer());
        let todo = rules.state_changed(PlaybackState::Loaded);
        assert_eq!(titles(&todo), ["Single-screen mode off"]);
        assert!(!rules.is_single());
    }

    #[test]
    fn the_djs_choice_needs_no_message() {
        let mut rules = rules(laptop_and(&["TV"]));
        rules.open(Beamer1);
        assert_eq!(rules.set_mode(SingleScreenMode::On), [Do::StayHere, Do::Close(Beamer1)]);
        assert!(rules.is_single());
        assert_eq!(rules.set_mode(SingleScreenMode::Automatic), [Do::StayHere]);
        assert!(!rules.is_single());
    }

    #[test]
    fn a_player_is_on_one_display_and_needs_a_microphone() {
        let mut rules = rules(laptop_and(&["TV"]));
        for player in [1, 2, 3, 4] {
            rules.assign(player, None);
        }
        rules.assign(3, Some(Beamer1));
        rules.assign(1, Some(Beamer1));
        rules.assign(3, Some(Beamer2));
        assert_eq!((rules.assigned(Beamer1), rules.assigned(Beamer2)), (&[1][..], &[3][..]));
        rules.keep_only(&[3, 4]);
        assert_eq!((rules.assigned(Beamer1), rules.assigned(Beamer2)), (&[][..], &[3][..]));
        rules.assign(3, None);
        assert!(rules.assigned(Beamer2).is_empty());
    }
}
