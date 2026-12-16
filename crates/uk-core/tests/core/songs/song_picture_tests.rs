use uk_core::songs::{Song, SongPicture};

fn file(path: &str) -> SongPicture {
    SongPicture::File(path.into())
}

fn thumbnail(id: &str) -> SongPicture {
    SongPicture::YouTubeThumbnail(id.into())
}

fn song(cover: Option<&str>, background: Option<&str>, youtube: Option<&str>) -> Song {
    let owned = |value: Option<&str>| value.map(str::to_owned);
    Song { cover_path: owned(cover), background_path: owned(background), youtube_id: owned(youtube), ..Song::default() }
}

#[test]
fn youtube_video_cover_first_then_thumbnail_then_background() {
    assert_eq!(
        vec![file("c.jpg"), thumbnail("dQw4w9WgXcQ"), file("b.jpg")],
        SongPicture::candidates(&song(Some("c.jpg"), Some("b.jpg"), Some("dQw4w9WgXcQ")))
    );
}

#[test]
fn usdb_song_no_local_files_thumbnail() {
    assert_eq!(vec![thumbnail("abcdefghijk")], SongPicture::candidates(&song(None, None, Some("abcdefghijk"))));
}

#[test]
fn backdrop_background_first_then_cover_no_thumbnail() {
    assert_eq!(
        vec![file("b.jpg"), file("c.jpg")],
        SongPicture::backdrop_candidates(&song(Some("c.jpg"), Some("b.jpg"), Some("abcdefghijk")))
    );
}

#[test]
fn local_video_cover_then_background_no_thumbnail() {
    // The local video wins over a YouTube link, so its own first frame (not a thumbnail) is the fallback picture.
    let song = Song { video_path: Some("v.mp4".into()), ..song(Some("c.jpg"), Some("b.jpg"), Some("abcdefghijk")) };
    assert_eq!(vec![file("c.jpg"), file("b.jpg")], SongPicture::candidates(&song));
}

#[test]
fn audio_only_cover_then_background() {
    let song = Song { audio_path: Some("a.mp3".into()), ..song(None, Some("b.jpg"), None) };
    assert_eq!(vec![file("b.jpg")], SongPicture::candidates(&song));
}

#[test]
fn nothing_is_empty() {
    assert!(SongPicture::candidates(&Song { audio_path: Some("a.mp3".into()), ..Song::default() }).is_empty());
}
