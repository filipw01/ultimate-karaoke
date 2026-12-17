//! Reading yt-dlp's answer and choosing from it, as mpv's format rule did when mpv ran yt-dlp itself:
//! `bestvideo[height<=h][vcodec^=avc1]+bestaudio / bestvideo[height<=h]+bestaudio / best[height<=h]`.

use std::time::{Duration, SystemTime};

use serde_json::Value;

/// Kept addresses stop a little before YouTube's own expiry, so a song never starts on one about to die.
const EXPIRY_MARGIN: Duration = Duration::from_secs(15 * 60);
/// An answer without an expiry in its addresses is kept this long.
const DEFAULT_LIFETIME: Duration = Duration::from_secs(60 * 60);

/// One stream of a video: its address, what it carries, and the headers to fetch it with.
#[derive(Debug, Clone, PartialEq)]
pub struct YouTubeFormat {
    /// YouTube's number for this quality: the same in every lookup of the video.
    pub id: String,
    pub url: String,
    pub height: Option<u32>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub bitrate: f64,
    pub headers: Vec<(String, String)>,
}

impl YouTubeFormat {
    pub fn has_video(&self) -> bool {
        is_codec(&self.video_codec)
    }

    pub fn has_audio(&self) -> bool {
        is_codec(&self.audio_codec)
    }
}

fn is_codec(name: &Option<String>) -> bool {
    name.as_deref().is_some_and(|n| !n.is_empty() && n != "none")
}

/// A video's streams, kept until `expires` (shortly before YouTube's addresses stop working).
#[derive(Debug, Clone, PartialEq)]
pub struct YouTubeInfo {
    pub video_id: String,
    pub formats: Vec<YouTubeFormat>,
    pub expires: SystemTime,
}

/// yt-dlp's `-J` output: the directly playable streams (no picture strips, no HLS playlists).
pub fn parse(video_id: &str, json: &str, now: SystemTime) -> Result<YouTubeInfo, serde_json::Error> {
    let answer: Value = serde_json::from_str(json)?;
    let text = |f: &Value, key: &str| f[key].as_str().map(str::to_owned);
    let formats: Vec<YouTubeFormat> = answer["formats"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| matches!(f["protocol"].as_str(), Some("https" | "http")))
        .filter_map(|f| {
            Some(YouTubeFormat {
                id: text(f, "format_id").unwrap_or_default(),
                url: text(f, "url")?,
                height: f["height"].as_u64().map(|h| h as u32),
                video_codec: text(f, "vcodec"),
                audio_codec: text(f, "acodec"),
                bitrate: f["tbr"].as_f64().or(f["abr"].as_f64()).unwrap_or(0.0),
                headers: (f["http_headers"].as_object().into_iter().flatten())
                    .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
                    .collect(),
            })
        })
        .filter(|f| f.has_video() || f.has_audio())
        .collect();
    let expires = match formats.iter().filter_map(|f| expiry(&f.url)).min() {
        Some(unix) => SystemTime::UNIX_EPOCH + Duration::from_secs(unix) - EXPIRY_MARGIN,
        None => now + DEFAULT_LIFETIME,
    };
    Ok(YouTubeInfo { video_id: video_id.to_owned(), formats, expires })
}

fn expiry(url: &str) -> Option<u64> {
    let after = url.split_once("expire=")?.1;
    let digits = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
    after[..digits].parse().ok().filter(|unix| *unix > EXPIRY_MARGIN.as_secs() && *unix < 1 << 40)
}

/// The streams of one load. At least one is there; a stream with both tracks is `video`, except when only its sound is
/// wanted.
#[derive(Debug, Clone, PartialEq)]
pub struct Picked<'a> {
    pub video: Option<&'a YouTubeFormat>,
    pub audio: Option<&'a YouTubeFormat>,
}

/// `None` when nothing fits: yt-dlp's "requested format is not available".
pub fn pick(info: &YouTubeInfo, video: bool, audio: bool, max_height: u32) -> Option<Picked<'_>> {
    let formats = || info.formats.iter();
    let fits = |f: &&YouTubeFormat| f.height.unwrap_or(0) <= max_height;
    let is_avc1 = |f: &&YouTubeFormat| f.video_codec.as_deref().is_some_and(|c| c.starts_with("avc1"));
    let picture = || formats().filter(|f| f.has_video() && !f.has_audio()).filter(fits);

    let best_audio = first_best(formats().filter(|f| f.has_audio() && !f.has_video()), |_| 0);
    let best_video = best(picture().filter(is_avc1)).or_else(|| best(picture()));
    let combined = || best(formats().filter(|f| f.has_video() && f.has_audio()).filter(fits));

    match (video, audio) {
        (false, _) if best_audio.is_some() => Some(Picked { video: None, audio: best_audio }),
        (true, false) if best_video.is_some() => Some(Picked { video: best_video, audio: None }),
        (true, true) if best_video.is_some() && best_audio.is_some() => Some(Picked { video: best_video, audio: best_audio }),
        _ => combined().map(|both| Picked { video: Some(both), audio: None }),
    }
}

/// What a phone's preview is made from: the smallest stream of sound alone that still sounds good, as it becomes a small
/// clip anyway and the party's internet is for the stage. Else the best sound alone, else the smallest stream with sound
/// and picture.
pub fn pick_clip_audio(info: &YouTubeInfo) -> Option<&YouTubeFormat> {
    /// Below this, YouTube's sound (AAC at 48 kbit/s) is duller than the clip.
    const ENOUGH_KBPS: f64 = 56.0;
    let sound_alone = || info.formats.iter().filter(|f| f.has_audio() && !f.has_video());
    let good = sound_alone().filter(|f| f.bitrate >= ENOUGH_KBPS).min_by(|a, b| a.bitrate.total_cmp(&b.bitrate));
    let smallest = |a: &&YouTubeFormat, b: &&YouTubeFormat| {
        a.height.unwrap_or(0).cmp(&b.height.unwrap_or(0)).then(a.bitrate.total_cmp(&b.bitrate))
    };
    good.or_else(|| first_best(sound_alone(), |_| 0)).or_else(|| info.formats.iter().filter(|f| f.has_audio()).min_by(smallest))
}

/// The tallest, then the one with the highest bitrate.
fn best<'a>(formats: impl Iterator<Item = &'a YouTubeFormat>) -> Option<&'a YouTubeFormat> {
    first_best(formats, |f| f.height.unwrap_or(0))
}

/// Of equal ones the first, as in yt-dlp's order.
fn first_best<'a>(
    formats: impl Iterator<Item = &'a YouTubeFormat>,
    height: impl Fn(&YouTubeFormat) -> u32,
) -> Option<&'a YouTubeFormat> {
    formats.reduce(|best, f| if (height(f), f.bitrate) > (height(best), best.bitrate) { f } else { best })
}
