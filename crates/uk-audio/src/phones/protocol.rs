//! What a phone's page sends, the same over a WebSocket and in a POST, and what it is answered: records, one after the other,
//! little endian. `phone-mic-messages` of the phone page's side.
//!
//! | Kind | Bytes | Fields |
//! |---|---|---|
//! | 1 block | 24 + 2·frames | `[2..4]` frames, `[4..8]` stream, `[8..16]` first sample's count, `[16..24]` stamp in the phone's ms; 16-bit samples |
//! | 2 synced | 32 | `[8..16]` asked (phone), `[16..24]` answered (ours), `[24..32]` had (phone) |
//! | 3 question | 16 | `[8..16]` asked; answered with 24 bytes: asked, ours |
//! | 4 state, to the phone | 8 | `[1]` flags ([`LISTEN`] …) |
//! | 5 says | 8 | `[1]` flags: 1 = muted |

use super::placer::Placer;

const BLOCK: u8 = 1;
const SYNCED: u8 = 2;
const QUESTION: u8 = 3;
const STATE: u8 = 4;
const SAYS: u8 = 5;

/// The level a voice reaches and a quiet room does not.
const LOUD: f32 = 0.05;

/// Flags of the state: send blocks now.
pub const LISTEN: u8 = 1;
/// The phone's person's song is on: the page is dark and locked.
pub const IN_SONG: u8 = 2;
/// A voice is heard from the phone.
pub const HEARD: u8 = 4;
/// Many blocks come late or not at all.
pub const WEAK: u8 = 8;

/// The most one message may hold: three seconds, with their headers.
pub const LONGEST_MESSAGE: usize = 512 * 1024;

/// What one message held.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Read {
    pub blocks: u32,
    /// The last thing it said of itself, if it did.
    pub muted: Option<bool>,
    /// A block of this message was louder than a quiet room.
    pub loud: bool,
}

fn f64_at(bytes: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

/// The state record.
pub fn state(flags: u8) -> [u8; 8] {
    [STATE, flags, 0, 0, 0, 0, 0, 0]
}

/// Gives every record to the placer, and every question's answer to `answer`. `None`: not our records; the rest is left out.
pub fn read(mut bytes: &[u8], now_ms: f64, placer: &mut Placer, answer: &mut Vec<u8>) -> Option<Read> {
    let mut said = Read::default();
    while let Some(kind) = bytes.first() {
        let length = match *kind {
            BLOCK => {
                let frames = usize::from(u16::from_le_bytes(bytes.get(2..4)?.try_into().ok()?));
                let stream = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
                let (first, stamp_ms) = (f64_at(bytes, 8)?, f64_at(bytes, 16)?);
                let samples = bytes.get(24..24 + frames * 2)?;
                if (0.0..1e12).contains(&first) {
                    let samples = samples.as_chunks::<2>().0.iter().map(|s| f32::from(i16::from_le_bytes(*s)) / 32768.0);
                    let samples = samples.inspect(|sample| said.loud |= sample.abs() > LOUD);
                    placer.block(stream, first as i64, stamp_ms, samples);
                    said.blocks += 1;
                }
                24 + frames * 2
            }
            SYNCED => {
                let [asked, answered, had] = [f64_at(bytes, 8)?, f64_at(bytes, 16)?, f64_at(bytes, 24)?];
                placer.sync(asked, answered, had);
                32
            }
            QUESTION => {
                let asked = bytes.get(8..16)?;
                answer.extend([QUESTION, 0, 0, 0, 0, 0, 0, 0]);
                answer.extend(asked);
                answer.extend(now_ms.to_le_bytes());
                16
            }
            SAYS => {
                let flags = *bytes.get(..8)?.get(1)?;
                said.muted = Some(flags & 1 != 0);
                8
            }
            _ => return None,
        };
        bytes = &bytes[length..];
    }
    Some(said)
}
