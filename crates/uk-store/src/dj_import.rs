use std::fs;
use std::path::Path;

use serde_json::Value;
use uk_core::players::DjMicConfig;
use uk_core::queue::SavedParty;
use uk_core::songs::StoreError;

use crate::documents::{
    AppDocument, DisplaysDocument, Document, MarksDocument, OutputsDocument, PlayersDocument, SongbookDocument, SourcesDocument,
    UsdbDocument, UsdbTextsDocument, old_difficulty,
};
use crate::settings_store::{read_document, write_private};

/// What an import did, by document name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DjImport {
    pub imported: Vec<&'static str>,
    /// Already here, so left as they are.
    pub kept: Vec<&'static str>,
    /// Damaged there; the app begins with its defaults.
    pub unreadable: Vec<&'static str>,
    /// Settings that begin differently here, for example "songbook.autoStart".
    pub changed: Vec<String>,
    /// Settings the app does not have, for example "players.players[3].singerName": they come from a newer Ultrastar DJ.
    pub unknown: Vec<String>,
}

/// Copies Ultrastar DJ's settings documents into `settings_folder`, before the app loads its own. Documents that are
/// already there stay, and nothing in `dj_data_folder` ([`AppPaths::ultrastar_dj`](crate::AppPaths::ultrastar_dj)) is
/// changed. Of the library database only the history and the ratings are worth it, once there is one here:
/// [`import_ultrastar_dj_history`](crate::import_ultrastar_dj_history). [`Library`](crate::Library) scans folders it knows
/// no songs of, and the USDB catalog is synced again.
pub fn import_ultrastar_dj(dj_data_folder: &Path, settings_folder: &Path) -> Result<DjImport, StoreError> {
    let from = dj_data_folder.join("settings");
    let mut import = DjImport::default();
    copy::<AppDocument>(&from, settings_folder, &mut import)?;
    copy::<PlayersDocument>(&from, settings_folder, &mut import)?;
    copy::<OutputsDocument>(&from, settings_folder, &mut import)?;
    copy::<DisplaysDocument>(&from, settings_folder, &mut import)?;
    copy::<SourcesDocument>(&from, settings_folder, &mut import)?;
    // As on a new install: it starts with the app, and the public link is the DJ's choice.
    copy_changed(&from, settings_folder, &mut import, |songbook: SongbookDocument| SongbookDocument {
        auto_start: true,
        public_link: false,
        ..songbook
    })?;
    copy::<SavedParty>(&from, settings_folder, &mut import)?;
    copy::<MarksDocument>(&from, settings_folder, &mut import)?;
    copy::<UsdbTextsDocument>(&from, settings_folder, &mut import)?;
    copy::<DjMicConfig>(&from, settings_folder, &mut import)?;
    // The catalog is not here yet, so the first sync must fetch all of it.
    copy_changed(&from, settings_folder, &mut import, |usdb: UsdbDocument| UsdbDocument { full_sync_done: false, ..usdb })?;
    give_difficulty(&from, settings_folder, &mut import)?;
    if !import.changed.is_empty() {
        log::info!("Ultrastar DJ's settings that begin differently here: {}", import.changed.join(", "));
    }
    if !import.unknown.is_empty() {
        log::warn!("Ultrastar DJ's settings that are unknown here and stay behind: {}", import.unknown.join(", "));
    }

    Ok(import)
}

/// The difficulty for everybody, from before each player had their own, becomes that of the players who have none.
fn give_difficulty(from: &Path, to: &Path, import: &mut DjImport) -> Result<(), StoreError> {
    import.unknown.retain(|name| name != "app.difficulty");
    if !import.imported.contains(&AppDocument::NAME) || import.kept.contains(&PlayersDocument::NAME) {
        return Ok(());
    }

    let app = read_document::<Value>(&from.join("app.json"))?.unwrap_or_default();
    let Some(of_all) = old_difficulty(&app) else { return Ok(()) };
    let file = to.join("players.json");
    let copied = read_document::<PlayersDocument>(&file)?.filter(|document| !document.players.is_empty());
    let mut players = copied.unwrap_or_else(PlayersDocument::first_start);
    if players.give_difficulty(of_all) {
        write_private(&file, &serde_json::to_vec_pretty(&players)?)?;
        import.changed.push("app.difficulty".into());
    }

    Ok(())
}

fn copy<T: Document>(from: &Path, to: &Path, import: &mut DjImport) -> Result<(), StoreError> {
    copy_changed(from, to, import, |document: T| document)
}

fn copy_changed<T: Document>(
    from: &Path,
    to: &Path,
    import: &mut DjImport,
    change: impl FnOnce(T) -> T,
) -> Result<(), StoreError> {
    let file = format!("{}.json", T::NAME);
    let target = to.join(&file);
    if target.exists() {
        if from.join(&file).exists() {
            import.kept.push(T::NAME);
        }

        return Ok(());
    }

    let read = || -> Result<Option<(Value, T)>, StoreError> {
        let Some(there) = read_document::<Value>(&from.join(&file))? else { return Ok(None) };
        let document = T::deserialize(&there)?;
        Ok(Some((there, document)))
    };
    match read() {
        Ok(None) => {}
        Ok(Some((there, document))) => {
            let as_there = serde_json::to_value(&document)?;
            let here = serde_json::to_value(change(document))?;
            fs::create_dir_all(to)?;
            write_private(&target, &serde_json::to_vec_pretty(&here)?)?;
            import.imported.push(T::NAME);
            let names = here.as_object().into_iter().flatten().filter(|(name, value)| as_there.get(name) != Some(*value));
            import.changed.extend(names.map(|(name, _)| format!("{}.{name}", T::NAME)));
            find_unknown(&there, &here, T::NAME, &mut import.unknown);
        }
        Err(e) => {
            log::warn!("Ultrastar DJ's settings document {} cannot be read: {e}", T::NAME);
            import.unreadable.push(T::NAME);
        }
    }

    Ok(())
}

/// The names of what is set `there` and has no place `here`. Names only: one of the documents holds a password.
fn find_unknown(there: &Value, here: &Value, path: &str, unknown: &mut Vec<String>) {
    match (there, here) {
        (Value::Object(there), Value::Object(here)) => {
            for (name, value) in there.iter().filter(|(_, value)| !value.is_null()) {
                let path = format!("{path}.{name}");
                match here.get(name) {
                    Some(here) => find_unknown(value, here, &path, unknown),
                    None => unknown.push(path),
                }
            }
        }
        (Value::Array(there), Value::Array(here)) => {
            let pairs = there.iter().zip(here).enumerate();
            pairs.for_each(|(i, (there, here))| find_unknown(there, here, &format!("{path}[{i}]"), unknown));
        }
        _ => {}
    }
}
