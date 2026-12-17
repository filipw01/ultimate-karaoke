use std::fs::File;
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;

use super::{mp4_start, resample};

/// A decoded file. Mono is on both channels; of more than two only the first two are kept.
#[derive(Debug, Clone, PartialEq)]
pub struct StereoAudio {
    pub rate: u32,
    pub channels: [Vec<f32>; 2],
}

impl StereoAudio {
    pub fn frames(&self) -> usize {
        self.channels[0].len()
    }
}

/// A whole WAV, MP3, FLAC, AAC (M4A) or Ogg Vorbis file. The error names the file.
pub fn decode(path: &Path) -> Result<StereoAudio, String> {
    read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The same at the rate of the output it will play on.
pub fn decode_at(path: &Path, rate: u32) -> Result<StereoAudio, String> {
    let audio = decode(path)?;
    if audio.rate == rate {
        return Ok(audio);
    }
    Ok(StereoAudio { rate, channels: audio.channels.map(|c| resample(&c, audio.rate, rate)) })
}

/// How long a file is, from its header where that says it, which takes no time.
pub fn length_sec(path: &Path) -> Result<f64, String> {
    let from_header = || {
        let (start_sec, format) = open(path)?;
        let track = format.default_track(TrackType::Audio).ok_or(Error::Unsupported("no audio track"))?;
        let rate = track.codec_params.as_ref().and_then(|p| p.audio()).and_then(|p| p.sample_rate);
        Ok(track.num_frames.zip(rate).map(|(frames, rate)| (frames as f64 / f64::from(rate) - start_sec).max(0.0)))
    };
    match from_header().map_err(|e: Error| format!("{}: {e}", path.display()))? {
        Some(sec) => Ok(sec),
        None => decode(path).map(|audio| audio.frames() as f64 / f64::from(audio.rate)),
    }
}

/// Where the sound starts in the file, and the file.
fn open(path: &Path) -> Result<(f64, Box<dyn FormatReader>), Error> {
    let mut file = File::open(path)?;
    let start_sec = mp4_start::start_sec(&mut file)?;
    let source = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|x| x.to_str()) {
        hint.with_extension(extension);
    }
    let probe = symphonia::default::get_probe();
    Ok((start_sec, probe.probe(&hint, source, FormatOptions::default(), MetadataOptions::default())?))
}

fn read(path: &Path) -> Result<StereoAudio, Error> {
    let (start_sec, mut format) = open(path)?;
    let track = format.default_track(TrackType::Audio).ok_or(Error::Unsupported("no audio track"))?;
    let track_id = track.id;
    let parameters = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or(Error::Unsupported("no audio track"))?;
    let mut decoder = symphonia::default::get_codecs().make_audio_decoder(parameters, &AudioDecoderOptions::default())?;

    let mut audio = StereoAudio { rate: 0, channels: [vec![], vec![]] };
    let mut block = vec![];
    while let Some(packet) = format.next_packet()? {
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                audio.rate = decoded.spec().rate();
                let channels = decoded.spec().channels().count();
                block.resize(decoded.samples_interleaved(), 0.0);
                decoded.copy_to_slice_interleaved(&mut block);
                for frame in block.chunks_exact(channels) {
                    audio.channels[0].push(frame[0]);
                    audio.channels[1].push(frame[1.min(channels - 1)]);
                }
            }
            // A damaged packet is left out, as players do.
            Err(Error::DecodeError(_) | Error::IoError(_)) => {}
            Err(e) => return Err(e),
        }
    }
    if audio.rate == 0 {
        return Err(Error::Unsupported("no audio in the file"));
    }
    let start = ((start_sec * f64::from(audio.rate)).round() as usize).min(audio.frames());
    audio.channels.iter_mut().for_each(|c| drop(c.drain(..start)));
    Ok(audio)
}
