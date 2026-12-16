//! What the spike needs of an UltraStar chart; the real parser is another workstream's.
use std::path::Path;

pub struct ChartNote {
    pub start_beat: f64,
    pub beats: f64,
    /// Semitones from C4.
    pub pitch: i32,
}

pub struct Chart {
    pub bpm: f64,
    pub gap_ms: f64,
    pub notes: Vec<ChartNote>,
}

impl Chart {
    pub fn read(path: &Path) -> Result<Chart, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let mut c = Chart { bpm: 0.0, gap_ms: 0.0, notes: vec![] };
        for line in String::from_utf8_lossy(&bytes).lines() {
            let number = |v: &str| v.trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
            if let Some(v) = line.strip_prefix("#BPM:") {
                c.bpm = number(v);
            } else if let Some(v) = line.strip_prefix("#GAP:") {
                c.gap_ms = number(v);
            } else if line.starts_with([':', '*', 'F', 'R', 'G']) {
                let f: Vec<&str> = line[1..].split_whitespace().collect();
                if let [s, l, p, ..] = f[..] {
                    c.notes.push(ChartNote { start_beat: number(s), beats: number(l), pitch: number(p) as i32 });
                }
            }
        }
        c.notes.sort_by(|a, b| a.start_beat.total_cmp(&b.start_beat));
        if c.bpm > 0.0 { Ok(c) } else { Err("no #BPM".into()) }
    }

    /// The sample a beat falls on. One UltraStar beat is 15 / BPM seconds.
    pub fn sample(&self, beat: f64, rate: u32) -> i64 {
        ((self.gap_ms / 1000.0 + beat * 15.0 / self.bpm) * rate as f64).round() as i64
    }
}
