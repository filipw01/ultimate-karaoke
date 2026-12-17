//! Where the sound in an MP4 file begins. An AAC encoder puts 1024 or 2112 samples of nothing first and notes it in
//! the file; players leave them out. The decoder does not, and everything would be 20–50 ms late.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

/// Seconds to leave out at the start; 0 for other files.
pub fn start_sec(file: &mut File) -> io::Result<f64> {
    let movie = find_movie(file)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(movie.as_deref().and_then(|m| from_edit_list(m).or_else(|| from_itunes(m))).unwrap_or(0.0))
}

/// The content of the top-level "moov" box, if the file is an MP4.
fn find_movie(file: &mut File) -> io::Result<Option<Vec<u8>>> {
    let (length, mut at) = (file.metadata()?.len(), 0);
    while at + 16 <= length {
        let mut head = [0; 16];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut head)?;
        if at == 0 && &head[4..8] != b"ftyp" {
            return Ok(None);
        }
        let Some((size, header)) = box_size(&head, length - at) else { return Ok(None) };
        if &head[4..8] == b"moov" {
            let mut content = vec![0; (size - header) as usize];
            file.seek(SeekFrom::Start(at + header))?;
            file.read_exact(&mut content)?;
            return Ok(Some(content));
        }
        at += size;
    }
    Ok(None)
}

/// A box's size with its header, and the header's. `None` if it does not fit into `room`.
fn box_size(head: &[u8], room: u64) -> Option<(u64, u64)> {
    let (size, header) = match u32_at(head, 0)? {
        0 => (room, 8),
        1 => (u64::from_be_bytes(head.get(8..16)?.try_into().ok()?), 16),
        size => (u64::from(size), 8),
    };
    (size >= header && size <= room).then_some((size, header))
}

/// The boxes in `content`, name and content each.
fn boxes(mut content: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let (size, header) = box_size(content, content.len() as u64)?;
        let (this, rest) = content.split_at(size as usize);
        content = rest;
        Some((&this[4..8], this.get(header as usize..)?))
    })
}

fn child<'a>(content: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(content, |content, name| boxes(content).find(|(n, _)| n == name).map(|(_, c)| c))
}

/// The edit list of the first sound track: its first real entry says where in the track the film begins.
fn from_edit_list(movie: &[u8]) -> Option<f64> {
    let is_sound = |track: &&[u8]| child(track, &[b"mdia", b"hdlr"]).and_then(|h| h.get(8..12)) == Some(b"soun");
    let track = boxes(movie).filter(|(name, _)| name == b"trak").map(|(_, content)| content).find(is_sound)?;
    let header = child(track, &[b"mdia", b"mdhd"])?;
    let timescale = u32_at(header, if header.first() == Some(&1) { 20 } else { 12 })?;
    let list = child(track, &[b"edts", b"elst"])?;
    let wide = list.first() == Some(&1);
    let entry = |n: usize| -> Option<i64> {
        if wide {
            Some(i64::from_be_bytes(list.get(8 + n * 20 + 8..8 + n * 20 + 16)?.try_into().ok()?))
        } else {
            Some(i64::from(u32_at(list, 8 + n * 12 + 4)?.cast_signed()))
        }
    };
    // −1 is a pause before the sound.
    let start = (0..u32_at(list, 4)? as usize).map_while(entry).find(|start| *start >= 0)?;
    (timescale > 0).then(|| start as f64 / f64::from(timescale))
}

/// iTunes' own note: " 00000000 00000840 …", the second number is what to leave out, at 44.1 kHz as good as always.
fn from_itunes(movie: &[u8]) -> Option<f64> {
    let after =
        |bytes: &'static [u8], within: &[u8]| within.windows(bytes.len()).position(|w| w == bytes).map(|p| p + bytes.len());
    let note = &movie[after(b"iTunSMPB", movie)?..];
    let text = note[after(b"data", note)?..].get(8..)?;
    let number = std::str::from_utf8(text.get(..18)?).ok()?.split_whitespace().nth(1)?;
    Some(f64::from(u32::from_str_radix(number, 16).ok()?) / 44100.0)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mp4_box(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
        [&(content.len() as u32 + 8).to_be_bytes()[..], name, content].concat()
    }

    /// ffmpeg writes edit lists (see `decode_tests`), so this is the note of a file iTunes made.
    #[test]
    fn reads_the_note_of_itunes() {
        let data = mp4_box(b"data", b"\0\0\0\x01\0\0\0\0 00000000 00000840 000001CA 00000000003F31F6 00000000");
        let note = [mp4_box(b"mean", b"\0\0\0\0com.apple.iTunes"), mp4_box(b"name", b"\0\0\0\0iTunSMPB"), data].concat();
        assert_eq!(Some(2112.0 / 44100.0), from_itunes(&mp4_box(b"----", &note)));
    }

    #[test]
    fn a_pause_before_the_sound_is_not_its_start() {
        let entries = [[2000u32, u32::MAX, 0x10000], [44100, 1024, 0x10000]].concat();
        let entries: Vec<u8> = entries.iter().flat_map(|n| n.to_be_bytes()).collect();
        let list = mp4_box(b"elst", &[&[0, 0, 0, 0, 0, 0, 0, 2][..], &entries].concat());
        let media_header = mp4_box(b"mdhd", &[&[0; 12][..], &44100u32.to_be_bytes(), &[0; 8]].concat());
        let handler = mp4_box(b"hdlr", b"\0\0\0\0\0\0\0\0soun\0\0\0\0");
        let track = [mp4_box(b"edts", &list), mp4_box(b"mdia", &[media_header, handler].concat())].concat();
        assert_eq!(Some(1024.0 / 44100.0), from_edit_list(&mp4_box(b"trak", &track)));
        assert_eq!(None, from_edit_list(&mp4_box(b"trak", &track[..20])));
    }
}
