//! A phone as a microphone in a real browser, in both languages (`tools/phone_mic_check.py`).

use std::time::Duration;

use crate::party::Party;
use crate::sofa_browser_tests::{pictures_of, said_by, tool};

/// A second of blocks of 20 ms: more than what could be left over from the start.
const ENOUGH: usize = 50;

async fn whole_way(party: Party, language: &str, more: &[&str]) {
    let party = party.start().await;
    {
        let mut p = party.app.party.lock().unwrap();
        (p.rating, p.simulate_tv, p.live_check) = (None, true, true);
    }
    // The TV listens and hears a voice.
    party.app.phones.0.lock().unwrap().flags = 1 | 4;
    let folder = pictures_of(&party).join(language);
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
                return assert!(said.is_none() || phones.there.len() == 1 && phones.blocks >= ENOUGH, "{} blocks", phones.blocks);
            }
            () = tokio::time::sleep(Duration::from_millis(100)) => {
                if party.app.phones.0.lock().unwrap().blocks >= ENOUGH && !arrived.exists() {
                    std::fs::write(&arrived, "").unwrap();
                }
            }
        }
    }
}

#[tokio::test]
async fn a_phone_is_a_microphone_in_a_browser() {
    whole_way(Party::new(), "en", &[]).await;
}

#[tokio::test]
async fn a_phone_is_a_microphone_over_short_requests_with_a_pin_in_polish() {
    let party = Party::with(|document| (document.pin_enabled, document.pin) = (true, "4321".into()));
    whole_way(party, "pl", &["--pin", "4321", "--post", "--worklet"]).await;
}
