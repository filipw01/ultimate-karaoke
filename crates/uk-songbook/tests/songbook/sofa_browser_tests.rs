//! Not from C#: the sofa page in a real browser on a 360 px screen, in both languages (`tools/sofa_check.py`). Its
//! pictures stay in `$SOFA_PICTURES` if that is set. Without Python or a headless browser it says so and passes.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::party::Party;

#[tokio::test]
async fn the_page_works_in_a_browser_on_a_narrow_screen() {
    let party = Party::started().await;
    let pictures = std::env::var_os("SOFA_PICTURES").map_or_else(|| party.folder.path().join("pictures"), PathBuf::from);
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/sofa_check.py");
    let (url, out) = (party.url(""), pictures.clone());

    let ran = tokio::task::spawn_blocking(move || Command::new("python3").arg(script).arg(url).arg(out).output()).await.unwrap();

    let Ok(ran) = ran else {
        eprintln!("not checked in a browser: no python3 here");
        return;
    };
    let said = format!("{}{}", String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
    if ran.status.code() == Some(2) {
        eprintln!("not checked in a browser: {said}");
        return;
    }
    assert!(ran.status.success(), "{said}");
    assert!(pictures.join("2-singers-pl.png").exists());
}
