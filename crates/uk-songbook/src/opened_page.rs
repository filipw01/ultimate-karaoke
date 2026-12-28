//! The page as a phone gets it: one compressed answer with everything that is the same for every phone in it, as each further
//! question costs a slow Wi-Fi a whole round trip.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, Write};
use std::num::NonZeroU64;
use std::sync::{Mutex, OnceLock, PoisonError};

use axum::body::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use serde::Deserialize;

use crate::{PhoneTexts, pages};

/// Where the search and the words of a phone go in.
const PLACE: &str = "<script src=\"/songbook-search.js\"></script>";
/// The keys of what [`OpenedPages::eight`] says. They are not in the page nor in `/api/texts`.
const EIGHT_TEXTS: &str = "eight.";
/// The same for [`OpenedPages::phone`].
const PHONE_TEXTS: &str = "phone.";
const STYLE: &str = "<style>";
const STYLE_END: &str = "</style>";
/// How often zopfli looks for a tighter packing: more than this saves ten bytes and takes twice as long.
const PACKING_ROUNDS: NonZeroU64 = NonZeroU64::new(5).unwrap();

#[derive(Clone)]
pub(crate) struct OpenedPage {
    pub gzipped: Bytes,
    /// Names the content, so that a phone that has it already is told only that.
    pub tag: String,
}

#[derive(Default)]
pub(crate) struct OpenedPages {
    /// By language, each for the library version it was built for.
    pages: Mutex<HashMap<&'static str, (u64, OpenedPage)>>,
    eight: OnceLock<OpenedPage>,
    phone: OnceLock<OpenedPage>,
}

/// A page that was packed quickly, for [`OpenedPages::pack`].
pub(crate) struct Loose {
    language: &'static str,
    tag: String,
    page: String,
}

impl OpenedPage {
    fn of(content: &str) -> io::Result<Self> {
        let mut hasher = DefaultHasher::new();
        content.hash(&mut hasher);
        let mut gzip = GzEncoder::new(Vec::new(), Compression::best());
        gzip.write_all(content.as_bytes())?;
        Ok(Self { gzipped: gzip.finish()?.into(), tag: format!("\"{:016x}\"", hasher.finish()) })
    }
}

impl OpenedPages {
    /// `library`: the version of the catalog, so that the page can ask for it without asking for the state first. The first
    /// phone gets it packed quickly, and with it comes what is to be packed better for the others.
    pub fn get(&self, texts: &PhoneTexts, accepted: Option<&str>, library: u64) -> io::Result<(OpenedPage, Option<Loose>)> {
        let language = texts.language(accepted);
        let mut kept = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, page)) = kept.get(language).filter(|(of, _)| *of == library) {
            return Ok((page.clone(), None));
        }

        let page = opened_page(&texts.answer(accepted), library);
        let packed = OpenedPage::of(&page)?;
        kept.insert(language, (library, packed.clone()));
        Ok((packed.clone(), Some(Loose { language, tag: packed.tag, page })))
    }

    /// The script for five and more microphones, with its words in every language in front.
    pub fn eight(&self, texts: &PhoneTexts) -> io::Result<OpenedPage> {
        with_words(&self.eight, texts, "EIGHT_TEXTS", EIGHT_TEXTS, pages::EIGHT)
    }

    /// The script of the phone as a microphone, the same way.
    pub fn phone(&self, texts: &PhoneTexts) -> io::Result<OpenedPage> {
        with_words(&self.phone, texts, "PHONE_TEXTS", PHONE_TEXTS, pages::PHONE)
    }

    /// 5 % smaller, and still gzip as any browser reads it. Takes 0.2 s, in which the others get the quick one. Blocks.
    pub fn pack(&self, loose: &Loose) {
        let how = zopfli::Options { iteration_count: PACKING_ROUNDS, ..zopfli::Options::default() };
        let mut gzipped = Vec::new();
        if let Err(e) = zopfli::compress(how, zopfli::Format::Gzip, loose.page.as_bytes(), &mut gzipped) {
            return log::warn!("The phone page stays larger than it could be: {e}");
        }
        let mut kept = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        // The library may be another one by now
        if let Some((_, page)) = kept.get_mut(loose.language).filter(|(_, page)| page.tag == loose.tag) {
            page.gzipped = gzipped.into();
        }
    }
}

#[derive(Deserialize)]
struct Words {
    texts: HashMap<String, String>,
}

fn opened_page(texts: &[u8], library: u64) -> String {
    let words = serde_json::from_slice(texts).map_or_else(|_| HashMap::new(), |words: Words| words.texts);
    // "<" could end the script.
    let texts = String::from_utf8_lossy(texts).replace('<', "\\u003c");
    let search = tightened(&without_notes(pages::SEARCH));
    // The words first: near the same ones in the page's HTML they pack better
    let scripts = format!("<script>const OPENED = {{ library:{library}, texts:{texts} }};</script>\n<script>\n{search}</script>");
    let page = without_doubles(&without_notes(pages::SOFA), &words);
    let page = match page.split_once(STYLE).and_then(|(head, rest)| Some((head, rest.split_once(STYLE_END)?))) {
        Some((head, (style, body))) => [head, STYLE, &squeezed(style), STYLE_END, body].concat(),
        None => page,
    };
    match page.split_once(PLACE) {
        Some((html, script)) => [html, &scripts, &tightened(script)].concat(),
        None => page,
    }
}

/// Lines of a script without the blanks beside `{ } ( ) , ; = ? :`, where they mean nothing. A line with a slash (a comment, a
/// pattern, the end of an element) or a text with values in it stays as it is, and so does what is in quotes.
fn tightened(script: &str) -> String {
    const MARKS: [char; 10] = ['{', '}', '(', ')', ',', ';', '=', '?', ':', '\n'];
    let mut out = String::with_capacity(script.len());
    for line in script.split_inclusive('\n') {
        if line.contains(['/', '`']) {
            out.push_str(line);
            continue;
        }
        let mut rest = line;
        while let Some(c) = rest.chars().next() {
            let mut taken = c.len_utf8();
            let after_mark = out.ends_with(MARKS);
            match c {
                '"' | '\'' => {
                    let mut is_escaped = false;
                    let end = rest[1..].find(|now| {
                        let ends = now == c && !is_escaped;
                        is_escaped = now == '\\' && !is_escaped;
                        ends
                    });
                    taken = end.map_or(rest.len(), |end| end + 2);
                    out.push_str(&rest[..taken]);
                }
                ' ' if after_mark || rest[1..].starts_with(MARKS) => {}
                _ => out.push(c),
            }
            rest = &rest[taken..];
        }
    }
    out
}

/// Without the English in the elements that get their words from `words` before anything is drawn. An element whose words are
/// not there keeps its English.
fn without_doubles(page: &str, words: &HashMap<String, String>) -> String {
    const NAMED: &str = " data-t=\"";
    let mut out = String::with_capacity(page.len());
    let mut rest = page;
    while let Some(at) = rest.find(NAMED) {
        let key = at + NAMED.len();
        let Some((name, after)) = rest[key..].split_once('"') else { break };
        // Its attributes may hold a ">", in quotes
        let mut is_quoted = false;
        let end = after.find(|c| {
            is_quoted ^= c == '"';
            c == '>' && !is_quoted
        });
        let Some(text) = end.map(|end| &after[end + 1..]) else { break };
        out.push_str(&rest[..rest.len() - text.len()]);
        let english = text.find('<').unwrap_or(0);
        let has_words = words.get(name).is_some_and(|words| !words.trim().is_empty());
        rest = if has_words && text[english..].starts_with("</") { &text[english..] } else { text };
    }
    out + rest
}

/// A style sheet without the blanks around `{`, `}`, `;` and `>` and after `,`, without the last `;` of a rule and without
/// comments. What is in quotes stays.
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
            '{' | '}' | ';' | '>' => {
                out.truncate(out.trim_end().len());
                if c == '}' && out.ends_with(';') {
                    out.pop();
                }
                out.push(c);
            }
            _ if c.is_whitespace() && (out.is_empty() || out.ends_with(['{', '}', ';', '>', ','])) => {}
            _ => out.push(c),
        }
        rest = &rest[taken..];
    }
    out
}

/// A script with the words that start with `prefix`, of every language, in front of it as `name`.
fn with_words(
    kept: &OnceLock<OpenedPage>,
    texts: &PhoneTexts,
    name: &str,
    prefix: &str,
    script: &str,
) -> io::Result<OpenedPage> {
    if let Some(script) = kept.get() {
        return Ok(script.clone());
    }
    let words = serde_json::to_string(&texts.starting_with(prefix))?;
    let script = OpenedPage::of(&format!("const {name} = {words};\n{}", without_notes(script)))?;
    Ok(kept.get_or_init(|| script).clone())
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
        let style = "\n.a .b,\n.c > .d {\n--f:\"Segoe  UI\", x; margin:0 -1px ; }\n/* it's { */ @media (x) and (y) { .e::after { content:\"; > }\" } }\n";
        let squeezed_style = ".a .b,.c>.d{--f:\"Segoe  UI\",x;margin:0 -1px}@media (x) and (y){.e::after{content:\"; > }\"}}";
        assert_eq!(squeezed_style, squeezed(style));

        let page = opened_page(b"{}", 7);
        let (style, _) = page.split_once(STYLE).unwrap().1.split_once(STYLE_END).unwrap();
        assert!(style.len() > 10_000);
        for gone in [" {", "; ", ";}", " >", "> ", "/*"] {
            assert!(!style.contains(gone), "{gone}");
        }
    }

    #[test]
    fn a_script_loses_only_blanks_that_mean_nothing() {
        let script =
            "if (a && b) { c = d ? 'x ; \\' = y' : \"( , )\"; }\nconst f = async ({ a, b }) => a + +b;\nreturn a in b;\n";
        let tight = "if(a && b){c=d?'x ; \\' = y':\"( , )\";}\nconst f=async({a,b})=> a + +b;\nreturn a in b;\n";
        assert_eq!(tight, tightened(script));
        for kept in ["a = b / c; // d\n", "x = `${ a } = b`;\n", "say('never closed = ; )\n"] {
            assert_eq!(kept, tightened(kept));
        }
        let page = opened_page(b"{}", 7);
        let script = page.split_once("texts:{} };</script>").unwrap().1;
        let loose = pages::SOFA.split_once(PLACE).unwrap().1;
        assert!(script.len() > 100_000 && !script.contains(") {\n"), "{}", script.len());
        // Nothing but blanks and notes is missing.
        let bare = |text: &str| without_notes(text).replace(' ', "");
        assert!(bare(script).ends_with(&bare(loose)) && bare(script).contains(&bare(pages::SEARCH)));
    }

    #[test]
    fn only_english_that_the_words_replace_is_left_out() {
        let page = r#"<b data-t="a">One</b><p id="x" data-t="b" onclick="n > 1" hidden>Two</p><i data-t="c">Three</i><u data-t="d">Four</u>
<b data-t="a">Five <i>six</i></b><b data-ta="a">Seven</b>"#;
        let words = [("a", "Raz"), ("b", "Dwa"), ("d", " ")].map(|(key, words)| (key.to_owned(), words.to_owned()));
        let left = r#"<b data-t="a"></b><p id="x" data-t="b" onclick="n > 1" hidden></p><i data-t="c">Three</i><u data-t="d">Four</u>
<b data-t="a">Five <i>six</i></b><b data-ta="a">Seven</b>"#;
        assert_eq!(left, without_doubles(page, &words.into()));
    }

    /// A language that is not finished, or was changed by hand.
    #[test]
    fn a_text_a_language_lacks_is_english_and_never_empty_or_a_key() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../languages");
        let english = std::fs::read_to_string(source.join("en.json")).unwrap();
        let polish = std::fs::read_to_string(source.join("pl.json")).unwrap();
        let mut polish: std::collections::BTreeMap<String, String> = serde_json::from_str(&polish).unwrap();
        // One of three is missing, one is blank
        for (i, key) in polish.keys().cloned().collect::<Vec<_>>().into_iter().enumerate() {
            match i % 3 {
                0 => _ = polish.remove(&key),
                1 => _ = polish.insert(key, " ".to_owned()),
                _ => {}
            }
        }
        let folder = tempfile::TempDir::new().unwrap();
        std::fs::write(folder.path().join("en.json"), &english).unwrap();
        std::fs::write(folder.path().join("pl.json"), serde_json::to_vec(&polish).unwrap()).unwrap();

        let page = OpenedPages::default().get(&PhoneTexts::read(folder.path()), Some("pl"), 7).unwrap().0;
        let page = std::io::read_to_string(flate2::read::GzDecoder::new(&page.gzipped[..])).unwrap();
        let opened = page.split_once("texts:").unwrap().1.split_once(" };</script>").unwrap().0;
        let words = serde_json::from_str::<Words>(opened).unwrap().texts;
        let english: HashMap<String, String> = serde_json::from_str(&english).unwrap();
        let named = regex::Regex::new(r#" data-t[pa]?="([^"]+)""#).unwrap();
        let named: Vec<&str> = named.captures_iter(&page).map(|found| found.extract::<1>().1[0]).collect();
        assert!(named.len() > 100, "{}", named.len());
        for key in named.into_iter().chain(english.keys().map(String::as_str).filter(|key| key.starts_with("sofa."))) {
            let expected = polish.get(key).filter(|text| !text.trim().is_empty()).unwrap_or(&english[key]);
            assert_eq!(Some(expected), words.get(key), "{key}");
        }
    }

    #[test]
    fn the_better_packed_page_takes_the_place_of_the_same_page_only() {
        let texts = PhoneTexts::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../languages"));
        let unpacked = |page: &OpenedPage| std::io::read_to_string(flate2::read::GzDecoder::new(&page.gzipped[..])).unwrap();
        let pages = OpenedPages::default();
        let (first, loose) = pages.get(&texts, Some("pl"), 7).unwrap();
        let loose = loose.unwrap();
        assert!(pages.get(&texts, Some("pl"), 7).unwrap().1.is_none(), "packed once");
        pages.pack(&loose);
        let (second, _) = pages.get(&texts, Some("pl"), 7).unwrap();
        assert!(second.gzipped.len() + 2000 < first.gzipped.len(), "{} {}", second.gzipped.len(), first.gzipped.len());
        assert_eq!((&first.tag, unpacked(&first)), (&second.tag, unpacked(&second)), "the same page");

        // A library that changed meanwhile, and a phone of another language
        let (third, _) = pages.get(&texts, Some("pl"), 8).unwrap();
        pages.pack(&loose);
        assert_eq!(third.gzipped, pages.get(&texts, Some("pl"), 8).unwrap().0.gzipped);
        assert!(pages.get(&texts, Some("en"), 8).unwrap().1.is_some());
    }

    /// Without any words the page's English stays.
    #[test]
    fn without_words_nothing_is_left_out() {
        assert!(opened_page(b"{}", 7).contains(">End the evening</button>"));
        let words = br#"{"texts":{"sofa.end_evening":"Koniec"}}"#;
        assert!(!opened_page(words, 7).contains(">End the evening</button>"));
    }

    /// Else a line inside it would lose its indent, or be left out.
    #[test]
    fn no_text_of_the_scripts_goes_over_several_lines() {
        for line in pages::SOFA.lines().chain(pages::SEARCH.lines()).filter(|line| !line.trim_start().starts_with("//")) {
            assert!(line.replace("'`'", "").matches('`').count() % 2 == 0 && !line.ends_with('\\'), "{line}");
        }
    }
}
