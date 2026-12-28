//! Phones as microphones: a phone's page sends its samples ([`protocol`]), [`Placer`] puts them where they were sung, and
//! [`PhoneBackend`] hands them to the same [`MicEngine`](crate::mics::MicEngine) that hears every other microphone.
//! [`WithPhones`] is the computer's own devices and the phones as one [`AudioBackend`].

mod backend;
mod clock_fit;
mod live;
mod placer;
pub mod protocol;
mod with_phones;

pub use backend::{DELAY_MS, PhoneBackend, PhoneStats, Taken};
pub use live::{Live, LiveStats};
pub use placer::{OUT_RATE, Placer, PlacerStats};
pub use with_phones::WithPhones;

/// What the device id of a phone begins with; the rest is the phone's own id.
pub const PREFIX: &str = "phone:";

/// The device id of the phone with this id.
pub fn device_id(phone: &str) -> String {
    format!("{PREFIX}{phone}")
}

pub fn is_phone(device_id: &str) -> bool {
    device_id.starts_with(PREFIX)
}
