//! A song in a moment: phones that are not there, in time that is computed. Only here the truth is known to the microsecond,
//! because the "sound" is the sample count itself.

use crate::placer::{OUT_RATE, Placer, PlacerStats};
use crate::random::Random;
use crate::wifi::{Wifi, arrives_ms};

const RATE: f64 = 48_000.0;
const FRAMES: i64 = 960;
/// Sample counts up to 2^24 fit a float exactly: 5 min 49 s.
const UNIT: f64 = (1 << 24) as f64;

pub struct Case {
    pub wifi: Wifi,
    pub seconds: f64,
    /// Of the converter and of `performance.now()`, against the core's clock.
    pub converter_ppm: f64,
    pub clock_ppm: f64,
    pub delay_ms: f64,
    /// Blocks that never come.
    pub lose: f64,
    /// The Wi-Fi is away: from, length, ms.
    pub pauses: Vec<(f64, f64)>,
    /// The phone records nothing (a call): from, length, ms. Below 0: the browser counts so much that was never recorded.
    pub interruption: Option<(f64, f64)>,
    pub seed: u64,
}

pub struct Outcome {
    /// Of every 10 ms that were heard: how far from where they were sung, ms.
    pub errors: Vec<f64>,
    /// Core's time of each of them, ms.
    pub times: Vec<f64>,
    pub silent_share: f64,
    /// Of every block: from its last sample to its arrival, ms.
    pub needed_ms: Vec<f64>,
    pub stats: PlacerStats,
}

enum Event {
    Block { first: i64, stamp_ms: f64 },
    Synced { asked: f64, answered: f64, had: f64 },
}

/// The first 3 s are the page's opening, before any song.
pub const OPENING_MS: f64 = 3000.0;

pub fn run(case: &Case) -> Outcome {
    let mut random = Random(case.seed);
    let length_ms = OPENING_MS + case.seconds * 1e3;
    // The phone's clock shows anything; its recording began at any moment.
    let (clock_off, began) = (random.between(1e3, 1e7), random.between(0.0, 50.0));
    let phone_clock = |core_ms: f64| clock_off + core_ms * (1.0 + case.clock_ppm * 1e-6);
    let sung_at = |count: f64| {
        let at = began + count / (RATE * (1.0 + case.converter_ppm * 1e-6)) * 1e3;
        match case.interruption {
            Some((from, length)) if at > from => at + length,
            _ => at,
        }
    };

    let mut events: Vec<(f64, Event)> = vec![];
    let mut needed_ms = vec![];
    let (mut up_before, mut down_before) = (0.0f64, 0.0f64);
    let (mut next_ask, mut asks) = (began, 0);
    for n in 0.. {
        let first = n * FRAMES;
        let ended = sung_at((first + FRAMES) as f64);
        if ended > length_ms {
            break;
        }
        // The browser hands a block on at once, mostly.
        let jam = if random.unit() < 0.01 { random.between(2.0, 30.0) } else { random.exponential(0.4) };
        let left = ended + 0.3 + jam;
        while next_ask < left {
            let there = arrives_ms(next_ask, case.wifi.delay_ms(&mut random), up_before, &case.pauses);
            let back = arrives_ms(there, case.wifi.delay_ms(&mut random), down_before, &case.pauses);
            (up_before, down_before) = (there, back);
            let told = arrives_ms(back, case.wifi.delay_ms(&mut random), 0.0, &case.pauses);
            events.push((told, Event::Synced { asked: phone_clock(next_ask), answered: there, had: phone_clock(back) }));
            asks += 1;
            next_ask += if asks < 12 { 150.0 } else { 1000.0 };
        }
        let arrived = arrives_ms(left, case.wifi.delay_ms(&mut random), up_before, &case.pauses);
        up_before = arrived;
        if random.unit() >= case.lose {
            needed_ms.push(arrived - ended);
            events.push((arrived, Event::Block { first, stamp_ms: phone_clock(left) }));
        }
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut placer = Placer::new(RATE);
    let mut outcome = Outcome { errors: vec![], times: vec![], silent_share: 0.0, needed_ms, stats: PlacerStats::default() };
    let mut out = [0f32; 480];
    let piece_ms = out.len() as f64 / OUT_RATE * 1e3;
    let (mut events, mut silent, mut pieces) = (events.into_iter().peekable(), 0, 0);
    let mut now = 0.0;
    while now < length_ms - 100.0 {
        while let Some((_, event)) = events.next_if(|(at, _)| *at <= now) {
            match event {
                Event::Block { first, stamp_ms } => {
                    placer.block(1, first, stamp_ms, (0..FRAMES as i32).map(|n| ((first + i64::from(n)) as f64 / UNIT) as f32));
                }
                Event::Synced { asked, answered, had } => placer.sync(asked, answered, had),
            }
        }
        let sung = now - case.delay_ms - piece_ms;
        placer.render(sung, &mut out);
        if now > OPENING_MS {
            pieces += 1;
            // In the middle of the piece: which sample is there, and when was it sung?
            let at = out.len() / 2;
            if out[at] == 0.0 {
                silent += 1;
            } else {
                let count = f64::from(out[at]) * UNIT;
                outcome.errors.push(sung + piece_ms / 2.0 - sung_at(count));
                outcome.times.push(now);
            }
        }
        now += piece_ms;
    }
    outcome.silent_share = f64::from(silent) / f64::from(pieces);
    outcome.stats = placer.stats;
    outcome
}

/// The value below which `share` of them lie.
pub fn quantile(values: &[f64], share: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted.get(((sorted.len().max(1) - 1) as f64 * share).round() as usize).copied().unwrap_or(f64::NAN)
}

/// How much later at the end than at the beginning, by the medians of a tenth of the values.
pub fn drift(values: &[f64]) -> f64 {
    let tenth = (values.len() / 10).max(1).min(values.len());
    quantile(&values[values.len() - tenth..], 0.5) - quantile(&values[..tenth], 0.5)
}
