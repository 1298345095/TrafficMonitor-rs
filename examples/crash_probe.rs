//! Disposable validation process. Never installed or launched by the product.
#![allow(
    unsafe_code,
    reason = "explicit software exception in this probe process only"
)]

use std::{fs, path::PathBuf};
use traffic_monitor_rs::{
    crashes::{CrashConfig, install},
    diagnostics::BUILD_ID,
};
use windows::Win32::System::Diagnostics::Debug::{
    RaiseException, SEM_NOGPFAULTERRORBOX, SetErrorMode,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().ok_or(
        "usage: crash_probe <normal|panic|native|dump-failure|caught|build-info> [diagnostic-root]",
    )?;
    if mode == "build-info" {
        println!("{BUILD_ID}");
        return Ok(());
    }
    let root = PathBuf::from(
        args.next()
            .ok_or("an explicit disposable diagnostics root is required")?,
    );
    let run_id = format!("probe-{}", std::process::id());
    install(CrashConfig::new(
        root.clone(),
        "desktop",
        &run_id,
        root.join("probe.log"),
    ))?;
    println!(
        "pid={} run_id={run_id} build_id={BUILD_ID} root={}",
        std::process::id(),
        root.display()
    );
    match mode.as_str() {
        "normal" => (),
        "panic" => panic!("ticket07 controlled panic"),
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
