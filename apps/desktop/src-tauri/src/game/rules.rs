//! When the game fills the window, without a window. After Ultrastar DJ's single-screen mode in `DisplayService`, which has
//! no tests of its own, but the result has no timer: it stays until somebody closes it (docs/ui, rule 14).

use uk_core::playback::PlaybackState;

#[derive(Debug, Default)]
pub struct Rules {
    state: PlaybackState,
    is_up: bool,
}

impl Rules {
    pub fn state(&self) -> PlaybackState {
        self.state
    }

    /// The game fills the window.
    pub fn is_up(&self) -> bool {
        self.is_up
    }

    /// `result_open`: the stage's. True: the game comes up, or goes on with the next thing, so the window belongs in front.
    pub fn stage_changed(&mut self, state: PlaybackState, result_open: bool) -> bool {
        use PlaybackState::{Countdown, Idle, Loaded, Score};
        let is_news = std::mem::replace(&mut self.state, state) != state;
        match state {
            Countdown => self.is_up = true,
            Score => self.is_up &= result_open,
            Idle | Loaded => self.is_up = false,
            _ => {}
        }
        is_news && state == Countdown
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use uk_core::playback::keep_screens_awake;

    use super::*;

    fn sung() -> Rules {
        let mut rules = Rules::default();
        assert!(!rules.stage_changed(PlaybackState::Loaded, false) && !rules.is_up());
        assert!(rules.stage_changed(PlaybackState::Countdown, false) && rules.is_up());
        assert!(!rules.stage_changed(PlaybackState::Countdown, false), "no news");
        assert!(!rules.stage_changed(PlaybackState::Playing, false) && rules.is_up());
        assert!(!rules.stage_changed(PlaybackState::Score, true) && rules.is_up());
        rules
    }

    #[test]
    fn the_result_stays_until_it_is_closed_and_the_screen_stays_awake() {
        let mut rules = sung();
        for _ in 0..1000 {
            rules.stage_changed(PlaybackState::Score, true);
        }
        assert!(rules.is_up());
        assert!(keep_screens_awake(rules.state(), rules.is_up(), TimeDelta::days(1)));
        rules.stage_changed(PlaybackState::Score, false);
        assert!(!rules.is_up());
        assert!(!keep_screens_awake(rules.state(), rules.is_up(), TimeDelta::days(1)));
    }

    #[test]
    fn the_next_song_closes_it() {
        for state in [PlaybackState::Idle, PlaybackState::Loaded] {
            let mut rules = sung();
            rules.stage_changed(state, false);
            assert!(!rules.is_up());
        }
        let mut again = sung();
        assert!(again.stage_changed(PlaybackState::Countdown, false) && again.is_up(), "played again");
    }
}
