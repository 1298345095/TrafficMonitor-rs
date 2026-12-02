#[path = "src/localization/resources.rs"]
mod localization_resources;
fn main() {
    let package = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = package
        .join("../..")
        .canonicalize()
        .expect("workspace root");
    for path in ["locales/zh-CN.json", "locales/en-US.json"] {
        println!("cargo:rerun-if-changed={}", package.join(path).display());
    }
    localization_resources::validate(
        &std::fs::read_to_string(package.join("locales/zh-CN.json")).expect("Chinese messages"),
        &std::fs::read_to_string(package.join("locales/en-US.json")).expect("English messages"),
    )
    .expect("matching localization resources");
    #[cfg(feature = "self-contained")]
    windows_reactor_setup::as_self_contained();
    std::env::set_current_dir(&workspace).expect("workspace resources");
    for path in ["app.rc", "app.manifest", "assets/tray/3.ico"] {
        println!("cargo:rerun-if-changed={}", workspace.join(path).display());
    }
    embed_resource::compile_for_everything(workspace.join("app.rc"), embed_resource::NONE)
        .manifest_required()
        .expect("embedded application icon");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let manifest = workspace.join("app.manifest");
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
