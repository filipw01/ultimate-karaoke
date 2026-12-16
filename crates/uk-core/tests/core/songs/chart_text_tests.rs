//! Not from C#, which read files with `File.ReadAllText`. The charts of `fixtures/charts/` cover whole files.

use uk_core::songs::chart_text::decode;

fn utf_16(text: &str, unit: fn(u16) -> [u8; 2]) -> Vec<u8> {
    text.encode_utf16().flat_map(unit).collect()
}

#[test]
fn every_encoding_gives_the_same_text() {
    const TEXT: &str = "#TITLE:Café Straße\n#ARTIST:Señor\n: 0 4 0 Über\n";
    let with_mark = |mark: &[u8], bytes: Vec<u8>| [mark, &bytes].concat();

    for (name, bytes) in [
        ("UTF-8", TEXT.as_bytes().to_vec()),
        ("UTF-8 with mark", with_mark(b"\xef\xbb\xbf", TEXT.as_bytes().to_vec())),
        ("UTF-16 LE with mark", with_mark(b"\xff\xfe", utf_16(TEXT, u16::to_le_bytes))),
        ("UTF-16 BE with mark", with_mark(b"\xfe\xff", utf_16(TEXT, u16::to_be_bytes))),
        ("UTF-16 LE", utf_16(TEXT, u16::to_le_bytes)),
        ("UTF-16 BE", utf_16(TEXT, u16::to_be_bytes)),
        ("Windows-1252", TEXT.chars().map(|c| c as u8).collect()),
    ] {
        assert_eq!(TEXT, decode(&bytes), "{name}");
    }
}

#[test]
fn windows_1252_has_its_own_quotes_and_dashes() {
    assert_eq!("l’été – “oui” €", decode(b"l\x92\xe9t\xe9 \x96 \x93oui\x94 \x80"));
    assert_eq!("é�", decode(b"\xe9\x81")); // 0x81 means nothing
}

#[test]
fn only_files_without_another_line_end_have_their_cr_replaced() {
    assert_eq!("#TITLE:a\n#ARTIST:b\n", decode(b"#TITLE:a\r#ARTIST:b\r"));
    assert_eq!("#TITLE:a\r\r\n#ARTIST:b\r\n", decode(b"#TITLE:a\r\r\n#ARTIST:b\r\n"));
}

#[test]
fn short_and_damaged_files_are_read_as_far_as_possible() {
    assert_eq!("", decode(b""));
    assert_eq!("a", decode(b"a"));
    assert_eq!("ab", decode(b"\xff\xfea\0b\0c")); // half a character at the end
}
