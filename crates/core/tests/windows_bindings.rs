//! Regenerate and verify the committed, project-specific SCM bindings.
use std::{
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

fn generate(output: &Path) {
    windows_bindgen::builder()
        .filter_file(Path::new(env!("CARGO_MANIFEST_DIR")).join("bindings/scm.txt"))
        .full()
        .rustfmt("edition=2024")
        .output(output)
        .write();
}

#[test]
#[ignore = "explicitly regenerates the committed SCM bindings after changing their API list"]
fn regenerate_scm_bindings() {
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/windows_bindings/scm.rs");
    fs::create_dir_all(output.parent().unwrap()).unwrap();
    generate(&output);
}

#[test]
fn committed_scm_bindings_are_current() {
    let directory = std::env::temp_dir().join(format!(
        "traffic-monitor-scm-bindings-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    let output = directory.join("scm.rs");
    generate(&output);
    let actual = fs::read(&output).unwrap();
    let committed =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/windows_bindings/scm.rs"))
            .unwrap();
    fs::remove_file(output).unwrap();
    fs::remove_dir(directory).unwrap();
    assert!(
        actual == committed,
        "SCM bindings are stale; run cargo test -p traffic-monitor-core --test windows_bindings regenerate_scm_bindings -- --ignored --exact"
    );
}
