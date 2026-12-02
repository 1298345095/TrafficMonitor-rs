//! One package identity can be shared by desktop and collector feature builds.
pub fn resolve(
    version: &str,
    revision: &str,
    built_unix_ms: u128,
    package_id: Option<&str>,
) -> Result<String, &'static str> {
    let prefix = format!("{version}-{revision}-");
    if let Some(id) = package_id {
        let timestamp = id
            .strip_prefix(&prefix)
            .ok_or("package build identity differs from this version/source revision")?;
        if timestamp.len() < 13 || !timestamp.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("package build identity must end with a Unix millisecond timestamp");
        }
        Ok(id.to_owned())
    } else {
        Ok(format!("{prefix}{built_unix_ms}"))
    }
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn ordinary_builds_keep_their_source_and_clock_identity() {
        assert_eq!(
            resolve("0.1.0", "abcdef123456", 1_798_000_000_000, None),
            Ok("0.1.0-abcdef123456-1798000000000".into())
        );
    }

    #[test]
    fn two_feature_builds_share_the_explicit_package_identity() {
        let id = "0.1.0-abcdef123456-1798000000000";
        assert_eq!(
            resolve("0.1.0", "abcdef123456", 1_798_000_000_001, Some(id)),
            resolve("0.1.0", "abcdef123456", 1_798_000_010_000, Some(id))
        );
        assert_eq!(resolve("0.1.0", "abcdef123456", 0, Some(id)), Ok(id.into()));
    }

    #[test]
    fn stale_or_malformed_package_identities_fail_the_build() {
        for id in [
            "0.2.0-abcdef123456-1798000000000",
            "0.1.0-fedcba654321-1798000000000",
            "0.1.0-abcdef123456-179800000000x",
            "0.1.0-abcdef123456-",
        ] {
            assert!(resolve("0.1.0", "abcdef123456", 0, Some(id)).is_err());
        }
    }
}
