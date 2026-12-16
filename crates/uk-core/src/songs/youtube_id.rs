//! Finds the 11-character YouTube video id in URLs (`watch?v=`, `youtu.be/`, `embed/`), a bare id, or USDB's `#VIDEO`
//! resource list (`a=<id>,co=cover.jpg,bg=bg.jpg` — `a`/`v` is the video).

const ID_LENGTH: usize = 11;

pub fn try_extract(value: &str) -> Option<&str> {
    let value = value.trim();
    const URL_FORMS: [&[&str]; 3] = [&["?v=", "&v="], &["youtu.be/"], &["youtube.com/embed/", "youtube.com/shorts/"]];
    URL_FORMS
        .iter()
        .find_map(|markers| first_id_after(value, markers))
        .or_else(|| usdb_resource(value))
        .or_else(|| is_id(value).then_some(value))
}

/// The id behind the first of the markers that has one.
fn first_id_after<'a>(value: &'a str, markers: &[&str]) -> Option<&'a str> {
    markers
        .iter()
        .flat_map(|marker| value.match_indices(marker).map(|(at, m)| at + m.len()))
        .filter(|&start| value.get(start..start + ID_LENGTH).is_some_and(is_id))
        .min()
        .map(|start| &value[start..start + ID_LENGTH])
}

fn usdb_resource(value: &str) -> Option<&str> {
    value
        .split(',')
        .map(str::trim)
        .find_map(|part| part.strip_prefix("a=").or_else(|| part.strip_prefix("v=")).filter(|id| is_id(id)))
}

fn is_id(text: &str) -> bool {
    text.len() == ID_LENGTH && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
