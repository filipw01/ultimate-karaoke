//! The songs' covers for phones: two small sizes and the main colour, made with ffmpeg and kept in a folder.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::Semaphore;
use uk_core::songbook::preview_clip_cache::{CachedClip, stable_hash, to_delete};

use crate::process::{hidden, start_idle};

/// The covers' folder: about 600 songs take 20 MB.
pub const COVERS_CAP_BYTES: u64 = 200 * 1024 * 1024;
/// How covers are made. Part of every name and tag: a change makes the old ones unused.
const RECIPE: &str = "cover-160-640-1";
/// Larger ones are no covers.
const MOST_BYTES: u64 = 40 * 1024 * 1024;
const MOST_PIXELS: &str = "50000000";
/// One takes well under a tenth of a second.
const TIME_LIMIT: Duration = Duration::from_secs(20);
/// The colour is looked for in a square of this many pixels.
const COLOR_SIDE: usize = 32;
/// Used again: written down at most this often.
const TOUCH_EVERY: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverWidth {
    /// 160 pixels at most, for a row of a list.
    Row,
    /// 640 pixels at most, for the stage.
    Large,
}

impl CoverWidth {
    pub fn of(pixels: &str) -> Option<Self> {
        match pixels {
            "160" => Some(Self::Row),
            "640" => Some(Self::Large),
            _ => None,
        }
    }

    fn ending(self) -> &'static str {
        match self {
            Self::Row => "160.jpg",
            Self::Large => "640.jpg",
        }
    }
}

/// What a phone gets of a cover: the file, or the colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cover<T> {
    Ready {
        /// [`CoverFile::tag`] of the file it was made from.
        tag: String,
        cover: T,
    },
    /// The song has none, or a file that is no picture.
    None,
    /// Not right now.
    Later,
}

/// The picture a song names as its cover, as it is on the disk now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverFile {
    path: PathBuf,
    name: String,
    tag: String,
}

impl CoverFile {
    /// `None`: it is not there, or too large. Reads the disk.
    pub fn of(path: &Path) -> Option<Self> {
        let about = path.metadata().ok().filter(|about| about.is_file() && (1..=MOST_BYTES).contains(&about.len()))?;
        let changed = about.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
        let hash = stable_hash(&format!("{RECIPE}|{}|{}|{}", path.display(), about.len(), changed.as_nanos()));
        let tag = (hash ^ (hash >> 32) ^ (hash >> 64) ^ (hash >> 96)) as u32;
        Some(Self { path: path.to_owned(), name: format!("{hash:032x}"), tag: format!("{tag:08x}") })
    }

    /// Another one when the file is another one: it is in the address phones keep the cover under.
    pub fn tag(&self) -> &str {
        &self.tag
    }
}

/// Makes covers one at a time at idle priority, so a list being scrolled never takes the processor from a song.
#[derive(Debug)]
pub struct Covers {
    ffmpeg: Option<PathBuf>,
    folder: PathBuf,
    cap_bytes: u64,
    place: Arc<Semaphore>,
    /// Files ffmpeg could not read: not tried again until the app restarts or the file changes.
    broken: Mutex<HashSet<String>>,
}

impl Covers {
    /// - `ffmpeg`: `None`: no covers.
    /// - `folder`: made if it is missing. What an earlier run did not finish is deleted.
    pub fn open(ffmpeg: Option<PathBuf>, folder: PathBuf, cap_bytes: u64) -> Self {
        if let Err(e) = std::fs::create_dir_all(&folder) {
            log::warn!("The phones' covers cannot be kept: {e}");
        }
        for file in files_in(&folder).filter(|file| file.extension().is_some_and(|kind| kind == "part")) {
            delete(&file);
        }
        Self { ffmpeg, folder, cap_bytes, place: Arc::new(Semaphore::new(1)), broken: Mutex::default() }
    }

    pub fn is_available(&self) -> bool {
        self.ffmpeg.is_some()
    }

    pub async fn picture(self: &Arc<Self>, cover: CoverFile, width: CoverWidth) -> Cover<PathBuf> {
        let file = self.file(&cover, width.ending());
        self.made(cover, file).await
    }

    /// "#7a2b3c": white text can be read on it.
    pub async fn color(self: &Arc<Self>, cover: CoverFile) -> Cover<String> {
        let file = self.file(&cover, "color");
        match self.made(cover, file).await {
            Cover::Ready { tag, cover: file } => match std::fs::read_to_string(&file) {
                Ok(color) => Cover::Ready { tag, cover: color },
                Err(_) => Cover::Later,
            },
            Cover::None => Cover::None,
            Cover::Later => Cover::Later,
        }
    }

    fn file(&self, cover: &CoverFile, ending: &str) -> PathBuf {
        self.folder.join(format!("{}-{ending}", cover.name))
    }

    /// Dropped while it waits for its turn, nothing is made; one that is being made is finished and kept.
    async fn made(self: &Arc<Self>, cover: CoverFile, wanted: PathBuf) -> Cover<PathBuf> {
        let ready = |cover: &CoverFile| Cover::Ready { tag: cover.tag.clone(), cover: wanted.clone() };
        if is_kept(&wanted) {
            return ready(&cover);
        }
        if self.is_broken(&cover) {
            return Cover::None;
        }
        let Some(ffmpeg) = self.ffmpeg.clone() else { return Cover::Later };
        let Ok(place) = self.place.clone().acquire_owned().await else { return Cover::Later };
        // Made by somebody else while this waited
        if is_kept(&wanted) {
            return ready(&cover);
        }
        if self.is_broken(&cover) {
            return Cover::None;
        }

        let (covers, file) = (self.clone(), cover.clone());
        let making = tokio::spawn(async move {
            let _place = place;
            covers.make(&ffmpeg, &file).await
        });
        match making.await {
            Ok(Made::Yes) => ready(&cover),
            Ok(Made::Broken) => Cover::None,
            Ok(Made::NotNow) | Err(_) => Cover::Later,
        }
    }

    fn is_broken(&self, cover: &CoverFile) -> bool {
        self.broken.lock().unwrap_or_else(PoisonError::into_inner).contains(&cover.name)
    }

    /// Both sizes and the colour in one go: the file is read once.
    async fn make(&self, ffmpeg: &Path, cover: &CoverFile) -> Made {
        let parts = [CoverWidth::Row, CoverWidth::Large].map(|width| (self.file(cover, width.ending()), width));
        let part = |file: &Path| file.with_extension("part");
        let mut command = hidden(ffmpeg);
        command.args(arguments(&cover.path, &part(&parts[0].0), &part(&parts[1].0))).stderr(Stdio::piped());
        let running = async { start_idle(&mut command)?.wait_with_output().await };
        let ran = tokio::time::timeout(TIME_LIMIT, running).await;

        let give_up = || parts.iter().for_each(|(file, _)| delete(&part(file)));
        let name = cover.path.file_name().unwrap_or_default().to_string_lossy();
        let pixels = match ran {
            Ok(Ok(done)) if done.status.success() && done.stdout.len() == COLOR_SIDE * COLOR_SIDE * 3 => done.stdout,
            Ok(Ok(done)) => {
                give_up();
                let why = String::from_utf8_lossy(&done.stderr);
                log::info!("No cover for phones from {name}: {}", why.lines().last().unwrap_or("no picture"));
                self.broken.lock().unwrap_or_else(PoisonError::into_inner).insert(cover.name.clone());
                return Made::Broken;
            }
            Ok(Err(e)) => {
                give_up();
                log::warn!("Covers for phones: ffmpeg does not run: {e}");
                return Made::NotNow;
            }
            Err(_) => {
                give_up();
                log::warn!("No cover for phones from {name}: it took longer than {} s", TIME_LIMIT.as_secs());
                return Made::NotNow;
            }
        };

        let color = self.file(cover, "color");
        let kept = std::fs::write(part(&color), main_color(&pixels)).and_then(|()| std::fs::rename(part(&color), &color));
        let kept = parts.iter().fold(kept, |kept, (file, _)| kept.and_then(|()| std::fs::rename(part(file), file)));
        if let Err(e) = kept {
            give_up();
            log::warn!("A cover for phones could not be kept: {e}");
            return Made::NotNow;
        }
        self.tidy();
        Made::Yes
    }

    /// Deletes what was not used for longest until the folder is small enough.
    fn tidy(&self) {
        let kept: Vec<CachedClip> = files_in(&self.folder)
            .filter_map(|file| {
                let about = file.metadata().ok()?;
                let name = file.file_name()?.to_str()?.to_owned();
                Some(CachedClip { name, bytes: about.len(), last_used: about.modified().ok()?.into() })
            })
            .collect();
        for name in to_delete(&kept, self.cap_bytes) {
            delete(&self.folder.join(name));
        }
    }
}

enum Made {
    Yes,
    Broken,
    NotNow,
}

/// It then counts as used, so it is kept longer.
fn is_kept(file: &Path) -> bool {
    let Some(about) = file.metadata().ok().filter(|about| about.is_file() && about.len() > 0) else { return false };
    let age = about.modified().ok().and_then(|used| used.elapsed().ok()).unwrap_or_default();
    if age > TOUCH_EVERY {
        let _ = std::fs::File::options().append(true).open(file).and_then(|file| file.set_modified(SystemTime::now()));
    }
    true
}

/// Two JPEGs in the picture's own proportions, never enlarged, and a small square of plain pixels on the output.
fn arguments(cover: &Path, row: &Path, large: &Path) -> Vec<OsString> {
    // Otherwise a folder named "AC:DC" would be read as an address
    let file = |path: &Path| {
        let mut file = OsString::from("file:");
        file.push(path);
        file
    };
    let within = |width: u32| format!("scale=w='min({width},iw)':h='min({},ih)':force_original_aspect_ratio=decrease", width * 2);
    let graph = format!(
        "[0:v:0]split=3[a][b][c];[a]{}[row];[b]{}[large];[c]scale={COLOR_SIDE}:{COLOR_SIDE}:flags=area,format=rgb24[color]",
        within(160),
        within(640)
    );
    let words = |words: &[&str]| words.iter().map(OsString::from).collect::<Vec<_>>();
    let mut all = words(&["-hide_banner", "-nostdin", "-loglevel", "error", "-threads", "1", "-max_pixels", MOST_PIXELS, "-i"]);
    all.push(file(cover));
    all.extend(words(&["-filter_complex_threads", "1", "-filter_complex", &graph]));
    for (from, to) in [("[row]", row), ("[large]", large)] {
        all.extend(words(&["-map", from, "-frames:v", "1", "-c:v", "mjpeg", "-q:v", "4", "-pix_fmt", "yuvj420p"]));
        all.extend(words(&["-threads", "1", "-map_metadata", "-1", "-f", "mjpeg", "-y"]));
        all.push(file(to));
    }
    all.extend(words(&["-map", "[color]", "-frames:v", "1", "-f", "rawvideo", "pipe:1"]));
    all
}

/// The strongest hue of a picture of red, green and blue bytes, or its average where it has none, as dark as white text
/// needs it (a contrast of 4.5).
fn main_color(pixels: &[u8]) -> String {
    const HUES: usize = 12;
    /// Below it the picture counts as grey.
    const LEAST_STRENGTH: f64 = 0.03;
    /// 1.05 / (0.183 + 0.05) = 4.5
    const LIGHTEST: f64 = 0.18;

    // Sums of weight, red, green, blue, by hue; the last is of everything
    let mut sums = [[0.0f64; 4]; HUES + 1];
    let mut add = |at: usize, weight: f64, rgb: [f64; 3]| {
        sums[at][0] += weight;
        (0..3).for_each(|i| sums[at][i + 1] += weight * rgb[i]);
    };
    for pixel in pixels.as_chunks::<3>().0 {
        let rgb = pixel.map(|part| f64::from(part) / 255.0);
        let [r, g, b] = rgb;
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let strength = most - least;
        add(HUES, 1.0, rgb);
        if strength > 0.0 {
            let hue = if most == r {
                ((g - b) / strength).rem_euclid(6.0)
            } else if most == g {
                (b - r) / strength + 2.0
            } else {
                (r - g) / strength + 4.0
            };
            add((hue * HUES as f64 / 6.0) as usize % HUES, strength, rgb);
        }
    }
    let count = sums[HUES][0].max(1.0);
    let strongest = sums[..HUES].iter().max_by(|a, b| a[0].total_cmp(&b[0])).filter(|sum| sum[0] / count >= LEAST_STRENGTH);
    let [weight, r, g, b] = *strongest.unwrap_or(&sums[HUES]);

    let linear = |part: f64| if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) };
    let shown = |part: f64| if part <= 0.003_130_8 { part * 12.92 } else { 1.055 * part.powf(1.0 / 2.4) - 0.055 };
    let light = [r, g, b].map(|sum| linear(sum / weight.max(f64::MIN_POSITIVE)));
    let luminance = 0.2126 * light[0] + 0.7152 * light[1] + 0.0722 * light[2];
    let darker = if luminance > LIGHTEST { LIGHTEST / luminance } else { 1.0 };
    let [r, g, b] = light.map(|part| (shown(part * darker) * 255.0).round().clamp(0.0, 255.0) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn files_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
}

fn delete(file: &Path) {
    let _ = std::fs::remove_file(file);
}

#[cfg(test)]
mod tests {
    use super::main_color;

    fn contrast_with_white(color: &str) -> f64 {
        let part = |at: usize| {
            let part = f64::from(u8::from_str_radix(&color[at..at + 2], 16).unwrap()) / 255.0;
            if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
        };
        1.05 / (0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5) + 0.05)
    }

    #[test]
    fn white_text_can_be_read_on_the_color_of_every_cover() {
        for pixel in [[255, 255, 255], [255, 255, 0], [0, 255, 255], [255, 120, 0], [128, 128, 128], [0, 0, 0], [90, 20, 30]] {
            let color = main_color(&pixel.repeat(1024));
            assert!(contrast_with_white(&color) >= 4.5, "{pixel:?}: {color}");
        }
    }

    #[test]
    fn the_color_is_the_strongest_one_not_the_average() {
        // Mostly white with some red and a little blue
        let pixels = [[250u8, 250, 250].repeat(700), [200, 10, 20].repeat(250), [20, 20, 200].repeat(74)].concat();
        let color = main_color(&pixels);
        let part = |at: usize| u8::from_str_radix(&color[at..at + 2], 16).unwrap();
        assert!(part(1) > 150 && part(3) < 40 && part(5) < 50, "{color}");
        assert_eq!("#000000", main_color(&[]));
    }
}
