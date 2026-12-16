//! Spike S2: two libmpv players on two output devices at once, YouTube included. See RESULT.md.
//!   s2-audio-routing devices               mpv's outputs, all and as offered
//!   s2-audio-routing accept [--drift 180]  DJ's acceptance items on virtual outputs (silent)
//!   s2-audio-routing real                  four quiet seconds on the real default output next to a virtual one
mod bench;
mod clock;
mod devices;
#[path = "../../s1-video-layer/src/frames.rs"]
mod frames;
#[path = "../../s1-video-layer/src/mpv.rs"]
mod mpv;
#[path = "../../s1-video-layer/src/ytstream.rs"]
mod ytstream;

use bench::{Ear, Sink};
use clock::{Follow, Follower, GameClock};
use frames::FrameBus;
use mpv::{Options, Player, Source};
use serde_json::{json, Value};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MEDIA: &str = "../../local/media";
const YT: &str = "aqz-KE-bpKQ"; // Big Buck Bunny (Creative Commons)

fn now() -> f64 {
    frames::now_ns() as f64 / 1e9
}
fn sleep(s: f64) {
    std::thread::sleep(Duration::from_secs_f64(s));
}
fn exact(p: &Player) -> f64 {
    p.get("time-pos").and_then(|v| v.parse().ok()).unwrap_or(f64::NAN)
}
fn r(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}
fn rs(v: Vec<f64>) -> Vec<f64> {
    v.into_iter().map(r).collect()
}
fn pct(mut v: Vec<f64>) -> Value {
    v.sort_by(f64::total_cmp);
    let p = |q: f64| v.get(((v.len().max(1) - 1) as f64 * q).round() as usize).map(|x| (x * 10.0).round() / 10.0);
    json!({ "n": v.len(), "p50": p(0.5), "p95": p(0.95), "p99": p(0.99), "max": p(1.0) })
}

struct Results(Vec<Value>);
impl Results {
    fn add(&mut self, item: &str, pass: bool, what: Value) {
        println!("{} {item}: {what}", if pass { "PASS" } else { "FAIL" });
        self.0.push(json!({ "item": item, "pass": pass, "measured": what }));
    }
}

fn player(name: &str, device: &str, volume: &str, bus: Option<Arc<FrameBus>>, extra: &[(&str, &str)]) -> Player {
    let mut o = vec![("audio-device", device), ("volume", volume)];
    o.extend_from_slice(extra);
    Player::new(Options { name, extra: &o, log_level: "warn", echo_log: true }, bus).unwrap()
}

/// Waits until a seek or a start is done.
fn settled(p: &Player, before: u64) {
    let t = Instant::now();
    while p.restarts() == before && t.elapsed().as_secs() < 15 {
        sleep(0.01);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("devices") => {
            let p = player("list", "auto", "0", None, &[]);
            let j: Value = serde_json::from_str(&p.get("audio-device-list").unwrap()).unwrap();
            let all: Vec<(&str, &str)> = j.as_array().unwrap().iter().map(|d| (d["name"].as_str().unwrap(), d["description"].as_str().unwrap_or(""))).collect();
            println!("mpv lists {}:", all.len());
            for (n, d) in &all { println!("  {n}   {d}") }
            let default = format!("pulse/{}", bench::default_sink());
            println!("offered:");
            for n in devices::offered(all.iter().map(|a| a.0)) {
                println!("  {n}   {}{} (sink {:?})", all.iter().find(|a| a.0 == n).unwrap().1, if n == default { " (default)" } else { "" }, devices::sink(n));
            }
        }
        Some("accept") => accept(args.iter().position(|a| a == "--drift").map_or(180.0, |i| args[i + 1].parse().unwrap())),
        Some("real") => real(),
        Some("youtube") => youtube(),
        _ => eprintln!("devices | accept [--drift seconds] | real | youtube"),
    }
}

/// Loading, playing and seeking in a YouTube video (no sound): does the stream hold?
fn youtube() {
    let bus = FrameBus::new();
    let p = player("yt", "auto", "0", Some(bus.clone()), &[("ao", "null")]);
    let t = Instant::now();
    if let Err(e) = p.load(&Source::youtube(YT, MEDIA, true, true, 720).unwrap(), true) {
        println!("load FAILED: {e}");
        return;
    }
    println!("loaded in {} ms, cache {:.1} s", t.elapsed().as_millis(), p.cache_sec());
    p.play();
    // Only the first minute is served (see RESULT.md), so it stays inside it.
    for to in [0.0, 40.0, 15.0] {
        let (n, t) = (p.restarts(), Instant::now());
        if to > 0.0 {
            p.seek(to);
            settled(&p, n);
        }
        let ms = t.elapsed().as_millis();
        sleep(1.0);
        let (a, f) = (exact(&p), bus.published.load(Relaxed));
        sleep(4.0);
        println!("at {to}: ready after {ms} ms, moved {:.2} s in 4 s, {} frames, cache {:.1} s", exact(&p) - a, bus.published.load(Relaxed) - f, p.cache_sec());
    }
    println!("mpv warnings: {}, pieces {}, refused and asked again {}", p.log_lines().len(), ytstream::REQUESTS.load(Relaxed), ytstream::REFUSED.load(Relaxed));
}

/// The only test that can be heard: a soft tone for four seconds on the real default output, while a second player
/// plays YouTube on a virtual one.
fn real() {
    let (a, b) = (Sink::real(&bench::default_sink()), Sink::virtual_("uk_s2_b", 2));
    let p = player("preview", &a.mpv(), "30", None, &[("start", "20")]);
    let g = player("game", &b.mpv(), "100", None, &[("start", "8")]);
    p.load(&Source::file(&format!("{MEDIA}/test_tone.mp3")), false).unwrap();
    g.load(&Source::youtube(YT, MEDIA, false, true, 720).unwrap(), true).unwrap();
    let (ea, eb) = (Ear::on(&a), Ear::on(&b));
    sleep(0.5);
    p.play();
    g.play();
    sleep(1.0);
    ea.clear();
    eb.clear();
    sleep(3.0);
    println!("{}: rms {:?}, 330 Hz left {:.4}, right {:.5} (ao {:?})", a.name, rs(ea.rms()), ea.tone(0, 330.0), ea.tone(1, 330.0), p.get("current-ao"));
    println!("{}: rms {:?}, 330 Hz {:.5} (ao {:?})", b.name, rs(eb.rms()), eb.tone(0, 330.0), g.get("current-ao"));
}

fn accept(drift_secs: f64) {
    let before = bench::default_sink();
    let mut out = Results(vec![]);
    let (a, mut b, m) = (Sink::virtual_("uk_s2_a", 2), Sink::virtual_("uk_s2_b", 2), Sink::virtual_("uk_s2_multi", 6));
    let (ea, eb, em) = (Ear::on(&a), Ear::on(&b), Ear::on(&m));
    let tone = Source::file(&format!("{MEDIA}/test_tone.mp3"));
    let clear = || { ea.clear(); eb.clear(); em.clear() };

    // 1 (audio half) + 2: YouTube on B, a local mp3 on A, at once.
    let bus = FrameBus::new();
    let game = player("game", &b.mpv(), "100", Some(bus.clone()), &[("start", "8")]);
    let preview = player("preview", &a.mpv(), "100", None, &[]);
    let t = Instant::now();
    game.load(&Source::youtube(YT, MEDIA, true, true, 720).unwrap(), true).unwrap();
    let load_ms = t.elapsed().as_millis() as u64;
    preview.load(&tone, false).unwrap();
    game.play();
    preview.play();
    sleep(2.0);
    clear();
    let f0 = bus.published.load(Relaxed);
    let (mut lg, mut lp) = (vec![], vec![]);
    for _ in 0..160 {
        lg.push(game.levels());
        lp.push(preview.levels());
        sleep(0.05);
    }
    let (ra, rb) = (ea.rms(), eb.rms());
    let (tone_a, tone_b) = (ea.tone(0, 330.0), eb.tone(0, 330.0));
    out.add("1+2 two players, two devices at once (YouTube on B, mp3 on A)", ra[0] > 0.02 && rb[0] > 0.0005 && tone_b < tone_a / 50.0,
        json!({ "A_rms": rs(ra.clone()), "B_rms": rs(rb.clone()), "A_330Hz": r(tone_a), "B_330Hz": r(tone_b), "game_load_ms": load_ms, "video_frames_per_s": (bus.published.load(Relaxed) - f0) as f64 / 8.0,
            "ao": [game.get("current-ao"), preview.get("current-ao")] }));
    // One pauses, the other goes on: no shared path.
    preview.pause();
    sleep(0.5);
    clear();
    sleep(1.5);
    let (qa, qb) = (ea.rms(), eb.rms());
    out.add("1+2 pausing A leaves B playing", qa[0] < 1e-5 && qb[0] > 0.0005, json!({ "A_rms": rs(qa), "B_rms": rs(qb) }));

    // 6: the meters against what the devices played.
    let rms = |v: &[[f64; 2]], c: usize| (v.iter().map(|l| l[c] * l[c]).sum::<f64>() / v.len() as f64).sqrt();
    let spread = |v: &[[f64; 2]]| v.iter().map(|l| l[0]).fold((f64::MAX, 0.0f64), |m, x| (m.0.min(x), m.1.max(x)));
    let mut distinct: Vec<u64> = lp.iter().map(|l| l[0].to_bits()).collect();
    distinct.dedup();
    let distinct = distinct.len();
    let near = |x: f64, y: f64| (20.0 * (x / y).log10()).abs() < 1.5;
    out.add("6 meters follow the music on both", near(rms(&lp, 0), ra[0]) && near(rms(&lp, 1), ra[1]) && near(rms(&lg, 0), rb[0]) && spread(&lp).1 > spread(&lp).0 * 2.0,
        json!({ "preview_meter_rms": [r(rms(&lp, 0)), r(rms(&lp, 1))], "A_rms": rs(ra), "game_meter_rms": [r(rms(&lg, 0)), r(rms(&lg, 1))], "B_rms": rs(rb),
            "preview_left_min_max": [r(spread(&lp).0), r(spread(&lp).1)], "distinct_values": distinct }));

    // 5: the game moves to A in the middle of the song.
    clear();
    let (f0, t0, p0) = (bus.published.load(Relaxed), Instant::now(), exact(&game));
    game.set_audio_device(&a.mpv());
    let call_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let mut heard = None;
    while t0.elapsed().as_secs() < 4 {
        if heard.is_none() && ea.rms()[0] > 1e-5 { heard = Some(t0.elapsed().as_millis() as u64) }
        sleep(0.01);
    }
    clear();
    sleep(1.5);
    let (na, nb) = (ea.rms(), eb.rms());
    let (dt, frames, moved) = (t0.elapsed().as_secs_f64(), bus.published.load(Relaxed) - f0, exact(&game) - p0);
    out.add("5 device changed mid-song", na[0] > 0.0005 && nb[0] < 1e-5 && frames as f64 / dt > 50.0,
        json!({ "A_rms": rs(na), "B_rms": rs(nb), "first_sound_on_A_ms": heard, "call_ms": call_ms.round(), "video_frames_per_s": (frames as f64 / dt * 10.0).round() / 10.0, "wall_s": r(dt), "song_moved_s": r(moved) }));
    drop(preview);
    drop(game);

    // Channel pairs on an output with six channels.
    let pair = player("game", &m.mpv(), "100", None, &[]);
    for offset in [0, 2, 4] {
        pair.set_channel_pair(6, offset);
        pair.load(&tone, false).unwrap();
        pair.play();
        sleep(1.0);
        em.clear();
        sleep(1.5);
        let (v, l) = (em.rms(), pair.levels());
        let ok = v.iter().enumerate().all(|(c, x)| if c == offset || c == offset + 1 { *x > 0.01 } else { *x < 1e-5 });
        out.add(&format!("channel pair {}–{} of 6", offset + 1, offset + 2), ok && l[0] > 0.0 && em.tone(offset, 330.0) > 20.0 * em.tone(offset + 1, 330.0),
            json!({ "rms_per_channel": rs(v), "left_is_left": r(em.tone(offset, 330.0)), "meter": rs(l.to_vec()), "out_params": pair.get("audio-out-params/hr-channels") }));
    }
    drop(pair);

    // 7: #VIDEOGAP, the video is the audio.
    let v = player("game", &a.mpv(), "100", Some(FrameBus::new()), &[("start", "19.5")]);
    v.load(&Source::file(&format!("{MEDIA}/test_720p30.mp4")), false).unwrap();
    sleep(0.3);
    let mut clock = GameClock::new(19.5);
    let (file0, game0) = (exact(&v), clock.position_sec(v.position(), v.playing(), 1.0, now()));
    v.play();
    let (mut last, mut back, mut errors, mut reports, mut last_rep) = (0.0, 0, vec![], 0, 0.0);
    let t = Instant::now();
    while t.elapsed().as_secs_f64() < 12.0 {
        let rep = v.position();
        reports += (rep != last_rep) as u32;
        last_rep = rep;
        let g = clock.position_sec(rep, v.playing(), 1.0, now());
        back += (g < last) as u32;
        last = g;
        if t.elapsed().as_secs_f64() > 2.0 {
            errors.push(((g - (exact(&v) - 19.5)) * 1000.0).abs());
        }
        sleep(1.0 / 60.0);
    }
    out.add("7 #VIDEOGAP:19.5, clock 0.0 at 19.5 s in the file", file0.max(19.5) - 19.5 < 0.04 && game0 < 0.04 && back == 0,
        json!({ "file_position_before_play": r(file0), "game_clock_before_play": r(game0), "clock_error_ms": pct(errors), "went_backwards": back, "reports_per_s": reports / 12, "corrections_forward": clock.jumps, "holds": clock.holds }));
    drop(v);

    // 3 + 4: an mp3 is the audio, the YouTube video follows its clock.
    let audio = player("game-audio", &a.mpv(), "100", None, &[]);
    let vbus = FrameBus::new();
    let visual = player("game-visual", "auto", "0", Some(vbus.clone()), &[("aid", "no")]);
    audio.load(&tone, false).unwrap();
    visual.load(&Source::youtube(YT, MEDIA, true, false, 720).unwrap(), true).unwrap();
    let (mut clock, mut follower) = (GameClock::new(0.0), Follower::default());
    let (mut seeks, mut nudges) = (0, 0);
    let mut reported = 0.0;
    // Runs the follower for a while; calls back with (seconds, drift as the follower sees it, drift asked from mpv).
    let mut follow = |audio: &Player, visual: &Player, secs: f64, seen: &mut dyn FnMut(f64, f64, f64)| {
        let t = Instant::now();
        let mut last_step = 0.0;
        while t.elapsed().as_secs_f64() < secs {
            let s = t.elapsed().as_secs_f64();
            let g = clock.position_sec(audio.position(), audio.playing(), 1.0, now());
            if s - last_step >= 0.05 {
                last_step = s;
                if audio.playing() && !visual.playing() { visual.play() }
                if audio.playing() {
                    match follower.step(visual.position(), g, 1.0) {
                        Follow::Seek(to) => { seeks += 1; visual.seek(to); sleep(0.15) }
                        Follow::Speed(v) => { nudges += 1; visual.set_speed(v) }
                        Follow::Nothing => {}
                    }
                    seen(s, visual.position() - g, exact(&visual) - exact(&audio));
                }
                if s - reported > 30.0 || s < reported { reported = s; eprintln!("  following, {s:.0} s") }
            }
            sleep(0.005);
        }
        (seeks, nudges)
    };
    let within = |v: &[(f64, f64)]| {
        if v.is_empty() || v.iter().any(|x| x.1.is_nan()) {
            return None; // a player without a position is not "in sync"
        }
        // The moment after which the drift stays below 50 ms.
        v.iter().rposition(|x| x.1.abs() > 0.05).map_or(Some(0.0), |i| v.get(i + 1).map(|x| (x.0 * 100.0).round() / 100.0))
    };

    audio.play();
    let mut d = vec![];
    follow(&audio, &visual, 8.0, &mut |t, _, e| d.push((t, e)));
    out.add("4 both start together", within(&d).is_some_and(|t| t < 3.0), json!({ "within_50ms_after_s": within(&d), "last_drift_ms": (d.last().unwrap().1 * 1000.0).round() }));
    audio.pause();
    visual.pause();
    sleep(1.5);
    let (pa, pv) = (exact(&audio), exact(&visual));
    sleep(0.5);
    let still = exact(&audio) == pa && exact(&visual) == pv;
    out.add("4 pause", still && (pv - pa).abs() < 0.06, json!({ "audio": r(pa), "visual": r(pv), "apart_ms": ((pv - pa) * 1000.0).round(), "both_stand_still": still }));
    audio.play();
    d.clear();
    follow(&audio, &visual, 5.0, &mut |t, _, e| d.push((t, e)));
    out.add("4 resume", within(&d).is_some_and(|t| t < 2.0), json!({ "within_50ms_after_s": within(&d), "last_drift_ms": (d.last().unwrap().1 * 1000.0).round() }));
    for to in [30.0, 12.0] {
        let n = audio.restarts();
        audio.seek(to);
        settled(&audio, n);
        d.clear();
        follow(&audio, &visual, 8.0, &mut |t, _, e| d.push((t, e)));
        out.add(&format!("4 seek to {to} s"), within(&d).is_some_and(|t| t < 4.0), json!({ "within_50ms_after_s": within(&d), "last_drift_ms": (d.last().unwrap().1 * 1000.0).round() }));
    }
    let mut measure = |item: String, audio: &Player, visual: &Player, bus: &FrameBus, secs: f64, out: &mut Results| {
        let (mut e, mut s, f0, t) = (vec![], vec![], bus.published.load(Relaxed), Instant::now());
        let (s0, n0) = follow(audio, visual, 0.0, &mut |_, _, _| {});
        let (s1, n1) = follow(audio, visual, secs, &mut |_, a, b| { s.push(a.abs() * 1000.0); e.push(b.abs() * 1000.0) });
        let over = e.iter().filter(|x| **x > 50.0).count();
        let last = *e.last().unwrap();
        out.add(&item, last < 50.0 && over * 100 < e.len(),
            json!({ "drift_ms": pct(e.clone()), "drift_ms_at_the_end": last.round(), "samples_over_50ms": over, "drift_ms_as_the_follower_sees_it": pct(s), "seeks": s1 - s0, "speed_changes": n1 - n0,
                "video_frames_per_s": ((bus.published.load(Relaxed) - f0) as f64 / t.elapsed().as_secs_f64() * 10.0).round() / 10.0, "vo_drops": visual.get_i64("frame-drop-count") }));
    };
    measure("3 mp3 + YouTube video for 25 s (only its first minute is served)".into(), &audio, &visual, &vbus, 25.0, &mut out);
    drop(visual);
    // The whole length with a local video: what follows is the same code.
    let vbus = FrameBus::new();
    let visual = player("game-visual", "auto", "0", Some(vbus.clone()), &[("aid", "no")]);
    visual.load(&Source::file(&format!("{MEDIA}/test_720p30.mp4")), false).unwrap();
    let n = audio.restarts();
    audio.seek(20.0);
    settled(&audio, n);
    visual.seek(20.0);
    visual.play();
    sleep(1.0);
    measure(format!("3 mp3 + local video for {drift_secs:.0} s"), &audio, &visual, &vbus, drift_secs, &mut out);
    drop(visual);

    // Not in DJ's list, but its lesson: the output disappears in the middle of a song.
    audio.set_audio_device(&b.mpv());
    sleep(1.0);
    let p0 = exact(&audio);
    b.unplug();
    sleep(1.5);
    let (ao, pos) = (audio.get("current-ao"), exact(&audio));
    audio.set_audio_device(&a.mpv());
    sleep(1.0);
    ea.clear();
    sleep(1.0);
    out.add("output unplugged mid-song, then another chosen", ea.rms()[0] > 0.01,
        json!({ "ao_after_unplug": ao, "song_moved_s_after_unplug": r(pos - p0), "A_rms_after_choosing_A": rs(ea.rms()) }));
    drop(audio);

    drop((ea, eb, em));
    drop((a, b, m));
    let after = bench::default_sink();
    println!("default output before {before}, after {after}");
    let _ = std::fs::create_dir_all("out");
    std::fs::write("out/accept.json", serde_json::to_string_pretty(&out.0).unwrap()).unwrap();
    println!("{} of {} passed", out.0.iter().filter(|r| r["pass"] == true).count(), out.0.len());
}
