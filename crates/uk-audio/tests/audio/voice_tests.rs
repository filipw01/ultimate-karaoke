//! "A voice was heard in microphone N" (the sofa interface, rule 8).

use std::f64::consts::TAU;
use std::path::PathBuf;

use uk_audio::mics::{CLEARLY_LOUDER_DB, HEARD_TICKS, MicPipeline, PitchSample, VoiceEvent, Voices, WINDOW_TICKS};
use uk_core::players::MicChannelSide::Mono;

use super::support::{Noise, process, singer};

const RATE: f64 = 48000.0;
/// One analysis tick of 33 ms, as the engine's thread reads.
const TICK: usize = 1600;

/// Made by `tests/voice_material.py` into `local/audio/voice` (never committed): raw f32 LE mono at 48 kHz.
pub fn material(name: &str) -> Option<Vec<f32>> {
    let dir = std::env::var_os("UK_VOICE_MATERIAL")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../local/audio/voice"));
    let bytes = std::fs::read(dir.join(format!("{name}.f32"))).ok()?;
    Some(bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

/// The analysis of a recording, tick by tick, behind the default gate.
fn analysed(recording: &[f32]) -> Vec<PitchSample> {
    let mut pipeline = MicPipeline::new(1, Mono, RATE);
    recording
        .chunks(TICK)
        .map(|tick| {
            process(pipeline.input(), tick, 1);
            pipeline.analyze()
        })
        .collect()
}

#[test]
#[ignore = "needs the material of tests/voice_material.py"]
fn recorded_material_numbers() {
    let names = [
        "speech_pl",
        "speech_en",
        "speech_flite",
        "singing",
        "hej",
        "cough",
        "bump",
        "room",
        "room_tv",
        "speech_pl_table",
        "speech_en_table",
        "speech_flite_table",
        "singing_table",
        "cough_table",
    ];
    for name in names {
        let Some(recording) = material(name) else { panic!("{name}: run tests/voice_material.py") };
        let ticks = analysed(&recording);
        let least: f64 = std::env::var("CLARITY").ok().and_then(|c| c.parse().ok()).unwrap_or(0.9);
        let voiced: Vec<bool> = ticks.iter().map(|s| s.frequency_hz > 0.0 && s.clarity >= least).collect();
        let most_in = |n: usize| voiced.windows(n.min(voiced.len())).map(|w| w.iter().filter(|v| **v).count()).max().unwrap_or(0);
        let longest = voiced.split(|v| !v).map(<[bool]>::len).max().unwrap_or(0);
        let mut levels: Vec<f64> =
            ticks.iter().zip(&voiced).filter(|(_, v)| **v).map(|(s, _)| 20.0 * s.level_rms.max(1e-9).log10()).collect();
        levels.sort_by(f64::total_cmp);
        let median = levels.get(levels.len() / 2).copied().unwrap_or(f64::NAN);
        let pitches: Vec<String> =
            ticks.iter().zip(&voiced).filter(|(_, v)| **v).take(4).map(|(s, _)| format!("{:.0}", s.frequency_hz)).collect();
        println!(
            "{name:19} voiced {:4} ms of {:5} ms, most in 1 s {:4} ms, in 1.5 s {:4} ms, longest run {:4} ms, median level {median:6.1} dB, f0 {pitches:?}",
            voiced.iter().filter(|v| **v).count() * 33,
            ticks.len() * 33,
            most_in(30) * 33,
            most_in(45) * 33,
            longest * 33,
        );
    }
}

/// Microphones, each with its own recording, analysed tick by tick at the same moments, as the engine does; and what
/// [`Voices`] says, with the tick it said it at.
fn listen(recordings: &[&[f32]]) -> Vec<(usize, VoiceEvent)> {
    listen_with_gains(recordings, &vec![1.0; recordings.len()])
}

/// The same with the input gains the user set: each recording is what reaches its microphone.
fn listen_with_gains(recordings: &[&[f32]], gains: &[f64]) -> Vec<(usize, VoiceEvent)> {
    let mut pipelines: Vec<MicPipeline> = (1..=recordings.len() as i32).map(|id| MicPipeline::new(id, Mono, RATE)).collect();
    for (pipeline, gain) in pipelines.iter_mut().zip(gains) {
        pipeline.input().set_input_gain(*gain);
    }
    let ticks = recordings.iter().map(|r| r.len().div_ceil(TICK)).max().unwrap_or(0);
    let mut voices = Voices::new();
    let mut heard = vec![];
    for tick in 0..ticks {
        let samples: Vec<PitchSample> = pipelines
            .iter_mut()
            .zip(recordings)
            .map(|(pipeline, recording)| {
                let from = (tick * TICK).min(recording.len());
                let mut part = recording[from..(from + TICK).min(recording.len())].to_vec();
                part.resize(TICK, 0.0);
                process(pipeline.input(), &part, 1);
                pipeline.analyze()
            })
            .collect();
        heard.extend(voices.push(&samples).into_iter().map(|e| (tick, e)));
    }
    heard
}

fn heard_in(events: &[(usize, VoiceEvent)], player_id: i32) -> Option<(usize, VoiceEvent)> {
    events.iter().copied().find(|(_, e)| matches!(e, VoiceEvent::Heard { .. }) && e.player_id() == player_id)
}

fn seconds(seconds: f64) -> Vec<f32> {
    vec![0.0; (RATE * seconds) as usize]
}

fn scaled(sound: &[f32], db: f64) -> Vec<f32> {
    let gain = 10f64.powf(db / 20.0) as f32;
    sound.iter().map(|s| s * gain).collect()
}

fn with_noise(sound: &[f32], db: f64, seed: u64) -> Vec<f32> {
    let (mut noise, gain) = (Noise(seed), 10f64.powf(db / 20.0) as f32 * 1.7);
    sound.iter().map(|s| s + gain * noise.next()).collect()
}

/// Broadband noise with a fast attack, 0.35 s.
fn cough() -> Vec<f32> {
    let mut noise = Noise(11);
    (0..(0.35 * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE;
            (0.5 * (t / 0.008).min(1.0) * (-t / 0.09).exp()) as f32 * noise.next()
        })
        .collect()
}

/// A microphone knocked: a click and a 90 Hz thump that rings out.
fn bump() -> Vec<f32> {
    let mut noise = Noise(12);
    (0..(0.12 * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE;
            (0.9 * (TAU * 90.0 * t).sin() * (-t / 0.025).exp()) as f32 + 0.6 * (-t / 0.002).exp() as f32 * noise.next()
        })
        .collect()
}

fn joined(parts: &[&[f32]]) -> Vec<f32> {
    parts.concat()
}

#[test]
fn steady_singing_in_a_held_microphone_is_heard_and_the_one_on_the_table_is_not_the_loudest() {
    let voice = joined(&[&seconds(0.5), &singer(RATE, 4.0), &seconds(2.0)]);
    // A metre away: 26 dB lower, in a quiet room.
    let table = with_noise(&scaled(&voice, -26.0), -60.0, 3);
    let events = listen(&[&voice, &table]);

    let (at, held) = heard_in(&events, 1).expect("the held one is heard");
    assert!(at * 33 < 1500 + 500, "heard {} ms after the start", at * 33);
    assert!(held.is_held(), "{held:?}");
    let VoiceEvent::Heard { lead_db: Some(lead), .. } = held else { unreachable!() };
    assert!((20.0..32.0).contains(&lead), "{lead} dB");
    if let Some((_, lying)) = heard_in(&events, 2) {
        assert!(!lying.is_held(), "{lying:?}");
    }
    assert!(events.iter().any(|(_, e)| *e == VoiceEvent::Quiet { player_id: 1 }), "quiet once it stopped");
}

#[test]
fn coughs_bumps_silence_and_a_quiet_room_are_no_voice() {
    let (cough, bump) = (cough(), bump());
    let coughs = joined(&[&seconds(0.5), &cough, &seconds(0.25), &cough, &seconds(2.0)]);
    let bumps = joined(&[&seconds(0.5), &bump, &seconds(0.6), &bump, &seconds(2.0)]);
    let room = with_noise(&seconds(4.0), -60.0, 5);
    let events = listen(&[&coughs, &bumps, &seconds(4.0), &room]);
    assert_eq!(Vec::<(usize, VoiceEvent)>::new(), events);
}

#[test]
fn the_only_microphone_open_is_held_when_it_is_clearly_louder_than_a_moment_ago() {
    let voice = joined(&[&with_noise(&seconds(3.0), -60.0, 4), &singer(RATE, 3.0)]);
    let (_, heard) = heard_in(&listen(&[&voice]), 1).expect("heard");
    assert!(matches!(heard, VoiceEvent::Heard { lead_db: None, rise_db: Some(rise), .. } if rise > 30.0), "{heard:?}");
    assert!(heard.is_held());
    // Talked into at once: nothing to compare with yet.
    let (_, at_once) = heard_in(&listen(&[&singer(RATE, 3.0)]), 1).expect("heard");
    assert!(matches!(at_once, VoiceEvent::Heard { rise_db: None, .. }) && !at_once.is_held(), "{at_once:?}");
}

/// A single microphone beside the TV hears the music, which has a pitch: heard, but not louder than a moment ago. Somebody
/// picks it up and talks: heard again, clearly louder.
#[test]
fn a_microphone_that_heard_the_tv_is_heard_again_when_somebody_talks_into_it() {
    let music = with_noise(&scaled(&singer(RATE, 9.0), -16.0), -60.0, 6);
    let mut room = music.clone();
    for (at, voice) in room.iter_mut().skip((RATE * 5.0) as usize).zip(singer(RATE, 4.0)) {
        *at += voice;
    }
    let events = listen(&[&room]);
    let heard: Vec<VoiceEvent> = events.iter().map(|(_, e)| *e).filter(|e| matches!(e, VoiceEvent::Heard { .. })).collect();
    assert_eq!(2, heard.len(), "{events:?}");
    assert!(!heard[0].is_held(), "the TV: {:?}", heard[0]);
    assert!(heard[1].is_held(), "the voice: {:?}", heard[1]);
}

/// What reached each microphone decides, not the gain the user set: the held one is set 12 dB lower (a hot microphone),
/// and the one on the table half a metre away hears the talker 20 dB lower. After the gains it is only 8 dB.
#[test]
fn gains_twelve_db_apart_do_not_change_which_microphone_is_held() {
    let voice = joined(&[&seconds(0.5), &singer(RATE, 4.0), &seconds(0.5)]);
    let table = with_noise(&scaled(&voice, -20.0), -60.0, 3);
    let events = listen_with_gains(&[&voice, &table], &[0.25, 1.0]);
    let (_, held) = heard_in(&events, 1).expect("the held one is heard");
    assert!(held.is_held(), "{held:?}");
    assert!(
        matches!(held, VoiceEvent::Heard { level_db, lead_db: Some(lead), .. } if (17.0..23.0).contains(&lead) && level_db < -15.0),
        "{held:?}"
    );
    if let Some((_, lying)) = heard_in(&events, 2) {
        assert!(!lying.is_held(), "{lying:?}");
    }
}

/// Counts and hysteresis, without sound.
#[test]
fn heard_after_enough_voiced_ticks_and_quiet_after_a_window_without_one() {
    let sample = |voiced: bool| PitchSample {
        player_id: 7,
        midi_note: -1.0,
        frequency_hz: if voiced { 200.0 } else { 0.0 },
        clarity: if voiced { 0.95 } else { 0.0 },
        level_rms: 0.1,
        input_gain: 1.0,
    };
    let mut voices = Voices::new();
    for _ in 0..HEARD_TICKS - 1 {
        assert!(voices.push(&[sample(true)]).is_empty());
    }
    assert!(matches!(voices.push(&[sample(true)])[..], [VoiceEvent::Heard { player_id: 7, .. }]));
    assert!(voices.is_heard(7));
    // A single voiced tick keeps it heard.
    for _ in 0..WINDOW_TICKS - 1 {
        assert!(voices.push(&[sample(false)]).is_empty());
    }
    assert!(voices.push(&[sample(true)]).is_empty());
    for _ in 0..WINDOW_TICKS - 1 {
        assert!(voices.push(&[sample(false)]).is_empty());
    }
    assert_eq!(vec![VoiceEvent::Quiet { player_id: 7 }], voices.push(&[sample(false)]));
    assert!(!voices.is_heard(7));
    // A voice spread too thin over the window (9 voiced ticks in 45) is none.
    let mut voices = Voices::new();
    for n in 0..WINDOW_TICKS * 4 {
        assert!(voices.push(&[sample(n % 5 == 0)]).is_empty(), "tick {n}");
    }
}

/// The pairs of `tests/voice_material.py`: the held microphone and one lying a metre away hear the same talker.
#[test]
#[ignore = "needs the material of tests/voice_material.py"]
fn recorded_speech_is_heard_in_the_held_microphone_and_nothing_else_is() {
    let mut failed = vec![];
    for name in ["speech_pl", "speech_en", "speech_flite", "singing"] {
        let (held, table) = (material(name).unwrap(), material(&format!("{name}_table")).unwrap());
        let events = listen(&[&held, &table]);
        let held = heard_in(&events, 1);
        let lying = heard_in(&events, 2);
        println!("{name:13} held: {held:?}\n{:13} table: {lying:?}", "");
        if !held.is_some_and(|(_, e)| e.is_held()) || lying.is_some_and(|(_, e)| e.is_held()) {
            failed.push(name);
        }
    }
    for name in ["hej", "cough", "bump", "room", "cough_table"] {
        let events = listen(&[&material(name).unwrap()]);
        println!("{name:13} alone: {events:?}");
        if !events.is_empty() {
            failed.push(name);
        }
    }
    // Two microphones lying near the TV: what each says, and whether one passes as held.
    let tv = material("room_tv").unwrap();
    let events = listen(&[&tv, &scaled(&tv, -3.0)]);
    println!("{:13} two near the TV: {events:?}", "room_tv");
    if events.iter().any(|(_, e)| e.is_held()) {
        failed.push("room_tv");
    }
    assert!(failed.is_empty(), "{failed:?} (clearly louder: {CLEARLY_LOUDER_DB} dB)");
}

/// One microphone, lying beside the TV that plays between songs (`tests/voice_material.py`): the TV alone is never held,
/// not when a chorus comes in nor when the next song starts after a quiet room; somebody who picks it up and talks is,
/// while the TV is well below the voice. Over a TV only 10 dB below the voice it is not (printed, not asserted).
#[test]
#[ignore = "needs the material of tests/voice_material.py"]
fn recorded_a_single_microphone_beside_the_tv() {
    for (name, held) in [
        ("room_tv", Some(false)),
        ("tv_chorus", Some(false)),
        ("tv_start", Some(false)),
        ("pickup_quiet_tv", Some(true)),
        ("pickup_loud_tv", None),
    ] {
        let events = listen(&[&material(name).unwrap()]);
        if let Some(held) = held {
            assert_eq!(held, events.iter().any(|(_, e)| e.is_held()), "{name}: {events:?}");
        }
        let told: Vec<String> = events
            .iter()
            .map(|(tick, e)| match e {
                VoiceEvent::Heard { level_db, rise_db, .. } => {
                    format!("{:.1} s heard at {level_db:.1} dB, rise {rise_db:.1?}, held {}", *tick as f64 / 30.0, e.is_held())
                }
                VoiceEvent::Quiet { .. } => format!("{:.1} s quiet", *tick as f64 / 30.0),
            })
            .collect();
        println!("{name:16} {told:?}");
    }
}

/// Somebody who says something: a voice of this pitch that glides a little, half a second of it and a short pause, over and over.
fn talker(hz: f64, db: f64, seconds: f64, seed: u64) -> Vec<f32> {
    let mut noise = Noise(seed);
    let mut phase = 0.0;
    let (word, pause) = (0.45 + 0.05 * (seed % 5) as f64, 0.10 + 0.04 * (seed % 4) as f64);
    let gain = 10f64.powf(db / 20.0);
    (0..(seconds * RATE) as usize)
        .map(|i| {
            let t = i as f64 / RATE;
            let at = (t + 0.13 * seed as f64) % (word + pause);
            let loud = (at / 0.03).min((word - at) / 0.05).clamp(0.0, 1.0);
            phase += hz * (1.0 + 0.06 * (TAU * 0.7 * t + seed as f64).sin()) / RATE;
            let voice: f64 = [0.5, 0.35, 0.2, 0.1].iter().zip(1..).map(|(a, h)| a * (TAU * phase * f64::from(h)).sin()).sum();
            (0.25 * gain * loud * (voice + 0.03 * f64::from(noise.next()))) as f32
        })
        .collect()
}

/// What eight microphones get when `voices[i]` goes into microphone i: each hears every other `bleed_db` lower (a hand's
/// breadth to a metre away; next to each other louder than across the room), and the noise of the room.
fn in_a_room(voices: &[Vec<f32>], bleed_db: f64) -> Vec<Vec<f32>> {
    let long = voices.iter().map(Vec::len).max().unwrap_or(0);
    (0..voices.len())
        .map(|mic| {
            let mut all = vec![0f32; long];
            for (from, voice) in voices.iter().enumerate() {
                let away = mic.abs_diff(from).min(voices.len() - mic.abs_diff(from));
                let db = if away == 0 { 0.0 } else { bleed_db - 2.0 * (away - 1) as f64 };
                for (sum, sample) in all.iter_mut().zip(voice) {
                    *sum += sample * 10f64.powf(db / 20.0) as f32;
                }
            }
            with_noise(&all, -60.0, 100 + mic as u64)
        })
        .collect()
}

const PITCHES: [f64; 8] = [110.0, 220.0, 131.0, 262.0, 165.0, 294.0, 147.0, 196.0];

/// When each microphone was first said to be held, in seconds.
fn first_held(mics: &[Vec<f32>]) -> Vec<Option<f64>> {
    let recordings: Vec<&[f32]> = mics.iter().map(Vec::as_slice).collect();
    let events = listen(&recordings);
    (1..=mics.len() as i32)
        .map(|id| events.iter().find(|(_, e)| e.player_id() == id && e.is_held()).map(|(tick, _)| *tick as f64 / 30.0))
        .collect()
}

/// `voices[i]` goes into microphone i of eight that hear each other; who of them passes as held, and after how long.
fn held_of_eight(voices: &[Vec<f32>], bleed_db: f64) -> Vec<Option<f64>> {
    first_held(&in_a_room(voices, bleed_db))
}

/// How much lower a microphone hears the singer beside it: from shoulder to shoulder to a metre apart.
const BLEEDS_DB: [f64; 3] = [-15.0, -20.0, -26.0];

#[test]
fn of_eight_microphones_the_one_sung_into_is_held_and_no_other() {
    for bleed in BLEEDS_DB {
        let voices: Vec<Vec<f32>> =
            (0..8).map(|i| if i == 2 { joined(&[&seconds(1.0), &talker(PITCHES[i], 0.0, 4.0, 2)]) } else { vec![] }).collect();
        let held = held_of_eight(&voices, bleed);
        assert!(held[2].is_some_and(|at| at < 2.0), "{bleed} dB: {held:?}");
        assert_eq!(1, held.iter().flatten().count(), "{bleed} dB: {held:?}");
    }
}

/// Nobody waits for the one before to be quiet: each was heard in every other microphone already.
#[test]
fn eight_who_try_theirs_one_right_after_the_other_are_all_held() {
    for bleed in BLEEDS_DB {
        let begins = |i: usize| 1.0 + 1.5 * i as f64;
        let voices: Vec<Vec<f32>> =
            (0..8).map(|i| joined(&[&seconds(begins(i)), &talker(PITCHES[i], 0.0, 1.6, i as u64)])).collect();
        let held = held_of_eight(&voices, bleed);
        for (i, at) in held.iter().enumerate() {
            assert!(at.is_some_and(|at| (begins(i)..begins(i) + 1.6).contains(&at)), "{bleed} dB: {held:?}");
        }
    }
}

#[test]
fn eight_who_sing_at_the_same_time_are_all_held() {
    for bleed in BLEEDS_DB {
        for quieter_db in [0.0, 6.0] {
            let sings = |i: usize| talker(PITCHES[i], -quieter_db * (i % 3) as f64 / 2.0, 3.0, i as u64);
            let voices: Vec<Vec<f32>> = (0..8).map(|i| joined(&[&seconds(3.0), &sings(i)])).collect();
            let held = held_of_eight(&voices, bleed);
            assert!(held.iter().all(|at| at.is_some_and(|at| at < 5.0)), "{bleed} dB, {quieter_db} dB apart: {held:?}");
        }
    }
}

/// The microphones were just opened, or what they heard was forgotten, and everybody sings already: there is no quiet before
/// the voices to compare with, and nobody stops.
#[test]
fn eight_who_sing_already_when_the_microphones_open_are_all_held() {
    for bleed in BLEEDS_DB {
        for quiet_sec in [0.0, 0.3] {
            let voices: Vec<Vec<f32>> =
                (0..8).map(|i| joined(&[&seconds(quiet_sec), &talker(PITCHES[i], 0.0, 5.0, i as u64)])).collect();
            let held = held_of_eight(&voices, bleed);
            assert!(held.iter().all(|at| at.is_some_and(|at| at < 3.0)), "{bleed} dB, {quiet_sec} s: {held:?}");
        }
    }
}

/// With up to four it is as it always was: held is only who is clearly louder than every other one.
#[test]
fn of_four_who_sing_at_the_same_time_none_is_held() {
    let voices: Vec<Vec<f32>> = (0..4).map(|i| joined(&[&seconds(3.0), &talker(PITCHES[i], 0.0, 3.0, i as u64)])).collect();
    assert_eq!(vec![None; 4], held_of_eight(&voices, -20.0));
}

/// One voice reaches all of them about equally loud, with the same pitch, out of a quiet room.
#[test]
fn a_talker_beside_eight_microphones_on_the_table_holds_none() {
    let voice = joined(&[&seconds(4.0), &talker(180.0, -12.0, 5.0, 3)]);
    let mics: Vec<Vec<f32>> =
        (0..8).map(|i| with_noise(&scaled(&voice, -1.5 * f64::from(i % 4)), -60.0, 40 + i as u64)).collect();
    assert_eq!(vec![None; 8], first_held(&mics));
}

/// The TV's songs in eight microphones about the room (`tests/voice_material.py`), each a little louder or quieter and later:
/// none is held. Printed as well: somebody who sings into one over it.
#[test]
#[ignore = "needs the material of tests/voice_material.py"]
fn recorded_the_tv_holds_none_of_eight() {
    let mut wrong = vec![];
    for name in ["room_tv", "tv_chorus", "tv_start"] {
        let tv = material(name).unwrap();
        for (spread_db, later) in [(0.0, 150), (1.5, 150), (2.0, 400), (3.0, 150), (3.0, 700)] {
            let at = |i: usize| joined(&[&vec![0.0; i * later], &scaled(&tv, -spread_db * (i % 4) as f64)]);
            let mics: Vec<Vec<f32>> = (0..8).map(|i| with_noise(&at(i), -60.0, 60 + i as u64)).collect();
            let held = first_held(&mics);
            let mut sung = mics.clone();
            let from = sung[4].len() / 2;
            for (sum, voice) in sung[4][from..].iter_mut().zip(talker(196.0, 0.0, 6.0, 1)) {
                *sum += voice;
            }
            println!("{name}, {spread_db} dB apart: {held:?}; sung into 5: {:?}", first_held(&sung));
            if held.iter().any(Option::is_some) {
                wrong.push((name, spread_db));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Eight recorded voices at once, in microphones that hear each other.
#[test]
#[ignore = "needs the material of tests/voice_material.py"]
fn recorded_eight_who_talk_at_once() {
    let names = ["speech_pl", "speech_en", "speech_flite", "singing"];
    for bleed in BLEEDS_DB {
        let voices: Vec<Vec<f32>> = (0..8)
            .map(|i| {
                let voice = material(names[i % 4]).unwrap();
                // The second four begin elsewhere in the recording.
                joined(&[&seconds(3.0), &voice[(i / 4) * voice.len() / 3..]])
            })
            .collect();
        println!("{bleed} dB: {:?}", held_of_eight(&voices, bleed));
        let already: Vec<Vec<f32>> = voices.iter().map(|voice| voice[3 * RATE as usize..].to_vec()).collect();
        println!("{bleed} dB, already talking: {:?}", held_of_eight(&already, bleed));
    }
}
