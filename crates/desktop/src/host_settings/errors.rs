//! Error context belongs to the import boundary; underlying filesystem codes remain recoverable.
use std::io;

#[derive(Debug, thiserror::Error)]
#[error("{context}：{source}")]
struct ImportFileError {
    context: String,
    source: io::Error,
}
pub(super) fn at_context(context: String, source: io::Error) -> io::Error {
    io::Error::new(source.kind(), ImportFileError { context, source })
}

/// Recovers an OS reason through import, parser, history and feature-store error contexts.
#[must_use]
pub fn windows_error(error: &io::Error) -> Option<i32> {
    let mut cause: &(dyn std::error::Error + 'static) = error;
    loop {
        if let Some(error) = cause.downcast_ref::<io::Error>() {
            if let Some(code) = error.raw_os_error() {
                return Some(code);
            }
            if let Some(inner) = error.get_ref() {
                cause = inner;
                continue;
            }
        }
        if let Some(error) = cause.downcast_ref::<crate::display_settings::SettingsError>() {
            return error.windows_error;
        }
        cause = cause.source()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, thiserror::Error)]
    #[error("feature save failed: {0}")]
    struct FeatureError(#[source] io::Error);

    #[test]
    fn native_codes_survive_feature_and_import_contexts() {
        let feature = io::Error::other(FeatureError(io::Error::from_raw_os_error(5)));
        let error = at_context("config.ini → appearance.json".into(), feature);
        assert_eq!(windows_error(&error), Some(5));
        assert!(error.to_string().contains("config.ini → appearance.json"));
        assert!(error.to_string().contains("feature save failed"));
    }

    #[test]
    fn parser_path_context_preserves_the_native_read_error() {
        let path = std::env::temp_dir().join(format!(
            "tm-import-missing-{}-{:?}/config.ini",
            std::process::id(),
            std::thread::current().id()
        ));
        let expected = std::fs::read(&path).unwrap_err().raw_os_error();
        let error = crate::legacy_ini::Document::read(&path).err().unwrap();
        assert_eq!(windows_error(&error), expected);
    }

    #[test]
    fn validation_errors_have_no_native_code() {
        assert_eq!(
            windows_error(&at_context(
                "selected source".into(),
                io::Error::new(io::ErrorKind::InvalidData, "invalid settings")
            )),
            None
        );
    }
}
