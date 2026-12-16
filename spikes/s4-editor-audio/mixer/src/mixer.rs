//! The mix: stems (stretched), then tones and clicks on top, placed by the same mapping the stretcher pins its grains
//! with. Nothing in here allocates, locks or logs after construction; commands arrive over a ring.
use crate::chart::Chart;
use crate::song::Song;
use crate::stretch::{HOP, Stretcher, View};
use crate::timeline::Timeline;
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;

/// Crossfade at a seek or a change of speed (5 ms at 48 kHz); fade-in when starting from silence.
const FADE: usize = 240;
const FADE_IN: usize = 48;
const VOICES: usize = 24;
pub const MAX_STEMS: usize = 4;

#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub start: i64,
    pub end: i64,
    pub hz: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Click {
    pub at: i64,
    pub accent: bool,
}

/// What is scheduled, in song samples. Built outside the callback, replaced as a whole when the chart changes.
#[derive(Default)]
pub struct Plan {
    pub tones: Vec<Tone>,
    pub clicks: Vec<Click>,
    /// Where the song has to be exact at reduced speed: every tone start and click that will be heard.
    pub pins: Vec<i64>,
}

impl Plan {
    pub fn new(mut tones: Vec<Tone>, mut clicks: Vec<Click>) -> Plan {
        tones.sort_by_key(|t| t.start);
        clicks.sort_by_key(|c| c.at);
        let mut pins: Vec<i64> = tones.iter().map(|t| t.start).chain(clicks.iter().map(|c| c.at)).collect();
        pins.sort_unstable();
        pins.dedup();
        Plan { tones, clicks, pins }
    }

    /// The chart's notes as tones, and a click every four UltraStar beats (a quarter note) with an accent every 16.
    pub fn of_chart(chart: &Chart, song: &Song, tones: bool, metronome: bool) -> Plan {
        let at = |beat: f64| chart.sample(beat, song.rate);
        let notes = chart.notes.iter().filter(|_| tones).map(|n| Tone { start: at(n.start_beat), end: at(n.start_beat + n.beats), hz: 440.0 * ((n.pitch as f64 + 60.0 - 69.0) / 12.0).exp2() });
        let mut clicks = vec![];
        if metronome {
            let first = (-chart.gap_ms / 1000.0 * chart.bpm / 15.0 / 4.0).ceil() as i64;
            clicks.extend((first..).map(|q| Click { at: at(q as f64 * 4.0), accent: q % 4 == 0 }).take_while(|c| c.at < song.frames()));
        }
        Plan::new(notes.collect(), clicks)
    }
}

pub enum Command {
    Play,
    Pause,
    Seek(i64),
    /// 0.5 to 1.
    Speed(f64),
    Loop(Option<(i64, i64)>),
    Plan(Arc<Plan>),
    StemGain(usize, f32),
    ToneGain(f32),
    ClickGain(f32),
    Master(f32),
    /// Hold the sound at a position while the playhead is dragged; None lets go.
    Scrub(Option<i64>),
}

/// The other end of a [`Mixer`]: lives on any thread.
pub struct Remote {
    commands: Producer<Command>,
    /// Plans the callback is done with; freed here, not there.
    used: Consumer<Arc<Plan>>,
}

impl Remote {
    /// False when 64 commands are waiting (the stream is not running).
    pub fn send(&mut self, c: Command) -> bool {
        while self.used.pop().is_ok() {}
        self.commands.push(c).is_ok()
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    /// Samples until it starts, then until it ends.
    delay: i64,
    left: i64,
    age: i64,
    phase: f64,
    step: f64,
    click: bool,
    gain: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Paused,
    Playing,
    Scrubbing { resume: bool },
}

pub struct Mixer {
    song: Arc<Song>,
    plan: Arc<Plan>,
    commands: Consumer<Command>,
    used: Producer<Arc<Plan>>,
    state: State,
    speed: f64,
    /// The region asked for; the timeline drops it when playing from behind its end.
    region: Option<(i64, i64)>,
    timeline: Timeline,
    stretch: Stretcher,
    /// Song sample where a paused mixer goes on.
    parked: i64,
    stem_gains: [f32; MAX_STEMS],
    /// Gains reached at the end of the last piece: changes are ramped over one.
    gains_now: [f32; MAX_STEMS],
    tone_gain: f32,
    click_gain: f32,
    master: f32,
    stems_out: Vec<[Vec<f32>; 2]>,
    piece: Vec<[f32; 2]>,
    used_of_piece: usize,
    fading_out: Vec<[f32; 2]>,
    has_fade_out: bool,
    fade_in: usize,
    voices: [Voice; VOICES],
}

impl Mixer {
    pub fn new(song: Arc<Song>) -> (Mixer, Remote) {
        assert!(song.stems.len() <= MAX_STEMS);
        let (commands, command_rx) = RingBuffer::new(64);
        let (used_tx, used) = RingBuffer::new(128);
        let n = song.stems.len();
        let m = Mixer {
            plan: Arc::default(),
            commands: command_rx,
            used: used_tx,
            state: State::Paused,
            speed: 1.0,
            region: None,
            timeline: Timeline::default(),
            stretch: Stretcher::new(n),
            parked: 0,
            stem_gains: [1.0; MAX_STEMS],
            gains_now: [1.0; MAX_STEMS],
            tone_gain: 0.3,
            click_gain: 0.5,
            master: 1.0,
            stems_out: (0..n).map(|_| [vec![0.0; HOP], vec![0.0; HOP]]).collect(),
            piece: vec![[0.0; 2]; HOP],
            used_of_piece: HOP,
            fading_out: vec![[0.0; 2]; HOP],
            has_fade_out: false,
            fade_in: 0,
            voices: [Voice::default(); VOICES],
            song,
        };
        (m, Remote { commands, used })
    }

    pub fn rate(&self) -> u32 {
        self.song.rate
    }

    /// Song position (in samples) heard with the next sample [`Mixer::render`] returns, and how fast it moves.
    pub fn position(&self) -> (f64, f64) {
        match self.state {
            State::Paused => (self.parked as f64, 0.0),
            State::Scrubbing { .. } => (self.stretch.scrub as f64, 0.0),
            State::Playing => {
                let v = self.stretch.heard(self.stretch.made() - (HOP - self.used_of_piece) as i64);
                let whole = v.floor();
                (self.timeline.song(whole as i64) as f64 + (v - whole), self.stretch.speed())
            }
        }
    }

    pub fn region(&self) -> Option<(i64, i64)> {
        self.timeline.region
    }

    /// Makes the next piece now if the last one is used up, so [`Mixer::position`] already knows the waiting commands.
    pub fn prepare(&mut self) {
        if self.used_of_piece == HOP {
            self.make_piece();
        }
    }

    /// Adds the next `out.len()` stereo frames (interleaved with `channels`) to `out`.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        for f in out.chunks_exact_mut(channels) {
            self.prepare();
            let s = self.piece[self.used_of_piece];
            f[0] += s[0] * self.master;
            f[1] += s[1] * self.master;
            self.used_of_piece += 1;
        }
    }

    fn make_piece(&mut self) {
        while let Ok(c) = self.commands.pop() {
            self.obey(c);
        }
        self.used_of_piece = 0;
        self.piece.fill([0.0; 2]);
        if self.state != State::Paused {
            let first = self.stretch.made();
            self.stems();
            if self.state == State::Playing {
                self.schedule(first);
            }
            if self.fade_in > 0 {
                let n = self.fade_in;
                for (i, f) in self.piece[..n].iter_mut().enumerate() {
                    f.iter_mut().for_each(|s| *s *= (i + 1) as f32 / (n + 1) as f32);
                }
                self.fade_in = 0;
            }
            if self.state == State::Playing && self.timeline.region.is_none() && self.stretch.heard(self.stretch.made()) >= self.song.frames() as f64 {
                self.state = State::Paused;
                self.parked = self.song.frames();
            }
        }
        if self.has_fade_out {
            for (f, o) in self.piece.iter_mut().zip(&self.fading_out) {
                f[0] += o[0];
                f[1] += o[1];
            }
            self.has_fade_out = false;
        }
        self.sound_voices();
    }

    /// The next piece of the song into `piece`.
    fn stems(&mut self) {
        let n = self.song.stems.len();
        let view = View { song: &self.song, timeline: self.timeline, gains: &self.stem_gains[..n] };
        self.stretch.hop(&view, &self.plan.pins, &mut self.stems_out);
        for (i, s) in self.stems_out.iter().enumerate() {
            let (from, to) = (self.gains_now[i], self.stem_gains[i]);
            for (k, f) in self.piece.iter_mut().enumerate() {
                let g = if from == to { to } else { from + (to - from) * k as f32 / HOP as f32 };
                f[0] += g * s[0][k];
                f[1] += g * s[1][k];
            }
            self.gains_now[i] = to;
        }
    }

    /// Starts what falls into the piece that begins at output sample `first`.
    fn schedule(&mut self, first: i64) {
        let (plan, timeline, s) = (&self.plan, self.timeline, &self.stretch);
        let last = first + HOP as i64;
        // A little wider than the piece: the rounding in `out_of` decides, so nothing is lost or doubled at an edge.
        let (from, to) = (s.heard(first).floor() as i64 - 2, s.heard(last).ceil() as i64 + 2);
        let from = from.max(s.heard(0) as i64);
        let voices = &mut self.voices;
        timeline.each(&plan.tones, |t| t.start, from, to, |v, t| {
            let at = s.out_of(v);
            if (first..last).contains(&at) {
                // A note that reaches over the loop's end stops there.
                let length = timeline.region.map_or(t.end, |(_, e)| if t.start < e { t.end.min(e) } else { t.end }) - t.start;
                start(voices, Voice { delay: at - first, left: s.out_of(v + length) - at, step: t.hz / self.song.rate as f64, gain: self.tone_gain, ..Voice::default() });
            }
        });
        timeline.each(&plan.clicks, |c| c.at, from, to, |v, c| {
            let at = s.out_of(v);
            if (first..last).contains(&at) {
                let hz = if c.accent { 1760.0 } else { 1175.0 };
                start(voices, Voice { delay: at - first, left: self.song.rate as i64 / 30, step: hz / self.song.rate as f64, click: true, gain: self.click_gain, ..Voice::default() });
            }
        });
    }

    fn sound_voices(&mut self) {
        let attack = self.song.rate as f32 * 0.003;
        let release = self.song.rate as f32 * 0.006;
        let decay = self.song.rate as f32 * 0.006;
        for v in self.voices.iter_mut().filter(|v| v.left > 0) {
            let from = v.delay.min(HOP as i64);
            v.delay -= from;
            for f in &mut self.piece[from as usize..] {
                if v.left <= 0 {
                    break;
                }
                // The very first sample already sounds: the start of a tone is a sample, not a slope.
                v.phase = (v.phase + v.step) % 1.0;
                let s = if v.click {
                    (v.phase * std::f64::consts::TAU).sin() as f32 * (-(v.age as f32) / decay).exp() * (v.left as f32 / release).min(1.0)
                } else {
                    let triangle = 1.0 - 4.0 * ((v.phase + 0.25) % 1.0 - 0.5).abs() as f32;
                    triangle * ((v.age + 1) as f32 / attack).min(1.0) * (v.left as f32 / release).min(1.0)
                };
                f[0] += v.gain * s;
                f[1] += v.gain * s;
                v.age += 1;
                v.left -= 1;
            }
        }
    }

    fn obey(&mut self, c: Command) {
        match c {
            Command::Play if self.state == State::Paused => {
                let at = if self.parked >= self.song.frames() { 0 } else { self.parked };
                self.state = State::Playing;
                self.start_at(at, self.speed, FADE_IN);
            }
            Command::Play => {}
            Command::Pause => {
                if let State::Scrubbing { resume } = &mut self.state {
                    *resume = false;
                } else if self.state == State::Playing {
                    self.parked = self.song_now();
                    self.leave();
                    self.state = State::Paused;
                }
            }
            Command::Seek(to) => {
                let to = to.clamp(0, self.song.frames());
                if self.state == State::Playing {
                    self.leave();
                    self.start_at(to, self.speed, FADE);
                } else {
                    self.parked = to;
                }
            }
            Command::Speed(s) => {
                let s = s.clamp(0.5, 1.0);
                if s != self.speed {
                    self.speed = s;
                    if self.state == State::Playing {
                        let at = self.song_now();
                        self.leave();
                        self.start_at(at, s, FADE);
                    }
                }
            }
            Command::Loop(r) => {
                self.region = r.filter(|(s, e)| e - s >= 2 * FADE as i64);
                if self.state == State::Playing {
                    let at = self.song_now();
                    // Playing behind the new region: go to its start. Otherwise play on without a seam.
                    let at = self.region.map_or(at, |(s, e)| if at >= e { s } else { at });
                    self.leave();
                    self.start_at(at, self.speed, FADE);
                }
            }
            Command::Plan(p) => {
                let old = std::mem::replace(&mut self.plan, p);
                // Full only if nobody sends any more; then leaking is better than freeing here.
                if let Err(rtrb::PushError::Full(p)) = self.used.push(old) {
                    std::mem::forget(p);
                }
            }
            Command::StemGain(i, g) if i < MAX_STEMS => self.stem_gains[i] = g,
            Command::StemGain(..) => {}
            Command::ToneGain(g) => self.tone_gain = g,
            Command::ClickGain(g) => self.click_gain = g,
            Command::Master(g) => self.master = g,
            Command::Scrub(Some(at)) => {
                let at = at.clamp(0, self.song.frames());
                if !matches!(self.state, State::Scrubbing { .. }) {
                    let resume = self.state == State::Playing;
                    self.leave();
                    self.state = State::Scrubbing { resume };
                    self.start_at(at, 0.0, FADE);
                }
                self.stretch.scrub = at;
            }
            Command::Scrub(None) => {
                if let State::Scrubbing { resume } = self.state {
                    self.parked = self.stretch.scrub;
                    self.leave();
                    self.state = State::Paused;
                    if resume {
                        self.state = State::Playing;
                        self.start_at(self.parked, self.speed, FADE);
                    }
                }
            }
        }
    }

    /// The song sample the next piece would begin with.
    fn song_now(&self) -> i64 {
        self.timeline.song(self.stretch.heard(self.stretch.made()).round() as i64)
    }

    /// Lets what plays now run out over the next few milliseconds.
    fn leave(&mut self) {
        if self.state != State::Paused {
            self.piece.fill([0.0; 2]);
            self.stems();
            for (i, (o, f)) in self.fading_out.iter_mut().zip(&self.piece).enumerate() {
                let w = FADE.saturating_sub(i + 1) as f32 / (FADE + 1) as f32;
                *o = [f[0] * w, f[1] * w];
            }
            self.piece.fill([0.0; 2]);
            self.has_fade_out = true;
        }
        for v in &mut self.voices {
            v.left = if v.delay > 0 { 0 } else { v.left.min(self.song.rate as i64 * 6 / 1000) };
        }
    }

    fn start_at(&mut self, at: i64, speed: f64, fade_in: usize) {
        self.timeline.region = self.region.filter(|(_, e)| at < *e);
        let n = self.song.stems.len();
        self.gains_now = self.stem_gains;
        let view = View { song: &self.song, timeline: self.timeline, gains: &self.stem_gains[..n] };
        self.stretch.start(&view, at, speed);
        self.fade_in = fade_in;
        if speed > 0.0 {
            // Notes that are already sounding at this place.
            let i = self.plan.tones.partition_point(|t| t.start < at);
            for t in self.plan.tones[i.saturating_sub(VOICES / 2)..i].iter().filter(|t| t.end > at) {
                start(&mut self.voices, Voice { left: self.stretch.out_of(t.end), step: t.hz / self.song.rate as f64, gain: self.tone_gain, ..Voice::default() });
            }
        }
    }
}

/// Takes a free voice, or the one that ends first.
fn start(voices: &mut [Voice; VOICES], v: Voice) {
    if let Some(slot) = voices.iter_mut().min_by_key(|v| v.left) {
        *slot = v;
    }
}
