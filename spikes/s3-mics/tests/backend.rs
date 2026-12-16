//! Port of `SoundServerSinkTests.cs` and `DeviceWatchdogTests.cs`.
use s3_mics::portaudio::{is_sink_pcm, sink_pcm};
use s3_mics::watchdog::{DeviceWatchdog, OpenError};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const HEADSET: &str = "alsa_output.usb-Logitech_Inc._Logi_USB_Headset_H340-00.analog-stereo";

#[test]
fn pipewire_plugin_first_then_pulse_then_none() {
    let all = ["HDA Intel PCH: ALC282 Analog (hw:0,0)", "sysdefault", "pulse", "pipewire", "default"];
    assert_eq!(Some(format!("pipewire:NODE={HEADSET}")), sink_pcm(HEADSET, all));
    assert_eq!(Some(format!("pulse:DEVICE={HEADSET}")), sink_pcm(HEADSET, ["sysdefault", "pulse", "default"]));
    assert_eq!(None, sink_pcm(HEADSET, ["HDA Intel PCH: ALC282 Analog (hw:0,0)", "default"]));
}

#[test]
fn names_alsa_cannot_carry_none() {
    for sink in ["odd,sink", "odd\"sink", "odd sink", ""] {
        assert_eq!(None, sink_pcm(sink, ["pipewire"]), "{sink}");
    }
}

#[test]
fn recognises_sink_ids() {
    assert!(is_sink_pcm(&format!("pipewire:NODE={HEADSET}")));
    assert!(is_sink_pcm(&format!("pulse:DEVICE={HEADSET}")));
    assert!(!is_sink_pcm("pipewire"));
    assert!(!is_sink_pcm("Logi USB Headset H340: Audio (hw:2,0)"));
}

/// Stands for an opened stream: records that it was closed.
struct Line(Arc<AtomicBool>);
impl Drop for Line {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[test]
fn open_answers_in_time_returns_the_stream() {
    let dog = DeviceWatchdog::new(Duration::from_millis(500), Duration::from_millis(500));
    assert_eq!(7, dog.open("mic", || Ok::<_, String>(7)).unwrap());
    assert!(matches!(dog.open("mic", || Err::<i32, _>("refused".to_string())), Err(OpenError::Failed(m)) if m == "refused"));
    assert!(!dog.is_stuck("mic"));
}

#[test]
fn open_blocks_gives_up_refuses_until_it_returns_and_closes_the_late_stream() {
    let dog = DeviceWatchdog::new(Duration::from_millis(60), Duration::from_millis(60));
    let (release, gate) = mpsc::channel::<()>();
    let closed = Arc::new(AtomicBool::new(false));
    let c = closed.clone();
    let t = Instant::now();
    let r = dog.open("mic", move || {
        gate.recv().ok();
        Ok::<_, String>(Line(c))
    });
    assert!(matches!(r, Err(OpenError::NotResponding)));
    assert!(t.elapsed() < Duration::from_millis(500));
    assert!(dog.is_stuck("mic"));
    // No second thread blocks on the same driver; another device is not affected.
    assert!(matches!(dog.open("mic", || Ok::<_, String>(1)), Err(OpenError::NotResponding)));
    assert_eq!(2, dog.open("other", || Ok::<_, String>(2)).unwrap());

    release.send(()).unwrap();
    let t = Instant::now();
    while dog.is_stuck("mic") && t.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!dog.is_stuck("mic"));
    assert!(closed.load(Ordering::SeqCst), "nobody waits for the late stream: it is closed");
    assert_eq!(3, dog.open("mic", || Ok::<_, String>(3)).unwrap());
}

#[test]
fn stop_blocks_returns_after_the_timeout() {
    let dog = DeviceWatchdog::new(Duration::from_millis(60), Duration::from_millis(60));
    let (release, gate) = mpsc::channel::<()>();
    let t = Instant::now();
    dog.stop("mic", move || {
        gate.recv().ok();
    });
    assert!(t.elapsed() < Duration::from_millis(500));
    assert!(dog.is_stuck("mic"));
    release.send(()).unwrap();
}
