//! How late a voice is heard, measured on a chart with a voice that is late by a known time.

use uk_app::hearing::{Hearing, ToneLateness};
use uk_audio::mics::MicPace;
use uk_core::songs::NoteTrack;
use uk_core::songs::ultrastar_parser::parse_notes;

const BPM: f64 = 150.0;
/// A beat lasts 100 ms. The last pitched note has the pitch of the one right before it; the rap has none.
const NOTES: &str = "#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:150\n#GAP:0\n: 10 8 0 la\n* 20 8 4 la\n: 28 8 7 la\n- 38\n: 40 8 2 la\n: 48 8 2 la\nR 60 4 0 la\nF 70 4 9 la\nE\n";
const PASS_SEC: f64 = 0.016;

fn track() -> NoteTrack {
    parse_notes(NOTES).remove(0)
}

/// What is sung at a time, an octave lower than written.
fn voice(track: &NoteTrack, sec: f64) -> f64 {
    let beat = (sec * 10.0).floor() as i32;
    track.all_notes().find(|n| (n.start_beat..n.end_beat()).contains(&beat)).map_or(-1.0, |n| f64::from(n.us_pitch) + 48.0)
}

struct Listener {
    lateness: ToneLateness,
    track: NoteTrack,
}

impl Listener {
    fn new() -> Self {
        let track = track();
        Self { lateness: ToneLateness::new(&track, BPM, 0.0), track }
    }

    fn hear(&mut self, from_sec: f64, to_sec: f64, late_sec: f64) {
        for pass in 0..((to_sec - from_sec) / PASS_SEC) as u32 {
            let sec = from_sec + f64::from(pass) * PASS_SEC;
            self.lateness.pass(sec, 1.0, voice(&self.track, sec - late_sec));
        }
    }

    fn result(&self) -> Hearing {
        self.lateness.result(MicPace::default())
    }
}

#[test]
fn a_late_voice_is_late_by_so_much() {
    for late_ms in [30.0, 100.0, 250.0] {
        let mut listener = Listener::new();
        listener.hear(0.0, 9.0, late_ms / 1e3);
        let Hearing { tones, not_heard, median_ms, highest_ms, .. } = listener.result();
        // Not the note that follows one of the same pitch, not the rap, not the freestyle note.
        assert_eq!((4, 0), (tones, not_heard), "{late_ms} ms");
        let pass_ms = PASS_SEC * 1e3;
        assert!((late_ms - 0.1..=late_ms + pass_ms).contains(&median_ms), "{median_ms} of {late_ms} ms");
        assert!((median_ms..=late_ms + pass_ms).contains(&highest_ms), "{highest_ms} of {late_ms} ms");
    }
}

#[test]
fn one_late_tone_is_the_highest_and_not_the_median() {
    let mut listener = Listener::new();
    listener.hear(0.0, 3.9, 0.1);
    listener.hear(3.9, 9.0, 0.3);
    let Hearing { tones, median_ms, highest_ms, .. } = listener.result();
    assert_eq!(4, tones);
    assert!((99.9..117.0).contains(&median_ms) && (299.9..317.0).contains(&highest_ms), "{median_ms} {highest_ms}");
}

#[test]
fn what_never_comes_is_not_heard() {
    let mut listener = Listener::new();
    for pass in 0..600 {
        listener.lateness.pass(f64::from(pass) * PASS_SEC, 1.0, -1.0);
    }
    assert_eq!(Hearing { not_heard: 5, ..Hearing::default() }, listener.result());
}

#[test]
fn a_skip_is_nobodys_fault() {
    let mut listener = Listener::new();
    listener.hear(0.0, 2.05, 0.1);
    assert_eq!(1, listener.result().tones);
    // The second note has begun and is not heard yet; the third is jumped over.
    listener.lateness.skipped();
    listener.hear(3.5, 9.0, 0.1);
    let Hearing { tones, not_heard, highest_ms, .. } = listener.result();
    assert_eq!((2, 0), (tones, not_heard));
    assert!(highest_ms < 117.0, "{highest_ms}");
}

#[test]
fn at_half_speed_it_is_still_real_time() {
    let mut listener = Listener::new();
    for pass in 0..1200 {
        let sec = f64::from(pass) * PASS_SEC / 2.0;
        listener.lateness.pass(sec, 0.5, voice(&listener.track, sec - 0.1 / 2.0));
    }
    let Hearing { tones, median_ms, .. } = listener.result();
    assert_eq!(4, tones);
    assert!((99.9..117.0).contains(&median_ms), "{median_ms}");
}
