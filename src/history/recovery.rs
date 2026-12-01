//! One previous committed snapshot, never a second contribution to traffic totals.
use super::{HISTORY_BACKUP_FILE, HistoryDays, LegacyHistoryImport, at_path, decode};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) struct Loaded {
    pub days: HistoryDays,
    pub imported: Option<LegacyHistoryImport>,
    pub notice: Option<String>,
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(at_path(path, error)),
    }
}

pub(super) fn load(path: &Path) -> io::Result<Loaded> {
    let primary = read(path)?;
    let primary_error = if let Some(bytes) = &primary {
        match decode(bytes) {
            Ok((days, imported)) => {
                return Ok(Loaded {
                    days,
                    imported,
                    notice: None,
                });
            }
            Err(error) if error.kind() == io::ErrorKind::Unsupported => return Err(error),
            Err(error) => Some(error),
        }
    } else {
        None
    };
    let backup_path = path.with_file_name(HISTORY_BACKUP_FILE);
    let Some(backup) = read(&backup_path)? else {
        return primary_error.map_or_else(
            || {
                Ok(Loaded {
                    days: HistoryDays::new(),
                    imported: None,
                    notice: None,
                })
            },
            Err,
        );
    };
    let (days, imported) = decode(&backup).map_err(|error| at_path(&backup_path, error))?;
    let mut notice = crate::localization::format(
        "ui.history_restored_from_backup",
        &[&backup_path.display().to_string()],
    );
    if let Some(bytes) = primary {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let preserved = path.with_file_name(format!("host-traffic.json.corrupt-{stamp}"));
        create_synced(&preserved, &bytes).map_err(|error| at_path(&preserved, error))?;
        notice.push('\n');
        notice.push_str(&crate::localization::format(
            "ui.the_damaged_original_was_preserved",
            &[&preserved.display().to_string()],
        ));
    }
    replace(path, &backup)?;
    Ok(Loaded {
        days,
        imported,
        notice: Some(notice),
    })
}

pub(super) fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(previous) = read(path)? {
        // Only an already committed, validated snapshot can become the recovery copy.
        decode(&previous)?;
        let backup = path.with_file_name(HISTORY_BACKUP_FILE);
        replace(&backup, &previous).map_err(|error| at_path(&backup, error))?;
    }
    replace(path, bytes)
}

fn create_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result
}

fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension(format!(
        "{}.{}.tmp",
        path.extension().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    create_synced(&temporary, bytes)?;
    let result = fs::rename(&temporary, path);
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
