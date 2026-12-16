//! The callback path allocates nothing, and a replayed recording gives the same pitches every time.
use s3_mics::monitor::MonitorMixer;
use s3_mics::pipeline::{ChannelSide, MicPipeline};
use s3_mics::replay::{pitch_sequence, synthetic_singer};
use s3_mics::rt_alloc::{self, RtAlloc};
use std::hint::black_box;

#[global_allocator]
static ALLOC: RtAlloc = RtAlloc;

#[test]
fn the_guard_sees_an_allocation() {
    let before = rt_alloc::violations();
    rt_alloc::realtime(|| drop(black_box(Box::new(1u64))));
    assert!(rt_alloc::violations() > before);
}

#[test]
fn input_and_monitor_callbacks_do_not_allocate() {
    let l = MicPipeline::new(1, ChannelSide::Left, 48000.0);
    let r = MicPipeline::new(2, ChannelSide::Right, 48000.0);
    let mut mixer = MonitorMixer::new(44100.0, 0, &[l.input().clone(), r.input().clone()]);
    let block: Vec<f32> = (0..2048).map(|i| (i as f32 * 0.05).sin()).collect();
    let (mut scratch, mut out) = (vec![0f32; 4096], vec![0f32; 1024]);
    let allocations = rt_alloc::count(|| {
        for _ in 0..200 {
            l.input().process(&block, 1024, 2, &mut scratch);
            r.input().process(&block, 1024, 2, &mut scratch);
            mixer.on_output(&mut out, 512, 2);
        }
    });
    assert_eq!(0, allocations);
}

#[test]
fn the_same_samples_give_the_same_pitches_every_run() {
    let song = synthetic_singer(48000.0, 20.0);
    let first = pitch_sequence(&song, 48000.0, 480);
    assert!(first.iter().filter(|s| s.midi_note >= 0.0).count() > first.len() / 2, "the singer is heard");
    for run in 0..20 {
        // Bit patterns, not values: -0.0, NaN or a last-digit difference would count.
        assert!(first.iter().map(|s| s.bits()).eq(pitch_sequence(&song, 48000.0, 480).iter().map(|s| s.bits())), "run {run}");
    }
}
