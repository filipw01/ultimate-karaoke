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
const STYLE: &str = "<style>";
const STYLE_END: &str = "</style>";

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
    // The words first: near the same ones in the page's HTML they pack better
    let scripts = format!("<script>const OPENED = {{ library:{library}, texts:{texts} }};</script>\n<script>\n{search}</script>");
    let page = without_notes(pages::SOFA);
    let page = match page.split_once(STYLE).and_then(|(head, rest)| Some((head, rest.split_once(STYLE_END)?))) {
        Some((head, (style, body))) => [head, STYLE, &squeezed(style), STYLE_END, body].concat(),
        None => page,
    };
    page.replacen(PLACE, &scripts, 1)
}

/// A style sheet without the blanks around `{`, `}` and `;` and after `,`, and without comments. What is in quotes stays.
fn squeezed(style: &str) -> String {
    let mut out = String::with_capacity(style.len());
    let mut rest = style;
    while let Some(c) = rest.chars().next() {
        let mut taken = c.len_utf8();
        match c {
            '/' if rest.starts_with("/*") => taken = rest.find("*/").map_or(rest.len(), |end| end + 2),
            '"' | '\'' => {
                taken = rest[1..].find(c).map_or(rest.len(), |end| end + 2);
                out.push_str(&rest[..taken]);
            }
            '{' | '}' | ';' => {
                out.truncate(out.trim_end().len());
                out.push(c);
            }
            _ if c.is_whitespace() && (out.is_empty() || out.ends_with(['{', '}', ';', ','])) => {}
            _ => out.push(c),
        }
        rest = &rest[taken..];
    }
    out
}

/// Without what only its writers read: indents, empty lines and comments that have their lines to themselves. No text of the
/// page's scripts goes over several lines, so none loses anything.
fn without_notes(page: &str) -> String {
    let lines: Vec<&str> = page.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let mut kept = String::with_capacity(page.len());
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        let after = if line.starts_with("//") { Some(at + 1) } else { after_block(&lines, at) };
        if after.is_none() {
            kept.extend([line, "\n"]);
        }
        at = after.unwrap_or(at + 1);
    }
    kept
}

/// The line after the block comment that begins line `at`. `None`: there is none, or something follows it in its last line.
fn after_block(lines: &[&str], at: usize) -> Option<usize> {
    let (open, close) = [("/*", "*/"), ("<!--", "-->")].into_iter().find(|(open, _)| lines[at].starts_with(open))?;
    let first = &lines[at][open.len()..];
    let inside = std::iter::once(first).chain(lines[at + 1..].iter().copied());
    let (more, end) = inside.enumerate().find_map(|(i, line)| Some((i, line.split_once(close)?.1)))?;
    end.is_empty().then_some(at + more + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_gets_the_page_without_its_notes() {
        assert_eq!("a {\nb: 'x // y'\n}\n", without_notes("// what\na {\n\n    b: 'x // y'\n  // why\n}"));
        assert_eq!("a\nb /* c */\n", without_notes("/** one */\na\n /* two\n   lines */\nb /* c */\n<!-- d\n\n-->"));
        for kept in ["/* a */ b\n", "/* a\nb */ c\n", "/*/\na\n", "<!-- a --><p>\n"] {
            assert_eq!(kept, without_notes(kept));
        }
        let page = opened_page(b"{}", 7);
        assert!(page.contains("const OPENED = { library:7, texts:{} };"));
        assert!(!page.contains(PLACE) && !page.contains("\n//") && !page.contains("\n "));
    }

    #[test]
    fn a_style_sheet_loses_only_blanks_that_mean_nothing() {
        let style = "\n.a .b,\n.c > .d {\n--f:\"Segoe  UI\", x; margin:0 -1px ; }\n/* it's { */ @media (x) and (y) { .e::after { content:\"; }\" } }\n";
        let squeezed_style = ".a .b,.c > .d{--f:\"Segoe  UI\",x;margin:0 -1px;}@media (x) and (y){.e::after{content:\"; }\"}}";
        assert_eq!(squeezed_style, squeezed(style));

        let page = opened_page(b"{}", 7);
        let (style, _) = page.split_once(STYLE).unwrap().1.split_once(STYLE_END).unwrap();
        assert!(style.len() > 10_000 && !style.contains(" {") && !style.contains("; ") && !style.contains("/*"));
    }

    /// Else a line inside it would lose its indent, or be left out.
    #[test]
    fn no_text_of_the_scripts_goes_over_several_lines() {
        for line in pages::SOFA.lines().chain(pages::SEARCH.lines()).filter(|line| !line.trim_start().starts_with("//")) {
            assert!(line.replace("'`'", "").matches('`').count() % 2 == 0 && !line.ends_with('\\'), "{line}");
        }
    }
}
