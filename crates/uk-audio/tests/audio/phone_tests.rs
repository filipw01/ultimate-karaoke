//! Phones as microphones: the records, the placing through an invented Wi-Fi, and the app's engine hearing one.

use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use uk_audio::mics::{MicEngine, MicEvent, MicSlot};
use uk_audio::phones::protocol::{self, LISTEN};
use uk_audio::phones::{DELAY_MS, OUT_RATE, PhoneBackend, Placer, WithPhones, device_id};
use uk_audio::{AudioBackend, clock};
use uk_core::players::{MicBinding, MicChannelSide};

use super::support::FakeBackend;

fn block(first: f64, stamp_ms: f64, samples: &[i16]) -> Vec<u8> {
    let mut bytes = vec![1, 0];
    bytes.extend((samples.len() as u16).to_le_bytes());
    bytes.extend(1u32.to_le_bytes());
    bytes.extend(first.to_le_bytes());
    bytes.extend(stamp_ms.to_le_bytes());
    bytes.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    bytes
}

fn synced(asked: f64, answered: f64, had: f64) -> Vec<u8> {
    let mut bytes = vec![2, 0, 0, 0, 0, 0, 0, 0];
    bytes.extend([asked, answered, had].iter().flat_map(|ms| ms.to_le_bytes()));
    bytes
}

fn question(asked: f64) -> Vec<u8> {
    let mut bytes = vec![3, 0, 0, 0, 0, 0, 0, 0];
    bytes.extend(asked.to_le_bytes());
    bytes
}

#[test]
fn records_are_read_one_after_the_other() {
    let mut placer = Placer::new(OUT_RATE);
    let message =
        [block(0.0, 20.0, &[16384; 960]), synced(100.0, 105.0, 110.0), question(12.5), vec![5, 1, 0, 0, 0, 0, 0, 0]].concat();
    let mut answer = vec![];
    let read = protocol::read(&message, 777.0, &mut placer, &mut answer).unwrap();
    assert_eq!((read.blocks, read.muted), (1, Some(true)));
    assert_eq!(placer.stats.round_trip_ms, 10.0);
    assert_eq!(answer.len(), 24);
    assert_eq!(answer[8..16], 12.5f64.to_le_bytes());
    assert_eq!(answer[16..24], 777f64.to_le_bytes());
}

#[test]
fn anything_else_is_refused_and_breaks_nothing() {
    let whole = block(0.0, 20.0, &[1; 960]);
    for bytes in [&whole[..whole.len() - 1], &whole[..5], &[9, 9, 9][..], &[2, 0][..], &[3][..], &[5, 1][..]] {
        assert_eq!(protocol::read(bytes, 0.0, &mut Placer::new(OUT_RATE), &mut vec![]), None);
    }
    for first in [f64::NAN, -1.0, f64::INFINITY] {
        let mut placer = Placer::new(OUT_RATE);
        protocol::read(&block(first, 20.0, &[1; 960]), 0.0, &mut placer, &mut vec![]);
        assert_eq!(placer.stats.blocks, 0);
    }
}

#[test]
fn a_message_is_answered_with_the_answers_and_the_state() {
    let phones = PhoneBackend::start();
    let taken = phones.take("abc", OUT_RATE, &question(1.0)).unwrap();
    assert!(taken.is_back);
    assert_eq!(taken.answer.len(), 24 + 8);
    assert_eq!(taken.answer[24..], protocol::state(0));
    phones.tell("abc", true, false, false);
    let taken = phones.take("abc", OUT_RATE, &question(2.0)).unwrap();
    assert!(!taken.is_back);
    assert_eq!(taken.answer[24..], protocol::state(LISTEN));
    assert_eq!(phones.there(), ["abc"]);
    assert!(phones.take("abc", OUT_RATE, &[9]).is_none());
    phones.forget("abc");
    assert!(phones.there().is_empty());
}

#[test]
fn a_phone_that_is_listened_to_and_sends_no_sound_is_silent() {
    let phones = PhoneBackend::start();
    let id = device_id("abc");
    let send = |bytes: &[u8]| drop(phones.take("abc", OUT_RATE, bytes).unwrap());
    send(&question(1.0));
    // Just asked to listen: nothing is missed yet
    phones.tell("abc", true, true, false);
    assert!(!phones.is_silent(&id));
    sleep(Duration::from_millis(1600));
    send(&question(2.0));
    assert!(phones.is_silent(&id), "questions are no sound");
    send(&block(0.0, 20.0, &[1; 960]));
    assert!(!phones.is_silent(&id));
    send(&[5, 1, 0, 0, 0, 0, 0, 0]);
    assert!(phones.is_silent(&id), "a call");
    phones.forget("abc");
    assert!(phones.is_silent(&id));
    assert!(!phones.is_silent("Mic 1"));
}

/// Blocks of 20 ms over a Wi-Fi that holds some back for a long time: placed where they were sung, not where they arrived.
#[test]
fn late_blocks_of_a_bad_wifi_are_still_placed_where_they_were_sung() {
    const FRAMES: i64 = 960;
    const UNIT: f64 = (1 << 24) as f64;
    let mut random = 7u64;
    let mut unit = move || {
        random = random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (random ^ (random >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    };
    // The phone's clock shows anything, and its converter is 200 ppm fast.
    let phone_clock = |core_ms: f64| 123_456.0 + core_ms;
    let sung_at = |count: f64| count / (48_000.0 * 1.0002) * 1e3;

    enum Event {
        Block(i64, f64),
        Synced(f64, f64, f64),
    }
    let mut events = vec![];
    let (mut before, wifi) = (0.0f64, |unit: &mut dyn FnMut() -> f64| {
        let luck = unit();
        if luck < 0.02 { 30.0 + 90.0 * unit() } else { 2.0 + 6.0 * unit() }
    });
    for n in 0..1500i64 {
        let ended = sung_at(((n + 1) * FRAMES) as f64);
        let arrived = (ended + wifi(&mut unit)).max(before);
        before = arrived;
        events.push((arrived, Event::Block(n * FRAMES, phone_clock(ended + 0.3))));
        if n % 50 == 0 {
            let there = ended + wifi(&mut unit);
            let back = there + wifi(&mut unit);
            events.push((back, Event::Synced(phone_clock(ended), there, phone_clock(back))));
        }
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut placer = Placer::new(48_000.0);
    let mut events = events.into_iter().peekable();
    let (mut out, mut errors) = ([0f32; 480], vec![]);
    let mut now = 0.0;
    while now < 29_000.0 {
        while let Some((_, event)) = events.next_if(|(at, _)| *at <= now) {
            match event {
                Event::Block(first, stamp) => {
                    placer.block(1, first, stamp, (0..FRAMES as i32).map(|k| ((first + i64::from(k)) as f64 / UNIT) as f32));
                }
                Event::Synced(asked, answered, had) => placer.sync(asked, answered, had),
            }
        }
        let sung = now - DELAY_MS - 10.0;
        placer.render(sung, &mut out);
        if now > 3000.0 && out[240] != 0.0 {
            errors.push((sung + 5.0 - sung_at(f64::from(out[240]) * UNIT)).abs());
        }
        now += 10.0;
    }
    errors.sort_by(f64::total_cmp);
    assert!(errors.len() > 2500, "{}", errors.len());
    assert!(errors[errors.len() * 99 / 100] < 20.0, "{}", errors[errors.len() * 99 / 100]);
}

/// Two seconds of A4 through the app's engine; the phone goes away and is lost.
#[test]
fn the_engine_hears_a_phone_like_any_microphone() {
    let phones = PhoneBackend::start();
    let computer = Arc::new(FakeBackend::new(vec![]));
    computer.plugged_in(&[]);
    let backend = Arc::new(WithPhones { computer, phones: phones.clone() });
    phones.take("abc", OUT_RATE, &question(1.0)).unwrap();
    assert_eq!(backend.later_ms(&device_id("abc")), DELAY_MS);
    let events = Arc::new(Mutex::new(vec![]));
    let told = events.clone();
    let slot =
        MicSlot { player_id: 7, mic: MicBinding::new(device_id("abc"), MicChannelSide::Left), input_gain: 1.0, threshold: 0.003 };
    let engine = MicEngine::start(backend.clone(), &[slot], move |event| told.lock().unwrap().push(event));
    assert!(engine.is_open(7));

    let began = Instant::now();
    for n in 0..100i64 {
        let due = Duration::from_millis(20 * (n as u64 + 1));
        sleep(due.saturating_sub(began.elapsed()));
        let now_ms = clock::now_us() / 1e3;
        let sine = |k: i64| (0.3 * (std::f64::consts::TAU * 440.0 * (n * 960 + k) as f64 / OUT_RATE).sin() * 32767.0) as i16;
        let samples: Vec<i16> = (0..960).map(sine).collect();
        let message = [synced(now_ms, now_ms, now_ms), block((n * 960) as f64, now_ms, &samples)].concat();
        phones.take("abc", OUT_RATE, &message).unwrap();
    }
    let notes: Vec<f64> = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| if let MicEvent::Analyzed(samples) = event { Some(samples[0].midi_note) } else { None })
        .collect();
    assert!(notes.iter().filter(|note| **note == 69.0).count() > 45, "{notes:?}");

    sleep(Duration::from_millis(6500));
    assert!(events.lock().unwrap().contains(&MicEvent::DeviceLost(device_id("abc"))));
    assert!(backend.live_inputs().unwrap().is_empty());
}
