//! Explicit one-shot read-only taskbar metadata collection; never part of desktop startup.
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io,
    path::{Path, PathBuf},
};
use traffic_monitor_rs::localization as l10n;
#[path = "native11_probe/model.rs"]
mod model;
#[path = "native11_probe/native.rs"]
mod native;
#[path = "native11_probe/walk.rs"]
mod walk;

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Help,
    Observed,
    Partial,
}
fn main() {
    let result = run(std::env::args_os().skip(1), native::capture);
    match result {
        Ok(Outcome::Help) => println!(
            "{}",
            l10n::text(
                "ui.usage_native11_taskbar_probe_collect_output_external_absolute_path_json_read_only_never"
            )
        ),
        Ok(Outcome::Observed) => {}
        Ok(Outcome::Partial) => std::process::exit(2),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    }
}
fn run(
    arguments: impl IntoIterator<Item = OsString>,
    capture: impl FnOnce(&mut File) -> io::Result<Outcome>,
) -> io::Result<Outcome> {
    let arguments: Vec<_> = arguments.into_iter().collect();
    if arguments.is_empty() || arguments == [OsString::from("--help")] {
        return Ok(Outcome::Help);
    }
    let mut collect = false;
    let mut output = None;
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--collect") if !collect => collect = true,
            Some("--output") if output.is_none() => {
                output = Some(PathBuf::from(arguments.next().ok_or_else(|| {
                    io::Error::other(l10n::text("ui.explicit_collection_consent_and_an_external_absolute_output_path_are_required"))
                })?));
            }
            _ => {
                return Err(io::Error::other(l10n::text(
                    "ui.explicit_collection_consent_and_an_external_absolute_output_path_are_required",
                )));
            }
        }
    }
    let output = output
        .filter(|path| collect && path.is_absolute())
        .ok_or_else(|| {
            io::Error::other(l10n::text(
                "ui.explicit_collection_consent_and_an_external_absolute_output_path_are_required",
            ))
        })?;
    let directory = output
        .parent()
        .ok_or_else(|| io::Error::other(l10n::text("ui.the_output_directory_is_unavailable")))?
        .canonicalize()?;
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    if directory.starts_with(workspace) {
        return Err(io::Error::other(l10n::text(
            "ui.the_observation_must_be_written_outside_the_source_workspace",
        )));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    capture(&mut file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        ffi::OsString,
        fs,
        sync::atomic::{AtomicBool, Ordering},
    };
    #[test]
    fn help_missing_consent_and_existing_output_never_query_the_host() {
        let called = AtomicBool::new(false);
        let capture = |_: &mut std::fs::File| {
            called.store(true, Ordering::Relaxed);
            Ok(Outcome::Observed)
        };
        assert!(matches!(
            run([OsString::from("--help")], capture).unwrap(),
            Outcome::Help
        ));
        assert_eq!(run([], capture).unwrap(), Outcome::Help);
        assert!(
            run(
                [
                    OsString::from("--collect"),
                    OsString::from("--output"),
                    OsString::from("relative.json")
                ],
                capture
            )
            .is_err()
        );
        let path =
            std::env::temp_dir().join(format!("tm-native11-cli-{}.json", std::process::id()));
        fs::write(&path, b"original").unwrap();
        assert!(
            run(
                [OsString::from("--output"), path.clone().into_os_string()],
                capture
            )
            .is_err()
        );
        assert!(
            run(
                [
                    OsString::from("--collect"),
                    OsString::from("--output"),
                    path.clone().into_os_string()
                ],
                capture
            )
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), b"original");
        assert!(!called.load(Ordering::Relaxed));
        fs::remove_file(path).unwrap();
    }
}
