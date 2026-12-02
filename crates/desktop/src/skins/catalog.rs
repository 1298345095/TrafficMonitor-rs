//! Original skin folders shipped beside the desktop executable.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Lists packaged skins without loading their images or changing user preferences.
/// # Errors
/// Reports unreadable application directories; an absent skins folder is an empty list.
pub fn bundled_skins() -> io::Result<Vec<PathBuf>> {
    let executable = std::env::current_exe()?;
    let directory = executable
        .parent()
        .ok_or_else(|| io::Error::other("Missing executable directory"))?;
    let skins = discover(&directory.join("skins"))?;
    // Development binaries live in Cargo's target tree, outside the distributable resources.
    #[cfg(debug_assertions)]
    if skins.is_empty() {
        return discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins"));
    }
    Ok(skins)
}

fn discover(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut skins = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir()
            && (path.join("skin.xml").is_file() || path.join("skin.ini").is_file())
        {
            skins.push(fs::canonicalize(path)?);
        }
    }
    skins.sort();
    Ok(skins)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        display_settings::DisplaySettings,
        skins::{LegacySkin, SkinSettings},
    };

    #[test]
    fn all_original_bundled_skins_load_in_both_layouts() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skins");
        let skins = discover(&directory).unwrap();
        assert_eq!(skins.len(), 15);
        let names: Vec<_> = skins
            .iter()
            .map(|skin| skin.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        for expected in ["0默认皮肤", "默认皮肤2", "皮肤10（竖排）", "xml_test"] {
            assert!(names.iter().any(|name| name == expected));
        }
        assert_eq!(
            discover(&directory.join("missing")).unwrap(),
            Vec::<PathBuf>::new()
        );
        let content = DisplaySettings::default().content(None);
        for directory in skins {
            let skin = LegacySkin::read(&directory)
                .unwrap_or_else(|error| panic!("{}: {error}", directory.display()));
            for large in [false, true] {
                let settings = SkinSettings {
                    directory: Some(directory.clone()),
                    large,
                    ..Default::default()
                };
                assert!(skin.layout(large).width > 0 && skin.layout(large).height > 0);
                assert!(!skin.text(&content, &settings).is_empty());
                if skin.png {
                    let rendered = skin.render_png(&content, &settings, 96).unwrap();
                    assert_eq!(
                        (rendered.width, rendered.height),
                        (skin.layout(large).width, skin.layout(large).height)
                    );
                }
            }
        }
    }
}
