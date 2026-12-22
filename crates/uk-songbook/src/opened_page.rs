//! The page as a phone gets it: one compressed answer with everything that is the same for every phone in it, as each further
//! question costs a slow Wi-Fi a whole round trip.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::sync::{Mutex, PoisonError};

use axum::body::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;

use crate::{PhoneTexts, pages};

/// Where the search and the words of a phone go in.
const PLACE: &str = "<script src=\"/songbook-search.js\"></script>";

#[derive(Clone)]
pub(crate) struct OpenedPage {
    pub gzipped: Bytes,
    /// Names the content, so that a phone that has it already is told only that.
    pub tag: String,
}

/// By language, each for the library version it was built for.
#[derive(Default)]
pub(crate) struct OpenedPages(Mutex<HashMap<&'static str, (u64, OpenedPage)>>);

impl OpenedPages {
    /// `library`: the version of the catalog, so that the page can ask for it without asking for the state first.
    pub fn get(&self, texts: &PhoneTexts, accepted: Option<&str>, library: u64) -> io::Result<OpenedPage> {
        let language = texts.language(accepted);
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, page)) = kept.get(language).filter(|(of, _)| *of == library) {
            return Ok(page.clone());
        }

        let page = opened_page(&texts.answer(accepted), library);
        let mut hasher = DefaultHasher::new();
        page.hash(&mut hasher);
        let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
        gzip.write_all(page.as_bytes())?;
        let page = OpenedPage { gzipped: gzip.finish()?.into(), tag: format!("\"{:016x}\"", hasher.finish()) };
        kept.insert(language, (library, page.clone()));
        Ok(page)
    }
}

fn opened_page(texts: &[u8], library: u64) -> String {
    // "<" could end the script.
    let texts = String::from_utf8_lossy(texts).replace('<', "\\u003c");
    let search = pages::SEARCH;
    let scripts = format!("<script>\n{search}</script>\n<script>const OPENED = {{ library:{library}, texts:{texts} }};</script>");
    pages::SOFA.replacen(PLACE, &scripts, 1)
}
