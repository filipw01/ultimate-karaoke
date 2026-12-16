mod beat_math_tests {
    use crate::assert_close;
    use uk_core::timing::beat_math::{beat_at, beat_length_sec, ms_to_beats, seconds_at};

    #[test]
    fn bpm_is_quadrupled() {
        // #BPM:120 → 480 beats/min → 125 ms per beat
        assert_close(0.125, beat_length_sec(120.0), 9);
        assert_close(1.0, ms_to_beats(120.0, 125.0), 9);
    }

    #[test]
    fn beat_at_is_negative_before_gap() {
        assert!(beat_at(1.0, 120.0, 2000.0) < 0.0);
        assert_close(0.0, beat_at(2.0, 120.0, 2000.0), 9);
    }

    #[test]
    fn seconds_at_round_trips_beat_at() {
        let sec = seconds_at(37.0, 300.5, 16528.0);
        assert_close(37.0, beat_at(sec, 300.5, 16528.0), 6);
    }
}

mod pitch_matching_tests {
    use crate::assert_close;
    use uk_core::game::Difficulty;
    use uk_core::game::pitch_matching::{hz_to_midi, matches, octave_distance, wrap_to_target_octave};

    #[test]
    fn matches_hard_is_octave_invariant_and_exact() {
        for (midi, target, expected) in [
            (60.0, 0, true),  // C4 vs C4
            (72.0, 0, true),  // octave above still matches
            (48.0, 0, true),  // octave below
            (61.0, 0, false), // semitone off on Hard
            (-1.0, 0, false), // silence
        ] {
            assert_eq!(expected, matches(midi, target, Difficulty::Hard.tolerance_semitones()), "{midi}");
        }
    }

    #[test]
    fn matches_easy_allows_two_semitones() {
        assert!(matches(62.0, 0, Difficulty::Easy.tolerance_semitones()));
        assert!(!matches(63.0, 0, Difficulty::Easy.tolerance_semitones()));
    }

    #[test]
    fn octave_distance_folds_to_six_max() {
        assert_eq!(1.0, octave_distance(60.0 + 11.0, 0));
        assert_eq!(6.0, octave_distance(60.0 + 6.0, 0));
    }

    #[test]
    fn wrap_to_target_octave_lands_within_six_semitones() {
        let wrapped = wrap_to_target_octave(60.0 + 26.0, 0);
        assert!((-6.0..=6.0).contains(&wrapped));
        assert_eq!(2.0, wrapped);
    }

    #[test]
    fn hz_to_midi_a4_is_69() {
        assert_close(69.0, hz_to_midi(440.0), 9);
        assert_close(60.0, hz_to_midi(261.6256), 3);
    }
}

mod pitch_ring_buffer_tests {
    use uk_core::game::PitchRingBuffer;

    #[test]
    fn median_rejects_single_spike() {
        let mut b = PitchRingBuffer::new(5);
        for note in [60.0, 60.0, 84.0, 60.0, 60.0] {
            b.push(note);
        }

        assert_eq!(60.0, b.median());
    }

    #[test]
    fn median_ignores_silence_samples() {
        let mut b = PitchRingBuffer::new(5);
        b.push(-1.0);
        b.push(62.0);
        b.push(-1.0);

        assert_eq!(62.0, b.median());
    }

    #[test]
    fn median_empty_or_all_silent_is_minus_one() {
        let mut b = PitchRingBuffer::new(3);
        assert_eq!(-1.0, b.median());
        b.push(-1.0);
        assert_eq!(-1.0, b.median());
    }

    #[test]
    fn reset_clears_history() {
        let mut b = PitchRingBuffer::new(3);
        b.push(60.0);
        b.reset();
        assert_eq!(-1.0, b.median());
    }
}

mod note_lane_geometry_tests {
    use uk_core::game::note_lane_geometry::{LineTiming, active_line, pitch_to_row, row_count};
    use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType};

    #[test]
    fn row_count_shrinks_for_three_or_more_players() {
        for (players, rows) in [(1, 16), (2, 16), (3, 12), (4, 12)] {
            assert_eq!(rows, row_count(players), "{players} players");
        }
    }

    #[test]
    fn pitch_to_row_higher_pitch_is_higher_on_screen() {
        let low = pitch_to_row(0, 4.0, 16);
        let high = pitch_to_row(6, 4.0, 16);
        assert!(high < low, "row 0 is the top");
    }

    #[test]
    fn pitch_to_row_wraps_octaves_into_window() {
        let in_window = pitch_to_row(2, 0.0, 12);
        let octave_up = pitch_to_row(14, 0.0, 12);
        assert_eq!(in_window, octave_up);
        assert!((0..=11).contains(&pitch_to_row(40, 0.0, 12)));
    }

    /// A track of one-note phrases of 4 beats, starting at these beats.
    fn phrases_at(starts: &[i32]) -> NoteTrack {
        NoteTrack::new(0, starts.iter().map(|&b| LyricLine::new(b, vec![Note::new(NoteType::Normal, b, 4, 0, "a")])).collect())
    }

    /// The first beat of the phrase shown.
    fn shown(track: &NoteTrack, beat: f64, timing: LineTiming) -> Option<i32> {
        active_line(track, beat, timing).map(|l| l.start_beat)
    }

    const LEAD_IN: LineTiming = LineTiming { extend_beats: 0.0, lead_in_beats: Some(20.0) };

    #[test]
    fn active_line_picks_containing_then_upcoming() {
        let t = phrases_at(&[0, 20]);

        assert_eq!(Some(0), shown(&t, 2.0, LineTiming::default()));
        assert_eq!(Some(20), shown(&t, 10.0, LineTiming::default())); // gap → next upcoming
        assert_eq!(Some(20), shown(&t, 99.0, LineTiming::default())); // past the end → last
    }

    #[test]
    fn active_line_extension_ends_when_the_next_phrase_starts() {
        let t = phrases_at(&[0, 8]);
        let extended = LineTiming { extend_beats: 10.0, lead_in_beats: None };

        // gap = 4 beats → the whole gap of the 10 requested; the next phrase shows by its first note at the latest
        assert_eq!(Some(0), shown(&t, 7.9, extended));
        assert_eq!(Some(8), shown(&t, 8.1, extended));
    }

    // Duets: a voice that is silent for a long stretch must not show its next phrase the whole time (in "Shallow" the
    // second voice showed Lady Gaga's first phrase — same melody as Bradley Cooper's — while he sang).

    #[test]
    fn active_line_lead_in_next_phrase_far_away_shows_nothing() {
        assert_eq!(None, shown(&phrases_at(&[0, 100]), 30.0, LEAD_IN));
    }

    #[test]
    fn active_line_lead_in_next_phrase_close_shows_it() {
        assert_eq!(Some(100), shown(&phrases_at(&[0, 100]), 85.0, LEAD_IN));
    }

    #[test]
    fn active_line_lead_in_before_the_first_phrase_shows_nothing_until_close() {
        let t = phrases_at(&[200]);
        assert_eq!(None, shown(&t, 0.0, LEAD_IN));
        assert_eq!(Some(200), shown(&t, 185.0, LEAD_IN));
    }

    #[test]
    fn active_line_lead_in_during_a_phrase_shows_it() {
        assert_eq!(Some(0), shown(&phrases_at(&[0, 100]), 2.0, LEAD_IN));
    }

    #[test]
    fn active_line_lead_in_after_the_last_phrase_shows_nothing() {
        assert_eq!(None, shown(&phrases_at(&[0, 100]), 150.0, LEAD_IN));
    }
}
