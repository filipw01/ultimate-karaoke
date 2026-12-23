use uk_core::songbook::PreviewStartReason::{Chorus, MedleyTag, PreviewStartTag, QuarterIn, SongStart};
use uk_core::songbook::preview_clip::{self, sources_of};
use uk_core::songbook::{PreviewMedia, PreviewSource, PreviewStart};
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::{parse_header, parse_notes};

/// #BPM:150 → one beat is 0.1 s; #GAP:10000 → beat 0 sings at 10 s. Lines every 40 beats (4 s).
fn txt(headers: &str, lines: &[&str]) -> String {
    let mut body = vec![];
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            body.push(format!("- {}", i * 40 - 4));
        }
        body.extend(line.split(' ').enumerate().map(|(w, word)| format!(": {} 3 5 {word} ", i * 40 + w * 4)));
    }
    format!("#TITLE:t\n#ARTIST:a\n#BPM:150\n#GAP:10000\n{headers}\n{}\nE\n", body.join("\n")).replace("\n\n", "\n")
}

fn start(txt: &str) -> PreviewStart {
    preview_clip::start(&parse_header(txt), &parse_notes(txt))
}

#[track_caller]
fn assert_sec(expected: f64, start: PreviewStart) {
    assert!((expected - start.song_time_sec).abs() < 5e-4, "expected {expected} s: {start:?}");
}

/// Line 0 at 10 s, each next line 4 s later. The chorus (lines 2–3) comes back as lines 6–7.
const SONG: [&str; 8] = [
    "walking down the street",
    "nothing on my mind",
    "we sing all night long",
    "under the bright lights",
    "talking to a stranger",
    "something in the air",
    "We sing all night long!",
    "under the bright~ lights",
];

#[test]
fn start_the_first_chorus_two_seconds_early() {
    let start = start(&txt("", &SONG));
    assert_eq!(Chorus, start.reason);
    assert_sec(10.0 + 2.0 * 4.0 - 2.0, start);
}

#[test]
fn start_preview_start_tag_wins_over_everything() {
    let start = start(&txt("#PREVIEWSTART:42,5\n#MEDLEYSTARTBEAT:120", &SONG));
    assert_eq!(PreviewStart { song_time_sec: 42.5, reason: PreviewStartTag }, start);
}

#[test]
fn start_preview_start_zero_counts_as_not_set() {
    assert_eq!(Chorus, start(&txt("#PREVIEWSTART:0", &SONG)).reason);
}

#[test]
fn start_medley_tag_before_the_guessed_chorus() {
    let start = start(&txt("#MEDLEYSTARTBEAT:240", &SONG));
    assert_eq!(MedleyTag, start.reason);
    assert_sec(10.0 + 24.0 - 2.0, start);
}

#[test]
fn start_chorus_sung_three_times_the_first_time() {
    let (sing, under) = ("we sing all night long", "under the bright lights");
    let lines = ["one two three four", sing, under, "five six seven eight", sing, under, "nine ten eleven twelve", sing, under];
    assert_sec(10.0 + 4.0 - 2.0, start(&txt("", &lines)));
}

/// As in "Creep": the first chorus has its two lead-in lines the other way round, so the longest exact repeat is the second
/// chorus with the last one. The preview still starts at the first.
#[test]
fn start_first_chorus_ordered_a_little_differently_still_the_first_chorus() {
    let (wish, you) = ("i wish i was special", "you are so very special");
    let (creep, here) = ("but i am a creep", "what am i doing here");
    #[rustfmt::skip]
    let lines = [
        "walking down the street", "nothing on my mind",
        wish, you, creep, here,
        "talking to a stranger", "something in the air",
        you, wish, creep, here,
        "she is running out again",
        you, wish, creep, here,
    ];
    let start = start(&txt("", &lines));
    assert_eq!(Chorus, start.reason);
    assert_sec(10.0 + 2.0 * 4.0 - 2.0, start);
}

/// As in a real song (the words are invented): sung twice at first, three times in a row later: the longest repeat is late.
#[test]
fn start_short_first_chorus_long_repeats_at_the_end_still_the_first_chorus() {
    let (a, b) = ("nie odjedzie czwarty woz", "ta cicha szafa");
    #[rustfmt::skip]
    let lines = [
        "walking down the street", "nothing on my mind",
        a, b,
        "talking to a stranger", "something in the air",
        a, b, a, b, a, b,
        "she is running out again",
        a, b, a, b, a, b,
    ];
    assert_sec(10.0 + 2.0 * 4.0 - 2.0, start(&txt("", &lines)));
}

/// One chorus line in the first verse (under 20 letters) is not where the chorus starts.
#[test]
fn start_a_lone_early_chorus_line_is_no_chorus_yet() {
    let (a, b) = ("nie odjedzie czwarty woz", "ta cicha szafa");
    let lines = ["walking down the street", b, "nothing on my mind", a, b, "talking to a stranger", a, b];
    assert_sec(10.0 + 3.0 * 4.0 - 2.0, start(&txt("", &lines)));
}

#[test]
fn start_short_repeats_are_no_chorus_a_quarter_into_the_sung_part() {
    let lines = ["walking down the street", "oh yeah", "nothing on my mind", "oh yeah", "something in the air"];
    let start = start(&txt("", &lines));
    // Sung from 10 s (beat 0) to 27.5 s (the last note ends at beat 175) → a quarter in.
    assert_eq!(QuarterIn, start.reason);
    assert_sec(10.0 + (27.5 - 10.0) * 0.25, start);
}

#[test]
fn start_chorus_at_the_very_start_not_before_the_song() {
    let lines = ["we sing all night long tonight", "verse line number one", "we sing all night long tonight"];
    assert_sec(0.0, start(&txt("", &lines).replace("#GAP:10000", "#GAP:1000")));
}

#[test]
fn start_never_before_start_tag() {
    assert_sec(30.0, start(&txt("#START:30", &SONG)));
}

#[test]
fn start_the_whole_clip_before_end_tag() {
    // Chorus at 16 s, but #END at 40 s: 30 s from 10 s still fit.
    assert_sec(10.0, start(&txt("#END:40000", &SONG)));
    // Too short for a whole clip: from #START.
    assert_sec(5.0, start(&txt("#START:5\n#END:20000", &SONG)));
}

#[test]
fn start_no_tempo_no_notes_or_relative_the_song_start() {
    let at = |song_time_sec| PreviewStart { song_time_sec, reason: SongStart };
    assert_eq!(at(0.0), start(&txt("", &SONG).replace("#BPM:150\n", "")));
    assert_eq!(at(12.0), start("#TITLE:t\n#ARTIST:a\n#BPM:150\n#START:12\nE\n"));
    assert_eq!(SongStart, start(&txt("#RELATIVE:yes", &SONG)).reason);
}

#[test]
fn start_duet_listens_to_the_first_voice() {
    let first: Vec<String> =
        SONG.iter().enumerate().map(|(i, line)| format!(": {} 3 5 {line}\n- {}", i * 40, i * 40 + 36)).collect();
    let second = "P2\n: 0 3 5 la la la la la la la la la la\n- 36\n: 40 3 5 la la la la la la la la la la\nE\n";
    let txt = format!("#TITLE:t\n#ARTIST:a\n#BPM:150\n#GAP:10000\nP1\n{}\n{second}", first.join("\n"));
    assert_sec(10.0 + 8.0 - 2.0, start(&txt));
}

/// `audio`, `vocals`, `instrumental`, `video`: files; "": it has none.
fn song(audio: &str, vocals: &str, instrumental: &str, video: &str, youtube: &str, video_gap_sec: Option<f64>) -> Song {
    let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    Song {
        id: "x::a".into(),
        source_id: "x".into(),
        title: "t".into(),
        artist: "a".into(),
        bpm: 300.0,
        audio_path: some(audio),
        vocals_path: some(vocals),
        instrumental_path: some(instrumental),
        video_path: some(video),
        youtube_id: some(youtube),
        video_gap_sec,
        ..Song::default()
    }
}

/// "/s/v.mp3+/s/i.mp3", "/s/clip.mp4@12.5", "youtube:abc@12.5": the media and where song time 0 sits in it.
fn describe(source: &PreviewSource) -> String {
    let media = match &source.media {
        PreviewMedia::Files(paths) => paths.join("+"),
        PreviewMedia::YouTube(id) => format!("youtube:{id}"),
    };
    if source.origin_sec > 0.0 { format!("{media}@{}", source.origin_sec) } else { media }
}

fn sources(song: &Song) -> Vec<String> {
    sources_of(song).iter().map(describe).collect()
}

const VOCALS: &str = "/s/v.mp3";
const INSTRUMENTAL: &str = "/s/i.mp3";

#[test]
fn sources_of_the_full_mix_first_then_the_stems_mixed_then_the_rest() {
    let song = song("/s/full.mp3", VOCALS, INSTRUMENTAL, "", "abc", None);
    assert_eq!(["/s/full.mp3", "/s/v.mp3+/s/i.mp3", "youtube:abc", VOCALS, INSTRUMENTAL], sources(&song)[..]);
}

#[test]
fn sources_of_stems_without_a_full_mix_are_mixed_so_the_singing_is_heard() {
    let mixed = ["/s/v.mp3+/s/i.mp3", VOCALS, INSTRUMENTAL];
    assert_eq!(mixed, sources(&song("", VOCALS, INSTRUMENTAL, "", "", None))[..]);
    // #MP3 naming the backing track is no full mix.
    assert_eq!(mixed, sources(&song(INSTRUMENTAL, VOCALS, INSTRUMENTAL, "", "", None))[..]);
    // A vocal file alone is the song's sound (the game plays it so).
    assert_eq!([VOCALS], sources(&song("", VOCALS, "", "", "", None))[..]);
}

#[test]
fn sources_of_video_as_the_sound_starts_at_the_video_gap() {
    assert_eq!(["/s/clip.mp4@12.5", "youtube:abc@12.5"], sources(&song("", "", "", "/s/clip.mp4", "abc", Some(12.5)))[..]);
    assert_eq!(["youtube:abc"], sources(&song("", "", "", "", "abc", Some(-3.0)))[..]);
}

#[test]
fn sources_of_the_instrumental_last_or_nothing() {
    assert_eq!([INSTRUMENTAL], sources(&song("", "", INSTRUMENTAL, "", "", None))[..]);
    // The game plays YouTube's sound here, not the backing track.
    assert_eq!(["youtube:abc", INSTRUMENTAL], sources(&song("", "", INSTRUMENTAL, "", "abc", None))[..]);
    assert!(sources(&song("", "", "", "", "", None)).is_empty());
}

fn attempts(song: &Song, txt: &str) -> Vec<String> {
    let attempts = preview_clip::attempts(song, &parse_header(txt), &parse_notes(txt));
    attempts.iter().map(|a| format!("{} {} {:?}", describe(&a.source), a.file_start_sec(), a.start.reason)).collect()
}

/// As "Stick Wit U": the full mix breaks off after 35 s and the stems are only 35 s long, the chorus at 36 s. The stems are
/// tried next, then the files from the song's start, before there is no preview.
#[test]
fn attempts_every_media_at_the_chorus_then_the_files_from_the_song_start() {
    let song = song("/s/full.mp3", VOCALS, INSTRUMENTAL, "", "abc", None);
    let expected = [
        "/s/full.mp3 16 Chorus",
        "/s/v.mp3+/s/i.mp3 16 Chorus",
        "youtube:abc 16 Chorus",
        "/s/v.mp3 16 Chorus",
        "/s/i.mp3 16 Chorus",
        "/s/full.mp3 0 SongStart",
        "/s/v.mp3+/s/i.mp3 0 SongStart",
        "/s/v.mp3 0 SongStart",
        "/s/i.mp3 0 SongStart",
    ];
    assert_eq!(expected, attempts(&song, &txt("", &SONG))[..]);
}

#[test]
fn attempts_from_the_song_start_anyway_once_each_and_none_without_media() {
    let no_notes = "#TITLE:t\n#ARTIST:a\n#BPM:150\n#START:12\nE\n";
    assert_eq!(["/s/full.mp3 12 SongStart"], attempts(&song("/s/full.mp3", "", "", "", "", None), no_notes)[..]);
    assert!(attempts(&song("", "", "", "", "", None), &txt("", &SONG)).is_empty());
}
