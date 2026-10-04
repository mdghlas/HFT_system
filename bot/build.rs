//! The build script: the build time as `BUILD_UNIX` (bot/SPEC.md §1) and — review J4,
//! 2026-10-03 — the git commit the binary is built from and the cargo features it is built with,
//! for the version string (`src/lib.rs` `BOT_VERSION`: `--version`, `check-config`, the start-up
//! line, the frame headers, the metrics `Hello`).  The rules are in `build_version.rs`, which the
//! crate's tests mount too.

use std::{env, fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};

include!("build_version.rs");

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
    // the commit: twelve hex characters of HEAD, `-dirty` when the files the binary is compiled
    // from differ from it, `unknown` where there is no git or no repository
    let crate_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"));
    println!("cargo:rustc-env=HFT_GIT_COMMIT={}", git_commit("git", &crate_dir));
    println!("cargo:rustc-env=HFT_BUILD_FEATURES={}", features_string(env::var_os("CARGO_FEATURE_LASERSTREAM").is_some(), env::var_os("CARGO_FEATURE_LIVE").is_some()));
    // Re-run when what the binary is compiled from changes (the commit may have become dirty), and
    // when HEAD moves (a commit, a checkout, a pull).  Until 2026-10-04 this was the manifest alone.
    for path in BINARY_SOURCES {
        println!("cargo:rerun-if-changed={path}");
    }
    for path in git_head_files("git", &crate_dir) {
        println!("cargo:rerun-if-changed={}", path.display());
    }
}
