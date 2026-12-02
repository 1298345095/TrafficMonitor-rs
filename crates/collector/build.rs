fn main() {
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root");
    std::env::set_current_dir(&workspace).expect("workspace resources");
    for path in ["app.rc", "assets/tray/3.ico"] {
        println!("cargo:rerun-if-changed={}", workspace.join(path).display());
    }
    embed_resource::compile_for_everything(workspace.join("app.rc"), embed_resource::NONE)
        .manifest_required()
        .expect("embedded service icon");
}
