use std::borrow::Cow;

const MASK: &str = "•••";

/// What is written before a value that is nobody's business: in an address, a header, JSON, or Rust's `{:?}`.
const SECRET: [&str; 7] = ["pin", "pass", "passwd", "password", "token", "sig", "signature"];
/// Their values have spaces and go on until the line's end.
const SECRET_LINES: [&str; 2] = ["authorization", "cookie"];
/// The addresses of YouTube's streams are signed, and name this computer's address on the internet.
const SIGNED_HOST: &str = "googlevideo.com";

/// The text without passwords, PINs, tokens and YouTube's signed addresses: somebody may send the log to a stranger. Nothing of
/// ours logs a password or a PIN; this is for what other programs say, and for mistakes.
pub fn without_secrets(text: &str) -> Cow<'_, str> {
    let mut clean = String::new();
    let mut copied = 0;
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let word = rest.find(|c: char| !is_of_word(c)).unwrap_or(rest.len());
        if word == 0 {
            at += rest.chars().next().map_or(1, char::len_utf8);
            continue;
        }
        let after = at + word;
        if let Some(secret) = secret_after(&text[at..after], &text[after..]) {
            clean.push_str(&text[copied..after + secret.start]);
            clean.push_str(MASK);
            copied = after + secret.end;
            at = copied;
        } else {
            at = after;
        }
    }
    if copied == 0 { text.into() } else { (clean + &text[copied..]).into() }
}

fn is_of_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Where the secret is in `rest`, which begins after the word.
fn secret_after(word: &str, rest: &str) -> Option<std::ops::Range<usize>> {
    let is = |names: &[&str]| names.iter().any(|name| word.eq_ignore_ascii_case(name));
    if word.eq_ignore_ascii_case("googlevideo") && rest.starts_with(&SIGNED_HOST["googlevideo".len()..]) {
        let start = SIGNED_HOST.len() - "googlevideo".len();
        let length = rest[start..].find(|c: char| c.is_whitespace() || "\"'<>".contains(c)).unwrap_or(rest.len() - start);
        return (length > 0).then(|| start..start + length);
    }
    let (names_it, to_the_end) = (is(&SECRET), is(&SECRET_LINES));
    if !names_it && !to_the_end {
        return None;
    }
    // `pin=1`, `"pin": "1"`, `pin: Some("1")`
    let value = rest.trim_start_matches(['"', '\'']).trim_start_matches(' ').strip_prefix([':', '='])?;
    let value = value.trim_start_matches(' ');
    let value = value.strip_prefix("Some(").unwrap_or(value);
    let quote = value.chars().next().filter(|c| "\"'".contains(*c));
    let value = quote.map_or(value, |_| &value[1..]);
    let mut is_escaped = false;
    let ends = |c: char| match quote {
        Some(quote) => {
            let is_end = c == quote && !is_escaped;
            is_escaped = c == '\\' && !is_escaped;
            is_end
        }
        None if to_the_end => c == '\n',
        None => c.is_whitespace() || "&,;)}]\"'".contains(c),
    };
    let start = rest.len() - value.len();
    let length = value.find(ends).unwrap_or(value.len());
    (length > 0).then(|| start..start + length)
}
