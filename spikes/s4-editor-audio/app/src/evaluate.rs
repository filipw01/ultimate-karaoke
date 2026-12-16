//! The position each frame drew against the position that was heard at that moment.
//!
//! "Heard" is known better afterwards than live: a straight line through the times the driver reported around a block
//! removes their jitter, and the round trips of a minute together tie the page's clock to the core's.
use crate::App;
use editor_audio::engine::LogRow;
use std::io::Write;
use std::path::Path;

/// One 60 Hz frame.
const FRAME_MS: f64 = 1000.0 / 60.0;

/// When each block was really heard: a line through the reports of the ±215 blocks (2.5 s) around it.
fn block_times(rows: &[LogRow]) -> Vec<f64> {
    const N: usize = 215;
    (0..rows.len()).map(|i| {
        let w = &rows[i.saturating_sub(N)..(i + N + 1).min(rows.len())];
        let n = w.len() as f64;
        let (fx, fy) = (rows[i].frame, rows[i].reported_us);
        let (mx, my) = w.iter().fold((0.0, 0.0), |(x, y), r| (x + (r.frame - fx) / n, y + (r.reported_us - fy) / n));
        let (sxy, sxx) = w.iter().fold((0.0, 0.0), |(a, b), r| {
            let (x, y) = (r.frame - fx - mx, r.reported_us - fy - my);
            (a + x * y, b + x * x)
        });
        fy + my - if sxx > 0.0 { sxy / sxx * mx } else { 0.0 }
    }).collect()
}

fn at(sorted: &[f64], share: f64) -> f64 {
    sorted.get(((sorted.len().max(1) - 1) as f64 * share).round() as usize).copied().unwrap_or(f64::NAN)
}

fn table_row(name: &str, errors: &[f64]) {
    let mut e = errors.to_vec();
    e.sort_by(f64::total_cmp);
    let mut size: Vec<f64> = e.iter().map(|v| v.abs()).collect();
    size.sort_by(f64::total_cmp);
    println!("{name:<28}{:>7}{:>9.2}{:>9.2}{:>9.2}{:>10.2}{:>9.2}{:>7}", e.len(), at(&e, 0.5), at(&e, 0.01), at(&e, 0.99), at(&size, 0.999), at(&size, 1.0), size.iter().filter(|v| **v > FRAME_MS).count());
}

pub fn print(app: &App, rows: &[LogRow], rate: f64) {
    let frames = app.frames.lock().unwrap().clone();
    let pings = app.pings.lock().unwrap().clone();
    let marks = app.marks.lock().unwrap().clone();
    let used_offset = *app.offset.lock().unwrap();
    if rows.len() < 1000 || frames.len() < 100 || pings.is_empty() {
        println!("too little to judge: {} blocks, {} frames, {} pings", rows.len(), frames.len(), pings.len());
        return;
    }
    let heard = block_times(rows);

    // The clocks, for each 5 s of the page's time. In every round trip the core's time lies between the two of the page,
    // and the page's clock is rounded down by up to one step. All of them in the 30 s on both sides leave a small range.
    let (isolated, step_ms) = *app.page_clock.lock().unwrap();
    let first = pings[0][0];
    let windows = ((pings.last().unwrap()[0] - first) / 5000.0) as usize + 1;
    let clock: Vec<(f64, f64)> = (0..windows).map(|w| {
        let middle = first + (w as f64 + 0.5) * 5000.0;
        let (low, high) = pings.iter().filter(|p| (p[0] - middle).abs() < 32_500.0).fold((f64::MIN, f64::MAX), |(low, high), p| (low.max(p[2] - (p[1] + step_ms) * 1000.0), high.min(p[2] - p[0] * 1000.0)));
        ((low + high) / 2.0, (high - low) / 2000.0)
    }).collect();
    let offset_at = |t: f64| clock[(((t - first) / 5000.0).max(0.0) as usize).min(clock.len() - 1)].0;

    let jumps: Vec<f64> = (1..rows.len()).filter(|&i| {
        let expected = rows[i - 1].position_sec + (rows[i].frame - rows[i - 1].frame) / rate * rows[i - 1].speed;
        rows[i].speed != rows[i - 1].speed || (rows[i].position_sec - expected).abs() > 0.02
    }).map(|i| heard[i]).collect();

    struct Frame { core: f64, error_ms: f64, part: usize, near_jump: bool }
    // Frames that still showed the place before a jump: how long after the jump was heard, ms.
    let mut late = vec![];
    let mut early = 0;
    let mut out = Vec::with_capacity(frames.len());
    let mut csv = String::from("core_ms,drawn_sec,heard_sec,error_ms,part\n");
    for [t, _, drawn] in &frames {
        let core = (t + step_ms / 2.0) * 1000.0 + offset_at(*t);
        let i = heard.partition_point(|h| *h <= core);
        // Before the first block, after the last, or before the first part began: nothing to compare.
        let part = marks.partition_point(|m| m.at_us <= core);
        if i == 0 || i == rows.len() || part == 0 {
            continue;
        }
        let (r, m) = (&rows[i - 1], &marks[part - 1]);
        let truth = r.position_sec + (core - heard[i - 1]) / 1e6 * r.speed;
        // The end of a loop is its start.
        let e = drawn - truth;
        let e = e - (e / m.loop_sec).round() * m.loop_sec;
        // In milliseconds of real time: at half speed 10 ms of song take 20 ms.
        let error_ms = e * 1000.0 / r.speed.max(0.5);
        let j = jumps.partition_point(|j| *j <= core);
        // The same frame against the blocks before the last jump, and after the next one.
        let against = |k: usize| rows.get(k).map_or(f64::MAX, |r| (drawn - r.position_sec - (core - heard[k]) / 1e6 * r.speed).abs());
        if error_ms.abs() > 1.5 && j > 0 && core - jumps[j - 1] < 100_000.0 && against(heard.partition_point(|h| *h < jumps[j - 1]).wrapping_sub(1)) < 0.0015 {
            late.push((core - jumps[j - 1]) / 1000.0);
        } else if error_ms.abs() > 1.5 && j < jumps.len() && jumps[j] - core < 100_000.0 && against(heard.partition_point(|h| *h < jumps[j])) < 0.0015 {
            early += 1;
        }
        let near_jump = [j.wrapping_sub(1), j].iter().any(|&k| jumps.get(k).is_some_and(|v| (v - core).abs() < 100_000.0));
        csv += &format!("{:.3},{drawn:.6},{truth:.6},{error_ms:.4},{}\n", core / 1000.0, m.name.replace(',', ""));
        out.push(Frame { core, error_ms, part, near_jump });
    }

    println!("\ndrawn minus heard, ms       frames   median      1 %     99 %  |99.9 %|  |worst|  >1 frame");
    let pick = |f: &dyn Fn(&Frame) -> bool| out.iter().filter(|o| f(o)).map(|o| o.error_ms).collect::<Vec<_>>();
    for (n, m) in marks.iter().enumerate() {
        table_row(&m.name, &pick(&|f| f.part == n + 1));
    }
    table_row("all", &pick(&|_| true));
    table_row("within 100 ms of a jump", &pick(&|f| f.near_jump));
    table_row("all others", &pick(&|f| !f.near_jump));
    late.sort_by(f64::total_cmp);
    println!("jumps: {}; frames that still drew the old place: {}; frames too early: {early}", jumps.len(), late.len());
    if let Some(last) = late.last() {
        println!("the latest of them {last:.1} ms after the jump was heard");
    }
    let (start, end) = (out[0].core, out[out.len() - 1].core);
    let mean = |v: Vec<f64>| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let tenth = (end - start) / 10.0;
    println!("drift: mean {:+.3} ms in the first tenth, {:+.3} ms in the last", mean(pick(&|f| f.core < start + tenth && !f.near_jump)), mean(pick(&|f| f.core > end - tenth && !f.near_jump)));

    let spread = |v: &mut Vec<f64>| { v.sort_by(f64::total_cmp); (at(v, 0.0), at(v, 0.5), at(v, 1.0)) };
    let (low, middle, high) = spread(&mut clock.iter().map(|c| (used_offset - c.0) / 1000.0).collect());
    println!("page's clock: performance.now() steps {step_ms:.3} ms, cross-origin isolated {isolated}; its offset (measured once) minus the best later one {low:+.3} … {middle:+.3} … {high:+.3} ms");
    println!("this check itself is good to ±{:.3} ms: clocks tied to ±{:.3}, and half a step", clock.iter().map(|c| c.1).fold(0.0, f64::max) + step_ms / 2.0, clock.iter().map(|c| c.1).fold(0.0, f64::max));
    let (low, middle, high) = spread(&mut rows.iter().zip(&heard).map(|(r, h)| (r.reported_us - h) / 1000.0).collect());
    println!("driver's reported times against the line: {low:+.3} … {middle:+.3} … {high:+.3} ms");
    let settled = (3.0 * rate / 512.0) as usize;
    let (low, middle, high) = spread(&mut rows.iter().zip(&heard).skip(settled).map(|(r, h)| (r.smoothed_us - h) / 1000.0).collect());
    println!("smoothed times (after 3 s):               {low:+.3} … {middle:+.3} … {high:+.3} ms");
    let arrivals = app.arrivals.lock().unwrap().clone();
    let core_ms = |t: f64| (t + step_ms / 2.0) + offset_at(t) / 1000.0;
    let (low, middle, high) = spread(&mut arrivals.iter().map(|a| (a[1] - a[2]) / 1000.0).collect());
    println!("messages sent before the moment they speak of: {low:.1} … {middle:.1} … {high:.1} ms");
    let (low, middle, high) = spread(&mut arrivals.iter().map(|a| core_ms(a[0]) - a[2] / 1000.0).collect());
    println!("on the way to the page:                        {low:.1} … {middle:.1} … {high:.1} ms");
    let sent = *app.sent.lock().unwrap();
    let mut steps: Vec<f64> = frames.windows(2).map(|w| w[1][0] - w[0][0]).collect();
    steps.sort_by(f64::total_cmp);
    println!("frames: {} drawn, {:.1} a second; step median {:.2}, 99 % {:.2}, longest {:.1} ms; {} messages, {:.1} a second", frames.len(), (frames.len() - 1) as f64 * 1000.0 / (frames[frames.len() - 1][0] - frames[0][0]), at(&steps, 0.5), at(&steps, 0.99), at(&steps, 1.0), sent, sent as f64 * 1e6 / (end - start));

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../local/audio/playhead.csv");
    match std::fs::File::create(&path).and_then(|mut f| f.write_all(csv.as_bytes())) {
        Ok(()) => println!("every frame: {}", path.display()),
        Err(e) => println!("no CSV: {e}"),
    }
}

