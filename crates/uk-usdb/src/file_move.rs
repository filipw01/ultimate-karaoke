use std::fs::{self, File};
use std::io;
use std::path::Path;

/// Moves a file, also to another drive, and keeps when it was written. Replaces a file that is there.
pub(crate) fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => copy_and_remove(from, to),
        result => result,
    }
}

pub(crate) fn copy_and_remove(from: &Path, to: &Path) -> io::Result<()> {
    let written = fs::metadata(from)?.modified()?;
    fs::copy(from, to)?;
    File::options().write(true).open(to)?.set_modified(written)?;
    fs::remove_file(from)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;

    #[test]
    fn copy_keeps_when_the_file_was_written() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&from, "text").unwrap();
        fs::write(&to, "old").unwrap();
        let written = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        File::options().write(true).open(&from).unwrap().set_modified(written).unwrap();

        copy_and_remove(&from, &to).unwrap();

        assert!(!from.exists());
        assert_eq!("text", fs::read_to_string(&to).unwrap());
        assert_eq!(written, fs::metadata(&to).unwrap().modified().unwrap());
    }
}
