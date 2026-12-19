//! When the game fills the window, without a window. After Ultrastar DJ's single-screen mode in `DisplayService`, which has
//! no tests of its own.

use std::time::{Duration, Instant};

use uk_core::playback::PlaybackState;

/// The scores stay in front this long (they count up for about 4 s), unless a click or a key goes back earlier.
const SCORES_IN_FRONT: Duration = Duration::from_secs(14);

#[derive(Debug, Default)]
pub struct Rules {
    state: PlaybackState,
    is_up: bool,
    /// When the scores have been in front for long enough.
    return_at: Option<Instant>,
}

impl Rules {
    pub fn state(&self) -> PlaybackState {
        self.state
    }

    /// The game fills the window.
    pub fn is_up(&self) -> bool {
        self.is_up
    }

    /// When [`pass`](Self::pass) has something to do.
    pub fn return_at(&self) -> Option<Instant> {
        self.return_at
    }

    /// True: the game comes up, or goes on with the next thing, so the window belongs in front.
    pub fn state_changed(&mut self, state: PlaybackState, now: Instant) -> bool {
        if std::mem::replace(&mut self.state, state) == state {
            return false;
        }
        self.return_at = None;
        match state {
            PlaybackState::Preview | PlaybackState::Countdown => self.is_up = true,
            PlaybackState::Score if self.is_up => self.return_at = Some(now + SCORES_IN_FRONT),
            PlaybackState::Idle | PlaybackState::Loaded => self.is_up = false,
            _ => {}
        }
        matches!(state, PlaybackState::Preview | PlaybackState::Countdown)
    }

    pub fn pass(&mut self, now: Instant) {
        if self.return_at.is_some_and(|at| at <= now) {
            self.back_to_tv();
        }
    }

    /// The host has seen enough of the scores, or their time is over. Never from under the singers.
    pub fn back_to_tv(&mut self) {
        use PlaybackState::{Countdown, Paused, Playing, Preview};
        if !matches!(self.state, Preview | Countdown | Playing | Paused) {
            self.is_up = false;
            self.return_at = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_comes_with_the_song_and_goes_after_the_scores() {
        let (mut rules, now) = (Rules::default(), Instant::now());
        assert!(!rules.state_changed(PlaybackState::Loaded, now) && !rules.is_up());
        assert!(rules.state_changed(PlaybackState::Countdown, now) && rules.is_up());
        assert!(!rules.state_changed(PlaybackState::Countdown, now), "no news");
        assert!(!rules.state_changed(PlaybackState::Playing, now));
        rules.back_to_tv();
        assert!(rules.is_up(), "not from under the singers");

        rules.state_changed(PlaybackState::Score, now);
        rules.pass(now + SCORES_IN_FRONT - Duration::from_millis(1));
        assert!(rules.is_up());
        rules.pass(rules.return_at().unwrap());
        assert!(!rules.is_up() && rules.return_at().is_none());
    }

    #[test]
    fn played_again_from_the_scores_it_stays() {
        let (mut rules, now) = (Rules::default(), Instant::now());
        for state in [PlaybackState::Preview, PlaybackState::Countdown, PlaybackState::Playing, PlaybackState::Score] {
            rules.state_changed(state, now);
        }
        rules.state_changed(PlaybackState::Countdown, now);
        rules.pass(now + 2 * SCORES_IN_FRONT);
        assert!(rules.is_up());
    }

    #[test]
    fn a_click_on_the_scores_or_home_goes_back_at_once() {
        let (mut rules, now) = (Rules::default(), Instant::now());
        rules.state_changed(PlaybackState::Countdown, now);
        rules.state_changed(PlaybackState::Score, now);
        rules.back_to_tv();
        assert!(!rules.is_up());
        rules.state_changed(PlaybackState::Preview, now);
        rules.state_changed(PlaybackState::Loaded, now);
        assert!(!rules.is_up());
    }
}
