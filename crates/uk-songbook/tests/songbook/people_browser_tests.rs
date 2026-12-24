//! The PIN, names, and People and microphones in a real browser, in both languages (`tools/people_check.py`).

use std::path::Path;
use std::time::Duration;

use uk_core::players::MicMark;

use crate::party::Party;
use crate::sofa_browser_tests::{pictures_of, said_by_phones, tool};

/// What no phone can do: the script asks for it with a file, which goes when it is done.
fn done(party: &Party, folder: &Path) {
    for what in ["pin", "no pin", "off", "on", "sing"] {
        let asked = folder.join(format!("do {what}"));
        if !asked.exists() {
            continue;
        }
        let mics = &mut party.app.party.lock().unwrap().mics;
        match what {
            "pin" => party.songbook.set_pin_enabled(true),
            "no pin" => party.songbook.set_pin_enabled(false),
            "off" => mics.now[2].usable = false,
            "sing" => mics.singing = vec![1],
            _ => {
                mics.now[2].usable = true;
                mics.singing.clear();
            }
        }
        std::fs::remove_file(asked).unwrap();
    }
}

async fn people_check(language: &str) {
    let party = Party::started().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.rating, p.simulate_tv, p.live_check) = (None, true, true);
        p.mics.players[1].mark = MicMark::Ring;
    }
    let folder = pictures_of(&party).join(language);
    std::fs::create_dir_all(&folder).unwrap();
    let mut command = tool("people_check.py");
    command.args(["--strict", "--language", language]).arg(party.url("")).arg(&folder);
    let checks = said_by_phones(command, 2);
    tokio::pin!(checks);
    loop {
        tokio::select! {
            _ = &mut checks => return,
            () = tokio::time::sleep(Duration::from_millis(30)) => done(&party, &folder),
        }
    }
}

#[tokio::test]
async fn people_and_microphones_work_in_a_browser() {
    people_check("en").await;
}

#[tokio::test]
async fn people_and_microphones_work_in_a_browser_in_polish() {
    people_check("pl").await;
}
