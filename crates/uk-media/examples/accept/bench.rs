//! Virtual outputs, made for the test and removed after it, and ears: recordings of what an output really plays (its
//! monitor), so "the sound is on B" is measured and not taken from mpv's word.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RATE: usize = 48000;

static MODULES: Mutex<Vec<String>> = Mutex::new(vec![]);

fn pactl(arguments: &[&str]) -> String {
    let out = Command::new("pactl").args(arguments).output().expect("pactl");
    assert!(out.status.success(), "pactl {arguments:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

pub fn default_sink() -> String {
    pactl(&["get-default-sink"])
}

/// Ends the program when it hangs, and takes its outputs with it.
pub fn stop_after(limit: Duration) {
    std::thread::spawn(move || {
        std::thread::sleep(limit);
        eprintln!("stopped after {limit:?}");
        for module in MODULES.lock().unwrap().drain(..) {
            pactl(&["unload-module", &module]);
        }
        std::process::exit(2);
    });
}

/// The order FFmpeg and mpv use for 5.1.
fn channel_map(channels: usize) -> String {
    ["front-left", "front-right", "front-center", "lfe", "rear-left", "rear-right"][..channels].join(",")
}

pub struct Output {
    pub name: String,
    channels: usize,
    module: String,
}

impl Output {
    pub fn new(name: &str, channels: usize) -> Self {
        assert!(std::env::var_os("UK_OWN_SOUND").is_some(), "run inside tools/own-sound.sh: it makes outputs");
        let module = pactl(&[
            "load-module",
            "module-null-sink",
            &format!("sink_name={name}"),
            &format!("rate={RATE}"),
            &format!("channels={channels}"),
            &format!("channel_map={}", channel_map(channels)),
        ]);
        MODULES.lock().unwrap().push(module.clone());
        Self { name: name.into(), channels, module }
    }

    /// `UK_AO=pulse` runs the list through mpv's other route.
    pub fn mpv_id(&self) -> String {
        format!("{}/{}", std::env::var("UK_AO").unwrap_or("pipewire".into()), self.name)
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        MODULES.lock().unwrap().retain(|module| *module != self.module);
        pactl(&["unload-module", &self.module]);
    }
}

pub struct Ear {
    recorder: Child,
    samples: Arc<Mutex<Vec<f32>>>,
    channels: usize,
}

impl Ear {
    pub fn on(output: &Output) -> Self {
        let mut recorder = Command::new("parec")
            .arg(format!("--device={}.monitor", output.name))
            .args(["--format=float32le", "--no-remix", "--raw", "--latency-msec=20"])
            .arg(format!("--rate={RATE}"))
            .arg(format!("--channels={}", output.channels))
            .arg(format!("--channel-map={}", channel_map(output.channels)))
            .stdout(Stdio::piped())
            .spawn()
            .expect("parec");
        let mut recorded = recorder.stdout.take().expect("a pipe");
        let samples = Arc::new(Mutex::new(vec![]));
        let heard = samples.clone();
        std::thread::spawn(move || {
            let (mut buffer, mut rest) = ([0u8; 16384], vec![]);
            while let Ok(n @ 1..) = recorded.read(&mut buffer) {
                rest.extend_from_slice(&buffer[..n]);
                let whole = rest.len() / 4 * 4;
                heard.lock().unwrap().extend(rest[..whole].as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)));
                rest.drain(..whole);
            }
        });
        Self { recorder, samples, channels: output.channels }
    }

    pub fn clear(&self) {
        self.samples.lock().unwrap().clear();
    }

    /// Per channel since `clear`.
    pub fn rms(&self) -> Vec<f64> {
        let samples = self.samples.lock().unwrap();
        let count = (samples.len() / self.channels).max(1) as f64;
        let of = |channel| samples.iter().skip(channel).step_by(self.channels);
        (0..self.channels).map(|c| (of(c).map(|s| f64::from(*s).powi(2)).sum::<f64>() / count).sqrt()).collect()
    }

    /// How loud one frequency is in one channel since `clear` (Goertzel).
    pub fn tone(&self, channel: usize, hz: f64) -> f64 {
        let samples = self.samples.lock().unwrap();
        let k = 2.0 * (std::f64::consts::TAU * hz / RATE as f64).cos();
        let (mut a, mut b, mut count) = (0.0, 0.0, 0usize);
        for sample in samples.iter().skip(channel).step_by(self.channels) {
            (a, b) = (f64::from(*sample) + k * a - b, a);
            count += 1;
        }
        (a * a + b * b - k * a * b).max(0.0).sqrt() * 2.0 / count.max(1) as f64
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        let _ = self.recorder.kill();
        let _ = self.recorder.wait();
    }
}
