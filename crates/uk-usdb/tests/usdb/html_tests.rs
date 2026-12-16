//! C#: the tests of `UsdbHtml` in `UsdbTests.cs`.

use uk_usdb::html::{extract_song_txt, parse_song_list};

use crate::fake_site::{Row, page};

#[test]
fn parse_song_list_reads_every_column() {
    let row = Row { id: 42, mtime: 1_700_000_000, artist: "Queen", title: "Bohemian Rhapsody", year: "1975", ..Row::default() };
    let list = parse_song_list(&page([row.html()]));

    assert_eq!(1, list.len());
    let e = &list[0];
    assert_eq!(42, e.song_id);
    assert_eq!("Queen", e.artist);
    assert_eq!("Bohemian Rhapsody", e.title);
    assert_eq!(Some("Pop".into()), e.genre);
    assert_eq!(Some(1975), e.year);
    assert_eq!(Some("SingStar".into()), e.edition);
    assert!(e.golden_notes);
    assert_eq!(Some("English".into()), e.language);
    assert_eq!(Some("creator".into()), e.creator);
    assert_eq!(4.5, e.rating);
    assert_eq!(1234, e.views);
    assert_eq!(Some("https://usdb.animux.de/data/cover/42.jpg".into()), e.cover_url);
    assert_eq!(1_700_000_000, e.usdb_mtime);
}

#[test]
fn parse_song_list_tolerates_missing_year_and_short_rows() {
    let rows = [
        Row { mtime: 5, year: "", golden: "no", ..Row::default() }.html(),
        r#"<tr data-songid="2"><td>2</td></tr>"#.to_owned(),
        "<tr><td>no id</td></tr>".to_owned(),
    ];
    let list = parse_song_list(&page(rows));

    assert_eq!(1, list.len());
    assert_eq!(None, list[0].year);
    assert!(!list[0].golden_notes);
    assert_eq!(1, list[0].song_id);
}

#[test]
fn extract_song_txt_unwraps_textarea_and_decodes_entities() {
    let text = extract_song_txt(
        "<html><body><textarea name=\"txt\">#TITLE:Rock &amp; Roll\r\n#BPM:300\r\n: 0 4 60 Hey\r\nE\r\n</textarea></body></html>",
    );
    assert_eq!(Some("#TITLE:Rock & Roll\n#BPM:300\n: 0 4 60 Hey\nE".into()), text);
    assert_eq!(None, extract_song_txt("<html><body>Please login</body></html>"));
}

// --- Not from C# ---

/// The row as the engine's `test_usdb.py` says the site writes it.
#[test]
fn row_as_the_site_writes_it() {
    let row = r#"<tr class="list_tr1" data-songid="7" data-lastchange="1700000000">
        <td onclick="show_detail(7)"><audio><source src="data/sample/7.mp3"></audio></td>
        <td><img src="data/cover/7.jpg" width="38"></td>
        <td>Simon &amp; Garfunkel</td>
        <td><a href="?link=detail&id=7">The Boxer</a></td>
        <td>Pop</td><td>2021</td><td></td><td>Ja</td><td>English</td><td>someone</td>
        <td><img src="images/star.png"><img src="images/star.png"></td><td>1.234</td></tr>"#;
    let list = parse_song_list(&page([row.to_owned()]));

    let e = &list[0];
    assert_eq!(("Simon & Garfunkel", "The Boxer", None), (e.artist.as_str(), e.title.as_str(), e.edition.as_deref()));
    assert_eq!((true, 1234, 0.0), (e.golden_notes, e.views, e.rating));
    assert_eq!(Some("https://usdb.animux.de/data/cover/7.jpg".into()), e.cover_url);
}

#[test]
fn empty_text_box_is_no_song() {
    assert_eq!(None, extract_song_txt("<textarea> \r\n </textarea>"));
}
