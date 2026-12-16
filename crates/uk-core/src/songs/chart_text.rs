//! The text of a chart file. Charts come from decades of tools: UTF-8, UTF-16 with and without a byte order mark,
//! Windows-1252, and line ends of every system. The rules are those of the engine's `decode_chart`
//! (`creator/backend/services/song_library.py`), so both read a file the same way.

/// Never fails: bytes without a meaning become "�".
pub fn decode(bytes: &[u8]) -> String {
    let text = match bytes {
        [0xff, 0xfe, text @ ..] => utf_16(text, u16::from_le_bytes),
        [0xfe, 0xff, text @ ..] => utf_16(text, u16::from_be_bytes),
        _ => match utf_16_without_mark(bytes) {
            Some(unit) => utf_16(bytes, unit),
            None => eight_bit(bytes),
        },
    };

    // Only files with no other line end: in "…\r\r\n" the extra one belongs to the line, and a blank line would end the
    // header.
    if text.contains('\r') && !text.contains('\n') { text.replace('\r', "\n") } else { text }
}

type Unit = fn([u8; 2]) -> u16;

fn utf_16(bytes: &[u8], unit: Unit) -> String {
    let units: Vec<u16> = bytes.as_chunks().0.iter().copied().map(unit).collect();
    String::from_utf16_lossy(&units)
}

/// Headers are mostly ASCII, so in UTF-16 every other byte is 0 — which half says the byte order.
fn utf_16_without_mark(bytes: &[u8]) -> Option<Unit> {
    let sample = &bytes[..bytes.len().min(256)];
    if sample.len() < 4 {
        return None;
    }

    let zeros_from = |first: usize| sample.iter().skip(first).step_by(2).filter(|byte| **byte == 0).count();
    let many = sample.len() / 8;
    if zeros_from(1) > many {
        Some(u16::from_le_bytes)
    } else if zeros_from(0) > many {
        Some(u16::from_be_bytes)
    } else {
        None
    }
}

fn eight_bit(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|byte| windows_1252(*byte)).collect(),
    }
}

/// Latin-1, except for 0x80–0x9F.
fn windows_1252(byte: u8) -> char {
    const FROM_0X80: [char; 32] = [
        '€', '�', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '�', 'Ž', '�', //
        '�', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '�', 'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9f => FROM_0X80[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}
