//! The singers of an evening (D22): names, each with the phone that added it, if any. A singer needs no phone, and
//! somebody who gives no name sings as the microphone they hold.

use serde::{Deserialize, Serialize};

use super::{PlayerConfig, Who};
use crate::casing::eq_ignore_case;
use crate::game::Difficulty;

/// Somebody who sings tonight.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EveningSinger {
    /// As [`PlayerConfig::clean_name`] keeps it.
    pub name: String,
    /// The singer's own phone, which joined with this name; `None`: named by somebody else for somebody without a phone,
    /// or at the keyboard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<Difficulty>,
}

/// Why a name is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NameRefused {
    /// Nothing but spaces.
    Empty,
    /// Another singer has it, in any case.
    Taken,
    /// A microphone is called so: only that microphone's unnamed voice may have it.
    MicName,
}

/// Tonight's singers, in the order they came.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EveningSingers(pub Vec<EveningSinger>);

impl EveningSingers {
    pub fn all(&self) -> &[EveningSinger] {
        &self.0
    }

    pub fn find(&self, name: &str) -> Option<&EveningSinger> {
        self.0.iter().find(|singer| eq_ignore_case(&singer.name, name))
    }

    pub fn set_difficulty(&mut self, name: &str, difficulty: Option<Difficulty>) -> bool {
        let Some(person) = self.0.iter_mut().find(|s| eq_ignore_case(&s.name, name)) else { return false };
        person.difficulty = difficulty;
        true
    }
    pub fn difficulty_of(&self, who: &Who, app: Difficulty) -> Difficulty {
        match who {
            Who::Name(name) => self.find(name).and_then(|s| s.difficulty).unwrap_or(app),
            Who::Voice(_) => app,
        }
    }
    /// The names of a phone: the one it joined with.
    pub fn of_phone<'a>(&'a self, client_id: &'a str) -> impl Iterator<Item = &'a EveningSinger> {
        self.0.iter().filter(move |singer| singer.client_id.as_deref() == Some(client_id))
    }

    /// The name as it would be kept, if it may be: [`PlayerConfig::clean_name`], not another singer's (`except` is the
    /// one being renamed), and not a microphone's name unless `voice_of` is that microphone's slot: naming its unnamed
    /// voice after it leaves it unnamed.
    pub fn check_name(
        &self,
        name: &str,
        mics: &[PlayerConfig],
        voice_of: Option<i32>,
        except: Option<&str>,
    ) -> Result<String, NameRefused> {
        let name = PlayerConfig::clean_name(name).ok_or(NameRefused::Empty)?;
        let is_other = |singer: &&EveningSinger| except.is_none_or(|except| !eq_ignore_case(&singer.name, except));
        if self.0.iter().filter(is_other).any(|singer| eq_ignore_case(&singer.name, &name)) {
            return Err(NameRefused::Taken);
        }

        let mic_called_so = mics.iter().find(|mic| eq_ignore_case(&mic.mic_label(), &name));
        match mic_called_so {
            Some(mic) if voice_of != Some(mic.id) => Err(NameRefused::MicName),
            _ => Ok(name),
        }
    }

    /// Adds a singer; the name as kept.
    pub fn add(&mut self, name: &str, client_id: Option<&str>, mics: &[PlayerConfig]) -> Result<String, NameRefused> {
        let name = self.check_name(name, mics, None, None)?;
        self.0.push(EveningSinger { name: name.clone(), difficulty: None, client_id: client_id.map(str::to_owned) });
        Ok(name)
    }

    /// The singer of a phone: the one it joined with. A phone that names others adds them without a phone.
    pub fn of_phone_own(&self, client_id: &str) -> Option<&EveningSinger> {
        self.0.iter().find(|singer| singer.client_id.as_deref() == Some(client_id))
    }

    /// A phone joins with a name, or changes the name it joined with. The name as kept.
    pub fn join(&mut self, name: &str, client_id: &str, mics: &[PlayerConfig]) -> Result<String, NameRefused> {
        match self.of_phone_own(client_id).map(|own| own.name.clone()) {
            Some(own) => Ok(self.rename(&own, name, mics)?.unwrap_or_default()),
            None => self.add(name, Some(client_id), mics),
        }
    }

    /// The new name as kept; `Ok(None)`: nobody had the old one.
    pub fn rename(&mut self, old: &str, new: &str, mics: &[PlayerConfig]) -> Result<Option<String>, NameRefused> {
        let new = self.check_name(new, mics, None, Some(old))?;
        let Some(singer) = self.0.iter_mut().find(|singer| eq_ignore_case(&singer.name, old)) else { return Ok(None) };
        singer.name = new.clone();
        Ok(Some(new))
    }

    /// `false`: nobody had the name.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|singer| !eq_ignore_case(&singer.name, name));
        self.0.len() != before
    }
}
