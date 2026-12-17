//! What was heard of the song at a moment of the clock, also a little in the past.

use uk_audio::editor::PlaybackPosition;

#[derive(Debug, Clone, Copy, Default)]
pub struct Heard {
    now: Option<Stretch>,
    /// Before the last jump: what is sung is compared with what was heard some 200 ms ago.
    before: Option<Stretch>,
}

/// From one jump to the next.
#[derive(Debug, Clone, Copy)]
struct Stretch {
    first: PlaybackPosition,
    last: PlaybackPosition,
}

impl Heard {
    pub fn is_at(&mut self, position: PlaybackPosition) {
        match &mut self.now {
            Some(now) if now.last.jump == position.jump => now.last = position,
            now => self.before = now.replace(Stretch { first: position, last: position }),
        }
    }

    /// Seconds of the song; `None` if it did not play then, as in a lead-in before its start.
    pub fn at_us(&self, us: f64) -> Option<f64> {
        let now = self.now?;
        let sec = if us >= now.last.jump_at_us { now.at_us(us) } else { self.before?.at_us(us) };
        sec.filter(|sec| *sec >= 0.0)
    }
}

impl Stretch {
    /// Like [`PlaybackPosition::position_at`], which only looks ahead.
    fn at_us(&self, us: f64) -> Option<f64> {
        let Self { first, last } = self;
        if last.speed <= 0.0 {
            return None;
        }
        if us >= last.at_us {
            return Some(last.position_at(us));
        }
        let position_sec = last.position_sec - (last.at_us - us) / 1e6 * last.speed;
        let length_sec = last.loop_end_sec - last.loop_start_sec;
        let straight_on_sec = first.position_sec + (last.at_us - first.at_us) / 1e6 * last.speed;
        let went_round = length_sec > 0.0 && straight_on_sec >= last.loop_end_sec;
        Some(if went_round && position_sec < last.loop_start_sec { position_sec + length_sec } else { position_sec })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(at_sec: f64, position_sec: f64, jump: u32, jump_at_sec: f64) -> PlaybackPosition {
        PlaybackPosition {
            at_us: at_sec * 1e6,
            position_sec,
            speed: 1.0,
            jump,
            jump_at_us: jump_at_sec * 1e6,
            ..Default::default()
        }
    }

    #[test]
    fn looks_back_over_a_jump() {
        let mut heard = Heard::default();
        assert_eq!(None, heard.at_us(1e6));
        heard.is_at(playing(10.0, 3.0, 1, 7.0));
        heard.is_at(playing(11.0, 50.0, 2, 10.9));
        assert_eq!(Some(50.5), heard.at_us(11.5e6));
        assert_eq!(Some(3.5), heard.at_us(10.5e6), "before the jump");
        heard.is_at(PlaybackPosition { speed: 0.0, ..playing(12.0, 51.0, 3, 12.0) });
        assert_eq!(None, heard.at_us(12.1e6), "paused");
        assert_eq!(Some(50.75), heard.at_us(11.75e6), "just before the pause");
    }

    #[test]
    fn looks_back_over_the_loops_seam() {
        let around = |began_sec, position_sec| {
            let mut heard = Heard::default();
            for (at_sec, position_sec) in [(began_sec, position_sec), (20.0, 4.25)] {
                let p = playing(at_sec, position_sec, 1, began_sec);
                heard.is_at(PlaybackPosition { loop_start_sec: 4.0, loop_end_sec: 6.0, ..p });
            }
            heard.at_us(19.5e6)
        };
        assert_eq!(Some(5.75), around(18.5, 4.75), "the end of the round before");
        assert_eq!(Some(3.75), around(19.25, 3.5), "it came from before the loop");
    }
}
