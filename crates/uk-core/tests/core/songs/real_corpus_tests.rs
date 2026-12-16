use std::path::{Path, PathBuf};

use uk_core::songs::chart_text;
use uk_core::songs::ultrastar_parser::{parse_notes, parse_song};

/// Parses every real .txt under $ULTRASTAR_SONGS (skipped when unset) — a corpus smoke test.
#[test]
fn every_txt_in_corpus_parses_with_notes() {
    let Some(root) = std::env::var_os("ULTRASTAR_SONGS").map(PathBuf::from).filter(|root| root.is_dir()) else { return };

    let mut files = Vec::new();
    collect_txt_files(&root, &mut files);
    let mut problems = Vec::new();
    for txt in &files {
        let name = txt.to_string_lossy();
        let text = chart_text::decode(&std::fs::read(txt).unwrap());
        let Some(song) = parse_song(&name, "corpus", &text) else {
            problems.push(format!("{name}: no title/artist"));
            continue;
        };

        if parse_notes(&text).iter().all(|t| t.all_notes().next().is_none()) {
            problems.push(format!("{name}: no notes"));
        }

        if !song.has_local_audio() && !song.has_local_video() && !song.has_youtube() {
            problems.push(format!("{name}: no media reference"));
        }
    }

    assert!(!files.is_empty(), "corpus is empty");
    assert!(problems.is_empty(), "{} of {} files:\n{}", problems.len(), files.len(), problems.join("\n"));
}

fn collect_txt_files(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
        if entry.is_dir() {
            collect_txt_files(&entry, files);
        } else if entry.extension().is_some_and(|e| e == "txt") {
            files.push(entry);
        }
    }
}
