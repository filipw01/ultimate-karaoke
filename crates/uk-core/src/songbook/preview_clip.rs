//! Guests' and the host's phone's song previews: which part of the song, made from which media. The app reads the files and
//! runs ffmpeg.

use std::collections::HashSet;

use crate::casing::{eq_ignore_case, is_letter_or_digit, lower};
use crate::songs::ultrastar_parser::SongHeader;
use crate::songs::{LyricLine, NoteTrack, Song};
use crate::timing::beat_math::seconds_at;

/// How long a preview plays.
pub const LENGTH_SEC: f64 = 30.0;

/// Before a chorus or a medley start: its run-up and first word are heard too.
const LEAD_IN_SEC: f64 = 2.0;
/// Repeated lyrics shorter than this, in letters, are no chorus ("oh oh", "yeah yeah").
const MIN_CHORUS_LETTERS: usize = 20;
/// Lyrics without a repeat: this share into the sung part (UltraStar Deluxe starts its previews a quarter into the song).
const FALLBACK_SHARE: f64 = 0.25;

/// Why a phone preview starts where it does: for the log and the tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewStartReason {
    /// The file's `#PREVIEWSTART`.
    PreviewStartTag,
    /// Shortly before the file's `#MEDLEYSTARTBEAT` (the part made for medleys, usually the chorus).
    MedleyTag,
    /// Shortly before the first chorus: the lines of the longest run of lyric lines sung again later.
    Chorus,
    /// No repeated lyrics: a quarter into the sung part.
    QuarterIn,
    /// Nothing to go by (no notes, no tempo): the start of the song.
    SongStart,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewStart {
    /// On the song's own timeline: 0 is the start of its audio, the time `#GAP` and the notes are counted from.
    pub song_time_sec: f64,
    pub reason: PreviewStartReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewMedia {
    /// Local files: one, or a vocal and an instrumental stem that are mixed.
    Files(Vec<String>),
    /// The sound of the song's YouTube video, by its id.
    YouTube(String),
}

/// What a phone preview is made from.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewSource {
    pub media: PreviewMedia,
    /// Where song time 0 sits in that media: a video that is the song's sound starts the song at `#VIDEOGAP`.
    pub origin_sec: f64,
}

/// One way to make a song's preview: from this media, at this part of the song.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewAttempt {
    pub source: PreviewSource,
    pub start: PreviewStart,
}

impl PreviewAttempt {
    /// Where the clip starts in the source's media.
    pub fn file_start_sec(&self) -> f64 {
        self.start.song_time_sec + self.source.origin_sec
    }
}

/// Where the preview starts: `#PREVIEWSTART`, else shortly before `#MEDLEYSTARTBEAT`, else shortly before the first chorus
/// (first voice: the lines of the longest run of lyric lines sung again later, from the earliest block with half of them),
/// else a quarter into the sung part. Never before `#START`, and the whole clip before `#END` where the song is long
/// enough.
pub fn start(header: &SongHeader, tracks: &[NoteTrack]) -> PreviewStart {
    let song_start_sec = song_start_sec(header);
    let chosen = choose(header, tracks, song_start_sec);
    PreviewStart { song_time_sec: fit(chosen.song_time_sec, song_start_sec, header.end_ms), ..chosen }
}

/// Every way to make the preview of a checked song ([`validate`](crate::songs::validate): missing files already
/// removed), best first: each of [`sources_of`] at [`start`], then the local files again from the song's start (`#START`):
/// a damaged file that breaks off, or a stem that ends early, still has its beginning. Empty when there is nothing to
/// play. The app takes the first one that gives a clip.
pub fn attempts(song: &Song, header: &SongHeader, tracks: &[NoteTrack]) -> Vec<PreviewAttempt> {
    let sources = sources_of(song);
    let start = start(header, tracks);
    let from_the_start = PreviewStart { song_time_sec: song_start_sec(header), reason: PreviewStartReason::SongStart };
    let is_file = |s: &&PreviewSource| matches!(s.media, PreviewMedia::Files(_));
    let again: Vec<PreviewAttempt> = if start.song_time_sec > from_the_start.song_time_sec {
        sources.iter().filter(is_file).map(|s| PreviewAttempt { source: s.clone(), start: from_the_start }).collect()
    } else {
        vec![]
    };
    sources.into_iter().map(|source| PreviewAttempt { source, start }).chain(again).collect()
}

/// The media a checked song's preview can be made from, best first, so that the singing is heard: the full mix (`#MP3`);
/// the vocal stem mixed with the instrumental (a vocal file alone is the song's sound, as in the game); the local video's
/// sound (before YouTube: no lookup, no download); the YouTube video's; then, should all of these fail, the vocals alone
/// and the instrumental alone.
pub fn sources_of(song: &Song) -> Vec<PreviewSource> {
    let (audio, vocals) = (present(&song.audio_path), present(&song.vocals_path));
    let instrumental = present(&song.instrumental_path);
    let video_gap_sec = song.video_gap_sec.unwrap_or(0.0).max(0.0);
    let files = |paths: &[&str], origin_sec| PreviewSource {
        media: PreviewMedia::Files(paths.iter().map(|path| (*path).to_owned()).collect()),
        origin_sec,
    };
    let mut sources = vec![];

    // #MP3 is the full mix, unless a chart points it at the backing track it also names as #INSTRUMENTAL.
    if let Some(audio) = audio
        && !instrumental.is_some_and(|i| eq_ignore_case(i, audio))
    {
        sources.push(files(&[audio], 0.0));
    }

    match (vocals, instrumental) {
        (Some(vocals), Some(instrumental)) => sources.push(files(&[vocals, instrumental], 0.0)),
        (Some(vocals), None) => sources.push(files(&[vocals], 0.0)),
        _ => {}
    }

    if let Some(video) = present(&song.video_path) {
        sources.push(files(&[video], video_gap_sec));
    }

    if let Some(id) = present(&song.youtube_id) {
        sources.push(PreviewSource { media: PreviewMedia::YouTube(id.to_owned()), origin_sec: video_gap_sec });
    }

    // Half the song is still a preview.
    if let Some(instrumental) = instrumental {
        sources.extend(vocals.map(|vocals| files(&[vocals], 0.0)));
        sources.push(files(&[instrumental], 0.0));
    }

    sources
}

fn present(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|v| !v.is_empty())
}

fn song_start_sec(header: &SongHeader) -> f64 {
    header.start_sec.unwrap_or(0.0).max(0.0)
}

fn choose(header: &SongHeader, tracks: &[NoteTrack], song_start_sec: f64) -> PreviewStart {
    use PreviewStartReason::{Chorus, MedleyTag, PreviewStartTag, QuarterIn, SongStart};
    let at = |song_time_sec, reason| PreviewStart { song_time_sec, reason };
    if let Some(preview_sec) = header.preview_start_sec.filter(|sec| *sec > 0.0) {
        return at(preview_sec, PreviewStartTag);
    }

    // Beats need the tempo; #RELATIVE files count beats per line, so no beat there is a time in the song.
    let Some(bpm) = header.bpm.filter(|bpm| *bpm > 0.0 && !header.relative) else {
        return at(song_start_sec, SongStart);
    };
    let sec = |beat: i32| seconds_at(beat.into(), bpm, header.gap_ms.unwrap_or(0.0));
    if let Some(medley_beat) = header.medley_start_beat {
        return at(sec(medley_beat) - LEAD_IN_SEC, MedleyTag);
    }

    let first_voice = tracks.iter().find(|t| t.player == 0).or(tracks.first());
    let lines = first_voice.map_or(&[][..], |t| &t.lines);
    let (Some(first_beat), Some(last_beat)) =
        (lines.iter().map(LyricLine::first_note_beat).min(), lines.iter().map(LyricLine::end_beat).max())
    else {
        return at(song_start_sec, SongStart);
    };
    match chorus_line(lines) {
        Some(chorus) => at(sec(lines[chorus].first_note_beat()) - LEAD_IN_SEC, Chorus),
        None => at(sec(first_beat) + (sec(last_beat) - sec(first_beat)) * FALLBACK_SHARE, QuarterIn),
    }
}

/// Inside the part the game plays: not before #START, and the whole clip before #END where the song is long enough.
fn fit(start_sec: f64, song_start_sec: f64, end_ms: Option<f64>) -> f64 {
    let latest_sec = end_ms.filter(|end| *end > 0.0).map_or(f64::INFINITY, |end| end / 1000.0 - LENGTH_SEC);
    start_sec.min(latest_sec).max(song_start_sec)
}

/// The first line of the first chorus. The longest run of lyric lines (counted in letters) that is sung again later says
/// which lines are the chorus; it starts at the earliest block of consecutive chorus lines that has at least half of the
/// chorus's different lines (and [`MIN_CHORUS_LETTERS`]). The first chorus is often ordered a little differently ("Creep":
/// its two lead-in lines swap after the first) or shorter than the repeats at the end.
fn chorus_line(lines: &[LyricLine]) -> Option<usize> {
    let texts: Vec<Vec<char>> = lines.iter().map(letters).collect();
    let mut best = 0..0;
    let mut best_letters = 0;
    for first in 0..texts.len() {
        for again in first + 1..texts.len() {
            // The run starting at `first`, sung again from `again` (the two runs do not overlap).
            let pairs = texts[first..again].iter().zip(&texts[again..]);
            let run = pairs.take_while(|(a, b)| !a.is_empty() && a == b);
            let (length, letters) = run.fold((0, 0), |(length, letters), (a, _)| (length + 1, letters + a.len()));
            if letters > best_letters {
                (best, best_letters) = (first..first + length, letters);
            }
        }
    }

    if best_letters < MIN_CHORUS_LETTERS {
        return None;
    }

    let chorus: HashSet<&[char]> = texts[best.clone()].iter().map(Vec::as_slice).collect();
    let is_first_chorus = |first: &usize| {
        let block = texts[*first..].iter().take_while(|text| chorus.contains(text.as_slice()));
        let (mut sung, mut letters) = (HashSet::new(), 0);
        for text in block {
            sung.insert(text);
            letters += text.len();
        }
        letters >= MIN_CHORUS_LETTERS && sung.len() * 2 >= chorus.len()
    };
    Some((0..best.start).find(is_first_chorus).unwrap_or(best.start))
}

/// A line's words as lower-case letters and digits: "Let it go, let it go!" and "let it go let it go~" are the same line.
/// Spacing, punctuation and UltraStar's "~" (a held vowel) differ between repeats.
fn letters(line: &LyricLine) -> Vec<char> {
    line.notes.iter().flat_map(|note| note.syllable.chars()).filter(|c| is_letter_or_digit(*c)).map(lower).collect()
}
