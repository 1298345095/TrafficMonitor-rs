//! One desktop language choice, applied on the next application start.
mod native;
pub use native::system_language;
use serde::Serialize;
use serde_json::json;
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LanguageSettings {
    requested: String,
    legacy_alias: Option<String>,
}
impl Default for LanguageSettings {
    fn default() -> Self {
        Self {
            requested: "system".into(),
            legacy_alias: None,
        }
    }
}
impl LanguageSettings {
    /// # Errors
    /// Rejects malformed language choices without changing saved preferences.
    pub fn for_language(language: &str) -> io::Result<Self> {
        if language.is_empty()
            || language.len() > 64
            || !language.split('-').all(|part| {
                !part.is_empty()
                    && part.len() <= 8
                    && part.bytes().all(|c| c.is_ascii_alphanumeric())
            })
        {
            return Err(io::Error::other("语言标记格式无效。"));
        }
        Ok(Self {
            requested: language.into(),
            legacy_alias: None,
        })
    }
    #[must_use]
    pub fn requested(&self) -> &str {
        &self.requested
    }
    #[must_use]
    pub fn legacy_alias(&self) -> Option<&str> {
        self.legacy_alias.as_deref()
    }
    /// Reads the fixed host's tag|display name|translator preference without discarding it.
    /// # Errors
    /// Rejects malformed tags and embedded NUL; the import snapshot can retain the original.
    pub fn from_legacy(raw: &str) -> io::Result<Self> {
        if raw.contains('\0') {
            return Err(io::Error::other("原版语言设置包含无效字符。"));
        }
        let tag = raw.split('|').next().unwrap_or("").trim();
        let mut settings = if tag.is_empty() || tag == "0" {
            Self::default()
        } else {
            Self::for_language(tag)?
        };
        settings.legacy_alias = Some(raw.into());
        Ok(settings)
    }
}

pub struct LanguageStore {
    path: PathBuf,
}
impl LanguageStore {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("language-settings.json"),
        }
    }
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
    /// # Errors
    /// Reports the independent setting path and its read, version or validation failure.
    pub fn load(&self) -> io::Result<LanguageSettings> {
        let read = || {
            let bytes = match fs::read(&self.path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Ok(LanguageSettings::default());
                }
                Err(error) => return Err(error),
            };
            let value: serde_json::Value = serde_json::from_slice(&bytes)?;
            if value["version"] != 1 {
                return Err(io::Error::other("不支持的语言设置版本。"));
            }
            let mut settings = LanguageSettings::for_language(
                value["language"]
                    .as_str()
                    .ok_or_else(|| io::Error::other("缺少语言选择。"))?,
            )?;
            settings.legacy_alias = match &value["legacy_alias"] {
                serde_json::Value::Null => None,
                serde_json::Value::String(alias) if !alias.contains('\0') => Some(alias.clone()),
                _ => return Err(io::Error::other("原版语言别名格式无效。")),
            };
            Ok(settings)
        };
        read().map_err(|error: io::Error| {
            io::Error::other(format!("{}：{error}", self.path.display()))
        })
    }
    /// # Errors
    /// Reports failed durable writes; an unsuccessful save preserves the previous choice.
    pub fn save(&self, settings: &LanguageSettings) -> io::Result<()> {
        let temporary = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut created = false;
        let mut write = || -> io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            created = true;
            file.write_all(&serde_json::to_vec_pretty(&json!({"version":1,"language":settings.requested,"legacy_alias":settings.legacy_alias}))?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &self.path)
        };
        write().map_err(|error| {
            if created {
                let _ = fs::remove_file(&temporary);
            }
            io::Error::other(format!("{}：{error}", self.path.display()))
        })
    }
}

#[path = "localization/resources.rs"]
#[allow(
    dead_code,
    reason = "the same resource validator also runs in build.rs and tests"
)]
mod resources;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackReason {
    MissingLanguage,
    MissingTranslation,
    InvalidFormat,
}

pub struct LocalizedText<'a> {
    pub text: Cow<'a, str>,
    pub fallback: Option<FallbackReason>,
}

/// An immutable view of rust-i18n's embedded messages for one startup language.
/// Owned templates preserve the existing borrowed-text API used by native window callbacks.
pub struct Catalog {
    language: &'static str,
    missing_language: bool,
    translations: BTreeMap<String, String>,
}
impl Catalog {
    /// Builds a startup-language view of the embedded rust-i18n messages.
    /// # Panics
    /// Panics if the compiled backend has no Chinese base resource, a build invariant.
    #[must_use]
    pub fn new(language: &str) -> Self {
        let tag = language.to_ascii_lowercase();
        let english = tag == "en" || tag.starts_with("en-");
        let chinese = matches!(tag.as_str(), "zh" | "zh-cn" | "zh-hans");
        let language = if english { "en-US" } else { "zh-CN" };
        let translations = crate::_rust_i18n_backend()
            .messages_for_locale("zh-CN")
            .expect("compiled Chinese resource")
            .into_iter()
            .map(|(id, _)| {
                let translated = rust_i18n::t!(id.as_ref(), locale = language).into_owned();
                (id.into_owned(), translated)
            })
            .collect();
        Self {
            language,
            missing_language: !english && !chinese,
            translations,
        }
    }
    #[must_use]
    pub const fn language(&self) -> &str {
        self.language
    }

    #[must_use]
    pub fn lookup<'a>(&'a self, id: &'a str) -> LocalizedText<'a> {
        let (text, fallback) = self.resolve(id);
        LocalizedText {
            text: Cow::Borrowed(text),
            fallback,
        }
    }
    fn resolve<'a>(&'a self, id: &'a str) -> (&'a str, Option<FallbackReason>) {
        if let Some(text) = self.translations.get(id) {
            return (
                text,
                self.missing_language
                    .then_some(FallbackReason::MissingLanguage),
            );
        }
        if id.is_empty() || id.starts_with("ui.") {
            return (
                &self.translations["ui.missing_interface_text"],
                Some(FallbackReason::MissingTranslation),
            );
        }
        // Neutral text (units, already localized labels) is never interpreted as a message ID.
        (id, None)
    }
    #[must_use]
    pub fn format<'a>(&'a self, id: &'a str, arguments: &[&str]) -> LocalizedText<'a> {
        let resolved = self.lookup(id);
        let Ok(fields) = resources::parameters(&resolved.text) else {
            return self.invalid_arguments();
        };
        if fields.iter().any(|index| *index >= arguments.len()) {
            return self.invalid_arguments();
        }
        let names: Vec<_> = (0..arguments.len())
            .map(|index| format!("arg{index}"))
            .collect();
        let patterns: Vec<_> = names.iter().map(String::as_str).collect();
        let values: Vec<_> = arguments.iter().map(|value| (*value).to_owned()).collect();
        LocalizedText {
            text: Cow::Owned(rust_i18n::replace_patterns(
                &resolved.text,
                &patterns,
                &values,
            )),
            fallback: resolved.fallback,
        }
    }
    fn invalid_arguments(&self) -> LocalizedText<'_> {
        LocalizedText {
            text: Cow::Borrowed(&self.translations["ui.invalid_message_arguments"]),
            fallback: Some(FallbackReason::InvalidFormat),
        }
    }
    /// Compatibility boundary for canonical Chinese statuses retained in old import receipts.
    /// New UI messages use stable IDs; raw errors and user data are passed through unchanged.
    #[must_use]
    pub fn legacy_status<'a>(&'a self, source: &'a str) -> LocalizedText<'a> {
        let translated = chinese_catalog()
            .translations
            .iter()
            .find(|(_, chinese)| chinese.as_str() == source)
            .and_then(|(id, _)| self.translations.get(id));
        LocalizedText {
            text: Cow::Borrowed(translated.map_or(source, String::as_str)),
            fallback: if self.missing_language {
                Some(FallbackReason::MissingLanguage)
            } else if translated.is_none() {
                Some(FallbackReason::MissingTranslation)
            } else {
                None
            },
        }
    }
}

pub struct LanguageSession {
    settings: LanguageSettings,
    catalog: Catalog,
}
impl LanguageSession {
    /// Keeps all UI usable when startup preferences/resources cannot be read.
    #[must_use]
    pub fn chinese_fallback() -> Self {
        Self {
            settings: LanguageSettings::default(),
            catalog: Catalog::new("zh-CN"),
        }
    }
    /// Starts an immutable language session; saving a new preference does not modify it.
    /// # Errors
    /// Reports unreadable or unsupported independent preferences.
    pub fn start(store: &LanguageStore, system_language: &str) -> io::Result<Self> {
        let settings = store.load()?;
        let requested = if settings.requested == "system" {
            system_language
        } else {
            settings.requested()
        };
        let catalog = Catalog::new(requested);
        Ok(Self { settings, catalog })
    }
    #[must_use]
    pub fn settings(&self) -> &LanguageSettings {
        &self.settings
    }
    #[must_use]
    pub fn language(&self) -> &str {
        self.catalog.language()
    }
    #[must_use]
    pub fn text<'a>(&'a self, source: &'a str) -> Cow<'a, str> {
        self.catalog.lookup(source).text
    }
}

static ACTIVE: OnceLock<LanguageSession> = OnceLock::new();
static DEFAULT: OnceLock<Catalog> = OnceLock::new();

/// Sets the immutable locale before creating any application window.
/// # Errors
/// Rejects a second initialization; saving a pending choice must wait for a fresh process.
pub fn initialize(session: LanguageSession) -> io::Result<()> {
    ACTIVE
        .set(session)
        .map_err(|_| io::Error::other("界面语言已经初始化；新选择将在下次启动生效。"))?;
    rust_i18n::set_locale(active_catalog().language());
    Ok(())
}
fn chinese_catalog() -> &'static Catalog {
    DEFAULT.get_or_init(|| Catalog::new("zh-CN"))
}
fn active_catalog() -> &'static Catalog {
    ACTIVE
        .get()
        .map_or_else(chinese_catalog, |session| &session.catalog)
}
/// Resolves an application-owned stable message ID. Never pass user/skin data here.
#[must_use]
pub fn text(source: &'static str) -> &'static str {
    active_catalog().resolve(source).0
}
#[must_use]
pub fn lookup(id: &str) -> LocalizedText<'_> {
    active_catalog().lookup(id)
}
/// Resolves retained application-owned status phrases without interpreting braces in raw errors.
/// User values, paths and labels must remain outside this translation boundary.
#[must_use]
pub fn legacy_status(source: &str) -> LocalizedText<'_> {
    active_catalog().legacy_status(source)
}
#[must_use]
pub fn format(source: &str, arguments: &[&str]) -> String {
    active_catalog().format(source, arguments).text.into_owned()
}
#[must_use]
pub fn is_chinese() -> bool {
    active_catalog().language() == "zh-CN"
}
#[must_use]
pub fn active_language() -> &'static str {
    active_catalog().language
}
