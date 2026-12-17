use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use uk_media::{FrameBus, FrameEvent, FrameSource, MAX_HEIGHT, MAX_WIDTH, target_size};

fn emit(source: &FrameSource) {
    source.publish(source.acquire(4, 4).expect("a free slot"));
}

fn count_frames(bus: &FrameBus) -> (Arc<AtomicU32>, uk_media::Subscription) {
    let count = Arc::new(AtomicU32::new(0));
    let counted = count.clone();
    let subscription = bus.subscribe(move |event| {
        if let FrameEvent::Frame(_) = event {
            counted.fetch_add(1, SeqCst);
        }
    });
    (count, subscription)
}

#[test]
fn fans_out_to_all_subscribers() {
    let bus = FrameBus::new();
    let source = bus.new_source();
    bus.set_source(Some(&source));
    let (a, _a) = count_frames(&bus);
    let (b, _b) = count_frames(&bus);

    emit(&source);

    assert_eq!((a.load(SeqCst), b.load(SeqCst)), (1, 1));
}

#[test]
fn swapping_source_keeps_subscribers_and_detaches_old() {
    let bus = FrameBus::new();
    let (first, second) = (bus.new_source(), bus.new_source());
    let (received, _subscription) = count_frames(&bus);
    let changes = Arc::new(AtomicU32::new(0));
    let counted = changes.clone();
    let _changes = bus.subscribe(move |event| {
        if let FrameEvent::SourceChanged = event {
            counted.fetch_add(1, SeqCst);
        }
    });

    bus.set_source(Some(&first));
    bus.set_source(Some(&second));
    emit(&first);
    emit(&second);

    assert_eq!(received.load(SeqCst), 1);
    assert_eq!(changes.load(SeqCst), 2);
    assert!(bus.has_source());
}

#[test]
fn set_source_null_clears_has_source() {
    let bus = FrameBus::new();
    bus.set_source(Some(&bus.new_source()));
    bus.set_source(None);
    assert!(!bus.has_source());
}

#[test]
fn a_dropped_subscription_hears_nothing_more() {
    let bus = FrameBus::new();
    let source = bus.new_source();
    bus.set_source(Some(&source));
    let (count, subscription) = count_frames(&bus);

    emit(&source);
    drop(subscription);
    emit(&source);

    assert_eq!(count.load(SeqCst), 1);
}

#[test]
fn the_newest_frame_stays_for_a_window_that_joins_later() {
    let bus = FrameBus::new();
    let source = bus.new_source();
    bus.set_source(Some(&source));
    emit(&source);
    emit(&source);

    let latest = bus.latest().unwrap();
    assert_eq!((latest.seq, latest.width, latest.height), (2, 4, 4));

    bus.set_source(None);
    assert!(bus.latest().is_none(), "the old song's picture is gone");
}

/// DJ's `FrameBufferTests` are about one buffer that is made anew; here the slots are fixed and handed back.
#[test]
fn a_slot_is_free_again_when_the_last_window_lets_go() {
    let bus = FrameBus::new();
    let source = bus.new_source();
    bus.set_source(Some(&source));
    let kept = Arc::new(Mutex::new(vec![]));
    let keep = kept.clone();
    let _subscription = bus.subscribe(move |event| {
        if let FrameEvent::Frame(frame) = event {
            keep.lock().unwrap().push(frame.clone());
        }
    });

    let mut shown = 0;
    while let Some(frame) = source.acquire(MAX_WIDTH, MAX_HEIGHT) {
        source.publish(frame);
        shown += 1;
    }
    assert!(shown >= 8, "only {shown} slots");

    kept.lock().unwrap().clear();
    let free = source.acquire(MAX_WIDTH, MAX_HEIGHT).expect("the windows let go");
    assert_eq!(free.bytes().len(), free.stride * MAX_HEIGHT);
}

#[test]
fn frames_do_not_overlap() {
    let source = FrameBus::new().new_source();
    let frames: Vec<_> = (0..4).map(|_| source.acquire(MAX_WIDTH, MAX_HEIGHT).unwrap()).collect();
    let mut offsets: Vec<_> = frames.iter().map(|f| f.offset()).collect();
    offsets.sort_unstable();
    assert!(offsets.windows(2).all(|w| w[1] - w[0] >= frames[0].bytes().len()));
}

#[test]
fn size_is_capped_even_and_in_proportion() {
    for (video, expected) in [
        (Some((1920, 1080)), (1280, 720)),
        (Some((640, 360)), (640, 360)), // never made larger
        (Some((1440, 1080)), (960, 720)),
        (Some((2560, 1080)), (1280, 540)),
        (Some((1080, 1920)), (404, 720)), // an upright phone video
        (Some((641, 361)), (640, 360)),
        (Some((0, 0)), (1280, 720)), // not known yet
        (None, (1280, 720)),
    ] {
        assert_eq!(target_size(video), expected, "{video:?}");
    }
}
