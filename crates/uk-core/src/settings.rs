use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::songs::StoreError;

/// Persists small, named settings documents (players, displays, outputs, app settings). Never fails on a missing or
/// unreadable document.
pub trait SettingsStore: Send + Sync {
    /// Loads the document `name`, or returns `defaults` when it is absent or unreadable.
    fn load<T: DeserializeOwned>(&self, name: &str, defaults: T) -> T;

    /// Writes the document atomically (temporary file + rename).
    fn save<T: Serialize>(&self, name: &str, value: &T) -> Result<(), StoreError>;
}
