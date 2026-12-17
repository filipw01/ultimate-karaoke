//! What phones play on their own speaker: previews and whole songs. Ported from Ultrastar DJ's `PhonePreviewService.cs`.
//!
//! For a preview it finds the part of the song worth hearing, has the clip made once and keeps it. It guards the party:
//! YouTube clips are made one at a time and may cause only a few new lookups, as YouTube pausing after too many would stop
//! the songs on stage too. A song being loaded for the stage goes first.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::{TimeDelta, Utc};
use tokio::sync::{Semaphore, watch};
use tokio_util::sync::CancellationToken;
use uk_core::songbook::preview_clip::{attempts, sources_of};
use uk_core::songbook::preview_clip_cache::{CAP_BYTES, file_name};
use uk_core::songbook::{LookupAllowance, PreviewAttempt, PreviewMedia};
use uk_core::songs::ultrastar_parser::{SongHeader, parse_header, parse_notes};
use uk_core::songs::{Song, chart_text};
use uk_media::youtube::streams::pick;
use uk_media::youtube::{YouTubeFormat, YouTubeInfo, YouTubeResolver};
use uk_media::{Cancel, MediaError, PlaybackError};
use uk_songbook::{AudioProbe, ClipChoice, ClipInput, PhoneAudio, PhoneTrack, Preview, PreviewClips};

use super::host::{PartyHost, SongLibrary};
use crate::lock;

// About 40 new lookups an hour at most, 10 of them at once. With the DJ's own songs that stays well below what YouTube bore
// in a test of three hours (about 110 an hour).
const LOOKUPS_AT_ONCE: u32 = 10;
const LOOKUP_EVERY: TimeDelta = TimeDelta::seconds(90);

pub struct PhoneSounds<H> {
    host: Arc<H>,
    ffmpeg: Option<PathBuf>,
    clips: PreviewClips,
    allowance: Mutex<LookupAllowance>,
    /// One yt-dlp and one download beside those of the stage.
    youtube_place: Semaphore,
    /// Clips being made, by file name: phones that want the same one wait for it together.
    jobs: Mutex<HashMap<String, Job>>,
    /// Songs without a preview (no media, nothing ffmpeg can read, the video is gone). Not tried again until the library
    /// changes.
    without: Mutex<HashSet<String>>,
    /// Of songs played whole, by file (with size and time of change) or video: asked for with every range.
    probes: Mutex<HashMap<String, AudioProbe>>,
}

struct Job {
    done: watch::Receiver<Option<Preview>>,
    /// The last phone that waited has given up.
    given_up: CancellationToken,
    waiting: usize,
}

struct Plan {
    song_id: String,
    /// Best first.
    attempts: Vec<PreviewAttempt>,
    /// The clip's file name, whichever attempt makes it.
    name: String,
}

/// A song as it can be used now.
struct Media {
    song: Song,
    text: String,
    header: SongHeader,
}

/// Why there is no sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Silence {
    /// There is none to be had.
    Never,
    /// Maybe in a while.
    NotNow,
}

impl From<Silence> for Preview {
    fn from(silence: Silence) -> Self {
        match silence {
            Silence::Never => Self::None,
            Silence::NotNow => Self::Later,
        }
    }
}

impl From<Silence> for PhoneAudio {
    fn from(silence: Silence) -> Self {
        match silence {
            Silence::Never => Self::None,
            Silence::NotNow => Self::Later,
        }
    }
}

impl<H: PartyHost> PhoneSounds<H> {
    pub fn new(host: Arc<H>, ffmpeg: Option<PathBuf>, previews: PathBuf) -> Self {
        if ffmpeg.is_none() {
            log::warn!("ffmpeg is missing: phones can play no songs and no previews");
        }
        Self {
            host,
            clips: PreviewClips::open(ffmpeg.clone(), previews, CAP_BYTES),
            ffmpeg,
            allowance: Mutex::new(LookupAllowance::new(LOOKUPS_AT_ONCE, LOOKUP_EVERY)),
            youtube_place: Semaphore::new(1),
            jobs: Mutex::default(),
            without: Mutex::default(),
            probes: Mutex::default(),
        }
    }

    pub fn library_changed(&self) {
        lock(&self.without).clear();
    }

    // --- Previews ---

    /// The song's clip: a kept one, or made now (well under a second for a file, a few for YouTube).
    pub async fn preview(self: &Arc<Self>, song: Song) -> Preview {
        if !self.clips.is_available() || lock(&self.without).contains(&song.id) {
            return Preview::None;
        }
        match self.plan(&song).await {
            Ok(Some(plan)) => match self.clips.cached(&plan.name) {
                Some(clip) => Preview::Ready(clip),
                None => self.join(plan).await,
            },
            Ok(None) => {
                lock(&self.without).insert(song.id);
                Preview::None
            }
            Err(silence) => silence.into(),
        }
    }

    /// `Ok(None)`: the song has nothing to play.
    async fn plan(&self, song: &Song) -> Result<Option<Plan>, Silence> {
        let folder = self.host.library().source_folder(&song.source_id);
        let Some(Media { song, text, header }) = self.media_of(song, folder.as_deref()).await? else { return Ok(None) };
        let attempts = attempts(&song, &header, &parse_notes(&text));
        let Some(first) = attempts.first() else { return Ok(None) };

        // Named after the media and the start of every attempt: a changed file of the same name gets a new clip.
        let identity = attempts.iter().map(|attempt| {
            let media = match &attempt.source.media {
                PreviewMedia::Files(files) => files.iter().map(|file| stamp(Path::new(file))).collect::<Vec<_>>().join("|"),
                PreviewMedia::YouTube(video) => format!("youtube:{video}"),
            };
            format!("{media}@{:.1}", attempt.file_start_sec())
        });
        let name = file_name(&identity.collect::<Vec<_>>().join(";"), first.file_start_sec());
        Ok(Some(Plan { song_id: song.id, attempts, name }))
    }

    /// The song's text says where the preview starts, its media what it is made from. `Ok(None)`: it has no text.
    ///
    /// `folder`: that of its source. Only files really inside it are used, and those gone since the scan drop out, so the
    /// next kind of media is.
    async fn media_of(&self, song: &Song, folder: Option<&Path>) -> Result<Option<Media>, Silence> {
        let text = match (song.usdb_id, &song.txt_path) {
            (Some(usdb_id), _) => self.host.usdb_text(usdb_id, song.usdb_mtime).await.ok_or(Silence::NotNow)?,
            (None, Some(path)) => {
                let (id, path) = (&song.id, path.clone());
                let read = tokio::task::spawn_blocking(move || std::fs::read(path)).await.map_err(std::io::Error::other);
                let bytes = read.flatten().map_err(|e| {
                    log::info!("Phone sound of {id}: its text cannot be read ({e})");
                    Silence::Never
                })?;
                chart_text::decode(&bytes)
            }
            (None, None) => return Ok(None),
        };

        let header = parse_header(&text);
        let mut song = song.clone();
        if song.usdb_id.is_some() {
            // As when it is loaded: the text names the video.
            (song.youtube_id, song.video_gap_sec) = (header.youtube_id.clone(), header.video_gap_sec);
        }
        let usable = |path: &String| folder.is_some_and(|folder| PhoneTrack::local(folder, Path::new(path)).is_some());
        for path in [&mut song.audio_path, &mut song.vocals_path, &mut song.instrumental_path, &mut song.video_path] {
            *path = path.take().filter(usable);
        }
        Ok(Some(Media { song, text, header }))
    }

    async fn join(self: &Arc<Self>, plan: Plan) -> Preview {
        let name = plan.name.clone();
        let (mut done, given_up) = {
            let mut jobs = lock(&self.jobs);
            let job = jobs.entry(name.clone()).or_insert_with(|| {
                let (tell, done) = watch::channel(None);
                let given_up = CancellationToken::new();
                let (sounds, stop) = (self.clone(), given_up.clone());
                // Of its own: a clip being made is finished and kept, also when this phone gives up.
                tokio::spawn(async move {
                    let made = sounds.make_and_tell(&plan, &stop).await;
                    sounds.forget(&plan.name, &stop);
                    tell.send_replace(Some(made));
                });
                Job { done, given_up, waiting: 0 }
            });
            job.waiting += 1;
            (job.done.clone(), job.given_up.clone())
        };
        let _waiting = Waiting { sounds: self, name, given_up };
        // The sender is gone without a word only if the task broke off.
        let made = done.wait_for(Option::is_some).await;
        made.ok().and_then(|made| made.clone()).unwrap_or(Preview::Later)
    }

    /// `stop` tells this job from a later one of the same name.
    fn forget(&self, name: &str, stop: &CancellationToken) {
        let mut jobs = lock(&self.jobs);
        if jobs.get(name).is_some_and(|job| job.given_up == *stop) {
            jobs.remove(name);
        }
    }

    async fn make_and_tell(&self, plan: &Plan, given_up: &CancellationToken) -> Preview {
        let started = Instant::now();
        let made = self.make(plan, given_up).await;
        if let Ok(clip) = made {
            let (ms, start) = (started.elapsed().as_millis(), plan.attempts[0].start);
            let (reason, at) = (start.reason, start.song_time_sec);
            log::info!("Phone preview of {}: made in {ms} ms ({reason:?}, from {at:.1} s)", plan.song_id);
            return Preview::Ready(clip);
        }
        if made == Err(Silence::Never) {
            lock(&self.without).insert(plan.song_id.clone());
        }
        made.map_or_else(Preview::from, Preview::Ready)
    }

    /// The attempts in order until one gives a clip. Files go to the clip maker together, and it takes the first that works
    /// (a damaged #MP3 falls back to the stems mixed, a file that ends early to its beginning). YouTube waits for its turn
    /// and the allowance; "not now" from it ends the round, as a worse clip from a file would be kept.
    async fn make(&self, plan: &Plan, given_up: &CancellationToken) -> Result<PathBuf, Silence> {
        let mut files: Vec<ClipChoice> = Vec::new();
        for attempt in &plan.attempts {
            let video = match &attempt.source.media {
                PreviewMedia::Files(paths) => {
                    let inputs = paths.iter().map(|path| ClipInput::File(path.into())).collect();
                    files.push(ClipChoice { inputs, start_sec: attempt.file_start_sec() });
                    continue;
                }
                PreviewMedia::YouTube(video) => video,
            };
            if let Some(clip) = self.clips.make(&plan.name, &std::mem::take(&mut files), given_up).await {
                return Ok(clip);
            }
            match self.clip_of_video(plan, video, attempt.file_start_sec(), given_up).await {
                Err(Silence::Never) => {}
                made => return made,
            }
        }
        let clip = self.clips.make(&plan.name, &files, given_up).await;
        // Nobody waited for it any more: that says nothing about the song.
        clip.ok_or(if given_up.is_cancelled() { Silence::NotNow } else { Silence::Never })
    }

    /// `Never`: the video is gone or blocked, or has no sound, so the next attempt is tried.
    async fn clip_of_video(
        &self,
        plan: &Plan,
        video: &str,
        start_sec: f64,
        given_up: &CancellationToken,
    ) -> Result<PathBuf, Silence> {
        let _place = tokio::select! {
            place = self.youtube_place.acquire() => place.map_err(|_| Silence::NotNow)?,
            () = given_up.cancelled() => return Err(Silence::NotNow),
        };
        let (youtube, info) = tokio::select! {
            found = self.look_up(&plan.song_id, video) => found?,
            () = given_up.cancelled() => return Err(Silence::NotNow),
        };
        let stream = clip_audio(&info).map(input).ok_or(Silence::Never)?;
        let clip = self.clips.make(&plan.name, &[ClipChoice { inputs: vec![stream], start_sec }], given_up).await;
        clip.ok_or_else(|| {
            // YouTube may have refused the kept address (it expired early, the router got a new one).
            youtube.forget_answer(&info);
            Silence::NotNow
        })
    }

    /// A video's streams for a phone. Call it with the place for YouTube, unless the answer is known.
    async fn look_up(&self, song_id: &str, video: &str) -> Result<(YouTubeResolver, Arc<YouTubeInfo>), Silence> {
        let youtube = self.host.youtube().ok_or(Silence::Never)?;
        if !youtube.has_answer(video) {
            let why_not = if youtube.is_paused() {
                Some("YouTube pauses lookups")
            } else if self.host.controls().can_cancel_load {
                Some("a song is being loaded for the stage")
            } else if !lock(&self.allowance).try_take(Utc::now()) {
                Some("the phones' lookups are used up for the moment")
            } else {
                None
            };
            if let Some(why) = why_not {
                log::info!("Phone sound of {song_id}: not now, {why}");
                return Err(Silence::NotNow);
            }
        }

        let cancel = CancelOnDrop(Cancel::default());
        let (asked, video, stop) = (youtube.clone(), video.to_owned(), cancel.0.clone());
        let found = tokio::task::spawn_blocking(move || asked.resolve(&video, &stop)).await;
        match found {
            Ok(Ok(info)) => Ok((youtube, info)),
            // The video is gone or blocked: nothing from it. The connection or YouTube itself: maybe later.
            Ok(Err(MediaError::Failed(why))) if PlaybackError::explain(&why).song_problem => Err(Silence::Never),
            Ok(Err(_)) | Err(_) => Err(Silence::NotNow),
        }
    }

    // --- Whole songs ---

    /// The song's files in the previews' order (the full mix, the stems mixed, the video's sound), else its YouTube video
    /// under the same rules as a preview. Nothing is encoded yet. Called for every range a phone asks for, so what it finds
    /// out is kept.
    ///
    /// `folder`: that of the song's source. Only files really inside it are used.
    pub async fn whole_song(&self, song: &Song, folder: Option<&Path>) -> PhoneAudio {
        let Some(ffmpeg) = self.ffmpeg.as_deref() else { return PhoneAudio::None };
        let media = match self.media_of(song, folder).await {
            Ok(Some(media)) => media,
            Ok(None) => return PhoneAudio::None,
            Err(silence) => return silence.into(),
        };
        let mut video = None;
        for source in sources_of(&media.song) {
            match source.media {
                PreviewMedia::Files(paths) => {
                    if let Some(track) = self.track_of_files(ffmpeg, &paths).await {
                        return PhoneAudio::Track(track);
                    }
                }
                PreviewMedia::YouTube(id) => video = video.or(Some(id)),
            }
        }
        match video {
            Some(video) => self.track_of_video(&song.id, &video, ffmpeg).await.map_or_else(PhoneAudio::from, PhoneAudio::Track),
            None => PhoneAudio::None,
        }
    }

    /// `None`: one of the files has no sound that can be read, so the next media is tried.
    async fn track_of_files(&self, ffmpeg: &Path, paths: &[String]) -> Option<PhoneTrack> {
        let stamps: Vec<String> = paths.iter().map(|path| stamp(Path::new(path))).collect();
        let inputs: Vec<ClipInput> = paths.iter().map(|path| ClipInput::File(path.into())).collect();
        let mut probes = Vec::new();
        for (input, stamp) in inputs.iter().zip(&stamps) {
            probes.push(self.probe(ffmpeg, stamp, input).await?);
        }
        let direct_type = match (paths, &probes[..]) {
            ([path], [probe]) => PhoneTrack::direct_type_of(Path::new(path), &probe.codec),
            _ => None,
        };
        Some(PhoneTrack {
            ffmpeg: ffmpeg.to_owned(),
            inputs,
            duration_sec: probes.iter().map(|probe| probe.duration_sec).fold(0.0, f64::max),
            tag: tag(&stamps),
            direct_type,
            on_no_sound: None,
        })
    }

    async fn track_of_video(&self, song_id: &str, video: &str, ffmpeg: &Path) -> Result<PhoneTrack, Silence> {
        // A jump in the song asks again: the address is known then, and no lookup for another phone is waited for.
        let is_known = self.host.youtube().is_some_and(|youtube| youtube.has_answer(video));
        let _place = match is_known {
            true => None,
            false => Some(self.youtube_place.acquire().await.map_err(|_| Silence::NotNow)?),
        };
        let (youtube, info) = self.look_up(song_id, video).await?;
        let picked = pick(&info, false, true, 720).ok_or(Silence::Never)?;
        let stream = picked.audio.or(picked.video).map(input).ok_or(Silence::Never)?;
        // YouTube may have refused the kept address: asked anew the next time.
        let forget = move || youtube.forget_answer(&info);
        let Some(probe) = self.probe(ffmpeg, &format!("youtube:{video}"), &stream).await else {
            log::info!("Phone sound of {song_id}: YouTube gave no sound for {video}");
            forget();
            return Err(Silence::NotNow);
        };
        Ok(PhoneTrack {
            ffmpeg: ffmpeg.to_owned(),
            inputs: vec![stream],
            duration_sec: probe.duration_sec,
            tag: tag(video),
            direct_type: None,
            on_no_sound: Some(Arc::new(forget)),
        })
    }

    async fn probe(&self, ffmpeg: &Path, key: &str, input: &ClipInput) -> Option<AudioProbe> {
        let known = lock(&self.probes).get(key).cloned();
        if known.is_some() {
            return known;
        }
        let probe = AudioProbe::of(ffmpeg, input).await?;
        lock(&self.probes).insert(key.to_owned(), probe.clone());
        Some(probe)
    }
}

/// A phone that waits for a clip.
struct Waiting<'a, H> {
    sounds: &'a PhoneSounds<H>,
    name: String,
    given_up: CancellationToken,
}

impl<H> Drop for Waiting<'_, H> {
    /// When the last one gives up, a clip still in line gives up its place, and the next phone starts afresh.
    fn drop(&mut self) {
        let mut jobs = lock(&self.sounds.jobs);
        if let Some(job) = jobs.get_mut(&self.name).filter(|job| job.given_up == self.given_up) {
            job.waiting -= 1;
            if job.waiting == 0 {
                job.given_up.cancel();
                jobs.remove(&self.name);
            }
        }
    }
}

struct CancelOnDrop(Cancel);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

fn input(stream: &YouTubeFormat) -> ClipInput {
    ClipInput::Stream { url: stream.url.clone(), headers: stream.headers.clone() }
}

/// The stream for a preview: the smallest that still sounds good, as it is made into a small clip anyway.
fn clip_audio(info: &YouTubeInfo) -> Option<&YouTubeFormat> {
    /// Below this, YouTube's sound (AAC at 48 kbit/s) is duller than the clip.
    const ENOUGH_KBPS: f64 = 56.0;
    let sound_alone = || info.formats.iter().filter(|f| f.has_audio() && !f.has_video());
    let by_bitrate = |a: &&YouTubeFormat, b: &&YouTubeFormat| a.bitrate.total_cmp(&b.bitrate);
    let by_size = |a: &&YouTubeFormat, b: &&YouTubeFormat| a.height.cmp(&b.height).then(a.bitrate.total_cmp(&b.bitrate));
    let good = sound_alone().filter(|f| f.bitrate >= ENOUGH_KBPS).min_by(by_bitrate);
    let best = || sound_alone().max_by(by_bitrate);
    good.or_else(best).or_else(|| info.formats.iter().filter(|f| f.has_audio()).min_by(by_size))
}

/// Another one when the file has changed.
fn stamp(file: &Path) -> String {
    let about = file.metadata().ok();
    let changed = about.as_ref().and_then(|about| about.modified().ok());
    let changed = changed.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).unwrap_or_default().as_nanos();
    format!("{}|{}|{changed}", file.display(), about.map_or(0, |about| about.len()))
}

/// An ETag.
fn tag(identity: impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    identity.hash(&mut hasher);
    format!("\"{:016x}\"", hasher.finish())
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    fn stream(id: &str, video: Option<&str>, audio: Option<&str>, bitrate: f64) -> YouTubeFormat {
        YouTubeFormat {
            id: id.to_owned(),
            url: format!("https://example.org/{id}"),
            height: video.map(|_| 360),
            video_codec: video.map(str::to_owned),
            audio_codec: audio.map(str::to_owned),
            bitrate,
            headers: Vec::new(),
        }
    }

    fn sounds(streams: &[(&str, f64)]) -> Vec<YouTubeFormat> {
        streams.iter().map(|(id, bitrate)| stream(id, None, Some("opus"), *bitrate)).collect()
    }

    fn chosen(formats: Vec<YouTubeFormat>) -> Option<String> {
        let info = YouTubeInfo { video_id: "v".to_owned(), formats, expires: SystemTime::now() };
        clip_audio(&info).map(|stream| stream.id.clone())
    }

    #[test]
    fn pick_clip_audio_the_smallest_audio_stream_that_sounds_good() {
        let streams = [("139", 48.8), ("249", 46.2), ("250", 61.1), ("140", 129.5), ("251", 128.9)];
        assert_eq!(Some("250".to_owned()), chosen(sounds(&streams)));
    }

    #[test]
    fn pick_clip_audio_only_small_streams_the_best_of_them() {
        assert_eq!(Some("139".to_owned()), chosen(sounds(&[("139", 48.8), ("249", 46.2)])));
    }

    #[test]
    fn pick_clip_audio_no_audio_only_stream_the_smallest_with_sound() {
        let with_sound = stream("18", Some("avc1"), Some("mp4a"), 500.0);
        let larger = YouTubeFormat { height: Some(720), ..stream("22", Some("avc1"), Some("mp4a"), 400.0) };
        let silent = stream("134", Some("avc1"), None, 100.0);
        assert_eq!(Some("18".to_owned()), chosen(vec![larger, silent, with_sound]));
        assert_eq!(None, chosen(Vec::new()));
    }
}
