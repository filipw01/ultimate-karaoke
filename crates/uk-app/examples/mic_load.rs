//! What so many microphones cost while they are scored: `mic_load <seconds> <device id>…`, one singer for each side given as
//! `<id>:L` or `<id>:R`, or for the whole device. Each is analysed, heard over the monitor, listened to for a voice and scored
//! in a song of long notes, and the game view's messages are written. Says the processor time, what was lost, and how many
//! ticks had the pitch named in `<id>@<hz>`. For made-up microphones on a sound server of its own.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use uk_audio::AudioBackend;
use uk_audio::mics::{MicEngine, MicEvent, MicSlot, PitchSample, Voices};
use uk_audio::monitor::MonitorMixer;
use uk_audio::port_audio::{PortAudioBackend, use_short_pipewire_cycle};
use uk_core::game::Difficulty;
use uk_core::players::{MicBinding, MicChannelSide, MicMark, PlayerConfig};
use uk_core::screens::{ClockReading, GameScreens, MicReading, NextStep, RoundSinger, ScreenPlayer, ScreenSettings};
use uk_core::songs::Song;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};

#[derive(Default)]
struct Seen {
    samples: Vec<PitchSample>,
    voices: Voices,
    ticks: u32,
    right: Vec<u32>,
    last: Option<Instant>,
    longest: Duration,
}

/// Processor seconds of every thread of this process, by name.
fn processor_sec() -> Vec<(String, f64)> {
    let tasks = std::fs::read_dir("/proc/self/task").unwrap().flatten();
    let one = |task: std::fs::DirEntry| {
        let stat = std::fs::read_to_string(task.path().join("stat")).ok()?;
        let (name, rest) = stat.split_once('(')?.1.rsplit_once(") ")?;
        let mut fields = rest.split(' ').skip(11);
        let ticks: f64 = fields.next()?.parse::<f64>().ok()? + fields.next()?.parse::<f64>().ok()?;
        Some((format!("{} {name}", task.file_name().to_string_lossy()), ticks / 100.0))
    };
    tasks.filter_map(one).collect()
}

fn main() {
    // SAFETY: there is no other thread yet.
    unsafe { use_short_pipewire_cycle() };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: f64 = args[0].parse().expect("seconds");
    let backend: Arc<dyn AudioBackend> = Arc::new(PortAudioBackend::new().expect("PortAudio"));
    let mut wanted_hz = vec![];
    let slots: Vec<MicSlot> = (1..)
        .zip(&args[1..])
        .map(|(player_id, arg)| {
            let (id, hz) = arg.split_once('@').expect("<id>@<hz>");
            wanted_hz.push(hz.parse::<f64>().expect("hz"));
            let (id, side) = match id.split_once(':') {
                Some((id, "L")) => (id, MicChannelSide::Left),
                Some((id, _)) => (id, MicChannelSide::Right),
                None => (id, MicChannelSide::Mono),
            };
            let player = PlayerConfig::new(player_id);
            MicSlot { player_id, mic: MicBinding::new(id, side), input_gain: 1.0, threshold: player.threshold }
        })
        .collect();
    let count = slots.len();

    let seen = Arc::new(Mutex::new(Seen { right: vec![0; count], ..Seen::default() }));
    let to = seen.clone();
    let hz = wanted_hz.clone();
    let engine = MicEngine::start(backend.clone(), &slots, move |event| {
        let MicEvent::Analyzed(samples) = event else { return println!("lost a microphone: {event:?}") };
        let mut seen = to.lock().unwrap();
        let now = Instant::now();
        if let Some(last) = seen.last.replace(now) {
            seen.longest = seen.longest.max(now - last);
        }
        seen.ticks += 1;
        for sample in &samples {
            let i = sample.player_id as usize - 1;
            seen.right[i] += u32::from((sample.frequency_hz / hz[i] - 1.0).abs() < 0.03);
        }
        seen.voices.push(&samples);
        seen.samples = samples;
    });
    let mut monitor = MonitorMixer::new(backend.clone());
    let output = backend.devices().into_iter().find(|d| d.max_output_channels > 0 && d.id.contains("pipewire"));
    if let Some(output) = &output {
        monitor.start(&output.id, 0, engine.inputs());
        monitor.open_if_audible();
    }

    // Notes of half a second, for as long as it runs.
    let notes: String = (0..400)
        .map(|n| {
            format!(": {} 7 {} la\n{}", n * 8, n % 12, if n % 6 == 5 { format!("- {}\n", n * 8 + 7) } else { String::new() })
        })
        .collect();
    let text = format!("#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:240\n#GAP:0\n{notes}E\n");
    let song = Song { notes: Some(parse_notes(&text)), ..parse_song("/a.txt", "a", &text).unwrap() };
    let singers = (1..=count as i32).map(|player_id| RoundSinger {
        player: ScreenPlayer {
            player_id,
            name: format!("Singer {player_id}"),
            mic_name: format!("Microphone {player_id}"),
            color: "blue".into(),
            mark: MicMark::Plain,
            phone: false,
            singer_name: None,
            given_mic_name: None,
        },
        voice: 0,
        mic_delay_ms: 80.0,
        difficulty: Difficulty::Easy,
    });
    let singers: Vec<RoundSinger> = singers.collect();
    let mut screens = GameScreens::new(ScreenSettings::default());
    screens.set_players(singers.iter().map(|s| s.player.clone()).collect());
    screens.set_singers(singers);
    screens.load(song, None).unwrap();
    std::thread::sleep(Duration::from_secs(2));

    let begun = Instant::now();
    screens.play(0.0);
    let reading = |core_sec: f64| ClockReading {
        at_core_sec: core_sec,
        clock_sec: (core_sec - 3.0).max(0.0),
        running: core_sec >= 3.0,
        output_latency_ms: 50.0,
    };
    let (before, lines_before) = (processor_sec(), engine.stats());
    *seen.lock().unwrap() = Seen { right: vec![0; count], ..Seen::default() };
    let (mut bytes, mut scoring, mut worst) = (0, Duration::ZERO, Duration::ZERO);
    while begun.elapsed().as_secs_f64() < seconds {
        let now = begun.elapsed().as_secs_f64();
        let mics: Vec<MicReading> = {
            let seen = seen.lock().unwrap();
            let midi = |s: &PitchSample| MicReading { player_id: s.player_id, midi_note: s.midi_note, level: s.level_rms };
            seen.samples.iter().map(midi).collect()
        };
        let at = Instant::now();
        if screens.advance(reading(now), &mics) == Some(NextStep::StartSong) {
            screens.start(reading(now), None);
        }
        for message in screens.take_messages() {
            bytes += serde_json::to_string(&message).unwrap().len();
        }
        scoring += at.elapsed();
        worst = worst.max(at.elapsed());
        std::thread::sleep(Duration::from_millis(16));
    }
    let ran = begun.elapsed().as_secs_f64();
    let after = processor_sec();
    let used = |name: &str, sec: f64| 100.0 * (sec - before.iter().find(|(n, _)| n == name).map_or(0.0, |(_, s)| *s)) / ran;
    let all: f64 = after.iter().map(|(name, sec)| used(name, *sec)).sum();
    println!("== {count} singers, {} devices, {ran:.1} s: {all:.1} % of one core", engine.stats().len());
    for (name, sec) in &after {
        if used(name, *sec) >= 0.3 {
            println!("   {name}: {:.1} %", used(name, *sec));
        }
    }
    println!(
        "   scoring and messages: {:.2} % of one core, {:.2} ms at the most, {bytes} bytes",
        100.0 * scoring.as_secs_f64() / ran,
        worst.as_secs_f64() * 1e3
    );
    let seen = seen.lock().unwrap();
    println!(
        "   analysis: {:.1} ticks a second, {:.0} ms between two at the most",
        f64::from(seen.ticks) / ran,
        seen.longest.as_secs_f64() * 1e3
    );
    let right: Vec<String> = seen.right.iter().map(|n| format!("{:.1}", 100.0 * f64::from(*n) / f64::from(seen.ticks))).collect();
    println!("   right pitch in % of the ticks: {}", right.join(" "));
    for ((id, now), (_, then)) in engine.stats().iter().zip(&lines_before) {
        println!(
            "   {id}: lost {} blocks, longest callback {:.2} ms, speed {:.5}",
            now.input_overflows - then.input_overflows,
            now.longest_ms,
            now.speed(backend.find(id).map_or(48000.0, |d| d.default_sample_rate_hz)).unwrap_or(0.0)
        );
    }
    if let Some(line) = monitor.line() {
        println!("   monitor: {} underflows, longest callback {:.2} ms", line.stats().output_underflows, line.stats().longest_ms);
    } else {
        println!("   no monitor");
    }
}
