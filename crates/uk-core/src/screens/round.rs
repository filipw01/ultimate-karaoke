use std::collections::BTreeMap;

use chrono::{DateTime, Utc};

use super::score_graph::Recorder;
use super::{ScoreMessage, ScoreRow, ScreenPlayer, SungBeat};
use crate::game::{Difficulty, GamePlayer, GameSession, NoNotes, phrase_rating, podium};
use crate::history::Performance;
use crate::playback::{PlaybackState, sung_through};
use crate::songs::Song;
use crate::timing::{SongTimeline, beat_math};

/// Songs play to `#END` or the end of the media; this only applies when neither is known.
const TAIL_WITHOUT_KNOWN_END_SEC: f64 = 4.0;

/// Someone who sings the song.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundSinger {
    pub player: ScreenPlayer,
    /// [`Singer::voice`](crate::game::Singer::voice).
    pub voice: i32,
    /// [`latency_model::mic_delay`](crate::timing::latency_model::mic_delay).
    pub mic_delay_ms: f64,
    /// [`PlayerConfig::difficulty`](crate::players::PlayerConfig::difficulty).
    pub difficulty: Difficulty,
}

/// What a player's microphone hears now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicReading {
    pub player_id: i32,
    /// Smoothed MIDI note, -1 = silence.
    pub midi_note: f64,
    /// [`mic_activity::level`](crate::players::mic_activity::level).
    pub level: f64,
}

/// A phrase of `singer` (index) that deserves a word or stars.
pub(super) struct Rated {
    pub singer: usize,
    pub rating: i32,
    pub full: bool,
}

/// One song sung once: the scores, and what each singer has sung so far.
#[derive(Debug)]
pub(super) struct Round {
    pub session: GameSession,
    pub singers: Vec<RoundSinger>,
    pub timeline: SongTimeline,
    /// The end was reached: nothing is judged any more.
    pub over: bool,
    end: Option<End>,
    sung: Vec<Sung>,
    recorder: Recorder,
}

/// How the song stopped.
#[derive(Debug, Clone, Copy)]
struct End {
    /// What the audience heard then.
    position_sec: f64,
    sung_through: bool,
}

/// What one singer has sung. Last tick per beat wins.
#[derive(Debug, Default)]
struct Sung {
    beats: BTreeMap<i32, (bool, f64)>,
    /// Beats in `beats` the game view does not know yet.
    untold: Vec<i32>,
    level: f64,
    next_to_rate: usize,
    /// False until the first pass: phrases before the start position (a later `#START`) are skipped, not rated.
    started: bool,
}

impl Round {
    pub fn new(song: &Song, singers: Vec<RoundSinger>, media_length_sec: Option<f64>) -> Result<Self, NoNotes> {
        let players: Vec<GamePlayer> = singers
            .iter()
            .map(|s| GamePlayer {
                player_id: s.player.player_id,
                track_index: s.voice,
                mic_delay_ms: s.mic_delay_ms,
                difficulty: s.difficulty,
            })
            .collect();
        let session = GameSession::new(song.clone(), &players)?;
        let timeline = SongTimeline::new(song, session.last_beat(), TAIL_WITHOUT_KNOWN_END_SEC, media_length_sec);
        let sung = singers.iter().map(|_| Sung::default()).collect();
        let recorder = Recorder::new(singers.len(), timeline.start_sec);
        Ok(Self { session, singers, timeline, over: false, end: None, sung, recorder })
    }

    /// Judges what is sung at `position_sec` and rates every phrase a singer's beat has passed.
    pub fn sing(&mut self, position_sec: f64, mics: &[MicReading]) -> Vec<Rated> {
        let mic = |player_id| mics.iter().find(|m| m.player_id == player_id);
        let ticks = self.session.tick(position_sec, |id| mic(id).map_or(-1.0, |m| m.midi_note));
        let mut rated = Vec::new();
        for (singer, (tick, sung)) in ticks.iter().zip(&mut self.sung).enumerate() {
            sung.level = mic(tick.player_id).map_or(0.0, |m| m.level);
            if tick.beat >= 0 {
                sung.sing(tick.beat, tick.correct, tick.row_pitch);
            }

            rated.extend(sung.rate(&self.session, tick.player_id, position_sec).map(|(rating, full)| Rated {
                singer,
                rating,
                full,
            }));
        }

        let Self { session, singers, recorder, .. } = self;
        recorder.pass(position_sec, |singer| score_of(session, singers, singer));
        rated
    }

    /// [`GameSession::skip`], and it shows in the result's graph.
    pub fn skip(&mut self, from_sec: f64, to_sec: f64) {
        self.session.skip(from_sec, to_sec);
        let Self { session, singers, recorder, .. } = self;
        recorder.skip(from_sec, to_sec, |singer| score_of(session, singers, singer));
    }

    pub fn score_of(&self, singer: usize) -> i32 {
        score_of(&self.session, &self.singers, singer)
    }

    pub fn level_of(&self, singer: usize) -> f64 {
        self.sung[singer].level
    }

    /// The beats of `singer` as lane `lane`: only the untold ones, or all.
    pub fn beats_of(&self, singer: usize, lane: usize, all: bool) -> Vec<SungBeat> {
        let sung = &self.sung[singer];
        let as_message = |(&beat, &(correct, row_pitch)): (&i32, &(bool, f64))| SungBeat { lane, beat, correct, row_pitch };
        if all {
            sung.beats.iter().map(as_message).collect()
        } else {
            sung.untold.iter().filter_map(|beat| sung.beats.get_key_value(beat)).map(as_message).collect()
        }
    }

    pub fn all_told(&mut self) {
        self.sung.iter_mut().for_each(|s| s.untold.clear());
    }

    /// The song stops now, in the state `before`. `media_ended`: by itself.
    pub fn end(&mut self, before: PlaybackState, media_ended: bool, position_sec: f64) {
        let (session, song) = (&self.session, self.session.song());
        let last_note_end_sec = beat_math::seconds_at(f64::from(session.last_beat()), song.bpm, song.gap_ms);
        let reached_end = media_ended || self.over;
        let sung_through = sung_through(before, reached_end, position_sec, last_note_end_sec, session.skipped_notes());
        self.end = Some(End { position_sec, sung_through });
        let Self { session, singers, recorder, .. } = self;
        recorder.write(position_sec, |singer| score_of(session, singers, singer));
    }

    /// `None` before the song has stopped. Each lane's points are of whoever held the microphone when the round began,
    /// also when it changed hands during the song (owner, 2026-12-19).
    pub fn performance(&self, started_at_utc: DateTime<Utc>, session_id: Option<i64>) -> Option<Performance> {
        let End { position_sec, sung_through } = self.end?;
        let (game, timeline) = (&self.session, &self.timeline);
        let who_of = |id: i32| {
            let player = &self.singers.iter().find(|singer| singer.player.player_id == id)?.player;
            Some((player.singer_name.clone(), player.given_mic_name.clone()))
        };
        let who_of = |id: i32| who_of(id).unwrap_or_default();
        Some(Performance::of(game, timeline, position_sec, sung_through, started_at_utc, session_id, who_of))
    }

    /// The result when the song stops now.
    pub fn score(&self, at_core_sec: f64, position_sec: f64, clock_sec: f64) -> ScoreMessage {
        let standings = self.session.standings();
        let possible = |player_id| self.session.possible_score_at(position_sec, player_id).unwrap_or(0);
        // Stopped early: each score is a share of what was possible until then, not of the whole song.
        let finished = standings.iter().all(|s| possible(s.player_id) >= s.max_score);

        let mut singers: Vec<(usize, &RoundSinger)> = self.singers.iter().enumerate().collect();
        singers.sort_by_key(|(_, s)| s.player.player_id);
        let scores: Vec<i32> = singers.iter().map(|&(i, _)| self.score_of(i)).collect();
        let song = self.session.song();
        let duet = song.notes.as_ref().is_some_and(|tracks| tracks.len() > 1);
        let rows = singers.iter().zip(podium::places(&scores)).zip(&scores).map(|(((index, singer), place), &score)| {
            let id = singer.player.player_id;
            let possible_score = possible(id);
            let notes = self
                .session
                .scorer(id)
                .zip(self.session.sung_beat_at(position_sec, id))
                .map(|(scorer, beat)| scorer.result_until(beat))
                .unwrap_or_default();
            let voice = duet.then_some(singer.voice);
            ScoreRow {
                voice,
                voice_name: voice.and_then(|i| song.voice_name(usize::try_from(i).ok()?).map(str::to_owned)),
                rating: (possible_score > 0).then(|| phrase_rating::rate(f64::from(score) / f64::from(possible_score))),
                notes_hit_percent: notes.notes_hit_percent,
                golden_hit: notes.golden_hit,
                golden_total: notes.golden_total,
                best_line: notes.best_line,
                best_line_rating: notes.best_line_rating,
                player: singer.player.clone(),
                difficulty: singer.difficulty,
                score,
                possible_score,
                place,
                points: self.recorder.points(*index),
            }
        });
        ScoreMessage {
            tonight: Vec::new(),
            next: None,
            at_core_sec,
            rows: rows.collect(),
            graph: self.recorder.graph(),
            stopped_at_sec: (!finished).then(|| self.timeline.elapsed_sec(clock_sec)),
            skipped_notes: self.session.has_skipped_notes(),
            speed: self.session.speed,
            counts_as_play: self.performance(DateTime::UNIX_EPOCH, None).is_some_and(|p| p.counts_as_play()),
        }
    }
}

fn score_of(session: &GameSession, singers: &[RoundSinger], singer: usize) -> i32 {
    session.scorer(singers[singer].player.player_id).map_or(0, |s| s.score())
}

impl Sung {
    fn sing(&mut self, beat: i32, correct: bool, row_pitch: f64) {
        let before = self.beats.insert(beat, (correct, row_pitch));
        if before != Some((correct, row_pitch)) && !self.untold.contains(&beat) {
            self.untold.push(beat);
        }
    }

    /// The rating of the last phrase that ended, if it gets a word. Rated once the mic has delivered the phrase's last
    /// beat (USDX's `OnSentenceEnd`).
    fn rate(&mut self, session: &GameSession, player_id: i32, position_sec: f64) -> Option<(i32, bool)> {
        let scorer = session.scorer(player_id)?;
        let sung_beat = session.sung_beat_at(position_sec, player_id)?;
        let mut praised = None;
        while let Some(line) = scorer.track().lines.get(self.next_to_rate).filter(|l| f64::from(l.end_beat()) <= sung_beat) {
            self.next_to_rate += 1;
            // Phrases the host jumped over or into get none either.
            if !self.started || scorer.is_cut(line) {
                continue;
            }

            let rating = phrase_rating::rate(scorer.line_perfection(line));
            let full = scorer.is_line_perfect(line);
            if phrase_rating::popup_text(rating).is_some() || full {
                praised = Some((rating, full));
            }
        }

        self.started = true;
        praised
    }
}
