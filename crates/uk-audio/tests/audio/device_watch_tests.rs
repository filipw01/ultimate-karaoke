//! The poll of DJ's `AudioInputService`: what is plugged in while nothing is open.

use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::channel;
use std::time::Duration;

use uk_audio::mics::{DeviceWatch, offered_inputs};
use uk_audio::{AudioBackend, InputAccess};

use crate::support::{FakeBackend, device};

const WAIT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(10);

#[test]
fn reports_what_was_plugged_in_and_out_while_nothing_is_open() {
    let name = |n: &str| if cfg!(target_os = "linux") { format!("{n} (hw:1,0)") } else { n.to_owned() };
    let mic = |n: &str| uk_audio::AudioDevice { name: name(n), ..device(n, 2, 0, 48000.0) };
    let backend = Arc::new(FakeBackend::new(vec![mic("a"), device("speaker", 0, 2, 48000.0)]));
    let (send, changes) = channel();
    let watch = DeviceWatch::start(backend.clone(), POLL, move |change| {
        let _ = send.send(change);
    });
    assert_eq!(vec!["a".to_owned()], watch.present().into_iter().collect::<Vec<_>>());

    // A stream is open: the list cannot be read again, so nothing is reported.
    let line = backend.open_input("a", 2, Box::new(|_, _, _, _| {})).unwrap();
    backend.devices.lock().unwrap().push(mic("b"));
    assert!(changes.recv_timeout(Duration::from_millis(100)).is_err());

    drop(line);
    let change = changes.recv_timeout(WAIT).unwrap();
    assert_eq!((vec!["b".to_owned()], vec![]), (change.added, change.removed));

    backend.devices.lock().unwrap().retain(|d| d.id != "a");
    let change = changes.recv_timeout(WAIT).unwrap();
    assert_eq!((vec![], vec!["a".to_owned()]), (change.added, change.removed));

    // A stream that died reported its device as lost already: no second message, but one when it is back.
    watch.lost("b");
    backend.devices.lock().unwrap().retain(|d| d.id != "b");
    assert!(changes.recv_timeout(Duration::from_millis(100)).is_err());
    backend.devices.lock().unwrap().push(mic("b"));
    assert_eq!(vec!["b".to_owned()], changes.recv_timeout(WAIT).unwrap().added);
}

#[test]
fn in_a_song_it_notices_what_the_system_says() {
    let name = |n: &str| if cfg!(target_os = "linux") { format!("{n} (hw:1,0)") } else { n.to_owned() };
    let mic = |n: &str| uk_audio::AudioDevice { name: name(n), ..device(n, 2, 0, 48000.0) };
    let backend = Arc::new(FakeBackend::new(vec![mic("a"), mic("b")]));
    backend.plugged_in(&["a", "b"]);
    let _line = backend.open_input("a", 2, Box::new(|_, _, _, _| {})).unwrap();
    let (send, changes) = channel();
    let _watch = DeviceWatch::start(backend.clone(), POLL, move |change| drop(send.send(change)));
    backend.plugged_in(&["a"]);
    assert_eq!(["b"], changes.recv_timeout(WAIT).unwrap().removed[..]);
    backend.plugged_in(&["a", "b"]);
    assert_eq!(["b"], changes.recv_timeout(WAIT).unwrap().added[..]);
}

#[test]
fn the_list_is_read_again_only_if_something_changed() {
    let mic = |n: &str| uk_audio::AudioDevice { name: format!("{n} (hw:1,0)"), ..device(n, 2, 0, 48000.0) };
    let backend = Arc::new(FakeBackend::new(vec![mic("a"), mic("b")]));
    backend.plugged_in(&["a", "b"]);
    let (send, changes) = channel();
    let _watch = DeviceWatch::start(backend.clone(), POLL, move |change| drop(send.send(change)));
    assert!(changes.recv_timeout(POLL * 10).is_err());
    assert_eq!(0, backend.refreshed.load(SeqCst), "reading it takes the microphones from others for a moment");

    backend.access.lock().unwrap().insert("a".into(), InputAccess::InUse { by: None });
    assert!(changes.recv_timeout(WAIT).unwrap().is_empty(), "how it can be had has changed");
    assert!(changes.recv_timeout(POLL * 10).is_err(), "once");
    backend.access.lock().unwrap().insert("a".into(), InputAccess::Refused);
    assert!(changes.recv_timeout(WAIT).unwrap().is_empty());
    std::thread::sleep(POLL * 5);
    assert!(backend.refreshed.load(SeqCst) > 0, "perhaps it opens now");
}

#[test]
fn offers_real_inputs_only() {
    let linux = ["Wireless Mic #1: USB Audio (hw:0,0)", "sysdefault", "pipewire", "default"];
    let anywhere = ["BlackHole 2ch", "Loopback Audio", "Audio Recorder", "Screen Recorder", "Stereo Mix (Realtek)"];
    let mut devices: Vec<_> = linux.iter().chain(&anywhere).map(|n| device(n, 2, 0, 48000.0)).collect();
    devices.push(device("speaker (hw:1,0)", 0, 2, 48000.0));
    let offered: Vec<String> = offered_inputs(&devices).map(|d| d.name.clone()).collect();
    if cfg!(target_os = "linux") {
        assert_eq!([linux[0]], offered[..]);
    } else {
        assert_eq!(linux, offered[..]);
    }
}
