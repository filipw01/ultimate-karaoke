//! A phone as a microphone in a real browser, in both languages (`tools/phone_mic_check.py`).

use std::path::Path;
use std::time::Duration;

use crate::party::Party;
use crate::sofa_browser_tests::{pictures_of, said_by, tool};

/// A second of blocks of 20 ms: more than what could be left over from the start.
const ENOUGH: usize = 50;

/// What no phone can do: the script asks for it with a file, which goes when it is done. 1 listen, 2 my song is on,
/// 4 heard, 8 weak Wi-Fi.
fn done(party: &Party, folder: &Path) {
    for what in ["off", "on", "song", "weak", "over", "full", "settings", "songs"] {
        let asked = folder.join(format!("do {what}"));
        if !asked.exists() {
            continue;
        }
        match what {
            "full" => party.app.phones.0.lock().unwrap().full = true,
            // The settings open only while no song is being prepared to be sung (the test app's live check)
            "settings" | "songs" => party.app.party.lock().unwrap().live_check = what == "songs",
            // The fourth is switched off from the start
            "off" | "on" => party.app.party.lock().unwrap().mics.now.iter_mut().take(3).for_each(|mic| mic.usable = what == "on"),
            _ => {
                party.app.phones.0.lock().unwrap().flags = match what {
                    "song" => 1 | 2 | 4,
                    "weak" => 1 | 2 | 4 | 8,
                    _ => 1 | 4,
                }
            }
        }
        std::fs::remove_file(asked).unwrap();
    }
}

/// `name`: a folder of its own for the pictures and for what the script asks by file, or another test's would be taken.
async fn whole_way(party: Party, name: &str, language: &str, more: &[&str]) {
    let party = party.start().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.rating, p.simulate_tv, p.live_check) = (None, true, true);
    }
    // The TV listens and hears a voice.
    party.app.phones.0.lock().unwrap().flags = 1 | 4;
    let folder = pictures_of(&party).join("phone-mic").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let arrived = folder.join("arrived");
    drop(std::fs::remove_file(&arrived));
    let mut command = tool("phone_mic_check.py");
    command.args(["--strict", "--language", language]).args(more).arg(party.url("")).arg(&folder);
    let checks = said_by(command);
    tokio::pin!(checks);
    loop {
        tokio::select! {
            said = &mut checks => {
                // Without a browser nothing was sent
                let phones = party.app.phones.0.lock().unwrap();
                // By "Stop", and by "Without my phone" after the refusal
                let sent = phones.stopped.len() == 2 && phones.blocks >= ENOUGH;
                return assert!(said.is_none() || sent, "{} blocks, stopped {:?}", phones.blocks, phones.stopped);
            }
            () = tokio::time::sleep(Duration::from_millis(30)) => {
                done(&party, &folder);
                if party.app.phones.0.lock().unwrap().blocks >= ENOUGH && !arrived.exists() {
                    std::fs::write(&arrived, "").unwrap();
                }
            }
        }
    }
}

#[tokio::test]
async fn a_phone_is_a_microphone_in_a_browser() {
    whole_way(Party::new(), "en", "en", &[]).await;
}

#[tokio::test]
async fn a_phone_is_a_microphone_over_short_requests_with_a_pin_in_polish() {
    let party = Party::with(|document| (document.pin_enabled, document.pin) = (true, "4321".into()));
    whole_way(party, "pl", "pl", &["--pin", "4321", "--post", "--worklet"]).await;
}

#[tokio::test]
async fn a_phone_is_a_microphone_beside_two_real_ones() {
    let party = Party::new();
    {
        let mut p = party.app.party.lock().unwrap();
        p.mics.players.truncate(2);
        p.mics.now.truncate(2);
    }
    whole_way(party, "two", "en", &["--two"]).await;
}

#[tokio::test]
async fn eight_phones_are_microphones_in_a_browser() {
    let party = Party::new();
    {
        let mut p = party.app.party.lock().unwrap();
        p.mics.players.clear();
        p.mics.now.clear();
    }
    let party = party.start().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.rating, p.simulate_tv, p.live_check) = (None, true, true);
    }
    party.app.phones.0.lock().unwrap().flags = 1 | 4;
    let folder = pictures_of(&party).join("phone-mic").join("eight");
    std::fs::create_dir_all(&folder).unwrap();
    let arrived = folder.join("arrived");
    drop(std::fs::remove_file(&arrived));
    let mut command = tool("phone_mic_eight_check.py");
    command.args(["--strict", "--language", "en"]).arg(party.url("")).arg(&folder);
    let checks = said_by(command);
    tokio::pin!(checks);
    loop {
        tokio::select! {
            said = &mut checks => {
                let phones = party.app.phones.0.lock().unwrap();
                let sent = phones.there.len() == 8 && phones.blocks >= 8 * ENOUGH && phones.stopped.is_empty();
                return assert!(said.is_none() || sent, "{} phones, {} blocks, stopped {:?}", phones.there.len(), phones.blocks, phones.stopped);
            }
            () = tokio::time::sleep(Duration::from_millis(30)) => {
                done(&party, &folder);
                if party.app.phones.0.lock().unwrap().blocks >= 8 * ENOUGH && !arrived.exists() {
                    std::fs::write(&arrived, "").unwrap();
                }
            }
        }
    }
}
