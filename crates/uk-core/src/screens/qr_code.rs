use qrcodegen::{QrCode, QrCodeEcc};

/// Scanners need this much white around the code, in modules.
const QUIET_ZONE: i32 = 4;

/// The QR code of `text` as rows of modules (`true` = dark), with its white edge. `None`: nothing to show, or too long
/// for any code.
///
/// Error correction L: a screen does not get scratched or stained, and fewer, bigger modules are what a phone at a
/// distance needs most — the public link (`https://….trycloudflare.com`) is long.
pub fn qr_modules(text: &str) -> Option<Vec<Vec<bool>>> {
    if text.is_empty() {
        return None;
    }

    let code = QrCode::encode_text(text, QrCodeEcc::Low).ok()?;
    let range = -QUIET_ZONE..code.size() + QUIET_ZONE;
    // Outside the code every module is light.
    Some(range.clone().map(|y| range.clone().map(|x| code.get_module(x, y)).collect()).collect())
}
