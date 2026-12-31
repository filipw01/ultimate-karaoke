//! A check borrows the open input. The existing mix and the saved player stay unchanged until Save.
use super::*;
use std::time::Instant;
use uk_songbook::room::{CheckMic, CheckReply, MicCheck, Refused};

static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

pub(super) struct Draft {
    token: u32,
    player: PlayerConfig,
    output: String,
    latency_ms: f64,
    last: Instant,
    pub(super) measuring: bool,
    stopped: bool,
    total_ms: Option<f64>,
}

fn valid(db: f64) -> Result<(), Refused> {
    if (input_gain_scale::MIN_DB..=input_gain_scale::MAX_DB).contains(&db) && input_gain_scale::snap_db(db) == db {
        Ok(())
    } else {
        Err(Refused::Changed)
    }
}

impl State {
    fn draft(&self, token: u32) -> Result<&Draft, Refused> {
        let d = self.check.as_ref().filter(|d| d.token == token).ok_or(Refused::Changed)?;
        if self.in_song
            || self.song_runs
            || self.off_tonight.contains(&d.player.id)
            || self.outputs.game_latency_ms() != d.latency_ms
            || self.outputs.game_key() != d.output
            || self.player(d.player.id).ok() != Some(&d.player)
        {
            return Err(Refused::Changed);
        }
        Ok(d)
    }

    pub(super) fn end_check(&mut self, inner: &Inner) {
        if self.check.take().is_some_and(|d| d.measuring) {
            inner.stop_calibration.store(true, Relaxed);
        }
    }

    pub(super) fn start_preview(&mut self, token: u32, id: i32) -> Answer<()> {
        if self.draft(token).is_err() || !self.is_open(id) {
            return Err(disconnected().into());
        }
        let draft = self.check.as_mut().unwrap();
        draft.measuring = true;
        draft.stopped = false;
        draft.total_ms = None;
        Ok(())
    }

    pub(super) fn finish_preview(&mut self, token: u32, key: &str, total_ms: f64) -> Answer<()> {
        if !self.draft(token).is_ok_and(|d| d.measuring && !d.stopped && d.output == key) {
            return Err(disconnected().into());
        }
        self.check.as_mut().unwrap().total_ms = Some(total_ms);
        Ok(())
    }

    fn begin_check(&mut self, inner: &Inner, id: i32) -> Result<CheckReply, Refused> {
        // A phone can disappear without closing. A new check can take over once its polls stop.
        if self.song_runs
            || self.in_song
            || self.calibration.as_ref().is_some_and(|c| c.running)
            || self.check.as_ref().is_some_and(|d| d.last.elapsed() < Duration::from_secs(8) && self.draft(d.token).is_ok())
        {
            return Err(Refused::Busy);
        }
        let mics: Vec<_> = self
            .players
            .iter()
            .filter(|p| self.is_open(p.id))
            .filter_map(|p| {
                let mic = p.mic.as_ref()?;
                Some(CheckMic {
                    id: p.id,
                    name: p.mic_label(),
                    color: p.mic_color(),
                    mark: p.mark,
                    device: (!is_phone(&mic.device_id)).then(|| mic.device_id.clone()),
                    side: format!("{:?}", mic.channel).to_lowercase(),
                })
            })
            .collect();
        let id = mics.iter().find(|m| m.id == id).or_else(|| mics.first()).ok_or(Refused::Later)?.id;
        let input = self.mics.as_ref().and_then(|m| m.input(id)).ok_or(Refused::Later)?;
        input.take_peak(); // Discard everything from before opening the wizard.
        let token = NEXT.fetch_add(1, Relaxed);
        let player = self.player(id).map_err(|_| Refused::Changed)?.clone();
        let db = input_gain_scale::snap_db(input_gain_scale::to_db(player.input_gain));
        let delay = self.mic_delay(&*inner.backend, &player);
        self.check = Some(Draft {
            token,
            player,
            output: self.outputs.game_key().to_owned(),
            latency_ms: self.outputs.game_latency_ms(),
            last: Instant::now(),
            measuring: false,
            stopped: false,
            total_ms: None,
        });
        Ok(CheckReply::Started {
            token,
            id,
            db,
            output: self.outputs.game_name(),
            mics,
            calibrated: delay.calibrated,
            delay_ms: delay.ms,
        })
    }
}

impl AudioDesk {
    pub fn mic_check(&self, request: MicCheck) -> Result<CheckReply, Refused> {
        let inner = &self.inner;
        match request {
            MicCheck::Begin { id } => inner.state().begin_check(inner, id),
            MicCheck::Sample { token } => {
                let mut s = inner.state();
                let d = s.draft(token)?;
                let id = d.player.id;
                let (peak, trials) = if d.measuring {
                    (0., s.calibration.as_ref().map_or(0, |c| c.trials_ms.len()))
                } else {
                    if !s.is_open(id) {
                        return Err(Refused::Later);
                    }
                    let input = s.mics.as_ref().and_then(|m| m.input(id)).ok_or(Refused::Later)?;
                    (input.take_peak() / input.input_gain().max(0.01), 0)
                };
                s.check.as_mut().unwrap().last = Instant::now();
                Ok(CheckReply::Reading { peak, trials })
            }
            MicCheck::Stop { token } | MicCheck::Cancel { token } => {
                let mut s = inner.state();
                let d = s.check.as_mut().filter(|d| d.token == token).ok_or(Refused::Changed)?;
                if d.measuring {
                    inner.stop_calibration.store(true, Relaxed);
                    d.stopped = true;
                }
                if matches!(request, MicCheck::Cancel { .. }) {
                    s.check = None;
                }
                Ok(CheckReply::Done)
            }
            MicCheck::Measure { token, db } => {
                valid(db)?;
                let id = inner.state().draft(token)?.player.id;
                self.calibrate_one(id, LatencyTest::default(), None, Some((token, db))).map_err(|_| Refused::Failed)?;
                let s = inner.state();
                let d = s.draft(token)?;
                let total = d.total_ms.ok_or(Refused::Failed)?;
                let player = d.player.clone().with_calibration(&d.output, total);
                Ok(CheckReply::Measured { delay_ms: s.mic_delay(&*inner.backend, &player).ms })
            }
            MicCheck::Save { token, db, measured } => inner.change(|s| {
                valid(db)?;
                let d = s.draft(token)?;
                if d.measuring || !s.is_open(d.player.id) {
                    return Err(Refused::Busy);
                }
                let mut player = d.player.clone();
                player.input_gain = gain_of(db);
                if measured {
                    player = player.with_calibration(&d.output, d.total_ms.ok_or(Refused::Changed)?);
                }
                s.update(inner, player.id, |p| *p = player).map_err(|_| Refused::Failed)?;
                s.check = None;
                Ok(CheckReply::Done)
            }),
        }
    }
}
