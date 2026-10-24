//! One worker owns all trust states, catalog cursors and file-version observations.
#![allow(
    unsafe_code,
    reason = "owned WinTrust state, catalog cursors and initialized handle-information buffers"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::SignatureResult;
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs::File,
    io::{Seek, SeekFrom},
    mem::size_of,
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{
            CERT_E_EXPIRED, CERT_E_REVOKED, CERT_E_UNTRUSTEDROOT, CERT_E_WRONG_USAGE,
            ERROR_NOT_FOUND, ERROR_SUCCESS, GetLastError, HANDLE, HWND, SetLastError,
            TRUST_E_BAD_DIGEST, TRUST_E_EXPLICIT_DISTRUST, TRUST_E_NOSIGNATURE,
            TRUST_E_PROVIDER_UNKNOWN, TRUST_E_SUBJECT_FORM_UNKNOWN, TRUST_E_SUBJECT_NOT_TRUSTED,
        },
        Security::{
            Cryptography::{
                CERT_NAME_SIMPLE_DISPLAY_TYPE,
                Catalog::{
                    CATALOG_INFO, CryptCATAdminAcquireContext2,
                    CryptCATAdminCalcHashFromFileHandle2, CryptCATAdminEnumCatalogFromHash,
                    CryptCATAdminReleaseCatalogContext, CryptCATAdminReleaseContext,
                    CryptCATCatalogInfoFromContext,
                },
                CertGetNameStringW,
            },
            WinTrust::{
                WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_CATALOG_INFO, WINTRUST_DATA,
                WINTRUST_DATA_0, WINTRUST_FILE_INFO, WINTRUST_SIGNATURE_SETTINGS,
                WSS_GET_SECONDARY_SIG_COUNT, WSS_VERIFY_SPECIFIC, WTD_CACHE_ONLY_URL_RETRIEVAL,
                WTD_CHOICE_CATALOG, WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE,
                WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
                WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
            },
        },
        Storage::FileSystem::{
            FILE_BASIC_INFO, FILE_ID_INFO, FILE_STANDARD_INFO, FileBasicInfo, FileIdInfo,
            FileStandardInfo, GetFileInformationByHandleEx,
        },
    },
    core::{PCWSTR, w},
};

// Metadata is an invalidation signal, not a cryptographic content identity.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Version {
    volume: u64,
    id: [u8; 16],
    size: i64,
    written: i64,
    changed: i64,
}
fn handle(file: &File) -> HANDLE {
    HANDLE(file.as_raw_handle())
}
fn version(file: &File) -> windows::core::Result<Version> {
    let mut id = FILE_ID_INFO::default();
    let mut basic = FILE_BASIC_INFO::default();
    let mut standard = FILE_STANDARD_INFO::default();
    // SAFETY: each output is aligned, initialized and exactly sized; File owns a live read handle.
    unsafe {
        GetFileInformationByHandleEx(
            handle(file),
            FileIdInfo,
            (&raw mut id).cast(),
            u32::try_from(size_of::<FILE_ID_INFO>()).expect("structure size"),
        )?;
        GetFileInformationByHandleEx(
            handle(file),
            FileBasicInfo,
            (&raw mut basic).cast(),
            u32::try_from(size_of::<FILE_BASIC_INFO>()).expect("structure size"),
        )?;
        GetFileInformationByHandleEx(
            handle(file),
            FileStandardInfo,
            (&raw mut standard).cast(),
            u32::try_from(size_of::<FILE_STANDARD_INFO>()).expect("structure size"),
        )?;
    }
    Ok(Version {
        volume: id.VolumeSerialNumber,
        id: id.FileId.Identifier,
        size: standard.EndOfFile,
        written: basic.LastWriteTime,
        changed: basic.ChangeTime,
    })
}
struct Cached {
    version: Version,
    result: SignatureResult,
    checked: Instant,
}
#[derive(Default)]
pub(super) struct FileSignatures {
    entries: BTreeMap<PathBuf, Cached>,
}
fn unavailable(operation: &str, status: Option<i32>) -> SignatureResult {
    SignatureResult::Unavailable {
        operation: operation.into(),
        status,
    }
}
fn win_error(operation: &str, error: &windows::core::Error) -> SignatureResult {
    unavailable(operation, Some(error.code().0))
}
impl FileSignatures {
    pub(super) fn verify(&mut self, path: &Path) -> SignatureResult {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(error) => {
                self.entries.remove(path);
                return unavailable("open file", error.raw_os_error());
            }
        };
        let before = match version(&file) {
            Ok(value) => value,
            Err(error) => {
                self.entries.remove(path);
                return win_error("file version", &error);
            }
        };
        if let Some(cached) = self.entries.get(path).filter(|cached| {
            cached.version == before && cached.checked.elapsed() < Duration::from_secs(60)
        }) {
            return cached.result.clone();
        }
        self.entries.remove(path);
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if wide[..wide.len() - 1].contains(&0) {
            return unavailable("invalid file path", None);
        }
        let result = verify(&mut file, &wide);
        let unchanged = version(&file).is_ok_and(|after| after == before)
            && File::open(path)
                .and_then(|current| version(&current).map_err(std::io::Error::other))
                .is_ok_and(|current| current == before);
        if !unchanged {
            return unavailable("file changed during verification", None);
        }
        if self.entries.len() >= 512 {
            if let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, value)| value.checked)
                .map(|(key, _)| key.clone())
            {
                self.entries.remove(&oldest);
            }
        }
        if !matches!(result, SignatureResult::Unavailable { .. }) {
            self.entries.insert(
                path.into(),
                Cached {
                    version: before,
                    result: result.clone(),
                    checked: Instant::now(),
                },
            );
        }
        result
    }
}

struct TrustState<'a> {
    data: &'a mut WINTRUST_DATA,
}
impl Drop for TrustState<'_> {
    fn drop(&mut self) {
        self.data.dwStateAction = WTD_STATEACTION_CLOSE;
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        // SAFETY: every VERIFY, including failure, is paired with CLOSE before its borrowed inputs expire.
        unsafe {
            WinVerifyTrust(
                HWND(-1_isize as *mut _),
                &raw mut action,
                std::ptr::from_mut(self.data).cast(),
            );
        }
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "keep verified signer borrowing adjacent to the trust state CLOSE guard"
)]
fn trust(data: &mut WINTRUST_DATA, catalog: bool) -> SignatureResult {
    data.cbStruct = u32::try_from(size_of::<WINTRUST_DATA>()).expect("structure size");
    data.dwUIChoice = WTD_UI_NONE;
    data.fdwRevocationChecks = WTD_REVOKE_NONE;
    data.dwProvFlags = WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE;
    data.dwStateAction = WTD_STATEACTION_VERIFY;
    let state = TrustState { data };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: initialized tagged structure and referenced file/catalog/settings stay live through CLOSE.
    let status = unsafe {
        WinVerifyTrust(
            HWND(-1_isize as *mut _),
            &raw mut action,
            std::ptr::from_mut(state.data).cast(),
        )
    };
    // Only exact LONG zero is success; positive HRESULT-style values are failures too.
    if status != 0 {
        // SAFETY: read thread-local last error immediately after WinVerifyTrust, before CLOSE.
        let last = i32::from_ne_bytes(unsafe { GetLastError() }.0.to_ne_bytes());
        return if status == TRUST_E_NOSIGNATURE.0
            && [
                TRUST_E_NOSIGNATURE.0,
                TRUST_E_SUBJECT_FORM_UNKNOWN.0,
                TRUST_E_PROVIDER_UNKNOWN.0,
            ]
            .contains(&last)
        {
            SignatureResult::Unsigned
        } else if [
            TRUST_E_BAD_DIGEST.0,
            TRUST_E_EXPLICIT_DISTRUST.0,
            TRUST_E_SUBJECT_NOT_TRUSTED.0,
            CERT_E_EXPIRED.0,
            CERT_E_UNTRUSTEDROOT.0,
            CERT_E_REVOKED.0,
            CERT_E_WRONG_USAGE.0,
        ]
        .contains(&status)
        {
            SignatureResult::Invalid {
                operation: if catalog {
                    "catalog member trust"
                } else {
                    "embedded trust"
                }
                .into(),
                status,
            }
        } else {
            unavailable(
                if catalog {
                    "catalog member trust"
                } else {
                    "embedded trust"
                },
                Some(status),
            )
        };
    }
    // SAFETY: provider pointers are borrowed only while successful WinTrust state remains open.
    unsafe {
        if let Some(settings) = state.data.pSignatureSettings.as_ref() {
            if settings.dwFlags.contains(WSS_VERIFY_SPECIFIC)
                && settings.dwVerifiedSigIndex != settings.dwIndex
            {
                return unavailable("verified signature index", None);
            }
        }
        let provider = WTHelperProvDataFromStateData(state.data.hWVTStateData);
        if provider.is_null() {
            return unavailable("verified signer provider", None);
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, false, 0);
        if signer.is_null() || (*signer).csCertChain == 0 || (*signer).pasCertChain.is_null() {
            return unavailable("verified signer chain", None);
        }
        let certificate = (*(*signer).pasCertChain).pCert;
        if certificate.is_null() {
            return unavailable("verified signer certificate", None);
        }
        let length = CertGetNameStringW(certificate, CERT_NAME_SIMPLE_DISPLAY_TYPE, 0, None, None);
        if !(2..=1024).contains(&length) {
            return unavailable("verified publisher name", None);
        }
        let mut buffer = vec![0; usize::try_from(length).expect("bounded name")];
        if CertGetNameStringW(
            certificate,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            None,
            Some(&mut buffer),
        ) != length
        {
            return unavailable("verified publisher name", None);
        }
        let Ok(publisher) = String::from_utf16(&buffer[..buffer.len() - 1]) else {
            return unavailable("verified publisher encoding", None);
        };
        let microsoft = publisher.to_lowercase().contains("microsoft");
        SignatureResult::Verified {
            publisher,
            microsoft,
            catalog,
        }
    }
}
fn embedded(file: &File, path: &[u16]) -> SignatureResult {
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: u32::try_from(size_of::<WINTRUST_FILE_INFO>()).expect("structure size"),
        pcwszFilePath: PCWSTR(path.as_ptr()),
        hFile: handle(file),
        ..Default::default()
    };
    let mut settings = WINTRUST_SIGNATURE_SETTINGS {
        cbStruct: u32::try_from(size_of::<WINTRUST_SIGNATURE_SETTINGS>()).expect("structure size"),
        dwFlags: WSS_VERIFY_SPECIFIC | WSS_GET_SECONDARY_SIG_COUNT,
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &raw mut info,
        },
        pSignatureSettings: &raw mut settings,
        ..Default::default()
    };
    let mut result = trust(&mut data, false);
    if matches!(result, SignatureResult::Verified { .. }) {
        return result;
    }
    let secondary = settings.cSecondarySigs;
    for index in 1..=secondary.min(16) {
        settings.dwFlags = WSS_VERIFY_SPECIFIC;
        settings.dwIndex = index;
        data.pSignatureSettings = &raw mut settings;
        data.hWVTStateData = HANDLE::default();
        let candidate = trust(&mut data, false);
        if matches!(candidate, SignatureResult::Verified { .. }) {
            return candidate;
        }
        if matches!(result, SignatureResult::Unsigned) {
            result = candidate;
        }
    }
    if secondary > 16 {
        unavailable("embedded signature limit", None)
    } else {
        result
    }
}
struct Catalogs {
    admin: isize,
    current: isize,
}
impl Drop for Catalogs {
    fn drop(&mut self) {
        // SAFETY: enumeration consumes its previous cursor; only the current cursor remains owned here.
        unsafe {
            if self.current != 0 {
                let _ = CryptCATAdminReleaseCatalogContext(self.admin, self.current, 0);
            }
            let _ = CryptCATAdminReleaseContext(self.admin, 0);
        }
    }
}
fn catalog(file: &mut File, path: &[u16], algorithm: PCWSTR) -> SignatureResult {
    let mut admin = 0;
    // SAFETY: output admin is initialized; SHA algorithm is static, no network policy is requested.
    if let Err(error) =
        unsafe { CryptCATAdminAcquireContext2(&raw mut admin, None, algorithm, None, None) }
    {
        return win_error("catalog admin", &error);
    }
    let mut catalogs = Catalogs { admin, current: 0 };
    if let Err(error) = file.seek(SeekFrom::Start(0)) {
        return unavailable("catalog seek", error.raw_os_error());
    }
    let mut length = 0;
    // SAFETY: size query writes only length; file remains owned and readable.
    if let Err(error) = unsafe {
        CryptCATAdminCalcHashFromFileHandle2(admin, handle(file), &raw mut length, None, None)
    } {
        return win_error("catalog hash size", &error);
    }
    if !(1..=64).contains(&length) {
        return unavailable("catalog hash length", None);
    }
    let mut hash = vec![0; usize::try_from(length).expect("bounded hash")];
    // SAFETY: hash allocation matches the reported bounded length and file/admin stay alive.
    if let Err(error) = unsafe {
        CryptCATAdminCalcHashFromFileHandle2(
            admin,
            handle(file),
            &raw mut length,
            Some(hash.as_mut_ptr()),
            None,
        )
    } {
        return win_error("catalog hash", &error);
    }
    let tag = hash.iter().fold(String::new(), |mut tag, byte| {
        let _ = write!(tag, "{byte:02X}");
        tag
    });
    let tag: Vec<u16> = tag.encode_utf16().chain(Some(0)).collect();
    let mut result = SignatureResult::Unsigned;
    for _ in 0..32 {
        // SAFETY: previous cursor belongs to this admin; enumeration consumes it (Microsoft sample ownership pattern).
        let next = unsafe {
            SetLastError(ERROR_SUCCESS);
            CryptCATAdminEnumCatalogFromHash(admin, &hash, None, Some(&raw mut catalogs.current))
        };
        catalogs.current = next;
        if next == 0 {
            // SAFETY: immediate thread-local error following enumeration.
            let error = unsafe { GetLastError() };
            return if error == ERROR_SUCCESS || error == ERROR_NOT_FOUND {
                result
            } else {
                unavailable(
                    "catalog enumeration",
                    Some(i32::from_ne_bytes(error.0.to_ne_bytes())),
                )
            };
        }
        let mut cat = CATALOG_INFO {
            cbStruct: u32::try_from(size_of::<CATALOG_INFO>()).expect("structure size"),
            ..Default::default()
        };
        // SAFETY: live enumeration cursor; fully sized writable structure.
        if let Err(error) = unsafe { CryptCATCatalogInfoFromContext(next, &raw mut cat, 0) } {
            return win_error("catalog path", &error);
        }
        let mut info = WINTRUST_CATALOG_INFO {
            cbStruct: u32::try_from(size_of::<WINTRUST_CATALOG_INFO>()).expect("structure size"),
            pcwszCatalogFilePath: PCWSTR(cat.wszCatalogFile.as_ptr()),
            pcwszMemberTag: PCWSTR(tag.as_ptr()),
            pcwszMemberFilePath: PCWSTR(path.as_ptr()),
            hMemberFile: handle(file),
            pbCalculatedFileHash: hash.as_mut_ptr(),
            cbCalculatedFileHash: length,
            hCatAdmin: admin,
            ..Default::default()
        };
        let mut data = WINTRUST_DATA {
            dwUnionChoice: WTD_CHOICE_CATALOG,
            Anonymous: WINTRUST_DATA_0 {
                pCatalog: &raw mut info,
            },
            ..Default::default()
        };
        let candidate = trust(&mut data, true);
        if matches!(candidate, SignatureResult::Verified { .. }) {
            return candidate;
        }
        if !matches!(candidate, SignatureResult::Unsigned) {
            result = candidate;
        }
    }
    unavailable("catalog candidate limit", None)
}
fn verify(file: &mut File, path: &[u16]) -> SignatureResult {
    let embedded = embedded(file, path);
    if matches!(embedded, SignatureResult::Verified { .. }) {
        return embedded;
    }
    let mut result = embedded;
    for algorithm in [w!("SHA256"), w!("SHA1")] {
        let candidate = catalog(file, path, algorithm);
        if matches!(candidate, SignatureResult::Verified { .. }) {
            return candidate;
        }
        if matches!(result, SignatureResult::Unsigned)
            || matches!(candidate, SignatureResult::Unavailable { .. })
        {
            result = candidate;
        }
    }
    result
}
