#![allow(
    unsafe_code,
    reason = "read-only user UI language and bounded locale-name conversion"
)]
use std::io;
use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};

/// Reads the Windows UI language without modifying thread/process/system language settings.
/// # Errors
/// Reports failed LCID conversion or invalid UTF-16; callers can use Chinese fallback.
pub fn system_language() -> io::Result<String> {
    let mut name = [0_u16; 128];
    // SAFETY: the query has no arguments; conversion receives a correctly sized writable slice.
    // A default-sort LCID has the same low LANGID returned by the user-UI-language query.
    let count =
        unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), Some(&mut name), 0) };
    let count = usize::try_from(count).unwrap_or_default();
    if count <= 1 || count > name.len() {
        return Err(io::Error::last_os_error());
    }
    String::from_utf16(&name[..count - 1])
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}
