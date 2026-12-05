//! File replacement only; validation, serialization and recovery belong to each owner.
use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::Path,
};

/// Writes and syncs a same-directory temporary file before replacing the destination.
/// A failed write or replace leaves the old destination intact and drops the temporary file.
pub(crate) fn replace_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    // Default creation/Write adapters add path context that hides raw_os_error().
    // Let tempfile own naming/cleanup while native I/O retains its original errors.
    let mut temporary = tempfile::Builder::new().make_in(parent, |path| {
        OpenOptions::new().write(true).create_new(true).open(path)
    })?;
    temporary.as_file_mut().write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn replacement_preserves_unrelated_files_and_cleans_up_after_failure() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("settings.json");
        let unrelated = root.path().join("settings.old.tmp");
        fs::write(&unrelated, b"unrelated writer").unwrap();
        replace_synced(&path, b"first").unwrap();

        let lock = crate::test_support::block_replace(&path);
        let expected = fs::rename(&unrelated, &path).unwrap_err().raw_os_error();
        assert!(expected.is_some());
        let error = replace_synced(&path, b"uncommitted").unwrap_err();
        assert_eq!(error.raw_os_error(), expected);
        assert_eq!(fs::read(&path).unwrap(), b"first");
        assert_eq!(fs::read(&unrelated).unwrap(), b"unrelated writer");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);

        drop(lock);
        replace_synced(&path, b"second").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
        root.close().unwrap();
    }

    #[test]
    fn missing_parent_is_reported_without_creating_the_destination() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("missing").join("settings.json");
        let error = replace_synced(&path, b"settings").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(error.raw_os_error().is_some());
        assert!(!path.exists());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
        root.close().unwrap();
    }
}
