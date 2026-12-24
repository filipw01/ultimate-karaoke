use super::repository::file_name;
use super::{FileExistence, NoteTrack, Song, validate};
use crate::localization::text;
use crate::timing::beat_math;

/// Enough to locate the overlaps in an editor; the rest are counted.
const MAX_OVERLAPS_LISTED: usize = 3;

/// Problems with a song's file, for the Details popup: what [`validate`] rejects (the song won't play) plus things
/// that play but are wrong (missing pictures, overlapping notes, a `#VIDEOGAP` without video …).
pub fn problems(song: &Song, tracks: Option<&[NoteTrack]>, files: &impl FileExistence) -> Vec<String> {
    let mut problems: Vec<String> = validate(song, files).errors.into_iter().map(|e| e.message.text).collect();

    let referenced = [
        (text::get("check.audio_file", "Audio file"), song.vocals_path.as_deref().or(song.audio_path.as_deref())),
        (text::get("transport.instrumental", "Instrumental"), song.instrumental_path.as_deref()),
        (text::get("check.video_file", "Video file"), song.video_path.as_deref()),
        (text::get("check.cover", "Cover"), song.cover_path.as_deref()),
        (text::get("check.background", "Background"), song.background_path.as_deref()),
    ];
    for (what, path) in referenced {
        let Some(path) = path.filter(|p| !p.is_empty() && !p.contains("://") && !files.exists(p)) else { continue };
        if !problems.iter().any(|p| p.contains(path)) {
            problems.push(text::format("check.not_found", "{0} not found: {1}", &[what.into(), file_name(path).into()]));
        }
    }

    if song.video_gap_sec.is_some_and(|gap| gap != 0.0) && !song.has_local_video() && !song.has_youtube() {
        problems.push("#VIDEOGAP is set, but the song has no video".to_owned());
    }

    if song.language.as_deref().unwrap_or_default().trim().is_empty() {
        problems.push(text::get("check.no_language", "No #LANGUAGE — the song cannot be found with the language filter"));
    }

    if let Some(tracks) = tracks {
        note_problems(song, tracks, &mut problems);
    }

    problems
}

fn note_problems(song: &Song, tracks: &[NoteTrack], problems: &mut Vec<String>) {
    let mut overlaps = Vec::new();
    for track in tracks {
        overlaps.extend(
            track
                .all_notes()
                .zip(track.all_notes().skip(1))
                .filter(|(prev, n)| n.start_beat < prev.end_beat())
                .map(|(_, n)| n.start_beat),
        );
    }

    if !overlaps.is_empty() {
        let at = overlaps.iter().take(MAX_OVERLAPS_LISTED).map(i32::to_string).collect::<Vec<_>>().join(", ");
        let more = match overlaps.len().saturating_sub(MAX_OVERLAPS_LISTED) {
            0 => String::new(),
            more => text::format("check.and_more", " and {0} more", &[more.into()]),
        };
        problems.push(text::format("check.overlap", "Notes overlap at beat {0}{1}", &[at.into(), more.into()]));
    }

    let notes = || tracks.iter().flat_map(NoteTrack::all_notes);
    match notes().filter(|n| n.length_beats <= 0).count() {
        0 => {}
        1 => problems.push(text::get("check.zero_one", "1 note has length 0")),
        n => problems.push(text::format("check.zero_n", "{0} notes have length 0", &[n.into()])),
    }

    let first_beat = notes().map(|n| n.start_beat).min();
    let last_beat = notes().map(|n| n.end_beat()).max();
    if let (Some(first_beat), Some(last_beat), true) = (first_beat, last_beat, song.bpm > 0.0) {
        let first_sec = beat_math::seconds_at(f64::from(first_beat), song.bpm, song.gap_ms);
        let last_sec = beat_math::seconds_at(f64::from(last_beat), song.bpm, song.gap_ms);
        if song.start_sec.is_some_and(|start| start >= last_sec) {
            problems.push("#START is after the last note — nothing is sung".to_owned());
        }

        if song.end_ms.is_some_and(|end| end / 1000.0 <= first_sec) {
            problems.push("#END is before the first note — nothing is sung".to_owned());
        }
    }
}
