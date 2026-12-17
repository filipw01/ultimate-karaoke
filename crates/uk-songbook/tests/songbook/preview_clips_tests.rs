use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use tempfile::TempDir;
use tokio_util::sync::CancellationToken;
use uk_core::songbook::preview_clip_cache::CAP_BYTES;
use uk_songbook::{ClipChoice, ClipInput, PreviewClips, clip_arguments};

use crate::sounds::{ffmpeg, tone};

fn arguments(inputs: &[ClipInput], start_sec: f64) -> Vec<String> {
    let arguments = clip_arguments(inputs, start_sec, 30.0, Path::new("/cache/x.part"));
    arguments.into_iter().map(|argument| argument.into_string().unwrap()).collect()
}

fn file(path: &str) -> ClipInput {
    ClipInput::File(path.into())
}

fn after<'a>(arguments: &'a [String], option: &str) -> Vec<&'a str> {
    arguments.windows(2).filter(|pair| pair[0] == option).map(|pair| pair[1].as_str()).collect()
}

#[test]
fn arguments_one_file_thirty_seconds_from_the_start_faded_mp3() {
    let arguments = arguments(&[file("/songs/AC:DC - Thunder.mp3")], 42.5);

    assert_eq!(["42.5"], after(&arguments, "-ss")[..]);
    assert_eq!(["file:/songs/AC:DC - Thunder.mp3"], after(&arguments, "-i")[..]);
    assert_eq!(["afade=t=in:d=0.5,afade=t=out:st=28:d=2"], after(&arguments, "-af")[..]);
    for (option, value) in [("-t", "30"), ("-c:a", "libmp3lame"), ("-b:a", "96k"), ("-f", "mp3")] {
        assert_eq!([value], after(&arguments, option)[..]);
    }
    assert_eq!("/cache/x.part", arguments.last().unwrap());
    assert!(!arguments.contains(&"-headers".to_owned()));
}

#[test]
fn arguments_two_stems_added_up_at_full_level() {
    let arguments = arguments(&[file("/s/vocals.mp3"), file("/s/instrumental.mp3")], 10.0);

    assert_eq!(["file:/s/vocals.mp3", "file:/s/instrumental.mp3"], after(&arguments, "-i")[..]);
    assert_eq!(["10", "10"], after(&arguments, "-ss")[..]);
    let filter = after(&arguments, "-filter_complex")[0];
    assert!(filter.starts_with("[0:a:0][1:a:0]amix=inputs=2:duration=longest:normalize=0,afade"), "{filter}");
    assert_eq!(["[clip]"], after(&arguments, "-map")[..]);
}

#[test]
fn arguments_stream_with_its_headers_no_file_prefix() {
    let headers = [("User-Agent", "UA/1.0"), ("Accept-Language", "en-us,en;q=0.5")];
    let headers = headers.map(|(name, value)| (name.to_owned(), value.to_owned())).to_vec();
    let url = "https://rr1.googlevideo.com/videoplayback?itag=250".to_owned();
    let arguments = arguments(&[ClipInput::Stream { url: url.clone(), headers }], 61.0);

    assert_eq!([url], after(&arguments, "-i")[..]);
    assert_eq!(["UA/1.0"], after(&arguments, "-user_agent")[..]);
    assert_eq!(["Accept-Language: en-us,en;q=0.5\r\n"], after(&arguments, "-headers")[..]);
    assert_eq!(["15000000"], after(&arguments, "-rw_timeout")[..]);
}

// --- With the real ffmpeg ---

struct Clips {
    clips: PreviewClips,
    folder: TempDir,
}

impl Clips {
    /// `None` without ffmpeg.
    fn new(cap_bytes: u64) -> Option<Self> {
        let folder = TempDir::new().unwrap();
        Some(Self { clips: PreviewClips::open(Some(ffmpeg()?), folder.path().join("previews"), cap_bytes), folder })
    }

    fn tone(&self, name: &str, frequency_hz: f64, length_sec: u32) -> PathBuf {
        let path = self.folder.path().join(name);
        tone(&path, frequency_hz, length_sec);
        path
    }

    async fn make(&self, name: &str, choices: &[ClipChoice]) -> Option<PathBuf> {
        self.clips.make(name, choices, &CancellationToken::new()).await
    }

    fn unfinished(&self) -> usize {
        let files = std::fs::read_dir(self.folder.path().join("previews")).unwrap();
        files.filter(|file| file.as_ref().unwrap().path().extension().is_some_and(|kind| kind == "part")).count()
    }
}

fn choice(start_sec: f64, files: &[&Path]) -> ClipChoice {
    ClipChoice { inputs: files.iter().map(|file| ClipInput::File(file.to_path_buf())).collect(), start_sec }
}

#[tokio::test]
async fn make_real_ffmpeg_thirty_second_mp3_kept_for_the_next_phone() {
    let Some(clips) = Clips::new(CAP_BYTES) else { return };
    let song = clips.tone("song: one.wav", 440.0, 40);

    let clip = clips.make("a.mp3", &[choice(5.0, &[&song])]).await.unwrap();

    // 30 s at 96 kbit/s are about 360 KB, starting with an ID3 tag or an MP3 frame.
    let bytes = std::fs::read(&clip).unwrap();
    assert!((330_000..400_000).contains(&bytes.len()), "{}", bytes.len());
    assert!(bytes.starts_with(b"ID3") || (bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0));
    assert_eq!(Some(clip), clips.clips.cached("a.mp3"));
    assert_eq!(0, clips.unfinished());
}

#[tokio::test]
async fn make_real_ffmpeg_stems_mixed_and_a_start_past_the_end_is_no_clip() {
    let Some(clips) = Clips::new(CAP_BYTES) else { return };
    let (vocals, instrumental) = (clips.tone("v.wav", 440.0, 35), clips.tone("i.wav", 220.0, 35));
    let short = clips.tone("short.wav", 440.0, 10);

    assert!(clips.make("mix.mp3", &[choice(2.0, &[&vocals, &instrumental])]).await.is_some());
    assert_eq!(None, clips.make("past.mp3", &[choice(60.0, &[&short])]).await);
    assert_eq!(None, clips.clips.cached("past.mp3"));
}

#[tokio::test]
async fn make_real_ffmpeg_over_the_cap_the_clip_used_longest_ago_goes() {
    let Some(clips) = Clips::new(500_000) else { return };
    let song = clips.tone("t.wav", 440.0, 35);

    let first = clips.make("first.mp3", &[choice(0.0, &[&song])]).await.unwrap();
    let an_hour_ago = SystemTime::now() - Duration::from_secs(3600);
    std::fs::File::options().append(true).open(&first).unwrap().set_modified(an_hour_ago).unwrap();
    let second = clips.make("second.mp3", &[choice(1.0, &[&song])]).await.unwrap();

    assert!(!first.exists());
    assert!(second.exists());
}

#[tokio::test]
async fn make_real_ffmpeg_damaged_main_file_the_stems_mixed_instead() {
    let Some(clips) = Clips::new(CAP_BYTES) else { return };
    // Bytes no audio format starts with (never 0xFF, so no MP3 frame either): ffmpeg cannot read them.
    let damaged = clips.folder.path().join("full.mp3");
    let bytes: Vec<u8> = (0..200_000_u64).map(|i| (i * 7919 % 251) as u8).collect();
    std::fs::write(&damaged, bytes).unwrap();
    let (vocals, instrumental) = (clips.tone("vocals.wav", 440.0, 40), clips.tone("instrumental.wav", 220.0, 40));

    assert_eq!(None, clips.make("alone.mp3", &[choice(5.0, &[&damaged])]).await);
    let clip = clips.make("song.mp3", &[choice(5.0, &[&damaged]), choice(5.0, &[&vocals, &instrumental])]).await;

    assert!(clip.is_some());
    assert_eq!(clip, clips.clips.cached("song.mp3"));
    assert_eq!(0, clips.unfinished());
}

#[tokio::test]
async fn make_real_ffmpeg_file_ending_before_the_chorus_from_its_beginning() {
    let Some(clips) = Clips::new(CAP_BYTES) else { return };
    // As "Stick Wit U": the files hold 35 s, the chorus is later; the beginning still makes a preview.
    let short = clips.tone("short.wav", 440.0, 10);

    assert_eq!(None, clips.make("chorus.mp3", &[choice(34.0, &[&short])]).await);
    assert!(clips.make("song.mp3", &[choice(34.0, &[&short]), choice(0.0, &[&short])]).await.is_some());
}

/// Not from C#.
#[tokio::test]
async fn what_an_earlier_run_did_not_finish_goes_and_without_ffmpeg_there_is_no_clip() {
    let folder = TempDir::new().unwrap();
    std::fs::write(folder.path().join("a.mp3.1-0.part"), "half a clip").unwrap();
    std::fs::write(folder.path().join("b.mp3"), "too short for a clip").unwrap();

    let clips = PreviewClips::open(None, folder.path().to_owned(), CAP_BYTES);

    assert!(!folder.path().join("a.mp3.1-0.part").exists());
    assert_eq!(None, clips.cached("b.mp3"));
    assert!(!clips.is_available());
    let choices = [choice(0.0, &[Path::new("/s/a.mp3")])];
    assert_eq!(None, clips.make("c.mp3", &choices, &CancellationToken::new()).await);
}
