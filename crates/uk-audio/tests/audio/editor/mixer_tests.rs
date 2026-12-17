//! The offline render is the proof: what is scheduled on a beat starts on the sample the song has at that beat.

use std::f64::consts::TAU;
use std::sync::Arc;

use uk_audio::dsp::YinDetector;
use uk_audio::editor::{Click, Command, HOP, LoneTone, Metronome, Mixer, Plan, Remote, Song, Stem, Tone};
use uk_audio::realtime;

use crate::support::Noise;

const RATE: u32 = 48000;
const SPEEDS: [f64; 9] = [1.0, 0.95, 0.9, 0.8, 0.75, 0.7, 0.6, 0.5, 0.25];

/// Beats at 117.3 BPM: no round sample numbers.
fn beats(n: i64) -> Vec<i64> {
    (1..=n).map(|b| (b as f64 * 60.0 / 117.3 * RATE as f64).round() as i64).collect()
}

/// Silence with a 50 ms burst on every beat, its first sample at full height.
fn bursts(at: &[i64], seconds: usize) -> Stem {
    let mut v = vec![0f32; RATE as usize * seconds];
    let mut noise = Noise(7);
    for b in at {
        for i in 0..2400 {
            v[*b as usize + i] = if i == 0 { 0.5 } else { 0.5 * noise.next() * (-(i as f32) / 800.0).exp() };
        }
    }
    Stem::new([v.clone(), v])
}

/// Something dense, like music: voices with vibrato over noise. No two places are alike.
fn music(seconds: usize) -> Stem {
    let mut noise = Noise(3);
    let mut low = 0f32;
    let v: Vec<f32> = (0..RATE as usize * seconds)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            low += 0.2 * (noise.next() - low);
            let voice: f64 = [196.0, 247.3, 311.1].iter().map(|f| (TAU * (f * t + 0.4 * (TAU * 5.1 * t).sin())).sin()).sum();
            0.12 * voice as f32 + 0.2 * low
        })
        .collect();
    Stem::new([v.clone(), v])
}

fn song(stems: Vec<Stem>) -> Arc<Song> {
    Arc::new(Song::new(RATE, stems))
}

fn tones_on(at: &[i64]) -> Vec<Tone> {
    at.iter().map(|b| Tone { start: *b, end: b + 4800, hz: 440.0 }).collect()
}

fn mixer(song: &Arc<Song>, plan: Plan, commands: Vec<Command>) -> (Mixer, Remote) {
    let (m, mut r) = Mixer::new(song.clone());
    r.send(Command::Plan(Arc::new(plan)));
    commands.into_iter().for_each(|c| assert!(r.send(c)));
    (m, r)
}

/// Left channel of the next `frames`, taken in blocks of an odd size.
fn render(m: &mut Mixer, frames: usize) -> Vec<f32> {
    let mut out = vec![0f32; frames * 2];
    for b in out.chunks_mut(2 * 477) {
        m.render(b, 2);
    }
    out.iter().step_by(2).copied().collect()
}

/// First samples that are not silent after at least 20 ms of silence.
fn starts(v: &[f32]) -> Vec<i64> {
    let mut quiet = 960;
    let mut out = vec![];
    for (i, s) in v.iter().enumerate() {
        if s.abs() > 1e-6 {
            if quiet >= 960 {
                out.push(i as i64);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    out
}

#[test]
fn a_tone_and_a_click_start_on_the_same_sample_as_the_song_at_every_speed() {
    let at = beats(18);
    let song = song(vec![bursts(&at, 10)]);
    for speed in SPEEDS {
        let frames = (10.0 * RATE as f64 / speed) as usize;
        let expected: Vec<i64> = at.iter().map(|b| (*b as f64 / speed).round() as i64).collect();
        let clicks = || at.iter().map(|b| Click { at: *b, accent: false }).collect::<Vec<_>>();
        // Three renders with the same schedule, each with only one of them audible.
        let solo = |stem: f32, tone: f32, click: f32| {
            let (mut m, _r) = mixer(
                &song,
                Plan::new(tones_on(&at), clicks()),
                vec![
                    Command::StemGain(0, stem),
                    Command::ToneGain(tone),
                    Command::ClickGain(click),
                    Command::Speed(speed),
                    Command::Play,
                ],
            );
            starts(&render(&mut m, frames))
        };
        assert_eq!(expected, solo(1.0, 0.0, 0.0), "song at {speed}");
        assert_eq!(expected, solo(0.0, 0.3, 0.0), "tones at {speed}");
        assert_eq!(expected, solo(0.0, 0.0, 0.5), "clicks at {speed}");
    }
}

#[test]
fn an_onset_is_heard_once_and_whole() {
    // One sample on each beat: the output has to be one sample on each beat. Nothing early, nothing twice, nothing lost.
    let at = beats(18);
    let mut v = vec![0f32; RATE as usize * 10];
    at.iter().for_each(|b| v[*b as usize] = 0.8);
    let song = song(vec![Stem::new([v.clone(), v])]);
    for speed in SPEEDS {
        let (mut m, _r) =
            mixer(&song, Plan::new(tones_on(&at), vec![]), vec![Command::ToneGain(0.0), Command::Speed(speed), Command::Play]);
        let out = render(&mut m, (10.0 * RATE as f64 / speed) as usize);
        let heard: Vec<i64> = out.iter().enumerate().filter(|(_, s)| s.abs() > 1e-4).map(|(i, _)| i as i64).collect();
        assert_eq!(at.iter().map(|b| (*b as f64 / speed).round() as i64).collect::<Vec<_>>(), heard, "{speed}");
        assert!(heard.iter().all(|i| (out[*i as usize] - 0.8).abs() < 1e-4), "{speed}");
    }
}

#[test]
fn dense_music_is_the_original_sample_for_sample_at_the_beat() {
    let at = beats(18);
    let song = song(vec![music(10)]);
    for speed in SPEEDS {
        let (mut m, _r) =
            mixer(&song, Plan::new(tones_on(&at), vec![]), vec![Command::ToneGain(0.0), Command::Speed(speed), Command::Play]);
        let out = render(&mut m, (10.0 * RATE as f64 / speed) as usize);
        for b in &at {
            let o = (*b as f64 / speed).round() as i64;
            let error = (out[o as usize] - song.stems[0].mono[*b as usize]).abs();
            assert!(error < 1e-5, "{speed}, beat at {b}: {error}");
            // And it is this place of the song, not a lucky value: 5 ms around match best without a shift.
            let distance = |lag: i64| {
                (-240..240).map(|i| (out[(o + i) as usize] - song.stems[0].mono[(b + i + lag) as usize]).powi(2)).sum::<f32>()
            };
            let best = (-400..=400).min_by(|a, b| distance(*a).total_cmp(&distance(*b))).unwrap();
            assert_eq!(0, best, "{speed}, beat at {b}");
        }
    }
}

#[test]
fn full_speed_is_untouched() {
    let song = song(vec![music(3)]);
    let (mut m, _r) = mixer(&song, Plan::default(), vec![Command::Play]);
    let out = render(&mut m, 2 * RATE as usize);
    // After the 1 ms fade-in: bit for bit.
    assert_eq!(song.stems[0].mono[48..2 * RATE as usize], out[48..]);
}

#[test]
fn the_loop_is_exact_to_the_sample_and_stays_so() {
    let at = beats(18);
    let song = song(vec![bursts(&at, 10)]);
    // From half a beat before beat 3 to half a beat before beat 7.
    let (from, to) = (at[2] - 12000, at[6] - 12000);
    for speed in [1.0, 0.8, 0.5] {
        let passes = 6;
        let expected: Vec<i64> = (0..passes)
            .flat_map(|p| at[2..6].iter().map(move |b| ((b - from + p * (to - from)) as f64 / speed).round() as i64))
            .collect();
        for stem in [1.0, 0.0] {
            let (mut m, _r) = mixer(
                &song,
                Plan::new(tones_on(&at), vec![]),
                vec![
                    Command::StemGain(0, stem),
                    Command::ToneGain(0.3 * (1.0 - stem)),
                    Command::Loop(Some((from, to))),
                    Command::Speed(speed),
                    Command::Seek(from),
                    Command::Play,
                ],
            );
            let out = render(&mut m, (((to - from) * passes) as f64 / speed) as usize);
            assert_eq!(expected, starts(&out), "speed {speed}, {}", if stem > 0.0 { "song" } else { "tones" });
        }
    }
}

#[test]
fn speed_changes_and_seeks_while_playing_keep_tones_and_song_together() {
    let at = beats(50);
    let song = song(vec![bursts(&at, 27)]);
    let run = |stem: f32| {
        let (mut m, mut r) = mixer(
            &song,
            Plan::new(tones_on(&at), vec![]),
            vec![Command::StemGain(0, stem), Command::ToneGain(0.3 * (1.0 - stem)), Command::Play],
        );
        let mut out = render(&mut m, 70000);
        for c in [
            Command::Speed(0.6),
            Command::Speed(0.85),
            Command::Seek(400_001),
            Command::Speed(1.0),
            Command::Seek(9_999),
            Command::Speed(0.5),
        ] {
            r.send(c);
            out.extend(render(&mut m, 70000));
        }
        starts(&out)
    };
    let (song_starts, tone_starts) = (run(1.0), run(0.0));
    // A jump into the middle of a burst or a tone is a start of its own; those differ (a tone lasts longer).
    let common = song_starts.iter().filter(|s| tone_starts.contains(s)).count();
    assert!(common >= 15, "{song_starts:?}\n{tone_starts:?}");
    assert!(song_starts.len() - common <= 4 && tone_starts.len() - common <= 4, "{song_starts:?}\n{tone_starts:?}");
}

#[test]
fn the_pitch_is_kept() {
    for hz in [98.0, 220.0, 440.0, 987.8] {
        let v: Vec<f32> = (0..RATE as usize * 4)
            .map(|i| (1..=4).map(|h| 0.3 / h as f64 * (TAU * hz * h as f64 * i as f64 / RATE as f64).sin()).sum::<f64>() as f32)
            .collect();
        let song = song(vec![Stem::new([v.clone(), v])]);
        for speed in SPEEDS {
            let (mut m, _r) = mixer(
                &song,
                Plan::new(tones_on(&beats(7)), vec![]),
                vec![Command::ToneGain(0.0), Command::Speed(speed), Command::Play],
            );
            let out = render(&mut m, 3 * RATE as usize);
            let mut yin = YinDetector::new(4096, RATE as f64);
            let mut cents: Vec<f64> =
                out[4800..].as_chunks::<4096>().0.iter().map(|w| 1200.0 * (yin.detect(w).0 / hz).log2()).collect();
            cents.sort_by(f64::total_cmp);
            let median = cents[cents.len() / 2];
            assert!(median.abs() < 3.0, "{hz} Hz at {speed}: {median} cents");
        }
    }
}

#[test]
fn seeks_stops_and_gains_do_not_click() {
    let v: Vec<f32> = (0..RATE as usize * 10).map(|i| (0.5 * (TAU * 200.0 * i as f64 / RATE as f64).sin()) as f32).collect();
    let song = song(vec![Stem::new([v.clone(), v])]);
    let (mut m, mut r) = mixer(&song, Plan::default(), vec![Command::Play]);
    let mut out = render(&mut m, 5000);
    for c in [
        Command::Seek(123_457),
        Command::Speed(0.7),
        Command::Loop(Some((150_000, 160_111))),
        Command::StemGain(0, 0.2),
        Command::Pause,
        Command::StemGain(0, 1.0),
        Command::Play,
        Command::Scrub(Some(50_000)),
        Command::Scrub(Some(50_700)),
        Command::Scrub(None),
        Command::Loop(None),
        Command::Speed(1.0),
    ] {
        r.send(c);
        out.extend(render(&mut m, 30_000));
    }
    // The tone itself moves 0.013 per sample; a jump would be up to 1.
    let step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(step < 0.05, "{step}");
}

#[test]
fn scrubbing_holds_the_sound_and_lets_go() {
    let song = song(vec![music(10)]);
    let (mut m, mut r) = mixer(&song, Plan::default(), vec![Command::Scrub(Some(100_000))]);
    let rms = |v: &[f32]| (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt();
    let held = render(&mut m, 48_000);
    assert!(held[4800..].chunks(4800).all(|c| rms(c) > 0.04), "a steady sound while held");
    assert_eq!((100_000.0, 0.0), m.position());
    r.send(Command::Scrub(Some(200_000)));
    render(&mut m, 4800);
    r.send(Command::Scrub(None));
    render(&mut m, 4800);
    assert_eq!(0.0, rms(&render(&mut m, 4800)));
    assert_eq!((200_000.0, 0.0), m.position());
}

fn rms(v: &[f32]) -> f32 {
    (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt()
}

fn silence(seconds: usize) -> Stem {
    let v = vec![0f32; RATE as usize * seconds];
    Stem::new([v.clone(), v])
}

fn hears(v: &[f32], hz: f64) -> bool {
    let (heard, clarity) = YinDetector::new(2048, RATE as f64).detect(&v[..2048]);
    clarity > 0.8 && (heard - hz).abs() < 2.0
}

#[test]
fn a_held_playhead_sounds_the_tones_under_it_and_no_others() {
    let song = song(vec![silence(10)]);
    let plan =
        Plan::new(vec![Tone { start: 10_000, end: 50_000, hz: 440.0 }, Tone { start: 60_000, end: 90_000, hz: 330.0 }], vec![]);
    let (mut m, mut r) = mixer(&song, plan, vec![Command::Scrub(Some(20_000))]);
    assert!(hears(&render(&mut m, 48_000)[40_000..], 440.0), "as long as it is held");
    r.send(Command::Scrub(Some(70_000)));
    assert!(hears(&render(&mut m, 9_600)[7_000..], 330.0));
    r.send(Command::Scrub(Some(55_000)));
    assert_eq!(0.0, rms(&render(&mut m, 9_600)[4_800..]), "between two notes");
    r.send(Command::Scrub(Some(20_000)));
    render(&mut m, 4_800);
    r.send(Command::Scrub(None));
    assert_eq!(0.0, rms(&render(&mut m, 9_600)[4_800..]));
}

#[test]
fn a_tone_by_itself_sounds_also_while_paused() {
    let song = song(vec![silence(10)]);
    let tone = |hz, frames| Command::Tone(Some(LoneTone { hz, frames }));
    let (mut m, mut r) = mixer(&song, Plan::default(), vec![tone(440.0, None)]);
    let mut heard = render(&mut m, 48_000);
    assert!(hears(&heard[40_000..], 440.0));
    // Another one in its place, and the song moving underneath.
    r.send(tone(330.0, None));
    r.send(Command::Play);
    heard.extend(render(&mut m, 24_000));
    r.send(Command::Seek(100_000));
    heard.extend(render(&mut m, 24_000));
    assert!(hears(&heard[90_000..], 330.0));
    let step = heard.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    assert!(step < 0.05, "a click of {step}");
    r.send(Command::Tone(None));
    assert_eq!(0.0, rms(&render(&mut m, 9_600)[4_800..]));
    r.send(tone(440.0, Some(24_000)));
    let heard = render(&mut m, 48_000);
    assert!(hears(&heard[20_000..], 440.0));
    assert_eq!(0.0, rms(&heard[26_000..]));
}

#[test]
fn other_sound_of_the_same_song_goes_on_at_the_same_sample() {
    let (one, other) = (song(vec![music(10)]), song(vec![bursts(&beats(18), 10)]));
    let (mut m, mut r) = mixer(&one, Plan::default(), vec![Command::Seek(1000), Command::Play]);
    render(&mut m, 10_000);
    r.send(Command::Song(other.clone()));
    let heard = render(&mut m, 100_000);
    assert_eq!((111_000.0, 1.0), m.position());
    assert_eq!(&other.stems[0].channels[0][12_000..111_000], &heard[1_000..]);
    // In a loop at reduced speed, and then one that is shorter than where it is.
    r.send(Command::Speed(0.5));
    r.send(Command::Loop(Some((120_000, 130_000))));
    render(&mut m, 60_000);
    r.send(Command::Song(one.clone()));
    render(&mut m, 60_000);
    assert_eq!(Some((120_000, 130_000)), m.region());
    assert!((120_000.0..130_000.0).contains(&m.position().0));
    r.send(Command::Song(song(vec![silence(1)])));
    r.send(Command::Loop(None));
    render(&mut m, 4_800);
    assert_eq!((48_000.0, 0.0), m.position());
}

#[test]
fn the_position_is_the_one_heard() {
    let song = song(vec![music(10)]);
    let (mut m, mut r) = mixer(&song, Plan::default(), vec![Command::Seek(1000), Command::Speed(0.5), Command::Play]);
    render(&mut m, 10_001);
    assert_eq!((1000.0 + 5000.5, 0.5), m.position());
    r.send(Command::Loop(Some((2000, 8000))));
    render(&mut m, 2 * HOP);
    let (before, _) = m.position();
    render(&mut m, 12_000 * 3);
    assert_eq!(before, m.position().0, "three passes of 6000 samples at half speed");
}

#[test]
fn rendering_and_commands_do_not_allocate() {
    let at = beats(18);
    let song = song(vec![music(10), bursts(&at, 10)]);
    let (mut m, mut r) = mixer(&song, Plan::new(tones_on(&at), vec![]), vec![Command::Play]);
    let mut out = vec![0f32; 1024];
    let plan = Arc::new(Plan::new(tones_on(&at), vec![]));
    let other = self::song(vec![music(10), bursts(&at, 10)]);
    let mut total = 0;
    for c in [
        Command::Speed(0.5),
        Command::Plan(plan),
        Command::Seek(40_000),
        Command::Loop(Some((30_000, 60_000))),
        Command::Scrub(Some(5000)),
        Command::Scrub(None),
        Command::StemGain(0, 0.5),
        Command::Song(other),
        Command::Tone(Some(LoneTone { hz: 440.0, frames: None })),
        Command::Tone(None),
        Command::Speed(0.75),
        Command::Pause,
        Command::Play,
    ] {
        r.send(c);
        total += realtime::allocations_in(|| (0..60).for_each(|_| m.render(&mut out, 2)));
    }
    assert_eq!(0, total);
}

#[test]
fn it_ends_at_the_end() {
    let song = song(vec![music(1)]);
    let (mut m, _r) = mixer(&song, Plan::default(), vec![Command::Speed(0.5), Command::Play]);
    render(&mut m, 3 * RATE as usize);
    assert_eq!((RATE as f64, 0.0), m.position());
}

#[test]
fn a_plan_from_beats() {
    // 120 real BPM; the first beat is at 1 s.
    let at = |sec: f64| (sec * RATE as f64) as i64;
    let tone = Tone::of_note(4.0, 2.0, 9, 120.0, 1000.0, RATE);
    assert_eq!((at(1.5), at(1.75)), (tone.start, tone.end));
    assert!((tone.hz - 440.0).abs() < 1e-9, "UltraStar 9 is A4");

    let metronome = Metronome { interval_beats: 4.0, offset_beats: 0.0, downbeat_beat: 4.0, downbeat_interval_beats: 16.0 };
    let clicks = metronome.clicks(120.0, 1000.0, RATE, at(5.0));
    let expected: Vec<(i64, bool)> = (0..10).map(|n| (at(n as f64 * 0.5), n % 4 == 3)).collect();
    assert_eq!(expected, clicks.iter().map(|c| (c.at, c.accent)).collect::<Vec<_>>());
    assert!(Metronome { interval_beats: 0.0, ..metronome }.clicks(120.0, 0.0, RATE, at(5.0)).is_empty());
}
