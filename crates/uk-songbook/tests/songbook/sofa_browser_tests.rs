//! Not from C#: the sofa page in a real browser on a 360 px screen, in both languages (`tools/sofa_check.py`). Its
//! pictures stay in `$SOFA_PICTURES` if that is set. Without Python or a headless browser it says so and passes.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use uk_core::players::{MicCheck, MicNow, NextSinger, Who, plan_mics};

use crate::fake_app::FakeApp;
use crate::party::Party;

/// The names the script renames itself to last: the TV then hears them in another microphone than planned.
const HEARD_ELSEWHERE: [&str; 2] = ["Ewa", "Iga"];

/// Stands in for the TV listening before the next song: once one of [`HEARD_ELSEWHERE`] is tonight's singer, plans the
/// next song for them and hears their voice in another microphone.
async fn listen(app: Arc<FakeApp>) {
    let mut done = Vec::new();
    loop {
        {
            let party = &mut *app.party.lock().unwrap();
            let joined: Vec<&str> =
                HEARD_ELSEWHERE.into_iter().filter(|name| !done.contains(name) && party.singers.find(name).is_some()).collect();
            for name in joined {
                let singer = NextSinger { who: Who::Name(name.to_owned()), voice: None };
                let nobody: Vec<_> = party.mics.now.iter().map(|mic| MicNow { holder: None, ..mic.clone() }).collect();
                let mut check = MicCheck::new(plan_mics(&[singer], &nobody));
                let planned = check.plan.takes[0].mic;
                check.voice_in((1..=3).find(|mic| Some(*mic) != planned).unwrap());
                party.mics.next = Some(check);
                done.push(name);
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn the_page_works_in_a_browser_on_a_narrow_screen() {
    let party = Party::started().await;
    let pictures = std::env::var_os("SOFA_PICTURES").map_or_else(|| party.folder.path().join("pictures"), PathBuf::from);
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/sofa_check.py");
    let (url, out) = (party.url(""), pictures.clone());

    let listening = tokio::spawn(listen(Arc::clone(&party.app)));
    let ran = tokio::task::spawn_blocking(move || Command::new("python3").arg(script).arg(url).arg(out).output()).await.unwrap();
    listening.abort();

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
