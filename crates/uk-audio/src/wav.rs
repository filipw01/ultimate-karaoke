//! WAV files of 32-bit floats: what was recorded, unrounded.

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

const HEADER_BYTES: u32 = 44;

pub struct WavWriter {
    file: BufWriter<File>,
    channels: u16,
    sample_rate_hz: u32,
    data_bytes: u32,
}

impl WavWriter {
    pub fn create(path: &Path, sample_rate_hz: u32, channels: u16) -> io::Result<Self> {
        let mut writer = Self { file: BufWriter::new(File::create(path)?), channels, sample_rate_hz, data_bytes: 0 };
        writer.header()?;
        Ok(writer)
    }

    /// Interleaved. Stops at 4 GB, where the format ends (3 hours of a mono mic at 96 kHz).
    pub fn write(&mut self, samples: &[f32]) -> io::Result<()> {
        let bytes = u32::try_from(size_of_val(samples)).ok().and_then(|n| self.data_bytes.checked_add(n));
        self.data_bytes = bytes.filter(|n| *n < u32::MAX - HEADER_BYTES).ok_or_else(|| io::Error::other("a WAV holds 4 GB"))?;
        samples.iter().try_for_each(|s| self.file.write_all(&s.to_le_bytes()))
    }

    /// Writes the sizes into the header.
    pub fn finish(mut self) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        self.header()?;
        self.file.flush()
    }

    fn header(&mut self) -> io::Result<()> {
        const FLOAT: u16 = 3;
        let frame_bytes = self.channels * 4;
        let f = &mut self.file;
        f.write_all(b"RIFF")?;
        f.write_all(&(HEADER_BYTES - 8 + self.data_bytes).to_le_bytes())?;
        f.write_all(b"WAVEfmt ")?;
        f.write_all(&16u32.to_le_bytes())?;
        f.write_all(&FLOAT.to_le_bytes())?;
        f.write_all(&self.channels.to_le_bytes())?;
        f.write_all(&self.sample_rate_hz.to_le_bytes())?;
        f.write_all(&(self.sample_rate_hz * u32::from(frame_bytes)).to_le_bytes())?;
        f.write_all(&frame_bytes.to_le_bytes())?;
        f.write_all(&32u16.to_le_bytes())?;
        f.write_all(b"data")?;
        f.write_all(&self.data_bytes.to_le_bytes())
    }
}
