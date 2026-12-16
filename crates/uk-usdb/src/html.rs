//! Reads the two USDB pages the app depends on. The site has no API.
//!
//! Columns of the song list (`details=1`): [0] sample, [1] cover, [2] artist, [3] title, [4] genre, [5] year,
//! [6] edition, [7] golden notes, [8] language, [9] creator, [10] rating, [11] views. Rows carry `data-songid` and
//! `data-lastchange`.

use std::sync::LazyLock;

use scraper::{ElementRef, Html, Selector};
use uk_core::songs::UsdbCatalogEntry;

pub const BASE_URL: &str = "https://usdb.animux.de";
const COLUMNS: usize = 12;

static ROW: LazyLock<Selector> = LazyLock::new(|| selector("tr[data-songid]"));
static CELL: LazyLock<Selector> = LazyLock::new(|| selector("td"));
static IMAGE: LazyLock<Selector> = LazyLock::new(|| selector("img"));
static TEXT_BOX: LazyLock<Selector> = LazyLock::new(|| selector("textarea"));

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("a valid selector")
}

pub fn is_login_rejected(page: &str) -> bool {
    page.to_ascii_lowercase().contains("login or password invalid")
}

/// What the site answers to everything without a session, also when the session has expired.
pub fn is_not_logged_in(page: &str) -> bool {
    page.to_ascii_lowercase().contains("you are not logged in")
}

pub fn parse_song_list(page: &str) -> Vec<UsdbCatalogEntry> {
    Html::parse_document(page).select(&ROW).filter_map(parse_row).collect()
}

fn parse_row(row: ElementRef) -> Option<UsdbCatalogEntry> {
    let song_id = row.attr("data-songid")?.trim().parse().ok()?;
    let cells: Vec<ElementRef> = row.select(&CELL).collect();
    if cells.len() < COLUMNS {
        return None;
    }

    Some(UsdbCatalogEntry {
        song_id,
        artist: text(cells[2]),
        title: text(cells[3]),
        genre: non_empty_text(cells[4]),
        year: text(cells[5]).parse().ok(),
        edition: non_empty_text(cells[6]),
        // The site answers in the language of the account.
        golden_notes: ["yes", "ja", "oui"].contains(&text(cells[7]).to_lowercase().as_str()),
        language: non_empty_text(cells[8]),
        creator: non_empty_text(cells[9]),
        rating: text(cells[10]).parse().ok().filter(|rating: &f64| rating.is_finite()).unwrap_or_default(),
        // "1,234" or "1.234".
        views: text(cells[11]).chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or_default(),
        cover_url: cells[1].select(&IMAGE).next().and_then(|image| absolute_url(image.attr("src")?)),
        usdb_mtime: row.attr("data-lastchange").and_then(|time| time.trim().parse().ok()).unwrap_or_default(),
    })
}

/// The "gettxt" page shows the file in a text box. `None`: the page has no song.
pub fn extract_song_txt(page: &str) -> Option<String> {
    let text: String = Html::parse_document(page).select(&TEXT_BOX).next()?.text().collect();
    let text = text.replace("\r\n", "\n");
    let text = text.trim_matches(['\n', ' ', '\u{feff}']);
    (!text.trim().is_empty()).then(|| text.to_owned())
}

fn text(element: ElementRef) -> String {
    element.text().collect::<String>().trim().to_owned()
}

fn non_empty_text(element: ElementRef) -> Option<String> {
    Some(text(element)).filter(|text| !text.is_empty())
}

fn absolute_url(source: &str) -> Option<String> {
    match source {
        "" => None,
        absolute if absolute.to_ascii_lowercase().starts_with("http") => Some(absolute.to_owned()),
        relative => Some(format!("{BASE_URL}/{}", relative.trim_start_matches('/'))),
    }
}
