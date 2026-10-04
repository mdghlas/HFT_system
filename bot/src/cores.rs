//! The hot core (review 2026-10-03, J2 and HI-8): what the kernel says about the core the hot
//! thread pins to, and a lock that keeps two bots off one core.
//!
//! * **Isolation.**  `ops.hot_core` is meant to be an `isolcpus` core (`deploy/VPS_RUNBOOK.md`
//!   §A.2): the pinned hot thread SPINS (`streams::merge::IdleWait::Spin`), and on a core the
//!   scheduler also hands to other tasks it is preempted in the middle of a trigger.  Until this
//!   module the bot only checked that `sched_setaffinity` succeeded.  The kernel publishes its
//!   isolated set in `/sys/devices/system/cpu/isolated` and a core's hardware threads in
//!   `cpu<n>/topology/thread_siblings_list`, both in its cpulist format (`7,55`, `6-7`);
//!   `CoreIsolation::read` reads them through a directory the caller names, so a test points it at
//!   files of its own and nothing here depends on the machine.
//! * **The lock.**  Every pinned config names the same core (`ops.hot_core = 7`), the out_dir lock
//!   is per folder, and so a second bot — a companion shadow run beside the live one — pinned its
//!   spinning thread onto the live bot's core.  `CoreLock` is an advisory `flock` on
//!   `/dev/shm/hft-bot-core-<n>.lock`, taken before the thread pins and held for the life of the
//!   process (the kernel drops it however the process ends); the file records who holds it, so
//!   the process that is refused can name the other run's `out_dir`.
//!
//! `claim_hot_core` is the start-up rule over both; `main` calls it before anything is created.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Where the kernel publishes its CPU topology.
pub const SYSFS_CPU: &str = "/sys/devices/system/cpu";

/// Where the per-core lock files live: a tmpfs every process of the machine shares (a unit's
/// `PrivateTmp=` hides `/tmp`, not this), emptied by a reboot.
pub const CORE_LOCK_DIR: &str = "/dev/shm";

/// No machine has a CPU numbered past this; a list that says so is not a cpulist.
const MAX_CPU: u32 = 65_535;

/// The kernel's cpulist format (`Documentation/admin-guide/cputopology.rst`): comma-separated
/// CPU numbers and inclusive ranges — `7,55`, `6-7`, `0-3,8-11`; an empty line is the empty set.
/// Sorted, each CPU once.  Anything else is an error, never a guess.
pub fn parse_cpu_list(text: &str) -> Result<Vec<u32>, String> {
    let t = text.trim();
    let mut out: Vec<u32> = Vec::new();
    if t.is_empty() {
        return Ok(out);
    }
    let num = |s: &str| -> Result<u32, String> {
        let s = s.trim();
        match s.parse::<u32>() {
            Ok(n) if n <= MAX_CPU => Ok(n),
            _ => Err(format!("cpu list {t:?}: {s:?} is not a CPU number")),
        }
    };
    for part in t.split(',') {
        match part.split_once('-') {
            Some((a, b)) => {
                let (lo, hi) = (num(a)?, num(b)?);
                if hi < lo {
                    return Err(format!("cpu list {t:?}: the range {:?} runs backwards", part.trim()));
                }
                out.extend(lo..=hi);
            }
            None => out.push(num(part)?),
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

fn fmt_cpus(cpus: &[u32]) -> String {
    if cpus.is_empty() {
        return "empty".into();
    }
    cpus.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",")
}

/// What the kernel says about one core.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreIsolation {
    pub core: u32,
    /// the core is in the kernel's isolated set; `None` = the set could not be read
    pub isolated: Option<bool>,
    /// the kernel's isolated set as read
    pub isolated_cpus: Option<Vec<u32>>,
    /// the OTHER hardware threads of the core's physical core (empty = no SMT sibling);
    /// `None` = the topology file could not be read
    pub siblings: Option<Vec<u32>>,
    /// the files that could not be read or parsed, with the reason
    pub errors: Vec<String>,
}

impl CoreIsolation {
    /// Reads `<sysfs_cpu>/isolated` and `<sysfs_cpu>/cpu<core>/topology/thread_siblings_list`
    /// (`SYSFS_CPU` on the box; a test's own directory in a test).
    pub fn read(sysfs_cpu: &Path, core: u32) -> CoreIsolation {
        let mut errors = Vec::new();
        let mut list = |path: PathBuf| -> Option<Vec<u32>> {
            let parsed = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| parse_cpu_list(&t));
            match parsed {
                Ok(v) => Some(v),
                Err(e) => {
                    errors.push(format!("{}: {e}", path.display()));
                    None
                }
            }
        };
        let isolated_cpus = list(sysfs_cpu.join("isolated"));
        let siblings = list(sysfs_cpu.join(format!("cpu{core}/topology/thread_siblings_list"))).map(|v| v.into_iter().filter(|c| *c != core).collect());
        CoreIsolation { core, isolated: isolated_cpus.as_ref().map(|l| l.contains(&core)), isolated_cpus, siblings, errors }
    }

    /// The core's SMT siblings the kernel does not isolate (empty when all are, when there is
    /// none, or when either file could not be read).
    pub fn siblings_not_isolated(&self) -> Vec<u32> {
        match (self.siblings.as_ref(), self.isolated_cpus.as_ref()) {
            (Some(s), Some(iso)) => s.iter().copied().filter(|c| !iso.contains(c)).collect(),
            _ => Vec::new(),
        }
    }

    /// One line for `check-config` and the start-up log: the isolation state, the kernel's list,
    /// the SMT sibling and whether it is isolated too.
    pub fn summary(&self) -> String {
        let own = match (self.isolated, self.isolated_cpus.as_ref()) {
            (Some(true), Some(l)) => format!("isolated (kernel isolated list: {})", fmt_cpus(l)),
            (Some(false), Some(l)) => format!("NOT isolated (kernel isolated list: {})", fmt_cpus(l)),
            _ => "isolation unknown".to_string(),
        };
        let sib = match self.siblings.as_ref() {
            None => "SMT sibling unknown".to_string(),
            Some(s) if s.is_empty() => "no SMT sibling".to_string(),
            Some(s) => {
                let state = match self.isolated_cpus.as_ref() {
                    None => "isolation unknown",
                    Some(_) if self.siblings_not_isolated().is_empty() => "isolated",
                    Some(_) => "NOT isolated",
                };
                format!("SMT sibling {}: {state}", fmt_cpus(s))
            }
        };
        let errs = if self.errors.is_empty() { String::new() } else { format!(" [{}]", self.errors.join("; ")) };
        format!("core {}: {own}; {sib}{errs}", self.core)
    }
}

/// Who holds a core's lock, as its lock file records it (best effort: the lock is the `flock`,
/// the text is for the message).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoreHolder {
    pub pid: Option<u32>,
    pub out_dir: Option<String>,
}

impl std::fmt::Display for CoreHolder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (self.pid, self.out_dir.as_deref()) {
            (Some(pid), Some(dir)) => write!(f, "pid {pid}, out_dir {dir}"),
            (Some(pid), None) => write!(f, "pid {pid}"),
            (None, Some(dir)) => write!(f, "out_dir {dir}"),
            (None, None) => write!(f, "holder not recorded"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreLockError {
    /// another process holds the core
    Held { core: u32, path: PathBuf, holder: CoreHolder },
    /// the lock file could not be opened or locked
    Io { core: u32, path: PathBuf, why: String },
}

impl std::fmt::Display for CoreLockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoreLockError::Held { core, path, holder } => {
                write!(f, "core {core} is already taken by another hft-bot ({holder}; lock {}): two bots must never pin one core — give this run another core, or -1 for no pinning", path.display())
            }
            CoreLockError::Io { core, path, why } => write!(f, "the lock of core {core} ({}) could not be taken: {why}", path.display()),
        }
    }
}

/// One core, held by this process until the value is dropped (or the process ends).
#[derive(Debug)]
pub struct CoreLock {
    /// the open file description that carries the `flock`
    _file: File,
    pub path: PathBuf,
    pub core: u32,
}

fn lock_path(dir: &Path, core: u32) -> PathBuf {
    dir.join(format!("hft-bot-core-{core}.lock"))
}

/// `flock(op | LOCK_NB)`: `Ok(false)` = another open file description holds it.
fn try_flock(f: &File, op: libc::c_int) -> std::io::Result<bool> {
    use std::os::unix::io::AsRawFd;
    let rc = unsafe { libc::flock(f.as_raw_fd(), op | libc::LOCK_NB) };
    if rc == 0 {
        return Ok(true);
    }
    let e = std::io::Error::last_os_error();
    if e.kind() == std::io::ErrorKind::WouldBlock {
        Ok(false)
    } else {
        Err(e)
    }
}

fn read_holder(f: &mut File) -> CoreHolder {
    let mut text = String::new();
    let _ = f.seek(SeekFrom::Start(0));
    let _ = (&mut *f).take(4_096).read_to_string(&mut text);
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap_or(serde_json::Value::Null);
    CoreHolder { pid: v.get("pid").and_then(|p| p.as_u64()).and_then(|p| u32::try_from(p).ok()), out_dir: v.get("out_dir").and_then(|d| d.as_str()).map(String::from) }
}

impl CoreLock {
    /// The lock of `core` in `CORE_LOCK_DIR`, recorded as held by the run in `out_dir`.
    pub fn acquire(core: u32, out_dir: &Path) -> Result<CoreLock, CoreLockError> {
        Self::acquire_in(Path::new(CORE_LOCK_DIR), core, out_dir)
    }

    /// `acquire` with the lock directory named (a test's own).  Never waits: a core another
    /// process holds is `Held` at once, with what that process recorded.
    pub fn acquire_in(dir: &Path, core: u32, out_dir: &Path) -> Result<CoreLock, CoreLockError> {
        use std::os::unix::fs::OpenOptionsExt;
        let path = lock_path(dir, core);
        let io = |why: std::io::Error| CoreLockError::Io { core, path: path.clone(), why: why.to_string() };
        // 0666 before the umask: a bot of another user must be able to take the lock later.  When
        // the file is another user's and cannot be opened for writing (a sticky directory under
        // `fs.protected_regular`, a read-only file), a read-only descriptor still carries the
        // `flock`; only the holder record is then not rewritten.
        let (mut file, writable) = match std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).mode(0o666).open(&path) {
            Ok(f) => (f, true),
            Err(first) => match File::open(&path) {
                Ok(f) => (f, false),
                Err(_) => return Err(io(first)),
            },
        };
        match try_flock(&file, libc::LOCK_EX) {
            Ok(true) => {}
            Ok(false) => return Err(CoreLockError::Held { core, path, holder: read_holder(&mut file) }),
            Err(e) => return Err(io(e)),
        }
        if writable {
            let record = serde_json::json!({ "pid": std::process::id(), "out_dir": out_dir.display().to_string(), "core": core, "since_unix_ns": crate::streams::unix_ns_now() });
            let _ = file.set_len(0);
            let _ = file.seek(SeekFrom::Start(0));
            let _ = file.write_all(format!("{record}\n").as_bytes());
            let _ = file.flush();
        }
        Ok(CoreLock { _file: file, path, core })
    }

    /// Who holds `core` right now, without taking it: `Ok(None)` = free.  A shared, non-blocking
    /// probe released at once (`check-config`); for the instant it is held, a bot starting on the
    /// same core would be refused.
    pub fn holder_in(dir: &Path, core: u32) -> Result<Option<CoreHolder>, String> {
        let path = lock_path(dir, core);
        let mut file = match File::open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        match try_flock(&file, libc::LOCK_SH) {
            Ok(true) => Ok(None),
            Ok(false) => Ok(Some(read_holder(&mut file))),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }
}

/// What `claim_hot_core` is asked: the config's two keys, whether the run sends, and where the
/// lock files and the kernel's topology are (`CORE_LOCK_DIR`, `SYSFS_CPU` on the box).
#[derive(Debug, Clone, Copy)]
pub struct HotCoreArgs<'a> {
    /// `ops.hot_core`; negative = no pinning
    pub core: i32,
    /// `ops.require_pinning`
    pub require_pinning: bool,
    /// the run sends (`mode.shadow = false` in run mode)
    pub live: bool,
    /// the run's `paths.out_dir`, recorded in the lock file
    pub out_dir: &'a Path,
    pub lock_dir: &'a Path,
    pub sysfs_cpu: &'a Path,
}

/// The hot core as claimed at start: the lock (held until the run ends), whether the hot thread
/// may pin, and what to tell the operator.
#[derive(Debug)]
pub struct HotCore {
    pub lock: Option<CoreLock>,
    /// the hot thread pins to the core (and spins); `false` = it runs unpinned and yields
    pub pin: bool,
    pub warnings: Vec<String>,
    pub isolation: Option<CoreIsolation>,
}

/// The isolation half of the start-up rule (review HI-8), on what `CoreIsolation::read` found:
/// `Err` = a run with these keys refuses to start (LIVE with `ops.require_pinning` on a core the
/// kernel does not isolate, or whose state could not be read — with how to isolate it); `Ok` =
/// it starts, with these warnings (a shadow run or a run that does not require its pin on such a
/// core; a sibling hardware thread that is not isolated, in every case).  `check-config` prints
/// the same verdict without taking the core.
pub fn isolation_rule(iso: &CoreIsolation, live: bool, require_pinning: bool, sysfs_cpu: &Path) -> Result<Vec<String>, String> {
    let core = iso.core;
    let mut warnings = Vec::new();
    if iso.isolated != Some(true) {
        let state = match iso.isolated_cpus.as_ref() {
            Some(l) => format!("the kernel's isolated list is {}", fmt_cpus(l)),
            None => format!("the kernel's isolated list could not be read ({})", iso.errors.join("; ")),
        };
        let how = format!(
            "ops.hot_core {core} is not an isolated core ({state}): the pinned hot thread spins, and on a core the scheduler also uses it is preempted in the middle of a trigger.  To isolate it: add `isolcpus=managed_irq,domain,<core>,<sibling> nohz_full=<core>,<sibling> rcu_nocbs=<core>,<sibling>` to the kernel line, reboot, and check that `cat {}/isolated` lists it (deploy/VPS_RUNBOOK.md §A.2)",
            sysfs_cpu.display()
        );
        if live && require_pinning {
            return Err(format!("ops.require_pinning: {how}"));
        }
        warnings.push(how);
    }
    let loose = iso.siblings_not_isolated();
    if !loose.is_empty() {
        warnings.push(format!(
            "core {core}'s SMT sibling {} is not isolated: whatever the scheduler runs there shares the physical core with the spinning hot thread — isolate it too and leave it idle (deploy/VPS_RUNBOOK.md §A.2)",
            fmt_cpus(&loose)
        ));
    }
    Ok(warnings)
}

/// The start-up rule (review J2 + HI-8), before anything is created:
///
/// 1. the core's lock is taken.  Held by another bot: with `ops.require_pinning` the start is
///    refused, naming that bot's `out_dir`; without it this run does not pin (a warning) — two
///    bots never spin on one core.
/// 2. the kernel's isolated set is read.  A LIVE run with `ops.require_pinning` refuses a core
///    that is not isolated (or whose state cannot be read), saying how to isolate it; a shadow
///    run, or a run that does not require the pin, is warned.  A sibling hardware thread that is
///    not isolated is a warning in every case.
pub fn claim_hot_core(a: &HotCoreArgs<'_>) -> Result<HotCore, String> {
    let Ok(core) = u32::try_from(a.core) else {
        return Ok(HotCore { lock: None, pin: false, warnings: Vec::new(), isolation: None });
    };
    let lock = match CoreLock::acquire_in(a.lock_dir, core, a.out_dir) {
        Ok(l) => l,
        Err(e) if a.require_pinning => return Err(format!("ops.require_pinning: ops.hot_core — {e}")),
        Err(e) => {
            let w = format!("ops.hot_core — {e}.  ops.require_pinning is false: this run does NOT pin its hot thread (it yields instead of spinning)");
            return Ok(HotCore { lock: None, pin: false, warnings: vec![w], isolation: None });
        }
    };
    let iso = CoreIsolation::read(a.sysfs_cpu, core);
    // a refusal drops the lock with it: the core stays free
    let warnings = isolation_rule(&iso, a.live, a.require_pinning, a.sysfs_cpu)?;
    Ok(HotCore { lock: Some(lock), pin: true, warnings, isolation: Some(iso) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hft-cores-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("mkdir");
        d
    }

    /// A stand-in for `/sys/devices/system/cpu`: the isolated list and one core's sibling list
    /// (`None` = the file is absent).
    fn sysfs(dir: &Path, isolated: Option<&str>, core: u32, siblings: Option<&str>) -> PathBuf {
        let root = dir.join("cpu");
        let topo = root.join(format!("cpu{core}/topology"));
        std::fs::create_dir_all(&topo).expect("mkdir");
        let put = |path: PathBuf, text: Option<&str>| match text {
            Some(t) => std::fs::write(path, t).expect("write"),
            None => {
                let _ = std::fs::remove_file(path);
            }
        };
        put(root.join("isolated"), isolated);
        put(topo.join("thread_siblings_list"), siblings);
        root
    }

    /// HI-8: the kernel's cpulist format, as `/sys/devices/system/cpu/isolated` and
    /// `thread_siblings_list` print it.
    #[test]
    fn the_kernels_cpu_list_parses() {
        assert_eq!(parse_cpu_list("7,55\n"), Ok(vec![7, 55]));
        assert_eq!(parse_cpu_list("6-7"), Ok(vec![6, 7]));
        assert_eq!(parse_cpu_list("0-3,8-11\n"), Ok(vec![0, 1, 2, 3, 8, 9, 10, 11]));
        assert_eq!(parse_cpu_list("6-7,54-55"), Ok(vec![6, 7, 54, 55]));
        assert_eq!(parse_cpu_list("55, 7 ,7"), Ok(vec![7, 55]), "sorted, each CPU once, blanks tolerated");
        assert_eq!(parse_cpu_list("\n"), Ok(vec![]), "no isolated CPU: an empty line (this laptop)");
        assert_eq!(parse_cpu_list(""), Ok(vec![]));
        assert_eq!(parse_cpu_list("3"), Ok(vec![3]));
        for bad in ["7-6", "a", "7,", "-", "7-", "0-3:2", "1,,2", "99999999", "0-4294967295"] {
            assert!(parse_cpu_list(bad).is_err(), "{bad:?} is not a cpulist");
        }
    }

    /// HI-8: the isolation state, the SMT sibling and the sibling's own state come from the two
    /// sysfs files, read through a directory the caller names — never from the machine the test
    /// runs on.
    #[test]
    fn a_cores_isolation_and_its_sibling_are_read_from_sysfs() {
        let dir = scratch("iso");
        // the box as the runbook sets it up: core 7 and its sibling 55, both isolated
        let root = sysfs(&dir, Some("7,55\n"), 7, Some("7,55\n"));
        let iso = CoreIsolation::read(&root, 7);
        assert_eq!((iso.isolated, iso.siblings.clone(), iso.siblings_not_isolated()), (Some(true), Some(vec![55]), vec![]));
        assert!(iso.errors.is_empty());
        let s = iso.summary();
        assert!(s.contains("core 7: isolated") && s.contains("7,55") && s.contains("SMT sibling 55: isolated"), "{s}");
        // the core isolated, its sibling left to the scheduler
        let root = sysfs(&dir, Some("7\n"), 7, Some("7,55\n"));
        let iso = CoreIsolation::read(&root, 7);
        assert_eq!((iso.isolated, iso.siblings_not_isolated()), (Some(true), vec![55]));
        assert!(iso.summary().contains("SMT sibling 55: NOT isolated"), "{}", iso.summary());
        // a range, and a core outside it
        let root = sysfs(&dir, Some("6-7\n"), 5, Some("5\n"));
        let iso = CoreIsolation::read(&root, 5);
        assert_eq!((iso.isolated, iso.siblings.clone()), (Some(false), Some(vec![])));
        let s = iso.summary();
        assert!(s.contains("core 5: NOT isolated") && s.contains("6,7") && s.contains("no SMT sibling"), "{s}");
        // nothing isolated at all (the laptop): an empty line
        let root = sysfs(&dir, Some("\n"), 7, Some("3,7\n"));
        let iso = CoreIsolation::read(&root, 7);
        assert_eq!((iso.isolated, iso.isolated_cpus.clone(), iso.siblings_not_isolated()), (Some(false), Some(vec![]), vec![3]));
        assert!(iso.summary().contains("kernel isolated list: empty"), "{}", iso.summary());
        // files that are not there or do not parse: unknown, never a guess, and the file is named
        let root = sysfs(&dir, None, 7, Some("seven\n"));
        let iso = CoreIsolation::read(&root, 7);
        assert_eq!((iso.isolated, iso.isolated_cpus.clone(), iso.siblings.clone()), (None, None, None));
        assert_eq!(iso.errors.len(), 2, "{:?}", iso.errors);
        assert!(iso.errors[0].contains("isolated") && iso.errors[1].contains("thread_siblings_list"), "{:?}", iso.errors);
        assert!(iso.summary().contains("isolation unknown") && iso.summary().contains("SMT sibling unknown"), "{}", iso.summary());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// J2: two bots never hold one core.  Two locks in one process stand for the two processes
    /// (`flock` belongs to the open file description, so a second open of the file is refused
    /// exactly as another process's would be).
    #[test]
    fn two_bots_never_hold_one_core() {
        let dir = scratch("lock");
        let live = CoreLock::acquire_in(&dir, 7, Path::new("bot/out_live_tiers")).expect("the first bot takes core 7");
        assert_eq!(live.core, 7);
        assert!(live.path.ends_with("hft-bot-core-7.lock"));
        // the companion: refused at once, and told whose core it is
        let err = CoreLock::acquire_in(&dir, 7, Path::new("bot/out_tiers")).expect_err("a second bot on core 7");
        match &err {
            CoreLockError::Held { core, holder, .. } => {
                assert_eq!(*core, 7);
                assert_eq!(holder.out_dir.as_deref(), Some("bot/out_live_tiers"), "the holder's out_dir, from the lock file");
                assert_eq!(holder.pid, Some(std::process::id()));
            }
            other => panic!("held, not {other:?}"),
        }
        let text = err.to_string();
        assert!(text.contains("core 7") && text.contains("bot/out_live_tiers") && text.contains("two bots must never pin one core"), "{text}");
        assert_eq!(CoreLock::holder_in(&dir, 7).expect("probe").and_then(|h| h.out_dir), Some("bot/out_live_tiers".to_string()));
        // another core is free
        let other = CoreLock::acquire_in(&dir, 6, Path::new("bot/out_tiers")).expect("core 6 is free");
        assert_eq!(CoreLock::holder_in(&dir, 5), Ok(None), "no file: free");
        // the first bot ends (its descriptor closes): the core is free again, and the record is the new holder's
        drop(live);
        assert_eq!(CoreLock::holder_in(&dir, 7), Ok(None), "released with the process");
        let again = CoreLock::acquire_in(&dir, 7, Path::new("bot/out_tiers")).expect("free after the first bot ended");
        let err = CoreLock::acquire_in(&dir, 7, Path::new("bot/out_x")).expect_err("held again");
        assert!(matches!(&err, CoreLockError::Held { holder, .. } if holder.out_dir.as_deref() == Some("bot/out_tiers")), "{err:?}");
        drop((other, again));
        // a lock directory that is not there: an error that names the file, not a silent pass
        let err = CoreLock::acquire_in(&dir.join("absent"), 7, Path::new("x")).expect_err("no directory");
        assert!(matches!(err, CoreLockError::Io { .. }), "{err:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// J2 + HI-8, the start-up rule: the lock before the pin; a held core refuses a run that
    /// requires its pin and leaves any other run unpinned; a LIVE run that requires its pin
    /// refuses a core the kernel does not isolate, a shadow run is warned.
    #[test]
    fn the_hot_core_is_claimed_before_the_thread_pins() {
        let dir = scratch("claim");
        let locks = dir.join("locks");
        std::fs::create_dir_all(&locks).expect("mkdir");
        let isolated = sysfs(&dir.join("a"), Some("7,55\n"), 7, Some("7,55\n"));
        let plain = sysfs(&dir.join("b"), Some("\n"), 7, Some("3,7\n"));
        let half = sysfs(&dir.join("c"), Some("7\n"), 7, Some("7,55\n"));
        let unknown = sysfs(&dir.join("d"), None, 7, None);
        let claim = |core: i32, require: bool, live: bool, out: &str, sys: &Path| claim_hot_core(&HotCoreArgs { core, require_pinning: require, live, out_dir: Path::new(out), lock_dir: &locks, sysfs_cpu: sys });
        // no pinning asked (the laptop's -1): nothing is locked, nothing is read
        let h = claim(-1, true, true, "bot/out_a", &plain).expect("no pinning");
        assert!(h.lock.is_none() && !h.pin && h.warnings.is_empty() && h.isolation.is_none());
        // the live bot on an isolated core with an isolated sibling: pinned, nothing to say
        let live = claim(7, true, true, "bot/out_live_tiers", &isolated).expect("the live bot");
        assert!(live.pin && live.lock.is_some() && live.warnings.is_empty(), "{:?}", live.warnings);
        // a companion with the same core and require_pinning (the shadow twin): refused by name
        let e = claim(7, true, false, "bot/out_shadow_live_tiers", &isolated).expect_err("the companion");
        assert!(e.contains("ops.require_pinning") && e.contains("core 7") && e.contains("bot/out_live_tiers"), "{e}");
        // …without require_pinning it runs, unpinned, with a warning
        let c = claim(7, false, false, "bot/out_tiers", &isolated).expect("the companion runs unpinned");
        assert!(!c.pin && c.lock.is_none(), "it must not pin a core another bot holds");
        assert!(c.warnings.len() == 1 && c.warnings[0].contains("bot/out_live_tiers") && c.warnings[0].contains("does NOT pin"), "{:?}", c.warnings);
        drop(live);
        // a LIVE run that requires its pin, on a core the kernel does not isolate: refused, with the remedy
        let e = claim(7, true, true, "bot/out_live_tiers", &plain).expect_err("not isolated");
        assert!(e.contains("not an isolated core") && e.contains("isolcpus=") && e.contains("deploy/VPS_RUNBOOK.md"), "{e}");
        // …and the refusal left the core free (the lock is dropped with the refusal)
        assert_eq!(CoreLock::holder_in(&locks, 7), Ok(None));
        // …the isolated list unreadable: the same refusal, the file named
        let e = claim(7, true, true, "bot/out_live_tiers", &unknown).expect_err("unknown is not isolated");
        assert!(e.contains("could not be read") && e.contains("isolated"), "{e}");
        // a shadow run on the same core: warned (the core and its sibling), pinned
        let s = claim(7, true, false, "bot/out_tiers", &plain).expect("a shadow run is warned");
        assert!(s.pin && s.lock.is_some());
        assert_eq!(s.warnings.len(), 2, "{:?}", s.warnings);
        assert!(s.warnings[0].contains("not an isolated core") && s.warnings[1].contains("SMT sibling 3"), "{:?}", s.warnings);
        drop(s);
        // a live run that does not require its pin: warned, never refused
        let l = claim(7, false, true, "bot/out_live", &plain).expect("warned");
        assert!(l.pin && l.warnings.iter().any(|w| w.contains("not an isolated core")));
        drop(l);
        // the core isolated, its sibling not: the live run starts and is told about the sibling
        let l = claim(7, true, true, "bot/out_live", &half).expect("the core itself is isolated");
        assert!(l.pin && l.warnings.len() == 1 && l.warnings[0].contains("SMT sibling 55"), "{:?}", l.warnings);
        assert_eq!(l.isolation.as_ref().map(|i| i.isolated), Some(Some(true)));
        drop(l);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
