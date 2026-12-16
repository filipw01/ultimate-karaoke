use std::fs;
use std::io::Write;
use std::path::Path;

use uk_core::players::DjMicConfig;
use uk_core::queue::SavedParty;
use uk_core::songs::StoreError;

use crate::documents::{
    AppDocument, DisplaysDocument, Document, MarksDocument, OutputsDocument, PlayersDocument, SongbookDocument, SourcesDocument,
    UsdbDocument, UsdbTextsDocument,
};
use crate::settings_store::{read_document, write_atomically};

/// What an import did, by document name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DjImport {
    pub imported: Vec<&'static str>,
    /// Already here, so left as they are.
    pub kept: Vec<&'static str>,
    /// Damaged there; the app begins with its defaults.
    pub unreadable: Vec<&'static str>,
}

/// Copies Ultrastar DJ's settings documents into `settings_folder`, before the app loads its own. Documents that are
/// already there stay, and nothing in `dj_data_folder` ([`AppPaths::ultrastar_dj`](crate::AppPaths::ultrastar_dj)) is
/// changed. The library database is not taken over: [`Library`](crate::Library) scans folders it knows no songs of, and
/// the USDB catalog is synced again.
pub fn import_ultrastar_dj(dj_data_folder: &Path, settings_folder: &Path) -> Result<DjImport, StoreError> {
    let from = dj_data_folder.join("settings");
    let mut import = DjImport::default();
    copy::<AppDocument>(&from, settings_folder, &mut import)?;
    copy::<PlayersDocument>(&from, settings_folder, &mut import)?;
    copy::<OutputsDocument>(&from, settings_folder, &mut import)?;
    copy::<DisplaysDocument>(&from, settings_folder, &mut import)?;
    copy::<SourcesDocument>(&from, settings_folder, &mut import)?;
    copy::<SongbookDocument>(&from, settings_folder, &mut import)?;
    copy::<SavedParty>(&from, settings_folder, &mut import)?;
    copy::<MarksDocument>(&from, settings_folder, &mut import)?;
    copy::<UsdbTextsDocument>(&from, settings_folder, &mut import)?;
    copy::<DjMicConfig>(&from, settings_folder, &mut import)?;
    // The catalog is not here yet, so the first sync must fetch all of it.
    copy_changed(&from, settings_folder, &mut import, |usdb: UsdbDocument| UsdbDocument { full_sync_done: false, ..usdb })?;
    Ok(import)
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

    match read_document::<T>(&from.join(&file)) {
        Ok(None) => {}
        Ok(Some(document)) => {
            let json = serde_json::to_vec_pretty(&change(document))?;
            fs::create_dir_all(to)?;
            write_atomically(&target, |file| file.write_all(&json))?;
            import.imported.push(T::NAME);
        }
        Err(e) => {
            log::warn!("Ultrastar DJ's settings document {} cannot be read: {e}", T::NAME);
            import.unreadable.push(T::NAME);
        }
    }

    Ok(())
}
