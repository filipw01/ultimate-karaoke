//! Covers for phones: what ffmpeg makes of good, broken and huge pictures, and how phones are told to keep them.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::json;
use tempfile::TempDir;
use uk_http::reqwest::{StatusCode, header};
use uk_songbook::{COVERS_CAP_BYTES, Cover, CoverFile, CoverWidth, Covers};

use crate::party::Party;
use crate::sounds::ffmpeg;

struct Shelf {
    ffmpeg: PathBuf,
    folder: TempDir,
}

impl Shelf {
    /// `None`: no ffmpeg on this computer.
    fn new() -> Option<Self> {
        Some(Self { ffmpeg: ffmpeg()?, folder: TempDir::new().unwrap() })
    }

    fn covers(&self, cap_bytes: u64) -> Arc<Covers> {
        Arc::new(Covers::open(Some(self.ffmpeg.clone()), self.made(), cap_bytes))
    }

    fn made(&self) -> PathBuf {
        self.folder.path().join("covers")
    }

    fn files(&self) -> usize {
        std::fs::read_dir(self.made()).unwrap().count()
    }

    /// One plain colour.
    fn picture(&self, name: &str, size: &str, color: &str) -> PathBuf {
        let file = self.folder.path().join(name);
        let source = format!("color=c={color}:s={size}");
        let mut ffmpeg = Command::new(&self.ffmpeg);
        ffmpeg.args(["-loglevel", "error", "-f", "lavfi", "-i", &source, "-frames:v", "1"]).arg(&file);
        assert!(ffmpeg.status().unwrap().success());
        file
    }

    fn size(&self, picture: &Path) -> String {
        let shown = Command::new(&self.ffmpeg).arg("-i").arg(picture).output().unwrap();
        let said = String::from_utf8_lossy(&shown.stderr).into_owned();
        let size = regex::Regex::new(r"Video: mjpeg.*? (\d+x\d+)").unwrap();
        size.captures(&said).unwrap_or_else(|| panic!("{said}"))[1].to_owned()
    }
}

async fn made(covers: &Arc<Covers>, picture: &Path, width: CoverWidth) -> PathBuf {
    let file = CoverFile::of(picture).unwrap();
    let tag = file.tag().to_owned();
    match covers.picture(file, width).await {
        Cover::Ready { tag: of, cover } if of == tag => cover,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_cover_comes_in_two_sizes_and_is_never_enlarged() {
    let Some(shelf) = Shelf::new() else { return };
    let covers = shelf.covers(COVERS_CAP_BYTES);
    for (name, size, row, large) in [
        ("big: 1.png", "1000x1000", "160x160", "640x640"),
        ("wide.jpg", "1280x720", "160x90", "640x360"),
        ("small.png", "100x80", "100x80", "100x80"),
        ("between.jpg", "300x300", "160x160", "300x300"),
    ] {
        let picture = shelf.picture(name, size, "red");
        assert_eq!(row, shelf.size(&made(&covers, &picture, CoverWidth::Row).await), "{name}");
        assert_eq!(large, shelf.size(&made(&covers, &picture, CoverWidth::Large).await), "{name}");
    }
    assert_eq!(4 * 3, shelf.files(), "two sizes and a colour of each, and nothing left behind");
}

#[tokio::test]
async fn the_color_is_the_covers_and_dark_enough() {
    let Some(shelf) = Shelf::new() else { return };
    let covers = shelf.covers(COVERS_CAP_BYTES);
    let picture = shelf.picture("yellow.png", "500x500", "yellow");
    let Cover::Ready { cover: color, .. } = covers.color(CoverFile::of(&picture).unwrap()).await else { panic!("no colour") };
    let part = |at: usize| u8::from_str_radix(&color[at..at + 2], 16).unwrap();
    assert!((90..140).contains(&part(1)) && (90..140).contains(&part(3)) && part(5) < 20, "{color}");
}

#[tokio::test]
async fn a_missing_a_broken_and_a_huge_cover_are_none_and_not_tried_again() {
    let Some(shelf) = Shelf::new() else { return };
    let covers = shelf.covers(COVERS_CAP_BYTES);
    let at = |name: &str| shelf.folder.path().join(name);
    assert_eq!(None, CoverFile::of(&at("missing.jpg")));
    assert_eq!(None, CoverFile::of(shelf.folder.path()), "a folder");
    std::fs::write(at("empty.jpg"), "").unwrap();
    assert_eq!(None, CoverFile::of(&at("empty.jpg")));
    std::fs::File::create(at("bytes.jpg")).unwrap().set_len(41 * 1024 * 1024).unwrap();
    assert_eq!(None, CoverFile::of(&at("bytes.jpg")), "too many bytes");

    std::fs::write(at("text.jpg"), "<html>404</html>").unwrap();
    // 100 megapixels of one colour are a small file
    let pixels = shelf.picture("pixels.png", "10000x10000", "red");
    for picture in [at("text.jpg"), pixels] {
        let file = CoverFile::of(&picture).unwrap();
        assert_eq!(Cover::None, covers.picture(file.clone(), CoverWidth::Row).await, "{picture:?}");
        assert_eq!(Cover::None, covers.color(file).await);
    }
    assert_eq!(0, shelf.files());

    // Repaired: another file, so another tag
    let before = CoverFile::of(&at("text.jpg")).unwrap();
    std::fs::rename(shelf.picture("good.jpg", "200x200", "blue"), at("text.jpg")).unwrap();
    assert_ne!(before.tag(), CoverFile::of(&at("text.jpg")).unwrap().tag());
    made(&covers, &at("text.jpg"), CoverWidth::Row).await;
}

#[tokio::test]
async fn covers_are_made_once_and_the_oldest_go_when_there_are_too_many() {
    let Some(shelf) = Shelf::new() else { return };
    let picture = shelf.picture("one.png", "700x700", "green");
    let first = made(&shelf.covers(COVERS_CAP_BYTES), &picture, CoverWidth::Row).await;
    let long_ago = SystemTime::now() - Duration::from_secs(3600);
    let set = |file: &Path, at| std::fs::File::options().append(true).open(file).unwrap().set_modified(at).unwrap();
    set(&first, long_ago);

    // After a restart, without a program that could make it
    let kept = Arc::new(Covers::open(None, shelf.made(), COVERS_CAP_BYTES));
    assert_eq!(first, made(&kept, &picture, CoverWidth::Row).await);
    assert!(first.metadata().unwrap().modified().unwrap() > long_ago + Duration::from_secs(60), "used again");

    for file in std::fs::read_dir(shelf.made()).unwrap() {
        set(&file.unwrap().path(), long_ago);
    }
    let other = shelf.picture("two.png", "700x700", "blue");
    let second = made(&shelf.covers(1), &other, CoverWidth::Row).await;
    assert!(!first.exists());
    assert!(shelf.files() <= 1, "{second:?}");
}

#[tokio::test]
async fn what_a_phone_scrolled_past_is_not_made() {
    let Some(shelf) = Shelf::new() else { return };
    let covers = shelf.covers(COVERS_CAP_BYTES);
    let pictures: Vec<_> = (0..12).map(|i| shelf.picture(&format!("{i}.png"), "900x900", "red")).collect();
    // All at once, given up at once: only the one that had its turn is made to the end
    let asked = futures(&covers, &pictures);
    let _ = tokio::time::timeout(Duration::from_millis(5), asked).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(shelf.files() <= 2 * 3, "{} files", shelf.files());
    made(&covers, &pictures[11], CoverWidth::Row).await;
}

async fn futures(covers: &Arc<Covers>, pictures: &[PathBuf]) {
    let mut all = tokio::task::JoinSet::new();
    for picture in pictures {
        let (covers, file) = (covers.clone(), CoverFile::of(picture).unwrap());
        all.spawn(async move { drop(covers.picture(file, CoverWidth::Row).await) });
    }
    while all.join_next().await.is_some() {}
}

#[tokio::test]
async fn a_phone_keeps_a_cover_for_good_under_its_own_tag() {
    let party = Party::with(|document| document.pin_enabled = true).start().await;
    let get = async |path: &str| {
        let answer = party.get(path).await;
        let of = |name: header::HeaderName| answer.headers().get(name).map(|value| value.to_str().unwrap().to_owned());
        (answer.status(), of(header::CONTENT_TYPE), of(header::CACHE_CONTROL))
    };
    let good = "private, max-age=31536000, immutable";
    let said = |kind: &str, kept: &str| (StatusCode::OK, Some(kind.to_owned()), Some(kept.to_owned()));
    for width in ["160", "640"] {
        let path = format!("/api/cover?id=queen&v=9f2c01ab&w={width}&pin=1234");
        assert_eq!(said("image/jpeg", good), get(&path).await);
    }
    assert_eq!(said("image/jpeg", "no-store"), get("/api/cover?id=queen&v=old&w=160&pin=1234").await);
    assert_eq!(said("image/jpeg", "no-store"), get("/api/cover?id=queen&w=160&pin=1234").await);
    assert_eq!(said("application/json", good), get("/api/cover-color?id=queen&v=9f2c01ab&pin=1234").await);
    assert_eq!(json!({ "color": "#7a2b3c" }), party.json("/api/cover-color?id=queen&pin=1234").await);

    for (status, path) in [
        (StatusCode::UNAUTHORIZED, "/api/cover?id=queen&w=160"),
        (StatusCode::UNAUTHORIZED, "/api/cover-color?id=queen"),
        (StatusCode::NOT_FOUND, "/api/cover?id=toto&w=160&pin=1234"),
        (StatusCode::NOT_FOUND, "/api/cover?id=abba&v=00000bad&w=160&pin=1234"),
        (StatusCode::NOT_FOUND, "/api/cover-color?id=nobody&pin=1234"),
        (StatusCode::BAD_REQUEST, "/api/cover?id=queen&w=5000&pin=1234"),
        (StatusCode::BAD_REQUEST, "/api/cover?w=160&pin=1234"),
    ] {
        assert_eq!(status, party.status_of(path).await, "{path}");
    }
}
