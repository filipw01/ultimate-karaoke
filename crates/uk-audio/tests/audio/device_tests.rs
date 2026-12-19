//! With a sound server. Not run by default. Those that make outputs and microphones run on a sound server of their own,
//! never on the owner's: `tools/heavy.sh tools/own-sound.sh cargo test -p uk-audio -- --ignored --test-threads 1
//! device_tests::on_own_sound --nocapture`. Those whose names begin with `owners_hardware_` open the owner's real speakers or
//! microphones: no script runs them, and they run only with the owner's word.
//! Everything is silent, or so quiet that nobody hears it, and no stream stays open longer than a few seconds.

use std::f64::consts::TAU;
use std::process::{Child, Command as Process, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use uk_audio::editor::{Command, EditorPlayback, Plan, Song, Stem, Tone};
use uk_audio::mics::{MicEngine, MicEvent, MicSlot, offered_inputs};
use uk_audio::monitor::{LatencyTest, MonitorMixer};
use uk_audio::port_audio::{PortAudioBackend, stay_on_the_chosen_device};
use uk_audio::{AudioBackend, AudioLine, InputAccess, OutputOptions, realtime};
use uk_core::players::{MicBinding, MicChannelSide::Mono};

/// A virtual speaker and a virtual mic that hears it, gone when dropped.
struct Cable {
    process: Child,
    speaker: String,
    mic: String,
    /// The speaker as the sound server names it.
    speaker_name: String,
}

impl Cable {
    const SPEAKER: &str = "uk_audio_test_speaker";
    const MIC: &str = "uk_audio_test_mic";

    fn new(backend: &PortAudioBackend) -> Self {
        Self::named(backend, "")
    }

    /// One of several, told apart by `name`.
    fn named(backend: &PortAudioBackend, name: &str) -> Self {
        assert_own_sound();
        let (speaker, mic) = (format!("{}{name}", Self::SPEAKER), format!("{}{name}", Self::MIC));
        let process = Process::new("pw-loopback")
            .arg(format!("--capture-props=media.class=Audio/Sink node.name={speaker}"))
            .arg(format!("--playback-props=media.class=Audio/Source node.name={mic}"))
            .spawn()
            .expect("PipeWire's pw-loopback");
        thread::sleep(Duration::from_millis(500));
        let id = |name| backend.sink_output_id(name).expect("PipeWire's ALSA plugin");
        Self { process, speaker: id(&speaker), mic: id(&mic), speaker_name: speaker }
    }

    /// Plays a recording of `voice_tests::material` into the speaker, so the mic hears it.
    fn play(&self, material: &str) -> Child {
        let dir = std::env::var_os("UK_VOICE_MATERIAL")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../local/audio/voice"));
        Process::new("pw-play")
            .args(["--target", &self.speaker_name, "--format=f32", "--rate=48000", "--channels=1", "--raw"])
            .arg(dir.join(format!("{material}.f32")))
            .stderr(Stdio::null())
            .spawn()
            .expect("pw-play")
    }
}

impl Drop for Cable {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

/// Outputs and microphones are made only on a sound server of their own: on the owner's, other programs would play into
/// them, or be moved away when they go.
fn assert_own_sound() {
    assert!(std::env::var_os("UK_OWN_SOUND").is_some(), "run inside tools/own-sound.sh: it makes outputs");
}

fn pactl(arguments: &[&str]) -> Option<String> {
    let output = Process::new("pactl").args(arguments).stderr(Stdio::null()).output().ok().filter(|o| o.status.success())?;
    String::from_utf8(output.stdout).ok()
}

fn backend() -> Arc<PortAudioBackend> {
    // Without it a stream whose virtual microphone ended went on with a real one, which PipeWire then never closed again.
    // SAFETY: the tests here run one at a time, and nothing of them reads the environment at this moment.
    unsafe { stay_on_the_chosen_device() };
    Arc::new(PortAudioBackend::new().expect("PortAudio"))
}

fn assert_clean(line: &dyn AudioLine, what: &str) {
    let stats = line.stats();
    println!("{what}: {stats:?}, {:.1} ms", line.latency_sec() * 1e3);
    assert!(line.is_active() && stats.callbacks > 10, "{what} runs");
    assert!(!stats.failed, "{what}");
    assert_eq!(0, stats.output_underflows, "{what}");
    assert_eq!(0, realtime::allocations(), "{what}");
}

/// DJ: `PortAudioBackendTests`, there for Windows' five host APIs; here for the two of a distribution's PortAudio.
#[test]
#[ignore = "the owner's real speakers or microphones: only with their word"]
fn owners_hardware_devices_are_listed_once_with_one_default_per_direction() {
    let backend = backend();
    let devices = backend.devices();
    for d in &devices {
        println!("{:60} in {:3} out {:3} {} Hz", d.id, d.max_input_channels, d.max_output_channels, d.default_sample_rate_hz);
        assert_eq!(Some(d), backend.find(&d.id).as_ref());
        assert_eq!(Some(&d.id), backend.find(&d.name).map(|f| f.id).as_ref(), "by its full name");
    }
    let ids: std::collections::HashSet<_> = devices.iter().map(|d| &d.id).collect();
    assert_eq!(devices.len(), ids.len());
    assert!(devices.iter().filter(|d| d.is_default_input).count() <= 1);
    assert_eq!(1, devices.iter().filter(|d| d.is_default_output).count());
    assert!(backend.refresh_devices());
    assert_eq!(devices, backend.devices());
}

/// A microphone is watched during a song by what the kernel calls it, so PortAudio has to call it the same.
#[test]
#[cfg(target_os = "linux")]
#[ignore = "the owner's real speakers or microphones: only with their word"]
fn owners_hardware_the_kernels_names_are_those_of_the_list() {
    let read = |file: &str| std::fs::read_to_string(format!("/proc/asound/{file}")).unwrap();
    let live = uk_audio::port_audio::capture_names(&read("cards"), &read("pcm"));
    let devices = backend().devices();
    let listed: std::collections::HashSet<String> = devices
        .iter()
        .filter(|d| d.max_input_channels > 0 && uk_audio::port_audio::hw_name(&d.name).is_some())
        .map(|d| d.name.clone())
        .collect();
    println!("{live:#?}");
    assert!(listed.is_subset(&live), "{listed:#?}");
}

/// Every microphone of the kernel is in the list, with a reason if it is not simply there. One that PipeWire has open is
/// heard through it, at its own rate, both channels for themselves. Needs one that PipeWire has open.
#[test]
#[cfg(target_os = "linux")]
#[ignore = "the owner's real speakers or microphones: only with their word"]
fn owners_hardware_a_microphone_in_use_is_listed_and_heard() {
    let backend = backend();
    let devices = backend.devices();
    let live = backend.live_inputs().expect("ALSA");
    for d in offered_inputs(&live) {
        assert!(devices.iter().any(|other| other.id == d.id && other.is_input()), "{}", d.id);
        println!("{}: {:?}", d.id, backend.input_access(&d.id));
    }
    let shared = offered_inputs(&devices).find(|d| matches!(backend.input_access(&d.id), InputAccess::Shared { .. }));
    let shared = shared.expect("a microphone PipeWire has open");
    let differ = Arc::new(AtomicU64::new(0));
    let counted = differ.clone();
    let count = move |samples: &[f32], _: usize, channels: usize, _: &uk_audio::BlockTime| {
        counted.fetch_add(samples.chunks(channels).filter(|f| f[0] != f[channels - 1]).count() as u64, Relaxed);
    };
    let line = backend.open_input(&shared.id, 2, Box::new(count)).unwrap();
    thread::sleep(Duration::from_millis(2500));
    assert_clean(&*line, &shared.id);
    let (stats, rate) = (line.stats(), line.sample_rate_hz());
    assert_eq!(shared.default_sample_rate_hz, rate);
    assert!((0.98..1.02).contains(&stats.speed(rate).unwrap()), "{stats:?}");
    assert!(differ.load(Relaxed) > stats.frames / 2, "left and right are two microphones");
}

/// What PipeWire does by itself: it gives us another microphone.
#[test]
#[ignore = "needs tools/own-sound.sh"]
fn on_own_sound_a_source_that_is_not_there_is_refused() {
    assert_own_sound();
    let backend = backend();
    let id = backend.sink_output_id("uk_audio_no_such_source").expect("PipeWire's ALSA plugin");
    assert!(backend.open_input(&id, 2, Box::new(|_, _, _, _| {})).is_err());
}

/// DJ: `Linux_EverySinkOpens`.
#[test]
#[ignore = "the owner's real speakers or microphones: only with their word"]
fn owners_hardware_every_sink_opens_and_runs() {
    let backend = backend();
    let sinks = pactl(&["list", "short", "sinks"]).expect("PipeWire or PulseAudio");
    for sink in sinks.lines().filter_map(|l| l.split('\t').nth(1)) {
        let id = backend.sink_output_id(sink).expect("a sound server's ALSA plugin");
        let line = backend.open_output(&id, OutputOptions::default(), Box::new(|_, _, _, _| {})).unwrap();
        assert!(!backend.refresh_devices(), "refused while a stream is open");
        thread::sleep(Duration::from_millis(400));
        assert_clean(&*line, sink);
    }
    assert!(backend.refresh_devices());
}

/// Opens the singing mics for two seconds. Nothing is kept.
#[test]
#[ignore = "the owner's real speakers or microphones: only with their word"]
fn owners_hardware_every_offered_mic_delivers() {
    let backend = backend();
    let devices = backend.devices();
    let slots: Vec<MicSlot> = offered_inputs(&devices)
        .zip(1..)
        .map(|(d, player_id)| MicSlot { player_id, mic: MicBinding::new(&d.id, Mono), input_gain: 1.0, threshold: 0.0 })
        .collect();
    let passes = Arc::new(AtomicU64::new(0));
    let counted = passes.clone();
    let engine = MicEngine::start(backend.clone(), &slots, move |event| match event {
        MicEvent::Analyzed(_) => {
            counted.fetch_add(1, Relaxed);
        }
        MicEvent::DeviceLost(device) | MicEvent::DeviceBack(device) => panic!("{device} stopped"),
    });
    thread::sleep(Duration::from_secs(2));
    println!("not responding: {:?}", engine.not_responding());
    for (device, stats) in engine.stats() {
        println!("{device}: {stats:?}");
        assert!(stats.callbacks > 10 && !stats.failed, "{device}");
    }
    let count = engine.stats().len();
    assert_eq!(0, realtime::allocations());
    assert!(count == 0 || (50..=62).contains(&passes.load(Relaxed)), "{passes:?} passes");
}

/// Through a speaker nobody hears: what DJ's calibration measures, without air.
#[test]
#[ignore = "needs tools/own-sound.sh"]
fn on_own_sound_the_latency_test_hears_its_tone() {
    let backend = backend();
    let cable = Cable::new(&backend);
    let test = LatencyTest { trials: 3, ..LatencyTest::default() };
    let result =
        test.run(&*backend, &cable.speaker, &MicBinding::new(&cable.mic, Mono), &AtomicBool::new(false), |_| {}).unwrap();
    println!("{result:?}");
    assert_eq!(3, result.trials_ms.len());
    assert!((40.0..300.0).contains(&result.median_ms));
}

/// The singers hear themselves while another program holds PipeWire at its long cycle (a browser, libmpv). In the spike
/// an output with the device's short buffer stood still then.
#[test]
#[ignore = "needs tools/own-sound.sh"]
fn on_own_sound_the_monitor_runs_beside_a_program_with_a_long_cycle() {
    let backend = backend();
    let cable = Cable::new(&backend);
    let mut other = Process::new("pw-play")
        .args([
            "--latency=2048",
            "--target",
            Cable::SPEAKER,
            "--format=s16",
            "--rate=48000",
            "--channels=2",
            "--raw",
            "/dev/zero",
        ])
        .stderr(Stdio::null())
        .spawn()
        .expect("pw-play");
    thread::sleep(Duration::from_millis(500));

    let slots = [MicSlot { player_id: 1, mic: MicBinding::new(&cable.mic, Mono), input_gain: 1.0, threshold: 0.0 }];
    let engine = MicEngine::start(backend.clone(), &slots, |_| {});
    let mut monitor = MonitorMixer::new(backend.clone());
    monitor.start(&cable.speaker, 0, engine.inputs());
    // Quiet enough not to feed back: the mic hears the monitor.
    monitor.set_gain(1, 0.1);
    monitor.open_if_audible();
    thread::sleep(Duration::from_secs(4));
    let line = monitor.line().expect("an open output");
    let (stats, rate) = (line.stats(), line.sample_rate_hz());
    assert!(other.try_wait().unwrap().is_none(), "the other program plays");
    let _ = other.kill();
    let _ = other.wait();
    println!("{stats:?}, {:.1} ms", line.latency_sec() * 1e3);
    let expected = 4.0 * rate / 512.0;
    assert!(stats.callbacks as f64 > 0.9 * expected, "{} of {expected} callbacks: it stood still", stats.callbacks);
    assert!(stats.output_underflows <= 1, "{stats:?}");
    assert_eq!(0, realtime::allocations());
}

/// The editor on the default output, at a loudness nobody hears, with everything it can do.
#[test]
#[ignore = "the owner's real speakers or microphones: only with their word"]
fn owners_hardware_the_editor_plays_without_a_drop_out() {
    let backend = backend();
    let output = backend.devices().into_iter().find(|d| d.is_default_output).expect("an output");
    let rate = output.default_sample_rate_hz as u32;
    let wave: Vec<f32> = (0..rate * 20).map(|i| (0.3 * (TAU * 220.0 * f64::from(i) / f64::from(rate)).sin()) as f32).collect();
    let song = Arc::new(Song::new(rate, vec![Stem::new([wave.clone(), wave])]));
    let mut playback = EditorPlayback::open(&*backend, &output.id, 0, song).unwrap();
    let tones = (0..40).map(|n| i64::from(rate) * n / 2).map(|at| Tone { start: at, end: at + 4800, hz: 440.0 }).collect();
    let second = i64::from(rate);
    for command in [
        Command::Master(0.0003),
        Command::Plan(Arc::new(Plan::new(tones, vec![]))),
        Command::Play,
        Command::Speed(0.7),
        Command::Seek(5 * second),
        Command::Loop(Some((5 * second, 6 * second))),
        Command::Scrub(Some(8 * second)),
        Command::Scrub(None),
        Command::Loop(None),
    ] {
        assert!(playback.send(command));
        thread::sleep(Duration::from_millis(400));
    }
    let position = playback.position().unwrap();
    println!("{position:?}");
    assert_eq!(0.7, position.speed);
    assert!((position.at_us - uk_audio::clock::now_us()).abs() < 500_000.0);
    assert_clean(playback.line(), "the editor");
}

/// What comes back from the virtual speaker is heard when the output said it would be: the two clocks are one.
#[test]
#[ignore = "needs tools/own-sound.sh"]
fn on_own_sound_block_times_of_an_output_and_an_input_agree() {
    let backend = backend();
    let cable = Cable::new(&backend);
    let (played, recorded): (Arc<Mutex<f64>>, Arc<Mutex<f64>>) = Default::default();
    let heard = recorded.clone();
    let input = backend.open_input(
        &cable.mic,
        2,
        Box::new(move |samples, _, channels, time| {
            let first = samples.chunks(channels).position(|f| f[0].abs() > 0.1);
            if let (Some(frame), Ok(mut at)) = (first, heard.try_lock())
                && *at == 0.0
            {
                *at = time.at_us + frame as f64 / 48000.0 * 1e6;
            }
        }),
    );
    let _input = input.unwrap();
    let (said, mut blocks) = (played.clone(), 0);
    let output = backend.open_output(
        &cable.speaker,
        OutputOptions::default(),
        Box::new(move |out, _, _, time| {
            blocks += 1;
            if blocks == 100 {
                out.fill(0.5);
                *said.lock().unwrap() = time.at_us;
            }
        }),
    );
    let _output = output.unwrap();
    thread::sleep(Duration::from_secs(2));
    let (played, recorded) = (*played.lock().unwrap(), *recorded.lock().unwrap());
    println!("recorded {:.1} ms after it was said to be heard", (recorded - played) / 1e3);
    assert!(played > 0.0 && recorded > 0.0);
    assert!((recorded - played).abs() < 60_000.0);
}

/// DJ measured an output at 29 % of its speed with a buffer of 8.7 ms, less than a block. Ours gets two blocks at least, and
/// keeps up with short PipeWire cycles; without them it gets 50 ms. Every sink and a virtual one, at both usual rates. Run it
/// also with `PIPEWIRE_QUANTUM=512/48000`, which is what `use_short_pipewire_cycle` sets.
#[test]
#[ignore = "needs tools/own-sound.sh"]
fn on_own_sound_an_output_with_the_shortest_buffer_runs_at_full_speed() {
    let backend = backend();
    let cable = Cable::new(&backend);
    let sinks = pactl(&["list", "short", "sinks"]).expect("PipeWire or PulseAudio");
    let mut outputs: Vec<String> = sinks.lines().filter_map(|l| backend.sink_output_id(l.split('\t').nth(1)?)).collect();
    outputs.retain(|id| *id != cable.speaker);
    outputs.push(cable.speaker.clone());
    let mut slow = vec![];
    for (output, rate) in outputs.iter().flat_map(|o| [(o, 44100.0), (o, 48000.0)]) {
        let options = OutputOptions { sample_rate_hz: Some(rate), ..OutputOptions::default() };
        let line = backend.open_output(output, options, Box::new(|_, _, _, _| {})).unwrap();
        thread::sleep(Duration::from_secs(3));
        let (stats, rate) = (line.stats(), line.sample_rate_hz());
        let speed = stats.speed(rate).expect("over two seconds");
        println!(
            "{output} @ {rate}: {:.1} ms, speed {speed:.3}, {} underflows",
            line.latency_sec() * 1e3,
            stats.output_underflows
        );
        if !(0.98..1.02).contains(&speed) || stats.output_underflows > 1 {
            slow.push(format!("{output} @ {rate}: {stats:?}"));
        }
    }
    assert!(slow.is_empty(), "{slow:#?}");
}

/// WirePlumber moves a stream opened on the default output to each new default (an HDMI screen
/// switched on), while the app believes it plays on the one chosen. Pinned, it stays; it waits in silence while its
/// output is gone, and plays there again when it is back.
#[test]
#[ignore = "needs tools/own-sound.sh"]
fn on_own_sound_a_stream_stays_on_the_output_it_was_opened_on() {
    assert_own_sound();
    const CHOSEN: &str = "uk_pin_chosen";
    const NEWCOMER: &str = "uk_pin_newcomer";
    let make = |name: &str, priority: u32| {
        let property = format!("sink_properties=priority.session={priority}");
        let module = pactl(&["load-module", "module-null-sink", &format!("sink_name={name}"), "rate=48000", &property]);
        thread::sleep(Duration::from_millis(1500));
        module.expect("a silent output").trim().to_owned()
    };
    let remove = |module: &str| {
        pactl(&["unload-module", module]);
        thread::sleep(Duration::from_millis(1500));
    };
    // The sink each stream plays into, by name; none while it waits.
    let streams_on = || {
        let sinks = pactl(&["list", "short", "sinks"]).unwrap_or_default();
        let name_of =
            |index: &str| sinks.lines().find_map(|l| l.split_once('\t').filter(|(i, _)| *i == index)?.1.split('\t').next());
        let inputs = pactl(&["list", "short", "sink-inputs"]).unwrap_or_default();
        inputs.lines().map(|l| l.split('\t').nth(1).and_then(name_of).unwrap_or("none").to_owned()).collect::<Vec<_>>()
    };
    let default = || pactl(&["get-default-sink"]).unwrap_or_default().trim().to_owned();

    let backend = backend();
    let chosen = make(CHOSEN, 1000);
    assert_eq!(CHOSEN, default());
    let id = backend.sink_output_id(CHOSEN).expect("PipeWire's ALSA plugin");
    let line = backend.open_output(&id, OutputOptions::default(), Box::new(|_, _, _, _| {})).unwrap();
    thread::sleep(Duration::from_millis(1000));
    assert_eq!(vec![CHOSEN.to_owned()], streams_on());

    let newcomer = make(NEWCOMER, 2000);
    assert_eq!(NEWCOMER, default());
    assert_eq!(vec![CHOSEN.to_owned()], streams_on(), "not moved to the new default");

    remove(&chosen);
    assert!(!streams_on().contains(&NEWCOMER.to_owned()), "no fallback: {:?}", streams_on());
    assert!(!line.stats().failed, "it waits");

    let chosen = make(CHOSEN, 1000);
    assert_eq!(vec![CHOSEN.to_owned()], streams_on(), "back on its output");
    assert!(!line.stats().failed);
    drop(line);
    remove(&chosen);
    remove(&newcomer);
}

/// CPU time of this process so far, in seconds (`/proc/self/stat`, at the usual 100 ticks a second).
fn cpu_sec() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = stat.rsplit_once(')').unwrap().1.split_whitespace().collect();
    (fields[11].parse::<f64>().unwrap() + fields[12].parse::<f64>().unwrap()) / 100.0
}

/// The engine's chain for each of these microphones, opened straight: the engine waits for microphones the system lists
/// as cards, and these are the sound server's. Analysed 30 times a second, as the engine's thread does.
struct OpenMics {
    _lines: Vec<Box<dyn AudioLine>>,
    pipelines: Vec<uk_audio::mics::MicPipeline>,
}

impl OpenMics {
    fn new(backend: &PortAudioBackend, cables: &[&Cable]) -> Self {
        let (mut lines, mut pipelines) = (vec![], vec![]);
        for (cable, player_id) in cables.iter().zip(1..) {
            let pipeline = uk_audio::mics::MicPipeline::new(player_id, Mono, 48000.0);
            pipeline.input().set_threshold(0.003);
            let callback = uk_audio::mics::input_callback(vec![pipeline.input().clone()]);
            lines.push(backend.open_input(&cable.mic, 2, callback).expect("a virtual microphone"));
            pipelines.push(pipeline);
        }
        Self { _lines: lines, pipelines }
    }

    /// What `voices` says within `seconds`, with the loudest level and the voiced ticks of each microphone.
    fn listen(&mut self, voices: &mut uk_audio::mics::Voices, seconds: f64) -> Vec<uk_audio::mics::VoiceEvent> {
        let (mut heard, mut levels) = (vec![], vec![(0.0f64, 0usize); self.pipelines.len()]);
        for _ in 0..(seconds * 30.0) as usize {
            thread::sleep(Duration::from_millis(33));
            let samples: Vec<_> = self.pipelines.iter_mut().map(|p| p.analyze()).collect();
            for (s, (loudest, voiced)) in samples.iter().zip(&mut levels) {
                *loudest = s.level_rms.max(*loudest);
                *voiced += usize::from(s.clarity >= uk_audio::mics::VOICED_CLARITY && s.frequency_hz > 0.0);
            }
            heard.extend(voices.push(&samples));
        }
        println!("loudest level and voiced ticks: {levels:?}");
        heard
    }
}

/// Two virtual microphones hear one talker: the held one close, the other as one lying a metre away
/// (`local/audio/voice/make.py`). Then the other way round.
#[test]
#[ignore = "needs tools/own-sound.sh and the material of local/audio/voice/make.py"]
fn on_own_sound_two_microphones_tell_the_held_one_from_the_one_on_the_table() {
    use uk_audio::mics::{VoiceEvent, Voices};
    let backend = backend();
    let (one, two) = (Cable::named(&backend, "_1"), Cable::named(&backend, "_2"));
    let mut mics = OpenMics::new(&backend, &[&one, &two]);
    let mut voices = Voices::new();
    let heard = |events: &[VoiceEvent], player: i32| {
        events.iter().copied().find(|e| matches!(e, VoiceEvent::Heard { player_id, .. } if *player_id == player))
    };

    let quiet = mics.listen(&mut voices, 3.0);
    assert!(quiet.is_empty(), "{quiet:?}");
    for (held, lying, close, far, recording) in [(1, 2, &one, &two, "speech_pl"), (2, 1, &two, &one, "singing")] {
        voices.reset();
        let (mut a, mut b) = (close.play(recording), far.play(&format!("{recording}_table")));
        let events = mics.listen(&mut voices, if recording == "singing" { 17.0 } else { 11.0 });
        let _ = (a.wait(), b.wait());
        println!("{recording} into {held}: {events:?}");
        let first = heard(&events, held).expect("the held one is heard");
        assert!(first.is_clearly_loudest(), "{first:?}");
        if let Some(on_the_table) = heard(&events, lying) {
            assert!(!on_the_table.is_clearly_loudest(), "{on_the_table:?}");
        }
    }
    for noise in ["cough", "bump", "room"] {
        voices.reset();
        let mut a = one.play(noise);
        let events = mics.listen(&mut voices, if noise == "room" { 8.0 } else { 3.0 });
        let _ = a.wait();
        assert!(events.is_empty(), "{noise}: {events:?}");
    }
}

/// What four open microphones cost while nobody sings: the streams, the analysis and the voices, nothing played.
#[test]
#[ignore = "needs tools/own-sound.sh"]
fn on_own_sound_four_open_microphones_cost() {
    let backend = backend();
    let cables: Vec<Cable> = (1..=4).map(|n| Cable::named(&backend, &format!("_{n}"))).collect();
    let idle = cpu_sec();
    thread::sleep(Duration::from_secs(5));
    let idle = (cpu_sec() - idle) / 5.0;
    let mut mics = OpenMics::new(&backend, &cables.iter().collect::<Vec<_>>());
    let mut voices = uk_audio::mics::Voices::new();
    mics.listen(&mut voices, 1.0);
    let open = cpu_sec();
    mics.listen(&mut voices, 10.0);
    let open = (cpu_sec() - open) / 10.0;
    println!("four microphones open: {:.1} % of one core (before: {:.1} %)", open * 100.0, idle * 100.0);
    for line in &mics._lines {
        let stats = line.stats();
        assert!(stats.callbacks > 100 && !stats.failed, "{stats:?}");
    }
    assert_eq!(0, realtime::allocations());
}
