#[path = "src/localization/resources.rs"]
mod localization_resources;

fn main() {
    for path in ["locales/zh-CN.json", "locales/en-US.json"] {
        println!("cargo:rerun-if-changed={path}");
    }
    localization_resources::validate(
        &std::fs::read_to_string("locales/zh-CN.json").expect("read Chinese messages"),
        &std::fs::read_to_string("locales/en-US.json").expect("read English messages"),
    )
    .expect("localization resources must have matching IDs and arguments");
    #[cfg(feature = "self-contained")]
    windows_reactor_setup::as_self_contained();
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
    println!(
        "cargo:rustc-env=TRAFFICMONITOR_BUILD_ID={}-{}-{}",
        env!("CARGO_PKG_VERSION"),
        revision,
        built
    );
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=examples");
    println!("cargo:rerun-if-changed=tests");
    // These are compiled with include_str!, so changing them changes the executable too.
    println!("cargo:rerun-if-changed=docs/help.txt");
    println!("cargo:rerun-if-changed=docs/project.txt");
    println!("cargo:rerun-if-changed=docs/help.en.txt");
    println!("cargo:rerun-if-changed=docs/project.en.txt");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=assets/tray/3.ico");
    embed_resource::compile_for_everything("app.rc", embed_resource::NONE)
        .manifest_required()
        .expect("compile embedded application icon");
    // In linked worktrees HEAD is a symbolic-ref file whose contents do not change
    // on commit. Watch Git's resolved ref location in the common repository as well.
    watch_git_path("HEAD", true);
    if let Some(branch) = git_output(&["symbolic-ref", "-q", "HEAD"]) {
        watch_git_path(&branch, true);
    }
    watch_git_path("packed-refs", false);
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("app.manifest");
        println!("cargo:rustc-link-arg-bin=TrafficMonitor-rs=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=TrafficMonitor-rs=/MANIFESTINPUT:{}",
            manifest.display()
        );
        // The opt-in observer must report a manifest-aware version too.
        println!("cargo:rustc-link-arg-bin=native11-taskbar-probe=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin=native11-taskbar-probe=/MANIFESTINPUT:{}",
            manifest.display()
        );
        // Native integration tests exercise layered child windows too. Windows requires the same
        // Windows 8+ compatibility declaration for those test executables as for the application.
        println!("cargo:rustc-link-arg-tests=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-tests=/MANIFESTINPUT:{}",
            manifest.display()
        );
        // Desktop acceptance examples call the same layered-child taskbar path. Normal example
        // executables need this too; the test-target directive does not cover cargo build --example.
        println!("cargo:rustc-link-arg-examples=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-examples=/MANIFESTINPUT:{}",
            manifest.display()
        );
    }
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
    // A packed branch has no loose ref yet. Watch its nearest existing parent so
    // creating the loose ref is observed; packed-refs also detects packed updates.
    if parent_if_missing {
        while !path.exists() && path.pop() {}
    }
    if path.exists() {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}
