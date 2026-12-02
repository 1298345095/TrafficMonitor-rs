#[path = "../../build_support/provenance.rs"]
mod provenance;
fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root");
    provenance::emit(&root);
}
