//! The noise gate judges 480 frames at a time, whatever the driver delivers (see `README.md`).

use uk_audio::dsp::SampleRing;
use uk_audio::mics::{ANALYSIS_WINDOW, GATE_BLOCK, MicPipeline, PitchSample};
use uk_core::players::MicChannelSide::Mono;

use crate::support::{process, singer};

const RATE: f64 = 48000.0;
/// Multiples of the gate's block, every 33 ms or so.
const ANALYZE_EVERY: usize = 3 * GATE_BLOCK;

fn bits(samples: &[PitchSample]) -> Vec<[u64; 4]> {
    samples.iter().map(|s| [s.midi_note, s.frequency_hz, s.clarity, s.level_rms].map(f64::to_bits)).collect()
}

/// The plain way: one decision per callback block. Returns what its ring would hold.
fn gated_block_by_block(song: &[f32], threshold: f64) -> (Vec<f32>, Vec<f64>) {
    let mut levels = vec![];
    let mut out = Vec::with_capacity(song.len());
    for block in song.chunks(GATE_BLOCK) {
        let rms = (block.iter().map(|s| f64::from(s * s)).sum::<f64>() / block.len() as f64).sqrt();
        levels.push(rms);
        out.extend(block.iter().map(|s| if rms < threshold { 0.0 } else { *s }));
    }
    (out, levels)
}

#[test]
fn in_blocks_of_480_it_gives_what_the_plain_way_gives() {
    let song = singer(RATE, 12.0);
    let (gated, levels) = gated_block_by_block(&song, 0.003);
    let cut = gated.iter().zip(&song).filter(|(g, s)| **g == 0.0 && **s != 0.0).count();
    assert!(cut > 48000 && cut < song.len() / 2, "the gate has work to do: {cut}");

    let mut ours = MicPipeline::new(1, Mono, RATE);
    let mut reference = MicPipeline::new(1, Mono, RATE);
    reference.input().set_threshold(0.0); // what it is given is gated already
    let monitor_tap: &SampleRing = ours.input().monitor();
    assert_eq!(0, monitor_tap.total_written());
    let (mut a, mut b) = (vec![], vec![]);
    for (i, block) in song.chunks(GATE_BLOCK).enumerate() {
        process(ours.input(), block, 1);
        process(reference.input(), &gated[i * GATE_BLOCK..i * GATE_BLOCK + block.len()], 1);
        let mut heard = vec![0f32; block.len()];
        ours.input().monitor().read_latest(&mut heard);
        assert_eq!(gated[i * GATE_BLOCK..i * GATE_BLOCK + block.len()], heard, "the monitor's block {i}");
        if i % 3 == 2 {
            a.push(ours.analyze());
            b.push(PitchSample { level_rms: levels[i], ..reference.analyze() });
        }
    }
    assert_eq!(bits(&b), bits(&a));
    assert!(a.iter().filter(|s| s.midi_note >= 0.0).count() > a.len() / 3, "the singer is heard");
}

#[test]
fn the_drivers_block_size_changes_nothing() {
    let song = singer(RATE, 12.0);
    let run = |sizes: &[usize]| {
        let mut pipeline = MicPipeline::new(1, Mono, RATE);
        let (mut at, mut next, mut out) = (0, ANALYZE_EVERY, vec![]);
        for size in sizes.iter().cycle() {
            let block = &song[at..(at + size).min(song.len())];
            if block.is_empty() {
                return out;
            }
            process(pipeline.input(), block, 1);
            at += block.len();
            while at >= next {
                out.push(pipeline.analyze_at(next as i64));
                next += ANALYZE_EVERY;
            }
        }
        unreachable!()
    };
    let expected = run(&[480]);
    // ALSA here delivers 1–96 frames, USB mics 256–1024, a late callback a burst.
    for sizes in [&[1, 96, 31, 64][..], &[64], &[256], &[441], &[512], &[1024, 2048, 7]] {
        assert_eq!(bits(&expected), bits(&run(sizes)), "{sizes:?}");
    }
}

#[test]
fn a_block_that_is_not_full_yet_is_judged_by_the_last_480_frames() {
    let loud = crate::support::tone(220.0, RATE, ANALYSIS_WINDOW + 10, 0.3);
    let pipeline = MicPipeline::new(1, Mono, RATE);
    process(pipeline.input(), &loud, 1);
    // The last ten samples are near a zero crossing or not: the voice around them is loud, so they pass.
    let mut heard = [0f32; 10];
    assert!(pipeline.input().monitor().read_latest(&mut heard));
    assert_eq!(loud[ANALYSIS_WINDOW..], heard);
    assert!(!pipeline.input().is_gated());
}
