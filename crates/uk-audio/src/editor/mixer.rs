//! The mix: the stems (stretched), then tones and clicks on top, placed by the same mapping the stretcher pins its
//! grains with. Nothing in here allocates, locks or logs once it is made; commands arrive through a ring.

use std::f64::consts::TAU;
use std::sync::Arc;

use rtrb::{Consumer, Producer, PushError, RingBuffer};

use super::stretch::{HOP, Stretcher, View};
use super::timeline::Timeline;
use super::{Plan, Song, Tone};

pub const MAX_STEMS: usize = 4;
/// Crossfade at a seek or a change of speed (5 ms at 48 kHz), and the fade-in from silence.
const FADE: usize = 240;
const FADE_IN: usize = 48;
/// Tones and clicks that can sound at once.
const VOICES: usize = 24;
/// The same for tones that are held: a lone one, and those under a dragged playhead with the ones just left.
const SUSTAINED: usize = 8;
const ENDLESS: i64 = i64::MAX / 2;
/// After a note's end, as the Creator Tool's editor.
const TONE_RELEASE_SEC: f64 = 0.03;
/// A tone or click that is interrupted.
const CUT_SEC: f64 = 0.006;
const CLICK_SEC: f64 = 0.06;
const CLICK_HZ: f64 = 800.0;
const ACCENT_HZ: f64 = 1200.0;
/// How loud a click is at its end, if it began at 1.
const CLICK_END: f64 = 0.001 / 0.3;

/// All places are samples of the song.
pub enum Command {
    /// At the end: from the start.
    Play,
    Pause,
    Seek(i64),
    /// 0.25 to 1.
    Speed(f64),
    /// First sample, and the one after the last. Playing behind it goes to its start.
    Loop(Option<(i64, i64)>),
    Plan(Arc<Plan>),
    StemGain(usize, f32),
    ToneGain(f32),
    ClickGain(f32),
    Master(f32),
    /// Holds the sound at a place while the playhead is dragged, with the plan's tones there; `None` lets go, and playing
    /// goes on there.
    Scrub(Option<i64>),
    /// One tone by itself, also while paused, in place of the one before. `None`: silence.
    Tone(Option<LoneTone>),
    /// The same song with other sound (another source, or an edited one), at the same rate and with as many stems. It goes
    /// on where it is.
    Song(Arc<Song>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoneTone {
    pub hz: f64,
    /// `None`: until the next one.
    pub frames: Option<i64>,
}

/// What the callback is done with. Only kept to be dropped on another thread.
#[expect(dead_code)]
enum Used {
    Plan(Arc<Plan>),
    Song(Arc<Song>),
}

/// The other end of a [`Mixer`], for any thread.
pub struct Remote {
    commands: Producer<Command>,
    /// Freed here, not in the callback.
    used: Consumer<Used>,
}

impl Remote {
    /// False when 64 commands are waiting: the output does not run.
    pub fn send(&mut self, command: Command) -> bool {
        while self.used.pop().is_ok() {}
        self.commands.push(command).is_ok()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Paused,
    Playing,
    Scrubbing { resume: bool },
}

#[derive(Clone, Copy, Default)]
struct Voice {
    /// Samples until it starts, then until it ends.
    delay: i64,
    left: i64,
    age: i64,
    phase: f64,
    phase_step: f64,
    is_click: bool,
    gain: f32,
    /// More than 0: it is interrupted and is this much quieter with every sample.
    cut_step: f32,
    cut: f32,
}

/// A tone that sounds until it is released.
#[derive(Clone, Copy, Default)]
struct Sustained {
    voice: Voice,
    by: By,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum By {
    /// Released, or never used.
    #[default]
    Nobody,
    Itself,
    /// The playhead is held on this one.
    Scrub(Tone),
}

pub struct Mixer {
    song: Arc<Song>,
    plan: Arc<Plan>,
    commands: Consumer<Command>,
    used: Producer<Used>,
    /// Commands so far that moved the song or may have.
    jumps: u32,
    state: State,
    speed: f64,
    /// The loop asked for. The timeline leaves it out when playing from behind its end.
    region: Option<(i64, i64)>,
    timeline: Timeline,
    stretcher: Stretcher,
    /// Where a paused mixer goes on.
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
    sustained: [Sustained; SUSTAINED],
}

impl Mixer {
    /// Paused at the start, without tones and clicks.
    ///
    /// # Panics
    /// With more than [`MAX_STEMS`] stems.
    pub fn new(song: Arc<Song>) -> (Self, Remote) {
        let stems = song.stems.len();
        assert!(stems <= MAX_STEMS, "{stems} stems");
        let (commands, waiting_commands) = RingBuffer::new(64);
        let (used_in, used) = RingBuffer::new(128);
        let mixer = Self {
            plan: Arc::default(),
            commands: waiting_commands,
            used: used_in,
            jumps: 0,
            state: State::Paused,
            speed: 1.0,
            region: None,
            timeline: Timeline::default(),
            stretcher: Stretcher::new(stems),
            parked: 0,
            stem_gains: [1.0; MAX_STEMS],
            gains_now: [1.0; MAX_STEMS],
            tone_gain: 0.3,
            click_gain: 0.3,
            master: 1.0,
            stems_out: (0..stems).map(|_| [vec![0.0; HOP], vec![0.0; HOP]]).collect(),
            piece: vec![[0.0; 2]; HOP],
            used_of_piece: HOP,
            fading_out: vec![[0.0; 2]; HOP],
            has_fade_out: false,
            fade_in: 0,
            voices: [Voice::default(); VOICES],
            sustained: [Sustained::default(); SUSTAINED],
            song,
        };
        (mixer, Remote { commands, used })
    }

    /// The song's sample heard with the next one [`render`](Self::render) gives, and how fast it moves.
    pub fn position(&self) -> (f64, f64) {
        match self.state {
            State::Paused => (self.parked as f64, 0.0),
            State::Scrubbing { .. } => (self.stretcher.held_at as f64, 0.0),
            State::Playing => {
                let position = self.stretcher.heard_at(self.stretcher.made() - (HOP - self.used_of_piece) as i64);
                let whole = position.floor();
                (self.timeline.song(whole as i64) as f64 + (position - whole), self.stretcher.speed())
            }
        }
    }

    /// The loop it plays in.
    pub fn region(&self) -> Option<(i64, i64)> {
        self.timeline.region
    }

    /// Counts the commands that start, stop or move the song, or change its speed or loop.
    pub fn jumps(&self) -> u32 {
        self.jumps
    }

    /// Makes the next piece now if the last one is used up, so [`position`](Self::position) knows the waiting commands.
    pub fn prepare(&mut self) {
        if self.used_of_piece == HOP {
            self.make_piece();
        }
    }

    /// Adds the next frames to the first two of `channels`. The last frame may be cut off after two.
    pub fn render(&mut self, interleaved: &mut [f32], channels: usize) {
        for frame in interleaved.chunks_mut(channels) {
            self.prepare();
            let mixed = self.piece[self.used_of_piece];
            frame.iter_mut().zip(mixed).for_each(|(out, s)| *out += s * self.master);
            self.used_of_piece += 1;
        }
    }

    fn make_piece(&mut self) {
        while let Ok(command) = self.commands.pop() {
            self.obey(command);
        }
        self.used_of_piece = 0;
        self.piece.fill([0.0; 2]);
        if self.state != State::Paused {
            let first = self.stretcher.made();
            self.add_stems();
            if self.state == State::Playing {
                self.schedule(first);
            }
            let length = self.fade_in;
            for (i, frame) in self.piece[..length].iter_mut().enumerate() {
                frame.iter_mut().for_each(|s| *s *= (i + 1) as f32 / (length + 1) as f32);
            }
            self.fade_in = 0;
            let ended = self.stretcher.heard_at(self.stretcher.made()) >= self.song.frames() as f64;
            if self.state == State::Playing && self.timeline.region.is_none() && ended {
                self.state = State::Paused;
                self.parked = self.song.frames();
            }
        }
        if self.has_fade_out {
            for (frame, old) in self.piece.iter_mut().zip(&self.fading_out) {
                frame.iter_mut().zip(old).for_each(|(s, o)| *s += o);
            }
            self.has_fade_out = false;
        }
        self.add_voices();
    }

    /// The song's next piece.
    fn add_stems(&mut self) {
        let gains = &self.stem_gains[..self.song.stems.len()];
        let view = View { song: &self.song, timeline: self.timeline, gains };
        self.stretcher.hop(&view, &self.plan.pins, &mut self.stems_out);
        for ((stem, now), gain) in self.stems_out.iter().zip(&mut self.gains_now).zip(self.stem_gains) {
            let from = std::mem::replace(now, gain);
            for (i, frame) in self.piece.iter_mut().enumerate() {
                let gain = if from == gain { gain } else { from + (gain - from) * i as f32 / HOP as f32 };
                frame[0] += gain * stem[0][i];
                frame[1] += gain * stem[1][i];
            }
        }
    }

    /// Starts what falls into the piece that begins at output sample `first`.
    fn schedule(&mut self, first: i64) {
        let (stretcher, timeline, rate) = (&self.stretcher, self.timeline, f64::from(self.song.rate));
        let piece = first..first + HOP as i64;
        // A little wider than the piece: the rounding in `output_of` decides, so nothing is lost or doubled at an edge.
        let from = (stretcher.heard_at(piece.start).floor() as i64 - 2).max(stretcher.heard_at(0) as i64);
        let to = stretcher.heard_at(piece.end).ceil() as i64 + 2;
        let voices = &mut self.voices;
        timeline.each(
            &self.plan.tones,
            |t| t.start,
            from,
            to,
            |v, tone| {
                let at = stretcher.output_of(v);
                if piece.contains(&at) {
                    // A note that reaches over the loop's end stops there.
                    let loop_end = timeline.region.map(|(_, end)| end).filter(|end| tone.start < *end);
                    let length = loop_end.map_or(tone.end, |end| tone.end.min(end)) - tone.start;
                    let sounding = stretcher.output_of(v + length) - at;
                    start(voices, Voice { delay: at - piece.start, ..Voice::tone(tone.hz, sounding, self.tone_gain, rate) });
                }
            },
        );
        timeline.each(
            &self.plan.clicks,
            |c| c.at,
            from,
            to,
            |v, click| {
                let at = stretcher.output_of(v);
                if piece.contains(&at) {
                    start(voices, Voice { delay: at - piece.start, ..Voice::click(click.accent, self.click_gain, rate) });
                }
            },
        );
    }

    fn add_voices(&mut self) {
        self.hold_scrubbed();
        let rate = f64::from(self.song.rate);
        let sustained = self.sustained.iter_mut().map(|s| &mut s.voice);
        for voice in self.voices.iter_mut().chain(sustained).filter(|v| v.left > 0) {
            let delay = voice.delay.min(HOP as i64);
            voice.delay -= delay;
            for frame in &mut self.piece[delay as usize..] {
                if voice.left <= 0 {
                    break;
                }
                let sample = voice.next(rate);
                frame.iter_mut().for_each(|s| *s += sample);
            }
        }
    }

    /// Sounds the plan's tones under a held playhead, and no others.
    fn hold_scrubbed(&mut self) {
        let at = matches!(self.state, State::Scrubbing { .. }).then_some(self.stretcher.held_at);
        let covers = |tone: &Tone| at.is_some_and(|at| tone.start <= at && at < tone.end);
        self.release(|by| matches!(by, By::Scrub(tone) if !covers(&tone)));
        let Some(at) = at else { return };
        let begun = self.plan.tones.partition_point(|t| t.start <= at);
        for i in begun.saturating_sub(VOICES / 2)..begun {
            let tone = self.plan.tones[i];
            if covers(&tone) && !self.sustained.iter().any(|s| s.by == By::Scrub(tone)) {
                self.sustain(tone.hz, ENDLESS, By::Scrub(tone));
            }
        }
    }

    fn sustain(&mut self, hz: f64, length: i64, by: By) {
        let voice = Voice::tone(hz, length, self.tone_gain, f64::from(self.song.rate));
        if let Some(slot) = self.sustained.iter_mut().filter(|s| s.by == By::Nobody).min_by_key(|s| s.voice.left) {
            *slot = Sustained { voice, by };
        }
    }

    /// Lets them fade.
    fn release(&mut self, which: impl Fn(By) -> bool) {
        let fade = (TONE_RELEASE_SEC * f64::from(self.song.rate)) as i64;
        for s in self.sustained.iter_mut().filter(|s| which(s.by)) {
            s.voice.left = s.voice.left.min(fade);
            s.by = By::Nobody;
        }
    }

    /// If nobody sends any more the ring is full. Then losing the memory is better than freeing it here.
    fn give_back(&mut self, used: Used) {
        if let Err(PushError::Full(used)) = self.used.push(used) {
            std::mem::forget(used);
        }
    }

    /// Crossfades to another sound of the same song.
    fn exchange(&mut self, song: Arc<Song>) {
        if song.stems.len() != self.song.stems.len() || song.rate != self.song.rate {
            return self.give_back(Used::Song(song));
        }
        let at = match self.state {
            State::Paused => self.parked,
            State::Playing => self.song_now(),
            State::Scrubbing { .. } => self.stretcher.held_at,
        }
        .min(song.frames());
        self.leave();
        let before = std::mem::replace(&mut self.song, song);
        self.give_back(Used::Song(before));
        match self.state {
            State::Paused => self.parked = at,
            State::Playing => self.start_at(at, self.speed, FADE),
            State::Scrubbing { .. } => self.start_at(at, 0.0, FADE),
        }
    }

    fn obey(&mut self, command: Command) {
        use Command::{Loop, Pause, Play, Scrub, Seek, Speed};
        if matches!(command, Play | Pause | Seek(_) | Speed(_) | Loop(_) | Scrub(_)) {
            self.jumps = self.jumps.wrapping_add(1);
        }
        match command {
            Command::Play => match &mut self.state {
                State::Paused => {
                    self.state = State::Playing;
                    self.start_at(if self.parked >= self.song.frames() { 0 } else { self.parked }, self.speed, FADE_IN);
                }
                State::Playing => {}
                State::Scrubbing { resume } => *resume = true,
            },
            Command::Pause => match &mut self.state {
                State::Paused => {}
                State::Playing => {
                    self.parked = self.song_now();
                    self.leave();
                    self.state = State::Paused;
                }
                State::Scrubbing { resume } => *resume = false,
            },
            Command::Seek(to) => {
                let to = to.clamp(0, self.song.frames());
                match self.state {
                    State::Paused => self.parked = to,
                    State::Playing => {
                        self.leave();
                        self.start_at(to, self.speed, FADE);
                    }
                    State::Scrubbing { .. } => self.stretcher.held_at = to,
                }
            }
            Command::Speed(speed) => {
                let speed = speed.clamp(0.25, 1.0);
                if speed != self.speed {
                    self.speed = speed;
                    if self.state == State::Playing {
                        let at = self.song_now();
                        self.leave();
                        self.start_at(at, speed, FADE);
                    }
                }
            }
            Command::Loop(region) => {
                self.region = region.filter(|(start, end)| *start >= 0 && end - start >= 2 * FADE as i64);
                if self.state == State::Playing {
                    let now = self.song_now();
                    let at = self.region.map_or(now, |(start, end)| if now >= end { start } else { now });
                    self.leave();
                    self.start_at(at, self.speed, FADE);
                }
            }
            Command::Plan(plan) => {
                let used = std::mem::replace(&mut self.plan, plan);
                self.give_back(Used::Plan(used));
            }
            Command::StemGain(stem, gain) => {
                if let Some(to) = self.stem_gains.get_mut(stem) {
                    *to = gain;
                }
            }
            Command::ToneGain(gain) => self.tone_gain = gain,
            Command::ClickGain(gain) => self.click_gain = gain,
            Command::Master(gain) => self.master = gain,
            Command::Tone(tone) => {
                self.release(|by| by == By::Itself);
                if let Some(LoneTone { hz, frames }) = tone {
                    self.sustain(hz, frames.unwrap_or(ENDLESS), By::Itself);
                }
            }
            Command::Song(song) => self.exchange(song),
            Command::Scrub(Some(at)) => {
                let at = at.clamp(0, self.song.frames());
                if !matches!(self.state, State::Scrubbing { .. }) {
                    let resume = self.state == State::Playing;
                    self.leave();
                    self.state = State::Scrubbing { resume };
                    self.start_at(at, 0.0, FADE);
                }
                self.stretcher.held_at = at;
            }
            Command::Scrub(None) => {
                if let State::Scrubbing { resume } = self.state {
                    self.parked = self.stretcher.held_at;
                    self.leave();
                    self.state = if resume { State::Playing } else { State::Paused };
                    if resume {
                        self.start_at(self.parked, self.speed, FADE);
                    }
                }
            }
        }
    }

    /// The song's sample the next piece would begin with.
    fn song_now(&self) -> i64 {
        self.timeline.song(self.stretcher.heard_at(self.stretcher.made()).round() as i64)
    }

    /// Lets what plays now run out over the next few milliseconds.
    fn leave(&mut self) {
        if self.state != State::Paused {
            // Another command in the same piece may have left something already, which nobody has heard.
            self.piece.fill([0.0; 2]);
            self.add_stems();
            for (i, (old, frame)) in self.fading_out.iter_mut().zip(&self.piece).enumerate() {
                let weight = FADE.saturating_sub(i + 1) as f32 / (FADE + 1) as f32;
                *old = frame.map(|s| s * weight);
            }
            self.piece.fill([0.0; 2]);
            self.has_fade_out = true;
        }
        let cut_step = (1.0 / (f64::from(self.song.rate) * CUT_SEC)) as f32;
        for voice in &mut self.voices {
            if voice.delay > 0 {
                voice.left = 0;
            }
            voice.cut_step = cut_step;
        }
    }

    fn start_at(&mut self, at: i64, speed: f64, fade_in: usize) {
        self.timeline.region = self.region.filter(|(_, end)| at < *end);
        self.gains_now = self.stem_gains;
        let gains = &self.stem_gains[..self.song.stems.len()];
        self.stretcher.start(&View { song: &self.song, timeline: self.timeline, gains }, at, speed);
        self.fade_in = fade_in;
        if speed > 0.0 {
            // Notes that are already sounding here.
            let before = self.plan.tones.partition_point(|t| t.start < at);
            for tone in self.plan.tones[before.saturating_sub(VOICES / 2)..before].iter().filter(|t| t.end > at) {
                let sounding = self.stretcher.output_of(tone.end);
                start(&mut self.voices, Voice::tone(tone.hz, sounding, self.tone_gain, f64::from(self.song.rate)));
            }
        }
    }
}

/// Takes a free voice, or the one that ends first.
fn start(voices: &mut [Voice; VOICES], voice: Voice) {
    if let Some(slot) = voices.iter_mut().min_by_key(|v| v.left) {
        *slot = voice;
    }
}

impl Voice {
    /// Sounds for `length` samples and then fades.
    fn tone(hz: f64, length: i64, gain: f32, rate: f64) -> Self {
        let left = length + (TONE_RELEASE_SEC * rate) as i64;
        Self { left, phase_step: hz / rate, gain, cut: 1.0, ..Self::default() }
    }

    fn click(accent: bool, gain: f32, rate: f64) -> Self {
        let phase_step = if accent { ACCENT_HZ } else { CLICK_HZ } / rate;
        Self { left: (CLICK_SEC * rate) as i64, phase_step, is_click: true, gain, cut: 1.0, ..Self::default() }
    }

    fn next(&mut self, rate: f64) -> f32 {
        // Before the sample: the very first one already sounds, so a start is a sample, not a slope.
        self.phase = (self.phase + self.phase_step) % 1.0;
        let sample = if self.is_click {
            let envelope = (CLICK_END.ln() * self.age as f64 / (CLICK_SEC * rate)).exp();
            (self.phase * TAU).sin() * envelope
        } else {
            let triangle = 1.0 - 4.0 * ((self.phase + 0.25) % 1.0 - 0.5).abs();
            triangle * (self.left as f64 / (TONE_RELEASE_SEC * rate)).min(1.0)
        };
        let sample = sample as f32 * self.gain * self.cut;
        self.cut -= self.cut_step;
        self.age += 1;
        self.left = if self.cut > 0.0 { self.left - 1 } else { 0 };
        sample
    }
}
