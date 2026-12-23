//! Compiles the server again when the web page was built.

use std::path::Path;

fn main() {
    let web = Path::new("../../web");
    let page = web.join("dist");
    // Cargo would run this every time if it had to watch a folder that does not exist.
    let watched = if page.exists() { &page } else { web };
    println!("cargo::rerun-if-changed={}", watched.display());
}
