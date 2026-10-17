#![allow(
    unsafe_code,
    reason = "read own process identity and GDI resource count"
)]
use traffic_monitor_rs::{process_icons::ProcessIconCache, process_monitor::ProcessIdentity};
use windows::Win32::{
    Foundation::FILETIME,
    System::Threading::{GetCurrentProcess, GetProcessTimes},
};

#[test]
fn asynchronous_icon_cache_accepts_only_the_exact_process_birth() {
    let mut birth = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: pseudohandle identifies this process; all FILETIME outputs are writable.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &raw mut birth,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
        .unwrap();
    }
    let started = u64::from(birth.dwLowDateTime) | u64::from(birth.dwHighDateTime) << 32;
    let identity = ProcessIdentity {
        pid: std::process::id(),
        started_at_100ns: Some(started),
        name: "process_icons.exe".into(),
    };
    let wrong = ProcessIdentity {
        started_at_100ns: Some(started + 1),
        ..identity.clone()
    };
    let mut cache = ProcessIconCache::start().unwrap();
    cache.request(&identity);
    cache.request(&wrong);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while (!cache.resolved(&identity) || !cache.resolved(&wrong))
        && std::time::Instant::now() < deadline
    {
        cache.poll();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(cache.icon(&identity).is_some());
    assert!(cache.resolved(&wrong));
    assert!(
        cache.icon(&wrong).is_none(),
        "a reused PID must never inherit an old executable icon"
    );
}
