use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use uk_youtube::{Installed, YtDlpUpdater, version_of};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::server::Server;

const ASSET: &str = if cfg!(target_os = "macos") { "/download/yt-dlp_macos.zip" } else { "/download/yt-dlp_linux.zip" };
const INSIDE: &str = if cfg!(target_os = "macos") { "yt-dlp_macos" } else { "yt-dlp_linux" };

/// A folder build whose program says `version`. Like the real one it needs the files next to it.
pub fn release(version: &str) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(vec![]));
    // Without the right to run: the updater has to give it.
    let options = SimpleFileOptions::default().unix_permissions(0o644);
    zip.start_file(INSIDE, options).unwrap();
    zip.write_all(b"#!/bin/sh\n[ \"$1\" = --version ] && cat \"$(dirname \"$0\")/_internal/version\"\n").unwrap();
    zip.start_file("_internal/version", options).unwrap();
    writeln!(zip, "{version}").unwrap();
    zip.finish().unwrap().into_inner()
}

/// GitHub with a newest release, and the folder for updates.
pub struct GitHub {
    pub server: Server,
    pub folder: TempDir,
}

impl GitHub {
    pub async fn with(version: &str) -> Self {
        let it = Self { server: Server::start().await, folder: TempDir::new().unwrap() };
        it.publish(version);
        it
    }

    pub fn publish(&self, version: &str) {
        self.server.put("/latest", format!(r#"{{"tag_name": "{version}", "name": "yt-dlp {version}", "assets": []}}"#));
        self.server.put(ASSET, release(version));
    }

    pub fn publish_file(&self, content: impl Into<Vec<u8>>) {
        self.server.put(ASSET, content);
    }

    pub fn updater(&self) -> YtDlpUpdater {
        let url = &self.server.url;
        YtDlpUpdater::at(self.sidecars(), &format!("{url}/latest"), &format!("{url}/download")).unwrap()
    }

    pub fn sidecars(&self) -> PathBuf {
        self.folder.path().join("sidecars")
    }

    pub fn program(&self) -> PathBuf {
        self.sidecars().join("yt-dlp/yt-dlp")
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> =
        fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[tokio::test]
async fn the_newest_version_is_the_releases_tag() {
    let github = GitHub::with("2026.12.06").await;

    assert_eq!("2026.12.06", github.updater().latest_version().await.unwrap());

    let (path, agent) = github.server.requests().remove(0);
    assert_eq!("/latest", path);
    assert!(agent.starts_with("UltimateKaraoke/"), "GitHub refuses requests without a user agent: {agent:?}");
}

#[tokio::test]
async fn an_update_replaces_the_folder_and_leaves_nothing_else() {
    let github = GitHub::with("2026.10.21").await;
    let installed = |version: &str| Installed { program: github.program(), version: version.into() };
    assert_eq!(Ok(installed("2026.10.21")), github.updater().install_latest().await);
    fs::write(github.sidecars().join("yt-dlp/of the old one"), "").unwrap();

    github.publish("2026.12.06");
    assert_eq!(Ok(installed("2026.12.06")), github.updater().install_latest().await);

    assert_eq!(Some("2026.12.06".into()), version_of(&github.program()).await);
    assert_eq!(["yt-dlp"], names_in(&github.sidecars())[..]);
    assert_eq!(["_internal", "yt-dlp"], names_in(&github.sidecars().join("yt-dlp"))[..]);
}

#[tokio::test]
async fn what_an_interrupted_update_left_does_not_matter() {
    let github = GitHub::with("2026.12.06").await;
    for left in ["yt-dlp.new", "yt-dlp.old"] {
        fs::create_dir_all(github.sidecars().join(left).join("_internal")).unwrap();
    }

    github.updater().install_latest().await.unwrap();

    assert_eq!(["yt-dlp"], names_in(&github.sidecars())[..]);
}

#[tokio::test]
async fn a_failed_update_leaves_the_version_before() {
    let github = GitHub::with("2026.10.21").await;
    github.updater().install_latest().await.unwrap();

    // Not a zip file; one whose program does not start; none at all.
    github.publish_file("<html>");
    assert!(github.updater().install_latest().await.is_err());
    github.publish_file({
        let mut zip = ZipWriter::new(Cursor::new(vec![]));
        zip.start_file(INSIDE, SimpleFileOptions::default()).unwrap();
        zip.write_all(b"#!/bin/sh\nexit 1\n").unwrap();
        zip.finish().unwrap().into_inner()
    });
    let error = github.updater().install_latest().await.unwrap_err();
    assert_eq!("The downloaded yt-dlp does not start.", error.to_string());
    github.server.remove(ASSET);
    assert!(github.updater().install_latest().await.unwrap_err().to_string().contains("404"));

    assert_eq!(Some("2026.10.21".into()), version_of(&github.program()).await);
    assert_eq!(["yt-dlp"], names_in(&github.sidecars())[..]);
}

#[tokio::test]
async fn a_program_that_does_not_start_has_no_version() {
    let folder = TempDir::new().unwrap();
    assert_eq!(None, version_of(&folder.path().join("missing")).await);
    let text = folder.path().join("text");
    fs::write(&text, "not a program").unwrap();
    assert_eq!(None, version_of(&text).await);
}
