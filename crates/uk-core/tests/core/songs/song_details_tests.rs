use uk_core::songs::{LyricLine, Note, NoteTrack, NoteType, Song};

fn song(gap_ms: f64) -> Song {
    Song {
        id: "a::x".into(),
        source_id: "a".into(),
        title: "T".into(),
        artist: "A".into(),
        bpm: 300.0,
        gap_ms,
        language: Some("English".into()),
        audio_path: Some("/s/a.mp3".into()),
        ..Song::default()
    }
}

fn track(notes: Vec<Note>) -> NoteTrack {
    NoteTrack::new(0, vec![LyricLine::new(0, notes)])
}

fn note(start: i32, length: i32) -> Note {
    Note::new(NoteType::Normal, start, length, 0, "a")
}

mod song_summary_tests {
    use super::*;
    use crate::assert_close;
    use uk_core::songs::{SongSummary, note_name};

    #[test]
    fn note_name_ultra_star_pitch_zero_is_c4() {
        for (us_pitch, name) in [(0, "C4"), (-3, "A3"), (13, "C#5"), (-13, "B2")] {
            assert_eq!(name, note_name(us_pitch));
        }
    }

    #[test]
    fn of_counts_types_and_range_ignoring_rap_and_freestyle() {
        let t = NoteTrack::new(
            0,
            vec![
                LyricLine::new(0, vec![Note::new(NoteType::Normal, 0, 4, -5, "a"), Note::new(NoteType::Golden, 4, 4, 7, "b")]),
                LyricLine::new(
                    10,
                    vec![Note::new(NoteType::Rap, 10, 2, 30, "c"), Note::new(NoteType::Freestyle, 12, 2, -20, "d")],
                ),
            ],
        );

        let s = SongSummary::of(&song(1000.0), &[t]);

        assert_eq!((2, 4, 1, 1), (s.phrases, s.notes, s.rap_notes, s.freestyle_notes));
        assert_close(4.0 / 10.0, s.golden_share, 6); // golden 4 of 10 scorable beats (4 + 4 + rap 2)
        assert_eq!((Some("G3"), Some("G4")), (s.lowest_note.as_deref(), s.highest_note.as_deref()));
        assert!(!s.is_duet());
    }

    #[test]
    fn of_singing_ends_at_the_last_note_in_seconds() {
        // BPM 300: a beat is 60 / 1200 = 0.05 s; last note ends at beat 20 → 1.0 s + gap 1.0 s.
        let s = SongSummary::of(&song(1000.0), &[track(vec![note(0, 20)])]);

        assert_close(2.0, s.singing_ends_sec, 6);
    }

    #[test]
    fn of_two_tracks_is_a_duet() {
        assert!(SongSummary::of(&song(1000.0), &[track(vec![note(0, 1)]), track(vec![note(2, 1)])]).is_duet());
    }
}

mod song_check_tests {
    use super::*;
    use uk_core::songs::{FileExistence, problems};

    struct Files(&'static [&'static str]);

    impl FileExistence for Files {
        fn exists(&self, path: &str) -> bool {
            self.0.contains(&path)
        }

        fn read_text(&self, _: &str) -> Option<String> {
            None
        }
    }

    const AUDIO: Files = Files(&["/s/a.mp3"]);

    fn contains(problems: &[String], problem: &str) -> bool {
        problems.iter().any(|p| p == problem)
    }

    #[test]
    fn clean_song_has_no_problems() {
        assert!(problems(&song(0.0), Some(&[track(vec![note(0, 4)])]), &AUDIO).is_empty());
    }

    #[test]
    fn missing_cover_is_reported_by_file_name() {
        let song = Song { cover_path: Some("/s/c.jpg".into()), ..song(0.0) };
        assert!(contains(&problems(&song, None, &AUDIO), "Cover not found: c.jpg"));
    }

    #[test]
    fn missing_audio_is_reported_once() {
        let p = problems(&song(0.0), None, &Files(&[]));

        assert_eq!(1, p.iter().filter(|p| p.contains("a.mp3")).count());
    }

    #[test]
    fn video_gap_without_video() {
        let song = Song { video_gap_sec: Some(1.5), ..song(0.0) };
        assert!(contains(&problems(&song, None, &AUDIO), "#VIDEOGAP is set, but the song has no video"));
    }

    #[test]
    fn no_language() {
        let song = Song { language: None, ..song(0.0) };
        assert!(problems(&song, None, &AUDIO).iter().any(|p| p.starts_with("No #LANGUAGE")));
    }

    #[test]
    fn overlapping_and_zero_length_notes() {
        let t = track(vec![note(0, 4), note(2, 4), note(8, 0)]);

        let p = problems(&song(0.0), Some(&[t]), &AUDIO);

        assert!(contains(&p, "Notes overlap at beat 2"));
        assert!(contains(&p, "1 note has length 0"));
    }

    /// Not in C#: the first three overlaps are listed, the rest counted.
    #[test]
    fn many_overlaps_are_counted() {
        let t = track((0..6).map(|i| note(i * 2, 3)).collect());

        assert_eq!(vec!["Notes overlap at beat 2, 4, 6 and 2 more"], problems(&song(0.0), Some(&[t]), &AUDIO));
    }

    #[test]
    fn start_after_the_last_note() {
        // Last note ends at beat 4 = 0.2 s.
        let song = Song { start_sec: Some(5.0), ..song(0.0) };
        assert!(contains(
            &problems(&song, Some(&[track(vec![note(0, 4)])]), &AUDIO),
            "#START is after the last note — nothing is sung"
        ));
    }
}
