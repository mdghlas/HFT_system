//! Records the build time as `BUILD_UNIX` (bot/SPEC.md §1: this directory is not a git
//! repository, so no git hash).  Nothing else.

use std::{env, fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};

fn main() {
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set by cargo"));
    fs::write(
        out.join("build_unix.rs"),
        format!("/// Unix time of this build (bot/SPEC.md §1).\npub const BUILD_UNIX: u64 = {unix};\n"),
    )
    .expect("write build_unix.rs");
    // Re-run only when the manifest changes (a fresh build stamp per dependency change is enough).
    println!("cargo:rerun-if-changed=Cargo.toml");
}
