//! How a song library opens its pictures: every song under a folder is loaded in a game channel as the app loads it (the
//! vocals and the instrumental when both are there), one after the other. For each: how long the load took, and when its
//! first frame was out or it was certain to have none. Nothing is played, and YouTube is never asked. Run it on a sound
//! server of its own:
//!
//!     tools/own-sound.sh cargo run --release -p uk-media --example first_frames -- <folder> [--limit N]
//!
//! One line per song (tab-separated), then the sums.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use uk_core::songs::ultrastar_parser::parse_song;
use uk_media::mpv::MpvPlayerFactory;
use uk_media::youtube::YouTubeResolver;
use uk_media::{Cancel, ChannelKind, MAX_HEIGHT, MediaChannel, MediaError, PictureState, SongMedia, resolve};

/// After the load, how long a picture may still take before it counts as never shown.
const PICTURE_LIMIT: Duration = Duration::from_secs(10);

/// Case, load ms, picture, first frame ms, the frame came before the load returned.
type Row = (u8, f64, String, Option<f64>, bool);

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = PathBuf::from(args.next().expect("first_frames <folder> [--limit N]"));
    let limit: usize = match (args.next().as_deref(), args.next()) {
        (Some("--limit"), Some(n)) => n.parse().expect("a number"),
        _ => usize::MAX,
    };
    let mut charts = vec![];
    find_charts(&folder, &mut charts);
    charts.sort();
    charts.truncate(limit);

    let refused = Arc::new(|_: &[String]| Err(MediaError::Failed("this measurement does not ask YouTube".into())));
    let youtube = YouTubeResolver::with(refused, SystemTime::now);
    let factory = Arc::new(MpvPlayerFactory::new(&[], youtube).expect("libmpv"));
    let channel = MediaChannel::new(ChannelKind::Game, factory, |_| {});
    let (told, heard) = mpsc::channel::<(PictureState, Instant)>();
    let told = Mutex::new(told);
    channel.on_picture(move |state| {
        let _ = told.lock().unwrap().send((state, Instant::now()));
    });

    println!("case\tload ms\tpicture\tfirst frame ms\tframe before ready\tsong");
    let mut rows: Vec<Row> = vec![];
    for chart in &charts {
        let Some(media) = media_of(chart) else {
            eprintln!("not a song: {}", chart.display());
            continue;
        };
        let plan = match resolve(&media, MAX_HEIGHT as u32) {
            Ok(plan) => plan,
            Err(error) => {
                eprintln!("nothing to play ({error}): {}", chart.display());
                continue;
            }
        };
        while heard.try_recv().is_ok() {}
        let began = Instant::now();
        let loaded = channel.load(plan.clone(), &Cancel::default());
        let load_ms = began.elapsed().as_secs_f64() * 1000.0;
        let (picture, at) = match heard.recv_timeout(PICTURE_LIMIT) {
            Ok((state, at)) => (state, Some(at.duration_since(began).as_secs_f64() * 1000.0)),
            Err(_) => (PictureState::Waiting, None),
        };
        if let Err(error) = &loaded {
            eprintln!("song failed ({error}): {}", chart.display());
        }
        let picture = if loaded.is_err() { "song failed".to_owned() } else { format!("{picture:?}") };
        let first_ms = at.filter(|_| picture == "Shown");
        let before = first_ms.is_some_and(|ms| ms <= load_ms);
        let name = chart.file_stem().unwrap_or_default().to_string_lossy();
        println!(
            "{}\t{load_ms:.0}\t{picture}\t{}\t{before}\t{name}",
            plan.case,
            first_ms.map_or("-".into(), |ms| format!("{ms:.0}"))
        );
        rows.push((plan.case, load_ms, picture, first_ms, before));
    }
    channel.unload();

    let count = |f: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| f(r)).count();
    println!("\nsongs {}", rows.len());
    for case in [1, 2, 3, 4, 5, 6] {
        let n = count(&|r| r.0 == case);
        if n > 0 {
            println!("case {case}: {n}");
        }
    }
    for picture in ["Shown", "None", "Waiting", "song failed"] {
        println!("{picture}: {}", count(&|r| r.2 == picture));
    }
    println!("shown, and before the load returned: {}", count(&|r| r.4));
    let mut firsts: Vec<f64> = rows.iter().filter_map(|r| r.3).collect();
    let mut loads: Vec<f64> = rows.iter().map(|r| r.1).collect();
    println!("first frame after the load began, ms: {}", spread(&mut firsts));
    println!("load, ms: {}", spread(&mut loads));
}

fn spread(values: &mut [f64]) -> String {
    if values.is_empty() {
        return "none".into();
    }
    values.sort_by(f64::total_cmp);
    let at = |q: f64| values[((values.len() - 1) as f64 * q).round() as usize];
    format!("median {:.0}, 90 % {:.0}, 99 % {:.0}, highest {:.0}", at(0.5), at(0.9), at(0.99), at(1.0))
}

fn find_charts(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            find_charts(&path, found);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
            found.push(path);
        }
    }
}

/// As the app plays it: both stems when there are both, the vocals or the song's file otherwise. A file named in another
/// case is found, as the library finds it.
fn media_of(chart: &Path) -> Option<SongMedia> {
    let bytes = std::fs::read(chart).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let song = parse_song(&chart.to_string_lossy(), "local", text.trim_start_matches('\u{feff}'))?;
    let path = |p: &Option<String>| p.as_deref().filter(|p| !p.is_empty()).map(|p| in_any_case(Path::new(p)));
    let (vocals, instrumental) = (path(&song.vocals_path), path(&song.instrumental_path));
    let media = SongMedia::of(&song);
    let video_path = media.video_path.as_deref().map(in_any_case);
    let audio_path = vocals.clone().or(media.audio_path.as_deref().map(in_any_case)).or(instrumental.clone());
    let instrumental_path = instrumental.filter(|_| vocals.is_some());
    Some(SongMedia { audio_path, instrumental_path, video_path, ..media })
}

fn in_any_case(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return path.to_path_buf() };
    let wanted = name.to_string_lossy().to_lowercase();
    let found = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().to_lowercase() == wanted);
    found.map_or_else(|| path.to_path_buf(), |e| e.path())
}
