//! What a window really showed. `presented` is filled by the compositor's own report where there is one
//! (wp_presentation), otherwise by the moment the frame was drawn.
use serde_json::{json, Value};
use std::sync::Mutex;

#[derive(Default)]
pub struct WindowStats(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    sent: u64,
    discarded: u64,
    /// (frame number, published, shown), ns of CLOCK_MONOTONIC
    shown: Vec<(u64, u64, u64)>,
    /// When GTK painted the web view.
    painted: Vec<u64>,
}

impl WindowStats {
    pub fn sent(&self) {
        self.0.lock().unwrap().sent += 1;
    }
    pub fn discarded(&self) {
        self.0.lock().unwrap().discarded += 1;
    }
    pub fn shown(&self, seq: u64, published: u64, at: u64) {
        self.0.lock().unwrap().shown.push((seq, published, at));
    }
    pub fn painted(&self, at: u64) {
        self.0.lock().unwrap().painted.push(at);
    }
    pub fn reset(&self) {
        *self.0.lock().unwrap() = Inner::default();
    }
    pub fn report(&self, published: u64) -> Value {
        let g = self.0.lock().unwrap();
        let mut seqs: Vec<u64> = g.shown.iter().map(|s| s.0).collect();
        seqs.sort();
        seqs.dedup();
        let gaps = seqs.windows(2).map(|w| w[1] - w[0] - 1).sum::<u64>();
        let ms = |v: Vec<f64>| pct(v);
        let paints: Vec<f64> = g.painted.windows(2).map(|w| (w[1] - w[0]) as f64 / 1e6).collect();
        json!({
            "published": published,
            "sent": g.sent,
            "shown": seqs.len(),
            "discarded": g.discarded,
            "skipped_between_shown": gaps,
            "page_painted_fps": (paints.len() as f64 * 1000.0 / paints.iter().sum::<f64>().max(1.0) * 10.0).round() / 10.0,
            "page_painted_over_25ms": paints.iter().filter(|p| **p > 25.0).count(),
            "page_painted_ms": ms(paints),
            "latency_ms": ms(g.shown.iter().map(|s| s.2.saturating_sub(s.1) as f64 / 1e6).collect()),
            "interval_ms": ms(g.shown.windows(2).map(|w| w[1].2.saturating_sub(w[0].2) as f64 / 1e6).collect()),
        })
    }
}

pub fn pct(mut v: Vec<f64>) -> Value {
    if v.is_empty() {
        return Value::Null;
    }
    v.sort_by(f64::total_cmp);
    let p = |q: f64| (v[((v.len() - 1) as f64 * q).round() as usize] * 100.0).round() / 100.0;
    json!({ "n": v.len(), "p50": p(0.5), "p95": p(0.95), "p99": p(0.99), "max": p(1.0), "mean": ((v.iter().sum::<f64>() / v.len() as f64) * 100.0).round() / 100.0 })
}

/// CPU seconds of this process, its children (WebKit's processes) and the compositor.
pub fn cpu() -> Vec<(String, f64)> {
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
    let me = std::process::id();
    let mut all = vec![];
    for e in std::fs::read_dir("/proc").unwrap().flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
        let Ok(s) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { continue };
        let (Some(a), Some(b)) = (s.find('('), s.rfind(')')) else { continue };
        let f: Vec<&str> = s[b + 2..].split(' ').collect();
        let n = |i: usize| f[i].parse::<f64>().unwrap_or(0.0);
        all.push((pid, n(1) as u32, s[a + 1..b].to_string(), (n(11) + n(12)) / hz));
    }
    let mut mine = vec![me];
    loop {
        let more: Vec<u32> = all.iter().filter(|p| mine.contains(&p.1) && !mine.contains(&p.0)).map(|p| p.0).collect();
        if more.is_empty() { break }
        mine.extend(more);
    }
    let kwin = std::env::var("S1_COMPOSITOR_PID").ok().and_then(|p| p.parse::<u32>().ok());
    all.into_iter()
        .filter(|p| mine.contains(&p.0) || Some(p.0) == kwin || (kwin.is_none() && p.2 == "kwin_wayland"))
        .map(|p| (if p.0 == me { "app".to_string() } else { format!("{}:{}", p.2, p.0) }, p.3))
        .collect()
}
