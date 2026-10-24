//! Explicitly selected local files only; no sample is executed or trust-store changed.
#![allow(
    unsafe_code,
    reason = "independent read-only fixture metadata evidence"
)]
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    process_monitor::ProcessIdentity,
    process_signatures::{ProcessSignatureCache, SignatureResult, SignatureTarget},
};
struct Cleanup(PathBuf);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn metadata_evidence(path: &std::path::Path, label: &str) {
    use std::{fs::File, mem::size_of, os::windows::io::AsRawHandle};
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            FILE_BASIC_INFO, FILE_ID_INFO, FileBasicInfo, FileIdInfo, GetFileInformationByHandleEx,
        },
    };
    let file = File::open(path).unwrap();
    let mut id = FILE_ID_INFO::default();
    let mut basic = FILE_BASIC_INFO::default();
    // SAFETY: file owns its read handle; initialized aligned output structs match the requested class and size.
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileIdInfo,
            (&raw mut id).cast(),
            u32::try_from(size_of::<FILE_ID_INFO>()).unwrap(),
        )
        .unwrap();
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileBasicInfo,
            (&raw mut basic).cast(),
            u32::try_from(size_of::<FILE_BASIC_INFO>()).unwrap(),
        )
        .unwrap();
    }
    println!(
        "{label} volume={} file_id={:02x?} size={} last_write={} change_time={}",
        id.VolumeSerialNumber,
        id.FileId.Identifier,
        file.metadata().unwrap().len(),
        basic.LastWriteTime,
        basic.ChangeTime
    );
}

fn observe(cache: &mut ProcessSignatureCache, path: PathBuf) -> SignatureResult {
    let target = SignatureTarget {
        identity: ProcessIdentity {
            pid: 123,
            started_at_100ns: Some(1),
            name: "controlled fixture".into(),
        },
        path,
    };
    cache.refresh(std::slice::from_ref(&target), Instant::now());
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        cache.poll();
        let result = cache.result(&target);
        if !cache.is_checking(&target) || Instant::now() >= deadline {
            return result;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "requires coordinated local copy/tamper verification; no source file is modified"]
fn offline_file_modification_replacement_and_removal_invalidate_cached_verified_result() {
    let root =
        std::env::temp_dir().join(format!("trafficmonitor-signatures-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let _cleanup = Cleanup(root.clone());
    let source =
        PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/kernel32.dll");
    let path = root.join("copied-sample.dll");
    std::fs::copy(&source, &path).unwrap();
    metadata_evidence(&path, "initial-copy-version");
    let mut cache = ProcessSignatureCache::start().unwrap();
    let initial = observe(&mut cache, path.clone());
    assert!(matches!(
        initial,
        SignatureResult::Verified {
            microsoft: true,
            catalog: false,
            ..
        }
    ));
    // Change a byte in the first section's raw data, which Authenticode includes in its digest.
    let mut bytes = std::fs::read(&path).unwrap();
    let offset =
        usize::try_from(u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap())).unwrap();
    let optional_size = usize::from(u16::from_le_bytes(
        bytes[offset + 20..offset + 22].try_into().unwrap(),
    ));
    let section = offset + 24 + optional_size;
    let raw = usize::try_from(u32::from_le_bytes(
        bytes[section + 20..section + 24].try_into().unwrap(),
    ))
    .unwrap();
    bytes[raw] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    metadata_evidence(&path, "modified-copy-version");
    let target = SignatureTarget {
        identity: ProcessIdentity {
            pid: 123,
            started_at_100ns: Some(1),
            name: "controlled fixture".into(),
        },
        path: path.clone(),
    };
    let recheck = |cache: &mut ProcessSignatureCache, target: &SignatureTarget, seconds| {
        cache.refresh(
            std::slice::from_ref(target),
            Instant::now() + Duration::from_secs(seconds),
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        while cache.is_checking(target) && Instant::now() < deadline {
            cache.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        cache.result(target)
    };
    let modified = recheck(&mut cache, &target, 4);
    println!("modified-copy {modified:?}");
    assert!(
        matches!(modified, SignatureResult::Invalid { status, .. } if status == i32::from_ne_bytes(0x8009_6010_u32.to_ne_bytes()))
    );
    let replacement = root.join("replacement.dll");
    std::fs::copy(&source, &replacement).unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::rename(replacement, &path).unwrap();
    let replaced = recheck(&mut cache, &target, 8);
    println!("replaced-copy {replaced:?}");
    metadata_evidence(&path, "replaced-copy-version");
    assert!(matches!(
        replaced,
        SignatureResult::Verified {
            microsoft: true,
            ..
        }
    ));
    std::fs::remove_file(&path).unwrap();
    let removed = recheck(&mut cache, &target, 12);
    println!("removed-copy {removed:?}");
    assert!(
        matches!(removed, SignatureResult::Unavailable { ref operation, status: Some(2) } if operation == "open file")
    );
}

#[test]
#[ignore = "requires coordinated read-only local signature samples"]
fn offline_selected_local_samples_report_verified_publisher_and_channel() {
    let mut cache = ProcessSignatureCache::start().unwrap();
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    for (relative, expected_catalog) in [
        ("System32/kernel32.dll", false),
        ("System32/ntdll.dll", false),
        ("System32/notepad.exe", true),
        ("System32/WindowsPowerShell/v1.0/powershell.exe", true),
    ] {
        let result = observe(&mut cache, system.join(relative));
        println!("public-system-sample={relative} {result:?}");
        assert!(matches!(
            result,
            SignatureResult::Verified {
                microsoft: true,
                catalog, ..
            } if catalog == expected_catalog
        ));
    }
    if let Some(path) = std::env::var_os("TICKET37_OTHER_SAMPLE") {
        let result = observe(&mut cache, PathBuf::from(path));
        println!("installed-third-party-sample {result:?}");
        assert!(matches!(
            result,
            SignatureResult::Verified {
                microsoft: false,
                ..
            }
        ));
    }
}
