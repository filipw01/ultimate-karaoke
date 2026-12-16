//! WAV, 32-bit float: just enough to keep and replay a recording without rounding.
use std::{fs, io, path::Path};

pub fn write(path: &Path, rate: u32, channels: u16, samples: &[f32]) -> io::Result<()> {
    let bytes = (samples.len() * 4) as u32;
    let mut v = Vec::with_capacity(44 + samples.len() * 4);
    v.extend(b"RIFF");
    v.extend((36 + bytes).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(3u16.to_le_bytes());
    v.extend(channels.to_le_bytes());
    v.extend(rate.to_le_bytes());
    v.extend((rate * channels as u32 * 4).to_le_bytes());
    v.extend((channels * 4).to_le_bytes());
    v.extend(32u16.to_le_bytes());
    v.extend(b"data");
    v.extend(bytes.to_le_bytes());
    v.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    fs::write(path, v)
}

/// Files written by [`write`] only: (rate, channels, samples).
pub fn read(path: &Path) -> io::Result<(u32, usize, Vec<f32>)> {
    let b = fs::read(path)?;
    if b.len() < 44 || &b[..4] != b"RIFF" || b[20..22] != [3, 0] || &b[36..40] != b"data" {
        return Err(io::Error::other("not a float WAV of this tool"));
    }
    let rate = u32::from_le_bytes(b[24..28].try_into().unwrap());
    Ok((rate, b[22] as usize, b[44..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()))
}
