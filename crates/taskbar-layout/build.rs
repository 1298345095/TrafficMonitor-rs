fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let exports = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo OUT_DIR"))
            .join("exports.def");
        std::fs::write(
            &exports,
            "EXPORTS\nDllGetClassObject PRIVATE\nDllCanUnloadNow PRIVATE\n",
        )
        .expect("COM exports");
        println!("cargo:rustc-cdylib-link-arg=/DEF:{}", exports.display());
    }
    windows_bindgen::builder()
        .filter("Windows.Win32.IXamlDiagnostics")
        .filter("Windows.Win32.IDesktopWindowXamlSourceNative")
        .filter("Windows.Win32.IVisualTreeService")
        .filter("Windows.Win32.IVisualTreeService2")
        .filter("Windows.Win32.IVisualTreeService3")
        .filter("Windows.Win32.IVisualTreeServiceCallback")
        .filter("Windows.Win32.IVisualTreeServiceCallback2")
        .filter("Windows.Win32.VisualMutationType")
        .filter("Windows.Win32.BaseValueSource")
        .implement("Windows.Win32.IVisualTreeServiceCallback2")
        .write();
}
