use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::Song;
use crate::casing::{is_letter_or_digit, is_non_spacing_mark, lower};

/// Where the search looks for the typed words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchScope {
    /// Title or artist: each word in either.
    #[default]
    All,
    Artist,
    Title,
}

/// The library search, forgiving the way people type:
///
/// 1. accents and special letters do not matter — "beyonce" finds "Beyoncé", "motorhead" "Motörhead", "strasse"
///    "Straße";
/// 2. punctuation does not matter — "dont" finds "Don't", "acdc" "AC/DC"; "&" and "and" are the same;
/// 3. every typed word only has to appear somewhere in title or artist, in any order — "queen bohemian"; or, with a
///    [`SearchScope`], only in the artist or only in the title;
/// 4. [`matches_similar`](Self::matches_similar) also forgives typos: one per word from 4 letters, two from 8
///    ("bohemain"). The library adds those matches only when the plain search finds few songs.
///
/// How well a song fits is its [`Hit`]: the best ones are listed first.
///
/// The songbook's phone pages (songbook-search.js) run the same rules; `fixtures/song-search.json` tests both.
#[derive(Debug, Clone)]
pub struct SongSearch {
    tokens: Vec<Token>,
    /// All words as one: "ac dc" → "acdc".
    phrase: String,
    scope: SearchScope,
}

/// Where a song has the typed words, the best first. All of them together are looked for first, in the title and in the
/// artist; only where they do not begin a word there, each for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hit {
    /// They are the title, the artist, or both.
    Whole,
    /// Title or artist starts with them: "love" in "Love Me Do" …
    Start,
    /// … and in "Lovely Day".
    StartOfLongerWord,
    /// Further on: "love" in "Crazy Love" …
    Word,
    /// … and in "My Lovely".
    WordStart,
    /// Each is a word somewhere: "queen bohemian".
    EachWord,
    /// Each begins a word somewhere: "queen bohem".
    EachWordStart,
    /// One is only inside a word: "love" in "Glove".
    Middle,
    /// With a typo.
    Similar,
}

#[derive(Debug, Clone)]
struct Token {
    text: String,
    chars: Vec<char>,
}

impl SongSearch {
    pub fn new(query: &str) -> Self {
        let tokens: Vec<Token> = words(&fold(query)).map(|w| Token { text: w.to_owned(), chars: w.chars().collect() }).collect();
        let phrase = tokens.iter().map(|t| t.text.as_str()).collect();
        Self { tokens, phrase, scope: SearchScope::All }
    }

    pub fn only_in(self, scope: SearchScope) -> Self {
        Self { scope, ..self }
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// Every typed word appears in the scope's fields (accents, punctuation and order ignored).
    pub fn matches(&self, song: &Song) -> bool {
        self.is_empty() || song.search_key.with(song, |key| self.is_in(key))
    }

    /// How well a song [`matches`](Self::matches); `None` if it does not. Without words all songs are the same.
    pub fn hit(&self, song: &Song) -> Option<Hit> {
        if self.is_empty() {
            return Some(Hit::Whole);
        }
        song.search_key.with(song, |key| self.is_in(key).then(|| self.judge(key)))
    }

    fn is_in(&self, key: &SearchKey) -> bool {
        self.tokens.iter().all(|t| key.compact_in(self.scope).contains(&t.text))
    }

    fn judge(&self, key: &SearchKey) -> Hit {
        let title = (self.scope != SearchScope::Artist).then(|| key.title());
        let artist = (self.scope != SearchScope::Title).then(|| key.artist());
        let best = |text: &str| title.iter().chain(&artist).filter_map(|field| field.hit(text)).min();
        if self.scope == SearchScope::All && key.is_both(&self.phrase) {
            return Hit::Whole;
        }
        best(&self.phrase).unwrap_or_else(|| {
            let each = self.tokens.iter().map(|t| match best(&t.text) {
                Some(Hit::StartOfLongerWord | Hit::WordStart) => Hit::EachWordStart,
                Some(_) => Hit::EachWord,
                None => Hit::Middle,
            });
            each.max().unwrap_or(Hit::Middle)
        })
    }

    /// Like [`matches`](Self::matches), but each word may also be a word of the fields with a typo or two.
    pub fn matches_similar(&self, song: &Song) -> bool {
        self.is_empty()
            || song.search_key.with(song, |key| {
                let (text, words) = (key.compact_in(self.scope), key.words_in(self.scope));
                self.tokens.iter().all(|t| text.contains(&t.text) || words.iter().any(|w| is_close(&t.chars, w)))
            })
    }
}

/// Typos a word may have: none up to 3 letters (else "love" finds "live"), one from 4, two from 8.
pub fn allowed_typos(length: usize) -> usize {
    match length {
        8.. => 2,
        4.. => 1,
        _ => 0,
    }
}

/// The typed word against a word of the song — or its beginning, while the host is still typing it.
fn is_close(typed: &[char], word: &[char]) -> bool {
    let allowed = allowed_typos(typed.len());
    allowed > 0
        && (char_distance(typed, word, allowed) <= allowed
            || (word.len() > typed.len() && char_distance(typed, &word[..typed.len()], allowed) <= allowed))
}

/// Letters to their plain form, in lower case: accents dropped (é → e, ö → o, ñ → n), letters without a plain form
/// spelled out (ß → ss, æ → ae, ø → o), "&" → " and "; anything else that is not a letter or digit → a space. Other
/// scripts (Cyrillic, Japanese …) stay as they are.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars() {
        // Accents that come as a separate mark (decomposed text) are dropped.
        if c <= '\u{ffff}' && is_non_spacing_mark(c) {
            continue;
        }

        let lower = lower(c);
        match lower {
            'a'..='z' | '0'..='9' => folded.push(lower),
            'ß' => folded.push_str("ss"),
            'æ' => folded.push_str("ae"),
            'œ' => folded.push_str("oe"),
            'ø' => folded.push('o'),
            'ł' => folded.push('l'),
            'đ' | 'ð' => folded.push('d'),
            'þ' => folded.push_str("th"),
            'ı' | 'İ' => folded.push('i'),
            '&' => folded.push_str(" and "),
            // Apostrophes join: "don't" is one word, "dont".
            '\'' | '’' | '`' | '´' => {}
            _ => folded.push(match plain_letter(lower) {
                Some(plain) => plain,
                // As .NET, which sees characters beyond U+FFFF (emoji, 𝄞) as halves, neither of them a letter.
                None if lower <= '\u{ffff}' && is_letter_or_digit(lower) => lower,
                None => ' ',
            }),
        }
    }

    folded
}

fn plain_letter(c: char) -> Option<char> {
    if c.is_ascii() {
        return None;
    }

    ACCENTED_LETTERS.iter().find(|(_, accented)| accented.contains(c)).map(|(plain, _)| *plain)
}

/// Accented Latin letters (Latin-1, Latin Extended-A/B, Vietnamese) by their plain letter.
const ACCENTED_LETTERS: [(char, &str); 25] = [
    ('a', "àáâãäåāăąǎǟǡǻȁȃȧḁạảấầẩẫậắằẳẵặ"),
    ('b', "ḃḅḇ"),
    ('c', "çćĉċčḉ"),
    ('d', "ďḋḍḏḑḓ"),
    ('e', "èéêëēĕėęěȅȇȩḕḗḙḛḝẹẻẽếềểễệ"),
    ('f', "ḟ"),
    ('g', "ĝğġģǧǵḡ"),
    ('h', "ĥȟḣḥḧḩḫẖ"),
    ('i', "ìíîïĩīĭįǐȉȋḭḯỉị"),
    ('j', "ĵǰ"),
    ('k', "ķǩḱḳḵ"),
    ('l', "ĺļľḷḹḻḽ"),
    ('m', "ḿṁṃ"),
    ('n', "ñńņňǹṅṇṉṋ"),
    ('o', "òóôõöōŏőơǒǫǭȍȏȫȭȯȱṍṏṑṓọỏốồổỗộớờởỡợ"),
    ('p', "ṕṗ"),
    ('r', "ŕŗřȑȓṙṛṝṟ"),
    ('s', "śŝşšșṡṣṥṧṩ"),
    ('t', "ţťțṫṭṯṱẗ"),
    ('u', "ùúûüũūŭůűųưǔǖǘǚǜȕȗṳṵṷṹṻụủứừửữự"),
    ('v', "ṽṿ"),
    ('w', "ŵẁẃẅẇẉẘ"),
    ('x', "ẋẍ"),
    ('y', "ýÿŷȳẏẙỳỵỷỹ"),
    ('z', "źżžẑẓẕ"),
];

fn words(folded: &str) -> impl Iterator<Item = &str> {
    folded.split(' ').filter(|w| !w.is_empty())
}

/// Where each word begins once the spaces are gone.
fn word_starts(folded: &str) -> impl Iterator<Item = usize> {
    words(folded).scan(0, |end, word| {
        let start = *end;
        *end += word.len();
        Some(start)
    })
}

#[derive(Debug, Clone)]
struct SearchKey {
    title: String,
    artist: String,
    /// Letters and digits only: "AC/DC" → "acdc", so "acdc" and "ac dc" both find it. The title first, so that a scope is a
    /// slice.
    compact: String,
    title_bytes: usize,
    /// The title's first.
    words: Vec<Vec<char>>,
    title_words: usize,
    /// Where each of the words begins in its field's part of `compact`.
    starts: Vec<usize>,
}

/// The title or the artist, letters and digits only.
struct Field<'a> {
    text: &'a str,
    starts: &'a [usize],
}

impl Field<'_> {
    /// The best place where `text` begins a word.
    fn hit(&self, text: &str) -> Option<Hit> {
        let places = self.starts.iter().filter(|&&start| self.text[start..].starts_with(text)).map(|&start| {
            let end = start + text.len();
            let ends_word = end == self.text.len() || self.starts.contains(&end);
            match (start, ends_word) {
                (0, _) if end == self.text.len() => Hit::Whole,
                (0, true) => Hit::Start,
                (0, false) => Hit::StartOfLongerWord,
                (_, true) => Hit::Word,
                (_, false) => Hit::WordStart,
            }
        });
        places.min()
    }
}

impl SearchKey {
    fn of(song: &Song) -> Self {
        let (title, artist) = (fold(&song.title), fold(&song.artist));
        let compact = |text: &str| text.replace(' ', "");
        let title_compact = compact(&title);
        Self {
            title: song.title.clone(),
            artist: song.artist.clone(),
            title_bytes: title_compact.len(),
            compact: title_compact + &compact(&artist),
            words: words(&title).chain(words(&artist)).map(|w| w.chars().collect()).collect(),
            title_words: words(&title).count(),
            starts: word_starts(&title).chain(word_starts(&artist)).collect(),
        }
    }

    fn title(&self) -> Field<'_> {
        Field { text: &self.compact[..self.title_bytes], starts: &self.starts[..self.title_words] }
    }

    fn artist(&self) -> Field<'_> {
        Field { text: &self.compact[self.title_bytes..], starts: &self.starts[self.title_words..] }
    }

    /// Title and artist one after the other, in either order.
    fn is_both(&self, text: &str) -> bool {
        text == self.compact || text.strip_prefix(self.artist().text) == Some(self.title().text)
    }

    fn compact_in(&self, scope: SearchScope) -> &str {
        match scope {
            SearchScope::All => &self.compact,
            SearchScope::Artist => &self.compact[self.title_bytes..],
            SearchScope::Title => &self.compact[..self.title_bytes],
        }
    }

    fn words_in(&self, scope: SearchScope) -> &[Vec<char>] {
        match scope {
            SearchScope::All => &self.words,
            SearchScope::Artist => &self.words[self.title_words..],
            SearchScope::Title => &self.words[..self.title_words],
        }
    }
}

/// A song's title and artist prepared for the search, computed once. It notices when the song got another title or
/// artist after that, so it can be copied along with the song.
#[derive(Debug, Clone, Default)]
pub struct SearchKeyCache(OnceLock<Box<SearchKey>>);

impl SearchKeyCache {
    fn with<T>(&self, song: &Song, use_key: impl FnOnce(&SearchKey) -> T) -> T {
        let key = self.0.get_or_init(|| Box::new(SearchKey::of(song)));
        if key.title == song.title && key.artist == song.artist { use_key(key) } else { use_key(&SearchKey::of(song)) }
    }
}

/// Never a difference between two songs.
impl PartialEq for SearchKeyCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Typing distance (optimal string alignment: a wrong, missing or extra letter, or two swapped ones, is one step),
/// giving up beyond `max`.
pub fn distance(a: &str, b: &str, max: usize) -> usize {
    char_distance(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>(), max)
}

fn char_distance(a: &[char], b: &[char], max: usize) -> usize {
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }

    let mut before = vec![0; b.len() + 1];
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        current[0] = i;
        let mut row_min = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (previous[j] + 1).min(current[j - 1] + 1).min(previous[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(before[j - 2] + 1);
            }

            current[j] = d;
            row_min = row_min.min(d);
        }

        if row_min > max {
            return max + 1;
        }

        std::mem::swap(&mut before, &mut previous);
        std::mem::swap(&mut previous, &mut current);
    }

    previous[b.len()]
}
