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
    let search = without_notes(pages::SEARCH);
    let scripts = format!("<script>\n{search}</script>\n<script>const OPENED = {{ library:{library}, texts:{texts} }};</script>");
    without_notes(pages::SOFA).replacen(PLACE, &scripts, 1)
}

/// Without what only its writers read: indents, empty lines and lines that are only a `//` comment. No text of the page's
/// scripts goes over several lines, so none loses anything.
fn without_notes(page: &str) -> String {
    let lines = page.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("//"));
    lines.flat_map(|line| [line, "\n"]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_gets_the_page_without_its_notes() {
        assert_eq!("a {\nb: 'x // y'\n}\n", without_notes("// what\na {\n\n    b: 'x // y'\n  // why\n}"));
        let page = opened_page(b"{}", 7);
        assert!(page.contains("const OPENED = { library:7, texts:{} };"));
        assert!(!page.contains(PLACE) && !page.contains("\n//") && !page.contains("\n "));
    }

    /// Else a line inside it would lose its indent, or be left out.
    #[test]
    fn no_text_of_the_scripts_goes_over_several_lines() {
        for line in pages::SOFA.lines().chain(pages::SEARCH.lines()).filter(|line| !line.trim_start().starts_with("//")) {
            assert!(line.replace("'`'", "").matches('`').count() % 2 == 0 && !line.ends_with('\\'), "{line}");
        }
    }
}
