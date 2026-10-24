//! One desktop language choice, applied on the next application start.
mod native;
pub use native::system_language;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallbackReason {
    MissingLanguage,
    MissingTranslation,
    InvalidFormat,
    InvalidResource,
}

pub struct LocalizedText<'a> {
    pub text: Cow<'a, str>,
    pub fallback: Option<FallbackReason>,
}

pub struct Catalog {
    language: &'static str,
    missing_language: bool,
    translations: BTreeMap<String, String>,
    diagnostic: Option<String>,
}
impl Catalog {
    #[must_use]
    pub fn new(language: &str) -> Self {
        let tag = language.to_ascii_lowercase();
        let english = tag == "en" || tag.starts_with("en-");
        let chinese = matches!(tag.as_str(), "zh" | "zh-cn" | "zh-hans");
        let mut catalog = Self {
            language: if english { "en-US" } else { "zh-CN" },
            missing_language: !english && !chinese,
            translations: BTreeMap::new(),
            diagnostic: None,
        };
        if english {
            match Self::from_json("en-US", include_str!("localization/english.json")) {
                Ok(english) => return english,
                Err(error) => catalog.diagnostic = Some(error.to_string()),
            }
        }
        catalog
    }
    /// Parses one built-in-style resource without doing I/O or touching the active session.
    /// # Errors
    /// Reports malformed resources or a mismatched language/version; callers can keep Chinese.
    pub fn from_json(language: &str, resource: &str) -> io::Result<Self> {
        #[derive(Deserialize)]
        struct Resource {
            version: u32,
            language: String,
            entries: BTreeMap<String, String>,
        }
        let parsed: Resource = serde_json::from_str(resource)
            .map_err(|error| io::Error::other(format!("语言资源格式无效：{error}")))?;
        if parsed.version != 1 || parsed.language != language {
            return Err(io::Error::other("语言资源版本或标记不匹配。"));
        }
        let language = match language {
            "en-US" => "en-US",
            "zh-CN" => "zh-CN",
            _ => return Err(io::Error::other("尚未提供此语言资源。")),
        };
        Ok(Self {
            language,
            missing_language: false,
            translations: parsed.entries,
            diagnostic: None,
        })
    }
    #[must_use]
    pub const fn language(&self) -> &str {
        self.language
    }
    #[must_use]
    pub fn diagnostic(&self) -> Option<&str> {
        self.diagnostic.as_deref()
    }
    #[must_use]
    pub fn lookup<'a>(&'a self, source: &'a str) -> LocalizedText<'a> {
        let (text, fallback) = self.resolve(source);
        LocalizedText {
            text: Cow::Borrowed(text),
            fallback,
        }
    }
    fn resolve<'a>(&'a self, source: &'a str) -> (&'a str, Option<FallbackReason>) {
        if source.is_empty() {
            return ("缺少界面文字", Some(FallbackReason::MissingTranslation));
        }
        if self.missing_language {
            return (source, Some(FallbackReason::MissingLanguage));
        }
        if self.diagnostic.is_some() {
            return (source, Some(FallbackReason::InvalidResource));
        }
        if self.language == "zh-CN" || source.is_ascii() {
            return (source, None);
        }
        self.translations
            .get(source)
            .filter(|text| !text.is_empty())
            .map_or(
                (source, Some(FallbackReason::MissingTranslation)),
                |translated| (translated.as_str(), None),
            )
    }
    #[must_use]
    pub fn format<'a>(&self, source: &'a str, arguments: &[&str]) -> LocalizedText<'a> {
        let Some((chinese, source_fields)) = expand(source, arguments) else {
            return LocalizedText {
                text: Cow::Borrowed("界面文字格式无效"),
                fallback: Some(FallbackReason::InvalidFormat),
            };
        };
        let resolved = self.lookup(source);
        if resolved.fallback.is_some() {
            return LocalizedText {
                text: Cow::Owned(chinese),
                fallback: resolved.fallback,
            };
        }
        match expand(&resolved.text, arguments) {
            Some((text, fields)) if fields == source_fields => LocalizedText {
                text: Cow::Owned(text),
                fallback: None,
            },
            _ => LocalizedText {
                text: Cow::Owned(chinese),
                fallback: Some(FallbackReason::InvalidFormat),
            },
        }
    }
}

fn expand(template: &str, arguments: &[&str]) -> Option<(String, BTreeSet<usize>)> {
    let mut output = String::new();
    let mut fields = BTreeSet::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                output.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                output.push('}');
            }
            '{' => {
                let mut digits = String::new();
                loop {
                    match chars.next()? {
                        '}' => break,
                        digit if digit.is_ascii_digit() => digits.push(digit),
                        _ => return None,
                    }
                }
                let field = digits.parse::<usize>().ok()?;
                output.push_str(arguments.get(field)?);
                fields.insert(field);
            }
            '}' => return None,
            other => output.push(other),
        }
    }
    Some((output, fields))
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
        .map_err(|_| io::Error::other("界面语言已经初始化；新选择将在下次启动生效。"))
}
fn active_catalog() -> &'static Catalog {
    ACTIVE.get().map_or_else(
        || DEFAULT.get_or_init(|| Catalog::new("zh-CN")),
        |session| &session.catalog,
    )
}
/// Resolves only an application-owned built-in source phrase. Never pass user/skin data here.
#[must_use]
pub fn text(source: &'static str) -> &'static str {
    active_catalog().resolve(source).0
}
/// Resolves retained application-owned status phrases without interpreting braces in raw errors.
/// User values, paths and labels must remain outside this translation boundary.
#[must_use]
pub fn lookup(source: &str) -> LocalizedText<'_> {
    active_catalog().lookup(source)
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
