//! The phones that are microphones: what the songbook's port hands on, the places they take at the desk, and what
//! each of them is told.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use uk_audio::phones::{PREFIX, PhoneBackend, device_id, protocol};
use uk_songbook::PhoneMicrophones;

use crate::desktop::{Desktop, lock};
use crate::sound::{Sound, sound};

/// How often the places and what the phones are told are looked at.
const EVERY: Duration = Duration::from_millis(200);
/// A phone that has just come is listened to for so long, song or not: its page shows "We hear you".
const TRIED_FOR: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Phones {
    /// Their people took another microphone: to be told until they ask again.
    stopped: Mutex<HashSet<String>>,
    /// When each last came.
    came: Mutex<HashMap<String, Instant>>,
}

/// What the songbook's port talks to.
struct AppPhones {
    phones: Arc<PhoneBackend>,
    app: AppHandle,
}

pub fn microphones(app: &AppHandle) -> Option<Arc<dyn PhoneMicrophones>> {
    let phones = sound(app).ok()?.phones;
    Some(Arc::new(AppPhones { phones, app: app.clone() }))
}

impl PhoneMicrophones for AppPhones {
    fn take(&self, phone: &str, rate: f64, bytes: &[u8]) -> Option<Vec<u8>> {
        let taken = self.phones.take(phone, rate, bytes)?;
        if taken.is_back {
            lock(&self.app.state::<Phones>().came).insert(phone.to_owned(), Instant::now());
        }
        Some(taken.answer)
    }

    fn state(&self, phone: &str) -> Option<Vec<u8>> {
        self.phones.state_of(phone).map(|flags| protocol::state(flags).to_vec())
    }

    fn stop(&self, phone: &str) {
        if let Ok(sound) = sound(&self.app) {
            sound.show.desk.forget_phone(&device_id(phone));
        }
        self.phones.forget(phone);
    }

    fn is_full(&self, phone: &str) -> bool {
        let place = sound(&self.app).map(|sound| sound.show.desk.phone_place(&device_id(phone)));
        place.is_ok_and(|place| place == (None, false))
    }

    fn is_stopped(&self, phone: &str) -> bool {
        lock(&self.app.state::<Phones>().stopped).contains(phone)
    }

    fn start(&self, phone: &str) {
        lock(&self.app.state::<Phones>().stopped).remove(phone);
    }
}

/// Once, with [`Desktop`] there. Looks after the places and tells the phones, as long as the app runs.
pub fn start(app: &AppHandle) {
    app.manage(Phones::default());
    let app = app.clone();
    let look = move || loop {
        std::thread::sleep(EVERY);
        if let Ok(sound) = sound(&app) {
            look_after(&app, &sound);
        }
    };
    std::thread::Builder::new().name("phone places".into()).spawn(look).expect("the system has a thread left");
}

fn look_after(app: &AppHandle, sound: &Sound) {
    let seats: Vec<(i32, String)> = sound
        .show
        .desk
        .phone_seats()
        .into_iter()
        .filter_map(|seat| Some((seat.player_id, seat.device_id.strip_prefix(PREFIX)?.to_owned())))
        .collect();
    let desktop = app.state::<Desktop>();
    let gave_up = lock(&desktop.party).drop_old_warnings(Instant::now());
    if gave_up
        && let Err(e) = desktop.change_party(app, |_| Ok(()))
    {
        log::warn!("A phone in the warning: {e}");
    }
    let differ = lock(&desktop.party).phones_differ(&seats);
    if differ {
        let (mut go, mut owners) = (Vec::new(), Vec::new());
        let changed = desktop.change_party(app, |party| {
            go = party.set_phones(&seats);
            owners = party.microphones().phones;
            Ok(())
        });
        if let Err(e) = changed {
            log::warn!("The party could not be saved: {e}");
        }
        for slot in owners {
            sound.show.desk.call_phone(&device_id(&slot.phone), slot.of.as_deref());
        }
        for (_, phone) in go {
            log::info!("A phone's owner took another microphone: the phone is none any more");
            lock(&app.state::<Phones>().stopped).insert(phone.clone());
            sound.show.desk.forget_phone(&device_id(&phone));
            sound.phones.forget(&phone);
        }
    }
    let told: Vec<(String, (bool, bool, bool))> = {
        let party = lock(&desktop.party);
        seats.iter().map(|(mic, phone)| (phone.clone(), party.phone_hears(*mic))).collect()
    };
    for ((mic, _), (phone, (in_song, planned, heard))) in seats.iter().zip(told) {
        let came = lock(&app.state::<Phones>().came).get(&phone).copied();
        let tried = !in_song && came.is_some_and(|came| came.elapsed() < TRIED_FOR);
        let listen = in_song || planned || tried || sound.show.desk.is_checked(*mic);
        sound.phones.tell(&phone, listen, in_song, heard || (tried && sound.phones.hears(&phone)));
    }
}
