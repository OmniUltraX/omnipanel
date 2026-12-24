// The runtime package libxkbcommon-x11-0 is present, but this image has no
// libxkbcommon-x11-dev (no unversioned .so / pkg-config). A local symlink in
// $CARGO_TARGET_DIR/native-lib lets the linker find -lxkbcommon-x11 without
// changing host library paths. This search path applies only to this crate.
fn main() {
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
    let mut candidates = Vec::new();
    if let Ok(dir) = std::env::var("CARGO_TARGET_DIR") {
        candidates.push(std::path::PathBuf::from(dir).join("native-lib"));
    }
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        candidates.push(std::path::PathBuf::from(&dir).join("../../target-rs199/native-lib"));
        candidates.push(std::path::PathBuf::from(dir).join("native-lib"));
    }
    for path in candidates {
        let lib = path.join("libxkbcommon-x11.so");
        if lib.exists() {
            let search = path.canonicalize().unwrap_or(path);
            println!("cargo:rustc-link-search=native={}", search.display());
            println!("cargo:rerun-if-changed={}", lib.display());
            return;
        }
    }
}
