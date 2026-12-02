//! One build authority for every executable linked against the shared core.
#[path = "identity.rs"]
mod identity;

pub fn emit(workspace: &std::path::Path) {
    std::env::set_current_dir(workspace).expect("workspace build directory");
    // The timestamp distinguishes rebuilt binaries, including uncommitted source builds.
    let revision = std::process::Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map_or_else(
            || "source".to_owned(),
            |output| String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        );
    let built = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("build clock is after the Unix epoch")
        .as_millis();
    println!("cargo:rerun-if-env-changed=TRAFFICMONITOR_PACKAGE_BUILD_ID");
    let requested = std::env::var("TRAFFICMONITOR_PACKAGE_BUILD_ID").ok();
    let id = identity::resolve(
        env!("CARGO_PKG_VERSION"),
        &revision,
        built,
        requested.as_deref(),
    )
    .expect("valid package identity");
    println!("cargo:rustc-env=TRAFFICMONITOR_BUILD_ID={id}");
    for path in [
        "crates",
        "build_support",
        "test_support",
        "Cargo.toml",
        "Cargo.lock",
        "app.manifest",
        "app.rc",
        "assets",
    ] {
        println!("cargo:rerun-if-changed={}", workspace.join(path).display());
    }
    watch_git_path("HEAD", true);
    if let Some(branch) = git_output(&["symbolic-ref", "-q", "HEAD"]) {
        watch_git_path(&branch, true);
    }
    watch_git_path("packed-refs", false);
}

fn git_output(arguments: &[&str]) -> Option<String> {
    let output = std::process::Command::new("git")
        .args(arguments)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn watch_git_path(name: &str, parent_if_missing: bool) {
    let Some(path) = git_output(&["rev-parse", "--git-path", name]) else {
        return;
    };
    let mut path = std::path::PathBuf::from(path);
    if path.is_relative() {
        path = std::env::current_dir()
            .expect("workspace directory")
            .join(path);
    }
    // A packed branch has no loose ref yet. Watch its nearest existing parent so
    // creating the loose ref is observed; packed-refs also detects packed updates.
    if parent_if_missing {
        while !path.exists() && path.pop() {}
    }
    if path.exists() {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}
