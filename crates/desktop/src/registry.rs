//! Current-user value queries with the existing registry type and access policy.
use windows_registry::{CURRENT_USER, Key, Type};

// OpenOptions::read/write also request subkey, notification and security rights.
// These adapters only query or set values, matching the original Win32 access masks.
const QUERY_VALUE_ACCESS: u32 = 0x0001;
const SET_VALUE_ACCESS: u32 = 0x0002;

pub(crate) fn open_current_user(path: &str, write: bool) -> windows_registry::Result<Key> {
    let mut options = CURRENT_USER.options();
    options.access(QUERY_VALUE_ACCESS);
    if write {
        options.access(SET_VALUE_ACCESS).create();
    }
    options.open(path)
}

pub(crate) fn current_user_dword(path: &str, name: &str) -> Option<u32> {
    let value = open_current_user(path, false).ok()?.get_value(name).ok()?;
    // get_u32 also accepts REG_QWORD; Windows theme preferences require REG_DWORD.
    if value.ty() != Type::U32 {
        return None;
    }
    value.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_queries_require_dwords_and_never_create_missing_keys() {
        let path = format!(
            r"Software\TrafficMonitor-rs\Tests\FocusedTheme-{}",
            std::process::id()
        );
        let _ = CURRENT_USER.remove_tree(&path);
        assert_eq!(current_user_dword(&path, "Theme"), None);
        assert!(CURRENT_USER.open(&path).is_err());
        let key = CURRENT_USER.create(&path).unwrap();
        key.set_u32("Theme", 1).unwrap();
        assert_eq!(current_user_dword(&path, "Theme"), Some(1));
        key.set_u32("Theme", 0).unwrap();
        assert_eq!(current_user_dword(&path, "Theme"), Some(0));
        key.set_u64("Theme", 1).unwrap();
        assert_eq!(current_user_dword(&path, "Theme"), None);
        key.set_string("Theme", "1").unwrap();
        assert_eq!(current_user_dword(&path, "Theme"), None);
        drop(key);
        CURRENT_USER.remove_tree(path).unwrap();
    }
}
