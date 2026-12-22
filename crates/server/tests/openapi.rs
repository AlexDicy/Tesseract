use std::fs;
use std::path::Path;

/// The web page is built against this file. `UPDATE_OPENAPI=1 cargo test` writes it.
#[test]
fn the_published_description_is_current() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/openapi.json");
    let current = tesseract_server::openapi().to_pretty_json().unwrap() + "\n";
    if std::env::var_os("UPDATE_OPENAPI").is_some() {
        fs::write(&path, &current).unwrap();
    }
    let published = fs::read_to_string(&path).unwrap_or_default();
    assert!(published == current, "docs/openapi.json is outdated; run this with UPDATE_OPENAPI=1");
}
