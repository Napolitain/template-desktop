//! Embed the application manifest in the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    let target = |key| std::env::var(key).unwrap_or_default();
    if target("CARGO_CFG_TARGET_ENV") == "msvc" {
        let manifest = target("CARGO_MANIFEST_DIR") + "\\app.manifest";
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{manifest}");
    }
}
