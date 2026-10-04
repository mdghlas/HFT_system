// What the build script embeds in the version string (review J4, 2026-10-03): the git commit the
// binary was built from and the cargo features it was built with.  `build.rs` `include!`s this
// file; `src/lib.rs` mounts it as a test module, so the rules below are unit-tested although a
// build script cannot be.  std only.

/// The files a binary of this crate is compiled from, relative to the crate directory: the
/// commit is "dirty" when any of them differs from HEAD or is untracked, and the build script
/// re-runs when any of them changes.
pub const BINARY_SOURCES: [&str; 5] = ["src", "build.rs", "build_version.rs", "Cargo.toml", "Cargo.lock"];

/// The commit as the version string carries it: twelve hex characters of HEAD, `-dirty` appended
/// when the binary's sources differ from it — or when that could not be checked (`None`: a
/// commit that cannot be vouched for is not reported clean) — and `unknown` when there is no
/// commit to name (git absent, not a repository, a source archive).
pub fn describe_commit(hash: Option<&str>, dirty: Option<bool>) -> String {
    let hash = hash.map(str::trim).filter(|h| h.len() >= 7 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    match hash {
        None => "unknown".to_string(),
        Some(h) if dirty == Some(false) => h.to_ascii_lowercase(),
        Some(h) => format!("{}-dirty", h.to_ascii_lowercase()),
    }
}

/// The features a binary was built with, as the version string carries them.
pub fn features_string(laserstream: bool, live: bool) -> &'static str {
    match (laserstream, live) {
        (false, false) => "default",
        (true, false) => "laserstream",
        (false, true) => "live",
        (true, true) => "laserstream,live",
    }
}

/// One read-only git command in `dir`; `None` when git is absent, fails, or prints nothing useful.
/// `GIT_OPTIONAL_LOCKS=0`: `git status` must not rewrite the index from inside a build.
fn git_stdout(git: &str, dir: &std::path::Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(git).arg("-C").arg(dir).args(args).env("GIT_OPTIONAL_LOCKS", "0").stderr(std::process::Stdio::null()).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// The commit of the tree `crate_dir` sits in, as `describe_commit` words it.  `git` is the
/// program to run (`"git"`; a test names one that does not exist).
pub fn git_commit(git: &str, crate_dir: &std::path::Path) -> String {
    let hash = git_stdout(git, crate_dir, &["rev-parse", "--short=12", "HEAD"]);
    let mut status: Vec<&str> = vec!["status", "--porcelain", "--untracked-files=normal", "--"];
    status.extend(BINARY_SOURCES);
    let dirty = git_stdout(git, crate_dir, &status).map(|s| !s.trim().is_empty());
    describe_commit(hash.as_deref(), dirty)
}

/// The files under the git directory whose change means HEAD moved (a commit, a checkout, a
/// reset, a pull): the build script re-runs on them.  Only paths that exist — cargo re-runs a
/// script every time for a path that does not.
pub fn git_head_files(git: &str, crate_dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let Some(dir) = git_stdout(git, crate_dir, &["rev-parse", "--absolute-git-dir"]) else { return Vec::new() };
    let dir = std::path::PathBuf::from(dir.trim());
    let (head, log, index) = (dir.join("HEAD"), dir.join("logs").join("HEAD"), dir.join("index"));
    // HEAD names the branch; its reflog moves with every commit on it.  Without a reflog the
    // index is the next best witness.
    let mut out = vec![head, if log.exists() { log } else { index }];
    out.retain(|p| p.exists());
    out
}
