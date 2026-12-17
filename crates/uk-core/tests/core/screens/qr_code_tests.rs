//! Not from C#: there the library QRCoder makes the code, and nothing tests it.

use uk_core::screens::{SongbookCode, qr_modules};

const LINK: &str = "https://some-very-long-words-here.trycloudflare.com/";

/// What a phone reads.
fn read(modules: &[Vec<bool>]) -> String {
    // Four pixels a module, as a camera sees more than one.
    let size = modules.len() * 4;
    let mut picture = rqrr::PreparedImage::prepare_from_greyscale(size, size, |x, y| if modules[y / 4][x / 4] { 0 } else { 255 });
    let codes = picture.detect_grids();
    assert_eq!(1, codes.len());
    codes[0].decode().unwrap().1
}

#[test]
fn a_phone_reads_the_address() {
    for url in ["http://192.168.1.20:5055/", LINK] {
        assert_eq!(url, read(&qr_modules(url).unwrap()));
    }
}

#[test]
fn it_is_square_with_four_white_modules_around() {
    let modules = qr_modules(LINK).unwrap();

    let size = modules.len();
    assert!(modules.iter().all(|row| row.len() == size));
    let in_edge = |i: usize| i < 4 || i >= size - 4;
    for (y, row) in modules.iter().enumerate() {
        assert!(row.iter().enumerate().all(|(x, &dark)| !dark || !(in_edge(x) || in_edge(y))));
    }

    // The corner's finder pattern begins right after the edge.
    assert!(modules[4][4..11].iter().all(|&dark| dark));
}

#[test]
fn the_long_public_link_still_gives_big_modules() {
    // Error correction L: version 3 (29 modules) holds 53 letters; M would need version 4.
    assert_eq!(29 + 8, qr_modules(LINK).unwrap().len());
}

#[test]
fn nothing_to_show_gives_no_code() {
    assert_eq!(None, qr_modules(""));
    assert_eq!(None, qr_modules(&"x".repeat(5000)));
    assert_eq!(None, SongbookCode::new("", Some("1234".into())));
}
