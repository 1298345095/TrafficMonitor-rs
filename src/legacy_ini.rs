//! Read-only INI syntax used by the pinned Lite host and skin formats.
//!
//! The compatibility rule selects the first section and prefers `key =` over `key=` even
//! when it occurs later. Ordinary INI maps discard that precedence and the ordered duplicate
//! entries needed for retained imports, so this small adapter keeps those format semantics.
//! Import outcomes, feature validation and localized reports belong to its callers.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub(crate) struct Entry {
    pub section: String,
    pub key: String,
    pub value: String,
    pub effective: bool,
}

pub(crate) struct Document {
    pub source: PathBuf,
    pub source_bytes: Vec<u8>,
    pub encoding: String,
    pub entries: Vec<Entry>,
}

impl Document {
    pub fn read(source: &Path) -> io::Result<Self> {
        let read = || -> io::Result<Self> {
            let canonical = fs::canonicalize(source)?;
            let source_bytes = fs::read(&canonical)?;
            let (text, encoding) = decode(&source_bytes)?;
            Ok(Self {
                source: canonical,
                entries: parse(&text)?,
                source_bytes,
                encoding,
            })
        };
        read().map_err(|error| {
            io::Error::new(
                error.kind(),
                ReadError {
                    path: source.to_owned(),
                    source: error,
                },
            )
        })
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|entry| entry.effective && entry.section == section && entry.key == key)
            .map(|entry| entry.value.as_str())
    }
}

fn decode(bytes: &[u8]) -> io::Result<(String, String)> {
    if let Some(bytes) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        Ok((
            std::str::from_utf8(bytes)
                .map_err(io::Error::other)?
                .to_owned(),
            "UTF-8 BOM".into(),
        ))
    } else if bytes.is_ascii() {
        Ok((
            String::from_utf8(bytes.to_vec()).map_err(io::Error::other)?,
            "ASCII (ACP compatible)".into(),
        ))
    } else {
        decode_ansi(bytes)
    }
}

fn parse(text: &str) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut section = String::new();
    let mut offset = 0;
    for (index, raw_line) in text.split_inclusive('\n').enumerate() {
        let line_offset = offset;
        offset += raw_line.len();
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().into();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(io::Error::other(format!(
                "第 {} 行不是 section 或 key=value",
                index + 1
            )));
        };
        if section.is_empty() || key.trim().is_empty() {
            return Err(io::Error::other(format!("第 {} 行缺少节或键名", index + 1)));
        }
        let effective = key_line(text, &section, key.trim()) == Some(line_offset);
        let value = value.trim();
        let value = value.strip_prefix(['\"', '$']).unwrap_or(value);
        let value = value.strip_suffix(['\"', '$']).unwrap_or(value);
        entries.push(Entry {
            section: section.clone(),
            key: key.trim().into(),
            value: value.into(),
            effective,
        });
    }
    if entries.is_empty() {
        return Err(io::Error::other("配置没有可导入的设置"));
    }
    Ok(entries)
}

/// Fixed Lite `IniHelper::_GetString` searches the first matching section for
/// newline+key+' ' before trying newline+key+'=', regardless of their line order.
fn key_line(text: &str, section: &str, key: &str) -> Option<usize> {
    let marker = format!("[{section}]");
    let start = text.find(&marker)?;
    let after_header = start + marker.len();
    let end = text[after_header..]
        .find("\n[")
        .map_or(text.len(), |offset| after_header + offset + 1);
    for separator in [' ', '='] {
        if let Some(offset) = text[start..].find(&format!("\n{key}{separator}")) {
            let newline = start + offset;
            if newline < end {
                return Some(newline + 1);
            }
        }
    }
    None
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "bounded Windows ANSI-to-UTF16 decoding matches the original reader"
)]
fn decode_ansi(bytes: &[u8]) -> io::Result<(String, String)> {
    use windows::Win32::Globalization::{GetACP, MB_ERR_INVALID_CHARS, MultiByteToWideChar};
    // SAFETY: both conversion calls borrow live bounded slices. The first computes
    // the destination length before allocation; the OS codepage query has no pointers.
    unsafe {
        let codepage = GetACP();
        let length = MultiByteToWideChar(codepage, MB_ERR_INVALID_CHARS, bytes, None);
        if length == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut wide = vec![0; usize::try_from(length).map_err(io::Error::other)?];
        if MultiByteToWideChar(codepage, MB_ERR_INVALID_CHARS, bytes, Some(&mut wide)) != length {
            return Err(io::Error::last_os_error());
        }
        Ok((
            String::from_utf16(&wide).map_err(io::Error::other)?,
            format!("Windows ACP {codepage}（无 BOM，与原版读取规则一致）"),
        ))
    }
}

// The pure format tests can run without a Windows codepage. Production reads use the
// system ACP above, including for byte sequences that also happen to be valid UTF-8.
#[cfg(not(windows))]
fn decode_ansi(_bytes: &[u8]) -> io::Result<(String, String)> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Windows ACP decoding requires Windows",
    ))
}

#[derive(Debug)]
struct ReadError {
    path: PathBuf,
    source: io::Error,
}
impl std::fmt::Display for ReadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}：{}", self.path.display(), self.source)
    }
}
impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(text: &str) -> Document {
        Document {
            source: PathBuf::new(),
            source_bytes: text.as_bytes().to_vec(),
            encoding: String::new(),
            entries: parse(text).unwrap(),
        }
    }

    #[test]
    fn spacing_priority_and_first_section_are_independent_of_entry_order() {
        let ini = document(
            "[config]\nkey=first\nkey = preferred\nkey = repeated\n[config]\nkey = later section\n",
        );
        assert_eq!(ini.get("config", "key"), Some("preferred"));
        assert_eq!(ini.entries.len(), 4);
        assert_eq!(
            ini.entries
                .iter()
                .map(|entry| entry.effective)
                .collect::<Vec<_>>(),
            [false, true, false, false]
        );
        assert_eq!(ini.entries[0].value, "first");
        assert_eq!(ini.entries[3].value, "later section");
    }

    #[test]
    fn whitespace_and_case_retain_the_original_lookup_semantics() {
        let ini = document(
            "[config]\n key=indented\nkey\t=tab\nKey=uppercase\nkey=exact\nother = value\n",
        );
        assert_eq!(ini.get("config", "key"), Some("exact"));
        assert_eq!(ini.get("config", "Key"), Some("uppercase"));
        assert_eq!(ini.get("CONFIG", "key"), None);
        assert!(!ini.entries[0].effective);
        assert!(!ini.entries[1].effective);
    }

    #[test]
    fn a_spaced_key_in_a_later_section_does_not_shadow_the_first_section() {
        let ini = document("[first]\nkey=selected\n[second]\nkey = later\n");
        assert_eq!(ini.get("first", "key"), Some("selected"));
        assert_eq!(ini.get("second", "key"), Some("later"));
    }

    #[test]
    fn quotes_dollars_crlf_and_final_line_are_preserved() {
        let ini = document(
            "; retained source comment\r\n[skin]\r\nname = \"with spaces\"\r\nlabel=$upload=$\r\nempty=\"\"\r\nfinal=value",
        );
        assert_eq!(ini.get("skin", "name"), Some("with spaces"));
        assert_eq!(ini.get("skin", "label"), Some("upload="));
        assert_eq!(ini.get("skin", "empty"), Some(""));
        assert_eq!(ini.get("skin", "final"), Some("value"));
    }

    #[test]
    fn malformed_and_empty_documents_keep_precise_line_errors() {
        for (source, expected) in [
            ("[a]\nmalformed\n", "第 2 行不是 section 或 key=value"),
            ("key=value\n", "第 1 行缺少节或键名"),
            ("[a]\n=value\n", "第 2 行缺少节或键名"),
            ("# comment\n[a]\n", "配置没有可导入的设置"),
        ] {
            assert_eq!(parse(source).err().unwrap().to_string(), expected);
        }
    }

    #[test]
    fn explicit_bom_decodes_unicode_and_invalid_utf8_is_rejected() {
        let mut bytes = vec![0xef, 0xbb, 0xbf];
        bytes.extend_from_slice("[skin]\nname=皮肤\n".as_bytes());
        let (text, encoding) = decode(&bytes).unwrap();
        assert_eq!(document(&text).get("skin", "name"), Some("皮肤"));
        assert_eq!(encoding, "UTF-8 BOM");
        assert!(decode(&[0xef, 0xbb, 0xbf, 0xff]).is_err());
        assert_eq!(decode(b"[a]\nk=v").unwrap().1, "ASCII (ACP compatible)");
    }

    #[test]
    fn read_freezes_original_bytes_and_values_after_source_changes() {
        let path = std::env::temp_dir().join(format!(
            "tm-ini-snapshot-{}-{:?}.ini",
            std::process::id(),
            std::thread::current().id()
        ));
        let bytes = b"[config]\nvalue=original\nvalue = selected\n";
        fs::write(&path, bytes).unwrap();
        let ini = Document::read(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(ini.source, fs::canonicalize(&path).unwrap());
        assert_eq!(ini.encoding, "ASCII (ACP compatible)");
        fs::write(&path, b"[config]\nvalue=changed\n").unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(ini.source_bytes, bytes);
        assert_eq!(ini.get("config", "value"), Some("selected"));
    }

    #[test]
    fn read_errors_retain_the_path_and_native_error_as_a_source() {
        use std::error::Error;
        let path = std::env::temp_dir().join(format!(
            "tm-missing-ini-{}-{:?}/config.ini",
            std::process::id(),
            std::thread::current().id()
        ));
        let native_code = fs::read(&path).unwrap_err().raw_os_error();
        let error = Document::read(&path).err().unwrap();
        assert!(error.to_string().contains("config.ini"));
        let context = error
            .get_ref()
            .unwrap()
            .downcast_ref::<ReadError>()
            .unwrap();
        let source = context
            .source()
            .unwrap()
            .downcast_ref::<io::Error>()
            .unwrap();
        assert_eq!(source.raw_os_error(), native_code);
    }
}
