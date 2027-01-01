use std::collections::HashMap;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use tempfile::TempDir;
use uk_app::core_now_ms;
use uk_app::desk::{Mic, MicOption, Side};
use uk_app::editor_audio::{
    Addresses, AudioPlan, EditorAudio, EditorCommand, EditorDevices, EditorMessage, MicrophoneMessage, Mix, NoteTone, PlanClick,
    PlaybackMessage, SongRange, Source, fetch_from_engine,
};
use uk_audio::editor::decode;
use uk_audio::wav::WavWriter;
use uk_core::players::MicBinding;

use crate::room::{BUFFER_US, RATE, Room, mic, speaker, until};

struct Desk {
    round_trip_ms: f64,
    output: Mutex<Option<String>>,
}

impl EditorDevices for Desk {
    fn output(&self) -> Option<(String, usize)> {
        Some((self.output.lock().unwrap().clone()?, 0))
    }
    fn microphones(&self) -> Vec<MicOption> {
        let option = |side, label: &str| MicOption {
            mic: Mic { device_id: "USB".into(), side },
            label: label.into(),
            used_by: None,
            note: None,
        };
        vec![option(Side::Left, "USB — Left"), option(Side::Right, "USB — Right")]
    }
    fn default_microphone(&self) -> Option<String> {
        Some("USB".into())
    }
    fn round_trip_ms(&self, _: &MicBinding) -> f64 {
        self.round_trip_ms
    }
}

struct Setup {
    room: Arc<Room>,
    desk: Arc<Desk>,
    audio: Arc<EditorAudio>,
    messages: Arc<Mutex<Vec<EditorMessage>>>,
    /// What is at which address.
    files: Arc<Mutex<HashMap<String, PathBuf>>>,
    folder: TempDir,
}

const CLICK_AT_SEC: f64 = 1.5;

/// 48 kHz mono: quiet, with one short click.
fn click_at(sec: f64, seconds: f64) -> Vec<f32> {
    let mut samples = vec![0f32; (seconds * RATE) as usize];
    let first = (sec * RATE) as usize;
    samples[first..first + 24].fill(0.8);
    samples
}

fn tone(hz: f64, gain: f64, seconds: f64) -> Vec<f32> {
    (0..(seconds * RATE) as usize).map(|i| (gain * (TAU * hz * i as f64 / RATE).sin()) as f32).collect()
}

fn write(path: &Path, samples: &[f32]) {
    let mut wav = WavWriter::create(path, RATE as u32, 1).unwrap();
    wav.write(samples).unwrap();
    wav.finish().unwrap();
}

/// The vocals are a tone of 220 Hz for four seconds; the full mix clicks once and is a second longer.
fn setup() -> Setup {
    let room = Room::with(vec![mic("USB", 2), speaker("Speaker"), speaker("Other")]);
    let desk = Arc::new(Desk { round_trip_ms: 0.0, output: Mutex::new(Some("Speaker".into())) });
    setup_in(room, desk)
}

fn setup_in(room: Arc<Room>, desk: Arc<Desk>) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let files: Arc<Mutex<HashMap<String, PathBuf>>> = Arc::default();
    for (address, samples) in [("v", tone(220.0, 0.5, 4.0)), ("o", click_at(CLICK_AT_SEC, 5.0)), ("i", tone(330.0, 0.2, 4.0))] {
        let path = folder.path().join(address);
        write(&path, &samples);
        files.lock().unwrap().insert(address.into(), path);
    }
    let there = files.clone();
    let fetch = move |address: &str, to: &Path| {
        let from = there.lock().unwrap().get(address).cloned().ok_or_else(|| format!("{address}: 404"))?;
        std::fs::copy(from, to).map(drop).map_err(|e| e.to_string())
    };
    let audio = Arc::new(EditorAudio::new(room.clone(), desk.clone(), Arc::new(fetch)));
    let messages: Arc<Mutex<Vec<EditorMessage>>> = Arc::default();
    let heard = messages.clone();
    audio.listen(move |message| heard.lock().unwrap().push(message));
    Setup { room, desk, audio, messages, files, folder }
}

impl Setup {
    fn open(&self) -> f64 {
        let addresses = Addresses {
            vocals: Some("v".into()),
            original: Some("o".into()),
            edited: Some("not there".into()),
            instrumental: Some("i".into()),
        };
        self.audio.open(&addresses).unwrap().duration_ms
    }

    fn send(&self, command: EditorCommand) {
        self.audio.send(command).unwrap();
    }

    fn playback(&self) -> Vec<PlaybackMessage> {
        let all = self.messages.lock().unwrap();
        all.iter().filter_map(|m| if let EditorMessage::Playback(p) = m { Some(*p) } else { None }).collect()
    }

    fn microphone(&self) -> Vec<MicrophoneMessage> {
        let all = self.messages.lock().unwrap();
        all.iter().filter_map(|m| if let EditorMessage::Microphone(p) = m { Some(*p) } else { None }).collect()
    }

    /// The message about the next jump after `jump`.
    fn after_jump(&self, jump: u32) -> PlaybackMessage {
        let find = || self.playback().into_iter().find(|p| p.jump > jump);
        until("a jump", || find().is_some());
        find().unwrap()
    }

    fn last_jump(&self) -> u32 {
        thread::sleep(Duration::from_millis(60));
        self.playback().last().map_or(0, |p| p.jump)
    }
}

fn mix(source: Source) -> EditorCommand {
    EditorCommand::Mix { mix: Mix { source, song: 1.0, tones: 0.25, clicks: 0.3 } }
}

#[test]
fn opens_what_can_be_read_paused_at_the_start() {
    let setup = setup();
    assert!((setup.open() - 5000.0).abs() < 1.0, "the longest one's length");
    until("the first message", || !setup.playback().is_empty());
    let first = setup.playback()[0];
    assert_eq!((false, 0.0, 1.0, None), (first.playing, first.position_ms, first.speed, first.r#loop));
    thread::sleep(Duration::from_millis(200));
    assert_eq!(1, setup.playback().len(), "nothing happens");
    setup.audio.close();
    assert!(setup.room.open().is_empty());
    assert!(setup.audio.send(EditorCommand::Play).is_err());
    assert!(setup.audio.open(&Addresses { vocals: Some("no".into()), ..Default::default() }).unwrap_err().contains("404"));
    assert!(setup.audio.open(&Addresses::default()).is_err());
}

#[test]
fn says_where_it_is_twenty_times_a_second() {
    let setup = setup();
    setup.open();
    let before = setup.last_jump();
    setup.send(EditorCommand::Seek { ms: 1000.0 });
    let sought = setup.after_jump(before);
    assert_eq!((false, 1000.0), (sought.playing, sought.position_ms));
    setup.send(EditorCommand::Play);
    let started = setup.after_jump(sought.jump);
    assert!(started.playing && started.jump_at_ms <= started.at_ms);
    let from = setup.playback().len();
    thread::sleep(Duration::from_secs(1));
    let heard = setup.playback()[from..].to_vec();
    assert!((15..=22).contains(&heard.len()), "{} messages", heard.len());
    for p in &heard {
        let position_ms = started.position_ms + (p.at_ms - started.at_ms);
        assert!((p.position_ms - position_ms).abs() < 4.0, "{} instead of {position_ms}", p.position_ms);
    }
    let ahead_ms = heard.last().unwrap().at_ms - core_now_ms();
    assert!((-60.0..60.0).contains(&ahead_ms), "on the core's clock: {ahead_ms}");
    setup.send(EditorCommand::Pause);
    assert!(!setup.after_jump(started.jump).playing);
}

#[test]
fn speed_and_loop_are_told_and_it_stops_at_the_end() {
    let setup = setup();
    setup.open();
    setup.send(EditorCommand::Speed { speed: 0.5 });
    let range = SongRange { start_ms: 500.0, end_ms: 700.0 };
    setup.send(EditorCommand::Loop { r#loop: Some(range) });
    setup.send(EditorCommand::Seek { ms: 500.0 });
    setup.send(EditorCommand::Play);
    until("the loop", || setup.playback().last().is_some_and(|p| p.playing && p.r#loop == Some(range) && p.speed == 0.5));
    let jump = setup.playback().last().unwrap().jump;
    thread::sleep(Duration::from_millis(900));
    let last = *setup.playback().last().unwrap();
    assert_eq!(jump, last.jump, "going round is no jump");
    assert!((499.0..=701.0).contains(&last.position_ms), "{}", last.position_ms);
    setup.send(EditorCommand::Loop { r#loop: None });
    setup.send(EditorCommand::Speed { speed: 1.0 });
    setup.send(EditorCommand::Seek { ms: 3900.0 });
    until("the end", || setup.playback().last().is_some_and(|p| !p.playing && p.position_ms > 3990.0));
}

#[test]
fn another_source_is_heard_in_the_same_place() {
    let setup = setup();
    setup.open();
    setup.send(EditorCommand::Play);
    until("the vocals", || setup.room.loudness(30) > 0.4 && setup.playback().last().is_some_and(|p| p.playing));
    let jump = setup.playback().last().unwrap().jump;
    setup.send(mix(Source::Original));
    until("the mix, which is quiet there", || setup.room.loudness(30) < 0.01);
    setup.send(mix(Source::Instrumental));
    until("the music alone", || (0.15..0.25).contains(&setup.room.loudness(30)));
    setup.send(mix(Source::Vocals));
    until("the vocals again", || setup.room.loudness(30) > 0.4);
    assert_eq!(jump, setup.playback().last().unwrap().jump);
    setup.send(mix(Source::Edited));
    thread::sleep(Duration::from_millis(100));
    assert!(setup.room.loudness(30) > 0.4, "one that is not there changes nothing");
    let muted = Mix { source: Source::Vocals, song: 0.0, tones: 0.0, clicks: 0.0 };
    setup.send(EditorCommand::Mix { mix: muted });
    until("silence", || setup.room.loudness(30) < 0.001);
}

#[test]
fn tones_and_clicks_of_the_plan_a_lone_tone_and_a_held_playhead() {
    let setup = setup();
    setup.open();
    let muted = Mix { source: Source::Vocals, song: 0.0, tones: 0.25, clicks: 0.3 };
    setup.send(EditorCommand::Mix { mix: muted });
    setup.send(EditorCommand::Tone { pitch: Some(69.0), length_ms: Some(150.0) });
    until("a lone tone while paused", || setup.room.loudness(30) > 0.1);
    until("its end", || setup.room.loudness(30) < 0.001);
    let tones = vec![NoteTone { start_ms: 1000.0, end_ms: 1500.0, pitch: 60.0 }];
    setup.send(EditorCommand::Plan { plan: AudioPlan { tones, clicks: vec![PlanClick { at_ms: 200.0, accent: true }] } });
    setup.send(EditorCommand::Scrub { ms: Some(1200.0) });
    until("the tone under the playhead", || setup.room.loudness(30) > 0.1);
    setup.send(EditorCommand::Scrub { ms: None });
    until("silence", || setup.room.loudness(30) < 0.001);
    setup.send(EditorCommand::Seek { ms: 0.0 });
    setup.send(EditorCommand::Play);
    until("the click", || setup.room.loudness(30) > 0.1);
}

#[test]
fn rows_of_numbers_come_as_floats() {
    let setup = setup();
    setup.open();
    let floats = |bytes: Vec<u8>| bytes.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect::<Vec<_>>();
    let peaks = floats(setup.audio.peaks(Source::Original).unwrap());
    assert_eq!((750.0, 1 + 5 * 750), (peaks[0], peaks.len()));
    let loudest = (1..peaks.len()).max_by(|a, b| peaks[*a].total_cmp(&peaks[*b])).unwrap();
    assert!(((loudest - 1) as f64 / 750.0 - CLICK_AT_SEC).abs() < 0.002);

    let line = floats(setup.audio.pitch_line(Source::Vocals).unwrap());
    let count = (line.len() - 1) / 2;
    assert!(count > 300 && line.len() % 2 == 1);
    assert!((line[0] - 10.667).abs() < 0.01 && (line[2] - line[1] - line[0]).abs() < 0.01);
    assert!(line[1 + count..].iter().all(|pitch| (pitch - 57.0).abs() < 0.1));
    let trace = floats(setup.audio.vocal_trace(Source::Vocals).unwrap());
    assert_eq!((25.0, 57.0), (trace[0], *trace.last().unwrap()));
    assert!(setup.audio.peaks(Source::Edited).is_err());
}

#[test]
fn a_source_written_anew_is_heard_at_once() {
    let setup = setup();
    setup.open();
    setup.send(EditorCommand::Play);
    until("the vocals", || setup.room.loudness(30) > 0.4 && setup.playback().last().is_some_and(|p| p.playing));
    let jump = setup.playback().last().unwrap().jump;
    let path = setup.folder.path().join("v2");
    write(&path, &tone(220.0, 0.1, 4.0));
    setup.files.lock().unwrap().insert("v2".into(), path);
    setup.audio.reload(Source::Vocals, Some("v2")).unwrap();
    until("the new ones", || (0.05..0.15).contains(&setup.room.loudness(30)));
    assert_eq!(jump, setup.playback().last().unwrap().jump);
    assert!(setup.audio.reload(Source::Edited, Some("gone")).is_err());
    setup.audio.reload(Source::Edited, Some("v2")).unwrap();
    assert!(setup.audio.peaks(Source::Edited).is_ok());
    setup.audio.reload(Source::Edited, None).unwrap();
    assert!(setup.audio.peaks(Source::Edited).is_err());
}

#[test]
fn an_unplugged_output_stops_it_and_the_next_one_goes_on() {
    let setup = setup();
    setup.open();
    setup.send(mix(Source::Vocals));
    setup.send(EditorCommand::Seek { ms: 1000.0 });
    setup.send(EditorCommand::Play);
    // The reported position can still be queued in the output buffer. Wait until it is audible.
    until("it plays", || {
        setup.playback().last().is_some_and(|p| {
            p.playing && p.position_ms + (uk_audio::clock::now_us() / 1e3 - p.at_ms) * p.speed > 1100.0
        })
    });
    let jump = setup.playback().last().unwrap().jump;
    *setup.desk.output.lock().unwrap() = None;
    setup.room.unplug("Speaker");
    let stopped = setup.after_jump(jump);
    assert!(!stopped.playing && stopped.position_ms > 1100.0);
    assert!(setup.audio.send(EditorCommand::Play).is_err());
    *setup.desk.output.lock().unwrap() = Some("Other".into());
    setup.send(EditorCommand::Play);
    assert_eq!(["Other"], setup.room.open()[..]);
    until("it goes on", || setup.playback().last().is_some_and(|p| p.playing));
    let last = *setup.playback().last().unwrap();
    assert!(last.jump > stopped.jump && last.position_ms >= stopped.position_ms - 1.0, "{stopped:?} {last:?}");
}

#[test]
fn singing_along_comes_with_the_place_in_the_song() {
    let room = Room::with(vec![mic("USB", 2), speaker("Speaker")]);
    // Quiet first, then a note that begins when the singer hears 1500 ms.
    room.microphones_hear_the_speakers_after(60.0);
    let round_trip_ms = 60.0 + BUFFER_US / 1e3 + uk_app::RECOGNITION_MS;
    let desk = Arc::new(Desk { round_trip_ms, output: Mutex::new(Some("Speaker".into())) });
    let setup = setup_in(room, desk);
    let path = setup.folder.path().join("late");
    let late = [vec![0.0; (1.5 * RATE) as usize], tone(220.0, 0.5, 1.5)].concat();
    write(&path, &late);
    setup.files.lock().unwrap().insert("v".into(), path);
    setup.open();

    let microphones = setup.audio.microphones();
    assert_eq!(["left|USB", "right|USB"], microphones.iter().map(|m| m.id.as_str()).collect::<Vec<_>>()[..]);
    assert_eq!([true, false], microphones.iter().map(|m| m.is_default).collect::<Vec<_>>()[..]);
    assert!(setup.audio.open_microphone("nonsense", 1.0).is_err());
    setup.audio.open_microphone("left|USB", 1.0).unwrap();
    until("silence", || setup.microphone().len() > 3);
    assert!(setup.microphone().iter().all(|m| m.pitch.is_none() && m.song_ms.is_none() && !m.lost), "it does not play");
    setup.send(EditorCommand::Play);
    until("the note", || setup.microphone().iter().any(|m| m.pitch.is_some()));
    let first = setup.microphone().into_iter().find(|m| m.pitch.is_some()).unwrap();
    assert!((first.pitch.unwrap() - 57.0).abs() < 0.3, "{first:?}");
    until("the note as it is scored", || setup.microphone().iter().any(|m| m.note == Some(57.0)));
    assert!((first.song_ms.unwrap() - 1500.0).abs() < 60.0, "{first:?}");
    let count = setup.microphone().len();
    thread::sleep(Duration::from_secs(1));
    assert!((24..=34).contains(&(setup.microphone().len() - count)));
    let level = setup.microphone().last().unwrap().level;
    assert!((0.6..0.9).contains(&level), "{level}");
    setup.audio.set_gain(4.0);
    until("too loud", || setup.microphone().last().is_some_and(|m| m.overloaded && m.level == 1.0));
    setup.room.unplug("USB");
    until("it is gone", || setup.microphone().last().is_some_and(|m| m.lost));
    let count = setup.microphone().len();
    thread::sleep(Duration::from_millis(150));
    assert_eq!(count, setup.microphone().len(), "nothing follows");
    setup.audio.close_microphone();
}

/// The room's way from the song being heard to the microphone.
const ECHO_MS: f64 = 70.0;

fn recording_setup() -> Setup {
    let room = Room::with(vec![mic("USB", 2), speaker("Speaker")]);
    room.microphones_hear_the_speakers_after(ECHO_MS);
    let round_trip_ms = ECHO_MS + 2.0 * 512.0 / 48.0 + uk_app::RECOGNITION_MS;
    let desk = Arc::new(Desk { round_trip_ms, output: Mutex::new(Some("Speaker".into())) });
    let setup = setup_in(room, desk);
    setup.open();
    setup.send(mix(Source::Original));
    setup.audio.peaks(Source::Original).unwrap();
    setup.audio.open_microphone("mono|USB", 1.0).unwrap();
    setup
}

fn samples_of(setup: &Setup, wav: &[u8]) -> Vec<f32> {
    let path = setup.folder.path().join("take.wav");
    std::fs::write(&path, wav).unwrap();
    let audio = decode(&path).unwrap();
    assert_eq!(RATE as u32, audio.rate);
    audio.channels.into_iter().next().unwrap()
}

#[test]
fn a_take_is_in_time_with_the_song() {
    let setup = recording_setup();
    setup.send(EditorCommand::Speed { speed: 0.5 });
    let passage = SongRange { start_ms: 1250.0, end_ms: 1750.0 };
    let busy = setup.audio.clone();
    let wav = thread::scope(|scope| {
        let take = scope.spawn(|| setup.audio.record(passage, 500.0, 1.0).unwrap());
        until("it plays", || setup.playback().last().is_some_and(|p| p.playing && p.speed == 1.0));
        assert!(busy.send(EditorCommand::Pause).is_err(), "not now");
        take.join().unwrap()
    });
    let samples = samples_of(&setup, &wav);
    assert_eq!((0.5 * RATE) as usize, samples.len());
    let click = samples.iter().position(|s| *s > 0.2).expect("the click is in it") as f64 / RATE * 1e3;
    assert!((click - 250.0).abs() < 4.0, "the song's click is at {click} ms instead of 250");
    until("the playhead waits at the end", || {
        setup.playback().last().is_some_and(|p| !p.playing && p.position_ms == 1750.0 && p.speed == 0.5)
    });
    let count = setup.microphone().len();
    until("singing along goes on", || setup.microphone().len() > count + 3);
}

#[test]
fn a_take_sung_at_half_speed_is_twice_as_long_and_in_time() {
    let setup = recording_setup();
    let region = SongRange { start_ms: 100.0, end_ms: 3000.0 };
    setup.send(EditorCommand::Loop { r#loop: Some(region) });
    // Stretching moves the song's own sounds a little; the metronome is exact at every speed.
    setup.send(EditorCommand::Mix { mix: Mix { source: Source::Original, song: 0.0, tones: 0.0, clicks: 1.0 } });
    let clicks = vec![PlanClick { at_ms: 1500.0, accent: true }];
    setup.send(EditorCommand::Plan { plan: AudioPlan { tones: vec![], clicks } });
    let asked = core_now_ms();
    let wav = setup.audio.record(SongRange { start_ms: 1250.0, end_ms: 1750.0 }, 250.0, 0.5).unwrap();
    assert!(core_now_ms() - asked > 1480.0, "the lead-in is half a second then");
    let samples = samples_of(&setup, &wav);
    assert_eq!(RATE as usize, samples.len());
    let click = samples.iter().position(|s| s.abs() > 0.1).expect("the click is in it") as f64 / RATE * 1e3;
    assert!((click - 500.0).abs() < 4.0, "the click is at {click} ms instead of 500");
    assert!(setup.playback().iter().any(|p| p.playing && p.speed == 0.5));
    setup.send(EditorCommand::Play);
    until("speed and loop are as before", || {
        setup.playback().last().is_some_and(|p| p.playing && p.speed == 1.0 && p.r#loop == Some(region))
    });
}

#[test]
fn the_lead_in_of_the_first_note_is_silence_and_counts_up_to_the_start() {
    let setup = recording_setup();
    let jump = setup.last_jump();
    let asked = core_now_ms();
    let wav = setup.audio.record(SongRange { start_ms: 0.0, end_ms: 400.0 }, 600.0, 1.0).unwrap();
    assert!(core_now_ms() - asked > 990.0);
    assert_eq!((0.4 * RATE) as usize, samples_of(&setup, &wav).len());

    let told = setup.playback();
    let counted: Vec<_> = told.iter().filter(|p| p.position_ms < 0.0).collect();
    assert!(counted.len() > 8 && counted.iter().all(|p| p.playing && p.speed == 1.0), "{counted:?}");
    assert!((counted[0].position_ms + 600.0).abs() < 30.0, "{:?}", counted[0]);
    let start_at = |p: &PlaybackMessage| p.at_ms - p.position_ms;
    assert!(counted.iter().all(|p| (start_at(p) - start_at(counted[0])).abs() < 0.01), "evenly");
    let first = told.iter().find(|p| p.jump > counted[0].jump && p.playing).expect("then the song plays");
    assert!((start_at(first) - start_at(counted[0])).abs() < 40.0, "{first:?} after {:?}", counted[0]);
    assert!(told.windows(2).all(|two| two[1].jump >= two[0].jump) && counted[0].jump > jump);
    assert!(setup.microphone().iter().all(|m| m.song_ms.is_none_or(|ms| ms >= 0.0)));
}

#[test]
fn the_last_take_is_heard_by_itself_as_loud_as_the_song() {
    let setup = recording_setup();
    assert!(setup.audio.play_take(true).is_err(), "there is none");
    setup.audio.record(SongRange { start_ms: 1250.0, end_ms: 1750.0 }, 0.0, 1.0).unwrap();
    let hear = || {
        thread::scope(|scope| {
            let playing = scope.spawn(|| {
                let asked = core_now_ms();
                setup.audio.play_take(true).unwrap();
                core_now_ms() - asked
            });
            let mut loudest = 0f32;
            while !playing.is_finished() {
                loudest = loudest.max(setup.room.loudness(20));
                thread::sleep(Duration::from_millis(5));
            }
            (playing.join().unwrap(), loudest)
        })
    };
    thread::sleep(Duration::from_millis(100));
    let (took_ms, loud) = hear();
    assert!((500.0..800.0).contains(&took_ms), "{took_ms}");
    let half = Mix { source: Source::Original, song: 0.5, tones: 0.0, clicks: 0.0 };
    setup.send(EditorCommand::Mix { mix: half });
    thread::sleep(Duration::from_millis(100));
    let (_, quieter) = hear();
    assert!(loud > 0.2 && (quieter / loud - 0.5).abs() < 0.1, "{loud} and {quieter}");

    let stopped_by = |stop: &dyn Fn()| {
        thread::scope(|scope| {
            let playing = scope.spawn(|| {
                let asked = core_now_ms();
                setup.audio.play_take(true).unwrap();
                core_now_ms() - asked
            });
            thread::sleep(Duration::from_millis(150));
            stop();
            let took_ms = playing.join().unwrap();
            assert!(took_ms < 300.0, "{took_ms}");
        });
    };
    stopped_by(&|| setup.audio.play_take(false).unwrap());
    stopped_by(&|| setup.send(EditorCommand::Play));
    until("the song plays", || setup.playback().last().is_some_and(|p| p.playing));
    setup.audio.play_take(true).unwrap();
    until("the song paused for it", || setup.playback().last().is_some_and(|p| !p.playing));
    stopped_by(&|| setup.audio.close());
    assert!(setup.room.open().is_empty());
}

#[test]
fn a_recording_can_be_stopped_kept_or_thrown_away() {
    let setup = recording_setup();
    let passage = SongRange { start_ms: 200.0, end_ms: 4800.0 };
    let record_and_stop = |keep| {
        thread::scope(|scope| {
            let take = scope.spawn(|| setup.audio.record(passage, 100.0, 1.0).unwrap());
            thread::sleep(Duration::from_millis(900));
            setup.audio.stop_recording(keep);
            take.join().unwrap()
        })
    };
    let kept = record_and_stop(true);
    let seconds = samples_of(&setup, &kept).len() as f64 / RATE;
    assert!((0.3..0.95).contains(&seconds), "{seconds}");
    assert!(record_and_stop(false).is_empty());
    setup.audio.close_microphone();
    assert!(setup.audio.record(passage, 0.0, 1.0).unwrap_err().contains("microphone"));
}

#[test]
fn closing_ends_a_recording() {
    let setup = recording_setup();
    thread::scope(|scope| {
        let take = scope.spawn(|| setup.audio.record(SongRange { start_ms: 0.0, end_ms: 4000.0 }, 0.0, 1.0));
        thread::sleep(Duration::from_millis(300));
        setup.audio.close();
        assert_eq!(Ok(vec![]), take.join().unwrap());
    });
    assert!(setup.room.open().is_empty());
}

#[test]
fn speaks_the_pages_json() {
    let commands = [
        (r#"{"type":"play"}"#, EditorCommand::Play),
        (r#"{"type":"seek","ms":12.5}"#, EditorCommand::Seek { ms: 12.5 }),
        (r#"{"type":"scrub","ms":null}"#, EditorCommand::Scrub { ms: None }),
        (
            r#"{"type":"loop","loop":{"startMs":1,"endMs":2}}"#,
            EditorCommand::Loop { r#loop: Some(SongRange { start_ms: 1.0, end_ms: 2.0 }) },
        ),
        (r#"{"type":"loop","loop":null}"#, EditorCommand::Loop { r#loop: None }),
        (r#"{"type":"speed","speed":0.25}"#, EditorCommand::Speed { speed: 0.25 }),
        (r#"{"type":"mix","mix":{"source":"original","song":1,"tones":0.25,"clicks":0.3}}"#, mix(Source::Original)),
        (r#"{"type":"mix","mix":{"source":"instrumental","song":1,"tones":0.25,"clicks":0.3}}"#, mix(Source::Instrumental)),
        (r#"{"type":"tone","pitch":60,"lengthMs":null}"#, EditorCommand::Tone { pitch: Some(60.0), length_ms: None }),
        (
            r#"{"type":"plan","plan":{"tones":[{"startMs":1,"endMs":2,"pitch":60}],"clicks":[{"atMs":3,"accent":true}]}}"#,
            EditorCommand::Plan {
                plan: AudioPlan {
                    tones: vec![NoteTone { start_ms: 1.0, end_ms: 2.0, pitch: 60.0 }],
                    clicks: vec![PlanClick { at_ms: 3.0, accent: true }],
                },
            },
        ),
    ];
    for (json, command) in commands {
        assert_eq!(command, serde_json::from_str(json).unwrap(), "{json}");
    }
    let addresses: Addresses = serde_json::from_str(r#"{"vocals":"http://x"}"#).unwrap();
    assert_eq!((Some("http://x"), None), (addresses.vocals.as_deref(), addresses.edited));
    let playback =
        PlaybackMessage { playing: true, at_ms: 1.0, position_ms: 2.0, speed: 1.0, r#loop: None, jump: 3, jump_at_ms: 4.0 };
    assert_eq!(
        r#"{"type":"playback","playing":true,"atMs":1.0,"positionMs":2.0,"speed":1.0,"loop":null,"jump":3,"jumpAtMs":4.0}"#,
        serde_json::to_string(&EditorMessage::Playback(playback)).unwrap()
    );
    assert_eq!(
        r#"{"type":"microphone","level":0.0,"overloaded":false,"note":null,"pitch":null,"songMs":null,"lost":false}"#,
        serde_json::to_string(&EditorMessage::Microphone(MicrophoneMessage::default())).unwrap()
    );
}

#[test]
fn the_engines_files_come_by_http_from_this_computer() {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/audio?x=1", server.local_addr().unwrap());
    let answer = thread::spawn(move || {
        for status in ["200 OK", "404 Not Found"] {
            let (mut stream, _) = server.accept().unwrap();
            let mut asked = [0; 1024];
            let length = stream.read(&mut asked).unwrap();
            assert!(asked[..length].starts_with(b"GET /audio?x=1 "));
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello").unwrap();
        }
    });
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("a");
    let fetch = fetch_from_engine();
    fetch(&address, &file).unwrap();
    assert_eq!("hello", std::fs::read_to_string(&file).unwrap());
    assert!(fetch(&address, &file).unwrap_err().contains("404"));
    assert!(fetch("http://example.com/a", &file).unwrap_err().contains("not an address of this computer"));
    answer.join().unwrap();
}
