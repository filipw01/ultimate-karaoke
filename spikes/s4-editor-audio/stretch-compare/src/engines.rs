//! Each candidate as a function: stereo in, stereo out, output sample 0 = input sample 0 as far as its API says so.
use crate::pinned::{HOP, Pinned};
use audio_stretch::Stretch;
use std::ffi::{c_double, c_float, c_int, c_long, c_uint, c_void};

pub type Stereo = [Vec<f32>; 2];

pub struct Run {
    pub out: Stereo,
    pub total_ms: f64,
    /// Slowest 512-frame call; None for the ones driven in one go.
    pub worst_ms: Option<f64>,
}

pub const NAMES: [&str; 8] = ["audio-stretch", "audio-stretch, cheaper", "Signalsmith C++", "Rubber Band R3", "Rubber Band R2", "timestretch", "wsola", "own WSOLA, pinned"];

pub fn run(name: &str, input: &Stereo, rate: u32, speed: f64, pins: &[i64]) -> Run {
    let frames = (input[0].len() as f64 / speed) as usize;
    let t = cpu_ms();
    let mut worst = 0f64;
    let mut out: Stereo = [vec![0.0; frames], vec![0.0; frames]];
    // Output in 512-frame blocks, each timed.
    let mut blocks = |out: &mut Stereo, f: &mut dyn FnMut(usize, [&mut [f32]; 2])| {
        let mut n = 0;
        while n + HOP <= frames {
            let t = cpu_ms();
            let [l, r] = out;
            f(n, [&mut l[n..n + HOP], &mut r[n..n + HOP]]);
            worst = worst.max(cpu_ms() - t);
            n += HOP;
        }
    };
    let slice = |from: i64, n: usize| -> [Vec<f32>; 2] { [0, 1].map(|c| (from..from + n as i64).map(|i| if i < 0 { 0.0 } else { input[c].get(i as usize).copied().unwrap_or(0.0) }).collect()) };
    let timed = match name {
        "audio-stretch" | "audio-stretch, cheaper" => {
            let mut s = Stretch::with_seed(1);
            if name == "audio-stretch" { s.preset_default(2, rate as f32, false) } else { s.preset_cheaper(2, rate as f32, false) }
            let pre = s.output_seek_length(speed as f32);
            s.output_seek(slice(0, pre).as_slice(), pre);
            let mut fed = pre as i64;
            blocks(&mut out, &mut |n, mut o| {
                let to = pre as i64 + ((n + HOP) as f64 * speed).round() as i64;
                let i = slice(fed, (to - fed) as usize);
                s.process(i.as_slice(), i[0].len(), o.as_mut_slice(), HOP);
                fed = to;
            });
            true
        }
        "Signalsmith C++" => {
            unsafe {
                let s = ss_new(rate as f32, 1);
                let (il, ol) = (ss_latency(s, 0) as i64, ss_latency(s, 1) as usize);
                // Its seek() aligns to the input only; the output latency is dropped here.
                let pre = slice(-il, 2 * il as usize);
                ss_seek(s, [pre[0].as_ptr(), pre[1].as_ptr()].as_ptr(), 2 * il as c_int, speed);
                let mut fed = il;
                let skip = (ol as f64 * speed).round() as i64;
                let i = slice(fed, skip as usize);
                let mut junk = [vec![0f32; ol], vec![0f32; ol]];
                ss_process(s, [i[0].as_ptr(), i[1].as_ptr()].as_ptr(), skip as c_int, [junk[0].as_mut_ptr(), junk[1].as_mut_ptr()].as_ptr(), ol as c_int);
                fed += skip;
                let base = fed;
                blocks(&mut out, &mut |n, [l, r]| {
                    let to = base + ((n + HOP) as f64 * speed).round() as i64;
                    let i = slice(fed, (to - fed) as usize);
                    ss_process(s, [i[0].as_ptr(), i[1].as_ptr()].as_ptr(), (to - fed) as c_int, [l.as_mut_ptr(), r.as_mut_ptr()].as_ptr(), HOP as c_int);
                    fed = to;
                });
                ss_free(s);
            }
            true
        }
        "Rubber Band R3" | "Rubber Band R2" => {
            const REAL_TIME: c_int = 1;
            const NO_THREADS: c_int = 0x10000;
            const TOGETHER: c_int = 0x10000000;
            const FINER: c_int = 0x20000000;
            unsafe {
                let s = rubberband_new(rate, 2, REAL_TIME | NO_THREADS | TOGETHER | if name.ends_with("R3") { FINER } else { 0 }, 1.0 / speed, 1.0);
                rubberband_set_max_process_size(s, 4096);
                let pad = rubberband_get_preferred_start_pad(s) as i64;
                let mut drop = rubberband_get_start_delay(s) as usize;
                let mut fed = -pad;
                let mut junk = [vec![0f32; 4096], vec![0f32; 4096]];
                blocks(&mut out, &mut |_, [l, r]| {
                    let mut got = 0;
                    while got < HOP {
                        let ready = rubberband_available(s).max(0) as usize;
                        if drop > 0 && ready > 0 {
                            drop -= rubberband_retrieve(s, [junk[0].as_mut_ptr(), junk[1].as_mut_ptr()].as_ptr(), drop.min(ready).min(4096) as c_uint) as usize;
                        } else if ready > 0 {
                            let n = ready.min(HOP - got);
                            got += rubberband_retrieve(s, [l[got..].as_mut_ptr(), r[got..].as_mut_ptr()].as_ptr(), n as c_uint) as usize;
                        } else {
                            let n = (rubberband_get_samples_required(s) as usize).clamp(1, 4096);
                            let i = slice(fed, n);
                            rubberband_process(s, [i[0].as_ptr(), i[1].as_ptr()].as_ptr(), n as c_uint, 0);
                            fed += n as i64;
                        }
                    }
                });
                rubberband_delete(s);
            }
            true
        }
        "own WSOLA, pinned" => {
            let mono: Vec<f32> = input[0].iter().zip(&input[1]).map(|(l, r)| 0.5 * (l + r)).collect();
            let mut p = Pinned::new([&input[0], &input[1]], &mono, pins, 0, speed);
            blocks(&mut out, &mut |_, o| p.hop(o));
            true
        }
        "timestretch" => {
            use timestretch::{Parameters, SessionConfig, TempoRate};
            let i: Vec<f32> = input[0].iter().zip(&input[1]).flat_map(|(l, r)| [*l, *r]).collect();
            let a = timestretch::render(&i, SessionConfig { source_sample_rate: rate, output_sample_rate: rate, channels: 2, parameters: Parameters::keylock(TempoRate::new(speed).unwrap()), ..Default::default() }).unwrap();
            // Its samples field: interleaved.
            fill(&mut out, &a.samples);
            false
        }
        "wsola" => {
            let i: Vec<f32> = input[0].iter().zip(&input[1]).flat_map(|(l, r)| [*l, *r]).collect();
            fill(&mut out, &wsola::stretch(&i, rate.try_into().unwrap(), 2.try_into().unwrap(), speed as f32).unwrap());
            false
        }
        _ => panic!("{name}"),
    };
    Run { out, total_ms: cpu_ms() - t, worst_ms: timed.then_some(worst) }
}

fn fill(out: &mut Stereo, interleaved: &[f32]) {
    for (n, f) in interleaved.chunks_exact(2).take(out[0].len()).enumerate() {
        out[0][n] = f[0];
        out[1][n] = f[1];
    }
}

unsafe extern "C" {
    fn ss_new(rate: c_float, seed: c_long) -> *mut c_void;
    fn ss_free(s: *mut c_void);
    fn ss_latency(s: *mut c_void, output: c_int) -> c_int;
    fn ss_seek(s: *mut c_void, input: *const *const f32, n: c_int, rate: c_double);
    fn ss_process(s: *mut c_void, input: *const *const f32, n: c_int, out: *const *mut f32, m: c_int);
    fn rubberband_new(rate: c_uint, channels: c_uint, options: c_int, time_ratio: c_double, pitch: c_double) -> *mut c_void;
    fn rubberband_delete(s: *mut c_void);
    fn rubberband_set_max_process_size(s: *mut c_void, n: c_uint);
    fn rubberband_get_preferred_start_pad(s: *mut c_void) -> c_uint;
    fn rubberband_get_start_delay(s: *mut c_void) -> c_uint;
    fn rubberband_get_samples_required(s: *mut c_void) -> c_uint;
    fn rubberband_process(s: *mut c_void, input: *const *const f32, n: c_uint, last: c_int);
    fn rubberband_available(s: *mut c_void) -> c_int;
    fn rubberband_retrieve(s: *mut c_void, out: *const *mut f32, n: c_uint) -> c_uint;
}

/// CPU time of this thread: other programs on the machine do not count.
fn cpu_ms() -> f64 {
    #[repr(C)]
    struct Timespec(i64, i64);
    unsafe extern "C" {
        fn clock_gettime(clock: c_int, t: *mut Timespec) -> c_int;
    }
    let mut t = Timespec(0, 0);
    unsafe { clock_gettime(3, &mut t) };
    t.0 as f64 * 1e3 + t.1 as f64 / 1e6
}
