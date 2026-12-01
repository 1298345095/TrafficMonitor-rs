//! Atomic persistence of validated taskbar appearance choices.
use super::Appearance;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub struct AppearanceStore {
    path: PathBuf,
}
impl AppearanceStore {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("taskbar-appearance.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Existing malformed or unreadable settings are retained and their path is reported.
    pub fn load(&self) -> io::Result<Appearance> {
        let load = || {
            let bytes = match fs::read(&self.path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Ok(Appearance::default());
                }
                Err(error) => return Err(error),
            };
            let value = Appearance::from_json(serde_json::from_slice(&bytes)?)?;
            value.validate()?;
            Ok(value)
        };
        load().map_err(|error| crate::history::at_path(&self.path, error))
    }
    /// # Errors
    /// A failed validation/write/flush/replace keeps the previous settings file intact.
    pub fn save(&self, value: &Appearance) -> io::Result<()> {
        value
            .validate()
            .map_err(|error| crate::history::at_path(&self.path, error))?;
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut created = false;
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            created = true;
            file.write_all(&serde_json::to_vec_pretty(value)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        })();
        if let Err(error) = result {
            if created {
                let _ = fs::remove_file(&temporary);
            }
            return Err(crate::history::at_path(&self.path, error));
        }
        Ok(())
    }
}
