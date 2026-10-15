//! Disposable validation process. Never installed or launched by the product.
#![allow(
    unsafe_code,
    reason = "explicit software exception in this probe process only"
)]

use std::{fs, path::PathBuf};
use traffic_monitor_rs::{
    crashes::{CrashConfig, install},
    diagnostics::{BUILD_ID, RunLog},
};
use windows::Win32::System::Diagnostics::Debug::{
    RaiseException, SEM_NOGPFAULTERRORBOX, SetErrorMode,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().ok_or(
        "usage: crash_probe <normal|panic|native|dump-failure|caught|build-info|service-normal|service-panic> [diagnostic-root]",
    )?;
    if mode == "build-info" {
        println!("{BUILD_ID}");
        return Ok(());
    }
    let root = PathBuf::from(
        args.next()
            .ok_or("an explicit disposable diagnostics root is required")?,
    );
    let mut service_log = if mode.starts_with("service-") {
        Some(RunLog::start_service(&root)?)
    } else {
        None
    };
    let run_id = service_log.as_ref().map_or_else(
        || format!("probe-{}", std::process::id()),
        |log| log.run_id().to_owned(),
    );
    install(CrashConfig::new(
        if service_log.is_some() {
            root.join("crashes")
        } else {
            root.clone()
        },
        if service_log.is_some() {
            "service"
        } else {
            "desktop"
        },
        &run_id,
        service_log
            .as_ref()
            .map_or_else(|| root.join("probe.log"), |log| log.path().to_owned()),
    ))?;
    println!(
        "pid={} run_id={run_id} build_id={BUILD_ID} root={}",
        std::process::id(),
        root.display()
    );
    match mode.as_str() {
        "normal" => (),
        "panic" => panic!("ticket07 controlled panic"),
        "service-panic" => panic!("ticket08 controlled service-role panic"),
        "service-normal" => {
            if let Some(log) = service_log.as_mut() {
                log.normal_exit()?;
            }
        }
        "dump-failure" => {
            fs::remove_dir(root.join("dumps"))?;
            fs::write(root.join("dumps"), "controlled dump destination failure")?;
            panic!("ticket07 controlled dump failure");
        }
        "native" => {
            // SAFETY: only this disposable process raises a private noncontinuable software
            // exception. This is not a null-pointer access or undefined-behavior injection.
            unsafe {
                SetErrorMode(SEM_NOGPFAULTERRORBOX);
                RaiseException(0xE042_0001, 1, None);
            }
        }
        "caught" => {
            let _ = std::panic::catch_unwind(|| panic!("controlled caught panic"));
        }
        _ => return Err("unknown probe mode".into()),
    }
    Ok(())
}
