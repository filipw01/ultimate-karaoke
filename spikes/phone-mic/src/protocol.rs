//! What the page sends, the same over the WebSocket and in a POST: records, one after the other, little endian.
//!
//! | Bytes | Block (1) | Synced (2) | Question (3), and its answer |
//! |---|---|---|---|
//! | 0 | 1 | 2 | 3 |
//! | 2–3 | frames | | |
//! | 4–7 | stream | | |
//! | 8–15 | first sample's count | asked, phone's ms | asked, phone's ms |
//! | 16–23 | stamp, phone's ms | answered, core's ms | (answer only) core's ms |
//! | 24– | samples, 16 bits | had, phone's ms | |

use crate::placer::Placer;

const BLOCK: u8 = 1;
const SYNCED: u8 = 2;
const QUESTION: u8 = 3;

/// The most one message may hold: three seconds, with their headers.
pub const LONGEST_MESSAGE: usize = 512 * 1024;

fn f64_at(bytes: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

/// Gives every record to the placer, and every question's answer to `answer`. False: not our records; the rest is left out.
/// `lose`: for tests, asked for every block.
pub fn read(mut bytes: &[u8], now_ms: f64, placer: &mut Placer, answer: &mut Vec<u8>, mut lose: impl FnMut() -> bool) -> bool {
    while let Some(kind) = bytes.first() {
        let read = match *kind {
            BLOCK => (|| {
                let frames = usize::from(u16::from_le_bytes(bytes.get(2..4)?.try_into().ok()?));
                let stream = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
                let (first, stamp_ms) = (f64_at(bytes, 8)?, f64_at(bytes, 16)?);
                let samples = bytes.get(24..24 + frames * 2)?;
                if !lose() && (0.0..1e12).contains(&first) {
                    let samples = samples.as_chunks::<2>().0.iter().map(|s| f32::from(i16::from_le_bytes(*s)) / 32768.0);
                    placer.block(stream, first as i64, stamp_ms, samples);
                }
                Some(24 + frames * 2)
            })(),
            SYNCED => (|| {
                let [asked, answered, had] = [f64_at(bytes, 8)?, f64_at(bytes, 16)?, f64_at(bytes, 24)?];
                placer.sync(asked, answered, had);
                Some(32)
            })(),
            QUESTION => bytes.get(8..16).map(|asked| {
                answer.extend([QUESTION, 0, 0, 0, 0, 0, 0, 0]);
                answer.extend(asked);
                answer.extend(now_ms.to_le_bytes());
                16
            }),
            _ => None,
        };
        let Some(read) = read else { return false };
        bytes = &bytes[read..];
    }
    true
}
