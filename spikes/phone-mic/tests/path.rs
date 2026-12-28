use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use phone_mic::backend::PhoneBackend;
use phone_mic::certificate::server_config;
use phone_mic::lab::{RATE, judge, song};
use phone_mic::placer::{OUT_RATE, Placer};
use phone_mic::protocol::read;
use uk_audio::mics::{MicEngine, MicEvent, MicSlot};
use uk_audio::{AudioBackend, clock};
use uk_core::players::{MicBinding, MicChannelSide};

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

#[test]
fn records_are_read_one_after_the_other() {
    let mut placer = Placer::new(OUT_RATE);
    let mut question = vec![3, 0, 0, 0, 0, 0, 0, 0];
    question.extend(12.5f64.to_le_bytes());
    let message = [block(0.0, 20.0, &[16384; 960]), synced(100.0, 105.0, 110.0), question].concat();
    let mut answer = vec![];
    assert!(read(&message, 777.0, &mut placer, &mut answer, || false));
    assert_eq!(placer.stats.blocks, 1);
    assert_eq!(placer.stats.round_trip_ms, 10.0);
    assert_eq!(answer.len(), 24);
    assert_eq!(answer[8..16], 12.5f64.to_le_bytes());
    assert_eq!(answer[16..24], 777f64.to_le_bytes());
}

#[test]
fn anything_else_is_refused_and_breaks_nothing() {
    let whole = block(0.0, 20.0, &[1; 960]);
    for bytes in [&whole[..whole.len() - 1], &whole[..5], &[9, 9, 9][..], &[2, 0][..], &[3][..]] {
        assert!(!read(bytes, 0.0, &mut Placer::new(OUT_RATE), &mut vec![], || false));
    }
    for first in [f64::NAN, -1.0, f64::INFINITY] {
        let mut placer = Placer::new(OUT_RATE);
        read(&block(first, 20.0, &[1; 960]), 0.0, &mut placer, &mut vec![], || false);
        assert_eq!(placer.stats.blocks, 0);
    }
}

#[test]
fn the_certificate_stays_the_same_until_the_address_changes() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("certificate");
    let _ = std::fs::remove_dir_all(&folder);
    let pem = || std::fs::read_to_string(folder.join("certificate.pem")).unwrap();
    server_config(&folder, "127.0.0.1".parse().unwrap()).unwrap();
    let first = pem();
    server_config(&folder, "127.0.0.1".parse().unwrap()).unwrap();
    assert_eq!(pem(), first);
    server_config(&folder, "192.0.2.7".parse().unwrap()).unwrap();
    assert_ne!(pem(), first);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(folder.join("certificate.pem")).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

/// Two seconds of A4 through the app's engine; the phone goes away and is lost.
#[test]
fn the_engine_hears_a_phone_like_any_microphone() {
    let backend = PhoneBackend::start(60.0);
    let phone = backend.phone("phone", OUT_RATE);
    let events = Arc::new(Mutex::new(vec![]));
    let told = events.clone();
    let slot = MicSlot { player_id: 7, mic: MicBinding::new("phone", MicChannelSide::Left), input_gain: 1.0, threshold: 0.003 };
    let engine = MicEngine::start(backend.clone(), &[slot], move |event| told.lock().unwrap().push(event));
    assert!(engine.is_open(7));

    let began = Instant::now();
    for n in 0..100i64 {
        let due = Duration::from_millis(20 * (n as u64 + 1));
        sleep(due.saturating_sub(began.elapsed()));
        let now_ms = clock::now_us() / 1e3;
        let mut placer = phone.placer();
        placer.sync(now_ms, now_ms, now_ms);
        let sine =
            move |k: i32| (0.3 * (std::f64::consts::TAU * 440.0 * (n * 960 + i64::from(k)) as f64 / OUT_RATE).sin()) as f32;
        placer.block(1, n * 960, now_ms, (0..960).map(sine));
        phone.heard();
    }
    let notes: Vec<f64> = events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| if let MicEvent::Analyzed(samples) = event { Some(samples[0].midi_note) } else { None })
        .collect();
    assert!(notes.iter().filter(|note| **note == 69.0).count() > 45, "{notes:?}");
    assert_eq!(engine.pace().slips, 0);

    sleep(Duration::from_millis(6500));
    assert!(events.lock().unwrap().contains(&MicEvent::DeviceLost("phone".into())));
    assert!(backend.live_inputs().unwrap().is_empty());
}

/// The judge itself: a tape that is late by 100 ms, has a hole, and from its middle on is 30 ms later.
#[test]
fn the_judge_sees_holes_and_shifts() {
    let song = song(20, 3);
    let mut tape = vec![0.0; 4800];
    tape.extend(&song);
    tape.extend([0.0; RATE]);
    tape[5 * RATE..5 * RATE + 4800].fill(0.0);
    let fine = judge(&song, &tape).unwrap();
    assert_eq!(fine.begins_at, 4800);
    assert!(fine.places.iter().all(|p| *p == 100.0));
    assert!(fine.silent_share > 0.004 && fine.silent_share < 0.008);
    let cut = 12 * RATE;
    let mut moved = tape[..cut].to_vec();
    moved.extend([0.0; 1440]);
    moved.extend(&tape[cut..]);
    let moved = judge(&song, &moved).unwrap();
    assert!(moved.places.contains(&100.0) && moved.places.contains(&130.0));
}

#[test]
fn the_judge_finds_the_beginning_of_any_song() {
    std::thread::scope(|scope| {
        for seed in 1..=8 {
            scope.spawn(move || {
                let song = song(20, seed);
                let mut tape = vec![0.0; 100 * seed as usize];
                tape.extend(&song);
                tape.extend([0.0; RATE]);
                let verdict = judge(&song, &tape).unwrap();
                assert_eq!(verdict.begins_at, 100 * seed as i64);
                assert_eq!((verdict.unknown_share, verdict.silent_share), (0.0, 0.0));
                assert_eq!(verdict.pitch.same, verdict.pitch.sung);
            });
        }
    });
}
