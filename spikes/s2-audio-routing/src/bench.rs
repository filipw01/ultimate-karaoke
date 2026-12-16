//! Test outputs and ears: virtual sinks made for the test and removed after it, and recordings of what a sink really
//! plays (its monitor), so "the sound is on device B" is measured and not taken from mpv's word.
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

pub const RATE: usize = 48000;

fn pactl(args: &[&str]) -> String {
    let o = Command::new("pactl").args(args).output().expect("pactl");
    assert!(o.status.success(), "pactl {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}
pub fn default_sink() -> String {
    pactl(&["get-default-sink"])
}

pub struct Sink {
    pub name: String,
    pub channels: usize,
    module: Option<String>,
}
impl Sink {
    pub fn virtual_(name: &str, channels: usize) -> Self {
        let map = ["front-left", "front-right", "front-center", "lfe", "rear-left", "rear-right"][..channels].join(",");
        let m = pactl(&["load-module", "module-null-sink", &format!("sink_name={name}"), &format!("rate={RATE}"), &format!("channels={channels}"), &format!("channel_map={map}")]);
        Self { name: name.into(), channels, module: Some(m) }
    }
    pub fn real(name: &str) -> Self {
        Self { name: name.into(), channels: 2, module: None }
    }
    pub fn mpv(&self) -> String {
        format!("pulse/{}", self.name)
    }
    pub fn unplug(&mut self) {
        if let Some(m) = self.module.take() {
            pactl(&["unload-module", &m]);
        }
    }
}
impl Drop for Sink {
    fn drop(&mut self) {
        self.unplug();
    }
}

pub struct Ear {
    child: Child,
    data: Arc<Mutex<Vec<f32>>>,
    channels: usize,
}
impl Ear {
    pub fn on(s: &Sink) -> Self {
        let mut child = Command::new("parec")
            .args([&format!("--device={}.monitor", s.name), "--format=float32le", &format!("--rate={RATE}"), &format!("--channels={}", s.channels), "--raw", "--latency-msec=20"])
            .stdout(Stdio::piped()).spawn().expect("parec");
        let (mut out, data) = (child.stdout.take().unwrap(), Arc::new(Mutex::new(vec![])));
        let d = data.clone();
        std::thread::spawn(move || {
            let (mut buf, mut rest) = ([0u8; 16384], vec![]);
            while let Ok(n) = out.read(&mut buf) {
                if n == 0 { break }
                rest.extend_from_slice(&buf[..n]);
                let k = rest.len() / 4 * 4;
                d.lock().unwrap().extend(rest[..k].chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())));
                rest.drain(..k);
            }
        });
        Self { child, data, channels: s.channels }
    }
    pub fn clear(&self) {
        self.data.lock().unwrap().clear();
    }
    /// RMS per channel since `clear`.
    pub fn rms(&self) -> Vec<f64> {
        let d = self.data.lock().unwrap();
        let n = (d.len() / self.channels).max(1) as f64;
        (0..self.channels).map(|c| (d.iter().skip(c).step_by(self.channels).map(|s| (*s as f64).powi(2)).sum::<f64>() / n).sqrt()).collect()
    }
    /// Amplitude of one tone in one channel since `clear` (Goertzel).
    pub fn tone(&self, channel: usize, hz: f64) -> f64 {
        let d = self.data.lock().unwrap();
        let k = 2.0 * (std::f64::consts::TAU * hz / RATE as f64).cos();
        let (mut a, mut b, mut n) = (0.0, 0.0, 0usize);
        for s in d.iter().skip(channel).step_by(self.channels) {
            (a, b) = (*s as f64 + k * a - b, a);
            n += 1;
        }
        (a * a + b * b - k * a * b).max(0.0).sqrt() * 2.0 / n.max(1) as f64
    }
    /// The longest stretch of silence in milliseconds since `clear`.
    pub fn longest_silence_ms(&self) -> f64 {
        let d = self.data.lock().unwrap();
        let (mut run, mut max) = (0usize, 0);
        for f in d.chunks_exact(self.channels) {
            if f.iter().all(|s| s.abs() < 1e-5) { run += 1; max = max.max(run) } else { run = 0 }
        }
        max as f64 * 1000.0 / RATE as f64
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
