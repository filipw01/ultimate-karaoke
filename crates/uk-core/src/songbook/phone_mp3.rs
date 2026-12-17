//! A song encoded for a phone while it is sent, laid out so that it behaves like a finished file: MP3 at 48 kHz and a
//! constant 128 kbit/s has frames of exactly [`FRAME_BYTES`] bytes and [`FRAME_SEC`] seconds. The length is known before
//! anything is encoded, and a byte offset is a time.

pub const FRAME_BYTES: u64 = 384;
pub const FRAME_SEC: f64 = 0.024;

/// The bytes every frame starts with (MPEG-1 layer 3, 128 kbit/s, 48 kHz): enough to answer a phone's probe for the first
/// two bytes without an encoder.
pub const FRAME_START: [u8; 3] = [0xFF, 0xFB, 0x94];

/// A frame of silence: fills up what was promised when a file ends earlier than it said.
pub const SILENT_FRAME: [u8; FRAME_BYTES as usize] = {
    let mut frame = [0; FRAME_BYTES as usize];
    [frame[0], frame[1], frame[2]] = FRAME_START;
    frame
};

/// The whole song's bytes.
pub fn length(duration_sec: f64) -> u64 {
    (duration_sec.max(0.0) / FRAME_SEC).ceil() as u64 * FRAME_BYTES
}

/// Where the encoder starts for bytes from `offset`, and how many of its first bytes to leave out.
pub fn at(offset: u64) -> (f64, usize) {
    ((offset / FRAME_BYTES) as f64 * FRAME_SEC, (offset % FRAME_BYTES) as usize)
}

/// What of a file a request asked for (RFC 9110 "Range").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteRange {
    pub from: u64,
    /// The byte after the last.
    pub end: u64,
    /// The answer is a 206.
    pub is_partial: bool,
}

impl ByteRange {
    pub fn count(&self) -> u64 {
        self.end - self.from
    }

    /// The range a `Range` header names in a file of `length` bytes; the whole file without one, or for anything not
    /// understood (other units, several ranges), as the RFC allows. `None`: outside the file (416).
    pub fn parse(header: Option<&str>, length: u64) -> Option<Self> {
        let whole = Some(Self { from: 0, end: length, is_partial: false });
        let Some(ends) = header.and_then(after_unit) else { return whole };
        let mut numbers = ends.split('-').map(number);
        let (Some(Ok(from)), Some(Ok(to)), None) = (numbers.next(), numbers.next(), numbers.next()) else { return whole };
        let (from, end) = match (from, to) {
            (Some(from), Some(to)) if to < from => return whole,
            (Some(from), to) => (from, to.map_or(length, |to| length.min(to.saturating_add(1)))),
            // "bytes=-500": the last 500.
            (None, Some(last)) => (length.saturating_sub(last), length),
            (None, None) => return whole,
        };
        (from < end).then_some(Self { from, end, is_partial: true })
    }
}

fn after_unit(header: &str) -> Option<&str> {
    let (unit, ends) = header.split_at_checked("bytes=".len())?;
    unit.eq_ignore_ascii_case("bytes=").then_some(ends)
}

/// `Ok(None)`: nothing is written there.
fn number(text: &str) -> Result<Option<u64>, ()> {
    match text.trim() {
        "" => Ok(None),
        digits if digits.bytes().all(|b| b.is_ascii_digit()) => digits.parse().map(Some).map_err(drop),
        _ => Err(()),
    }
}
