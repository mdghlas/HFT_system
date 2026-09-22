//! Configuration: command-line flags, the API key lookup (environment first, then a
//! `.env` file in the working directory) and the constants of the signal study that the
//! engine reproduces.
//!
//! Nothing in this module touches the network. The key is handed to the caller and is
//! never logged or written to disk.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};

/// pump.fun bonding-curve program.
pub const PUMP_PROGRAM: &str = "6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P";
/// pump.fun Mayhem autotrader program; excluded at the subscription level.
pub const MAYHEM_PROGRAM: &str = "MAyhSmzXzV1pTf7LsNkrNwkWKTo4ougAJ1PPg47MD4e";
/// Helius Enhanced WebSocket endpoint (the key is appended as `?api-key=`).
pub const DEFAULT_WS_URL: &str = "wss://mainnet.helius-rpc.com";
/// Billing: 2 credits per 0.1 MB of uncompressed streamed data.
pub const CREDITS_PER_MB: f64 = 20.0;
/// Billing: 1 credit per connection opened.
pub const CREDITS_PER_CONNECTION: f64 = 1.0;
/// Measured in the live probe: about 24,000 credits per hour of streaming.
pub const PROBE_CREDITS_PER_HOUR: f64 = 24_000.0;
/// Interval between WebSocket pings (Helius closes idle sockets after 10 minutes).
pub const PING_INTERVAL: Duration = Duration::from_secs(30);
/// Silence on the stream that is reported as a warning.
pub const SILENCE_WARN: Duration = Duration::from_secs(20);
/// Silence on the stream that forces a reconnect.
pub const SILENCE_RECONNECT: Duration = Duration::from_secs(60);
/// Reconnect backoff bounds (doubling).
pub const BACKOFF_MIN: Duration = Duration::from_secs(1);
pub const BACKOFF_MAX: Duration = Duration::from_secs(30);
/// A session that streamed notifications for at least this long counts as healthy: only then
/// does the backoff go back to `BACKOFF_MIN` (an ack-then-close loop keeps doubling).
pub const HEALTHY_SESSION: Duration = Duration::from_secs(60);
/// Consecutive rejections (an HTTP 4xx handshake such as 401 on a bad key, or a JSON-RPC
/// error reply to `transactionSubscribe`) that end the process as a configuration error
/// (exit 2) while no subscription has ever been acknowledged: 1 s + 2 s of backoff, so a
/// wrong key is reported within about 3 s.
pub const MAX_REJECTIONS_BEFORE_SUBSCRIBED: u32 = 3;
/// The same limit once a subscription has worked (a key revoked or a plan exhausted mid-run):
/// about eight minutes at the 30 s backoff cap, so a short outage at the gateway is survived.
pub const MAX_REJECTIONS_AFTER_SUBSCRIBED: u32 = 20;
/// Rotated log files kept (`logs/scorer.log.<date>`, one per UTC day).
pub const LOG_KEEP_DAYS: usize = 14;
/// Recency weighting half-life for every weighted mean: 24 hours of slots.
pub const RECENCY_HALF_LIFE_SLOTS: f64 = 216_000.0;
/// Trigger outcomes retained per wallet and per creator.
pub const MAX_OUTCOMES: usize = 50;
/// Global caps on retained outcomes across the whole wallet / creator map (64 B and 88 B
/// each in memory): when reached, the least-recently-seen entries are evicted even below
/// the entry caps, which bounds the outcome rows to roughly 192 MB + 88 MB on the worst
/// day; with the 88 B route histogram, the 88 B all-time history (plus 20 B per active day
/// in its 30-day ring, 600 B at most) per entry and the map overhead the accumulators then
/// take about 385 MB, or up to 625 MB if every entry were active on all 30 days.
pub const MAX_WALLET_OUTCOMES_TOTAL: usize = 3_000_000;
pub const MAX_CREATOR_OUTCOMES_TOTAL: usize = 1_000_000;
/// UTC days kept in the per-accumulator daily ring (consistency across days).
pub const HISTORY_DAYS: usize = 30;
/// Slot rate used to turn "slots since seen" into hours (`hours_since_seen`).
pub const SLOTS_PER_SECOND: f64 = 2.5;
/// Largest copy size the edge figures are valid for: the simulation buys exactly this much
/// (`curve::COPY_SOL`), a bigger copy moves the curve more than the measured edge assumed.
pub const IMPACT_CAP_SOL: f64 = 1.0;
/// A mint is dropped this many slots after its last trade.
pub const MINT_PRUNE_SLOTS: u64 = 300;
/// Minimum trade log retained per mint, in slots.
pub const MINT_LOG_SLOTS: u64 = 40;
/// Rug detection window for creators, in slots after the dev buy.
pub const RUG_WINDOW_SLOTS: u64 = 30;
/// Share of the dev-buy tokens the creator must sell inside the rug window to count as a rug.
pub const RUG_SHARE: f64 = 0.5;
/// Number of fill positions simulated for creator launches (position 1 = right behind the dev buy).
pub const CREATOR_POSITIONS: usize = 6;
/// Largest horizon the trade log supports.
pub const MAX_HORIZON: u64 = 38;
/// A registry entry is `dormant` (and archived at the next registry write) after this many
/// hours without a trigger, by default (`--registry-dormant-hours`).
pub const DEFAULT_DORMANT_HOURS: f64 = 168.0;

/// When a wallet or creator gets its permanent registry entry (`--registry-bar`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum RegistryBar {
    /// The first report round that finds the entry listed and `confirmed`, whatever its class.
    #[default]
    Confirmed,
    /// The first report round that finds it listed with class hot / strict (creators: good /
    /// strong), or listed and confirmed: about twice as many entries per day.
    Listed,
}

impl RegistryBar {
    pub fn name(self) -> &'static str {
        match self {
            RegistryBar::Confirmed => "confirmed",
            RegistryBar::Listed => "listed",
        }
    }
}

/// Command-line flags. Every duration accepts `30s`, `5m`, `1h` or a bare number of seconds.
#[derive(Parser, Debug, Clone)]
#[command(
    name = "pump-scorer",
    version,
    about = "Scores pump.fun wallets and creators from the Helius Enhanced WebSocket"
)]
pub struct Cli {
    /// Subscription commitment: processed, confirmed or finalized.
    #[arg(long, default_value = "processed")]
    pub commitment: String,
    /// How often the report files (JSON, CSV, timestamped snapshots) are rewritten.
    #[arg(long, default_value = "15m", value_parser = parse_duration)]
    pub report_interval: Duration,
    /// How often <out-dir>/state.json (the checkpoint a restart resumes from) is rewritten;
    /// it is also written on shutdown. Independent of --report-interval because the
    /// checkpoint holds every retained outcome as a JSON row of about 140 (wallet) to
    /// 190 (creator) bytes: roughly 660 MB at the accumulator caps, and twice that on disk
    /// while the new file is written next to the old one.
    #[arg(long, default_value = "10m", value_parser = parse_duration)]
    pub checkpoint_interval: Duration,
    /// How often the top tables are printed to the terminal.
    #[arg(long, default_value = "5m", value_parser = parse_duration)]
    pub table_interval: Duration,
    /// How often the one-line status is printed.
    #[arg(long, default_value = "30s", value_parser = parse_duration)]
    pub status_interval: Duration,
    /// Credit budget; the program stops the stream and exits when it is reached.
    #[arg(long, default_value_t = 8_500_000.0)]
    pub credit_budget: f64,
    /// Minimum evaluated outcomes before a wallet or creator is listed (below: candidate).
    #[arg(long, default_value_t = 3)]
    pub min_samples: usize,
    /// Listing additionally requires a median of at least this many followers_5 (distinct
    /// other wallets buying behind the trigger through slot s + 5).
    #[arg(long, default_value_t = 0)]
    pub min_followers: u32,
    /// Keep only confirmed entries (n >= 5, t_stat >= 2, f5_others median >= 1 SOL, median
    /// followers_5 >= 2) in the ranked lists and the CSVs; candidates are unaffected.
    #[arg(long)]
    pub confirmed_only: bool,
    /// Minimum buy size in SOL for a wallet trigger.
    #[arg(long, default_value_t = 0.5)]
    pub min_trigger_sol: f64,
    /// Minimum dev buy in SOL for a creator trigger (the study's candidate floor).
    #[arg(long, default_value_t = 0.3)]
    pub min_dev_buy_sol: f64,
    /// Maximum real SOL in the curve before the trade for a wallet trigger.
    #[arg(long, default_value_t = 60.0)]
    pub max_curve_sol: f64,
    /// Outcome horizon H in slots (10 to 38).
    #[arg(long, default_value_t = 20)]
    pub horizon: u64,
    /// Directory for reports, snapshots and the state checkpoint.
    #[arg(long, default_value = "out")]
    pub out_dir: PathBuf,
    /// Directory for the rolling log file.
    #[arg(long, default_value = "logs")]
    pub log_dir: PathBuf,
    /// Accepted for compatibility: <out-dir>/state.json is resumed automatically whenever
    /// it exists, so this flag changes nothing.
    #[arg(long)]
    pub resume: bool,
    /// Ignore an existing <out-dir>/state.json (it is moved to state.json.bak first) and
    /// start a new analysis with an empty credit meter. The registry (registry.json and
    /// registry_archive.jsonl) is kept.
    #[arg(long, conflicts_with = "resume")]
    pub fresh: bool,
    /// Merge the checkpoint file at PATH (any version from 3 up, migrated on the fly) into
    /// the accumulators after <out-dir>/state.json has been resumed, then continue: the
    /// merged state is persisted at the next checkpoint. Idempotent: the file's identity
    /// (saved_at, last_slot) is recorded in state.json and a file already merged is
    /// skipped, so the flag can stay on a permanent command line. May be repeated.
    #[arg(long, value_name = "PATH")]
    pub import_checkpoint: Vec<PathBuf>,
    /// Move an existing <out-dir>/registry.json to registry.json.bak and
    /// registry_archive.jsonl to registry_archive.jsonl.bak (timestamped names when those
    /// are taken, never over an earlier backup) and start with an empty registry (the
    /// permanent record of every wallet and creator ever registered).
    #[arg(long)]
    pub fresh_registry: bool,
    /// When a wallet or creator gets its registry entry: `confirmed` = the first report
    /// round that finds it listed and confirmed (any class); `listed` = the first round
    /// that finds it listed with class hot / strict / good / strong, or listed and confirmed
    /// (about twice as many entries per day). Entries already in the file are kept whatever
    /// the bar.
    #[arg(long, value_enum, default_value_t = RegistryBar::Confirmed)]
    pub registry_bar: RegistryBar,
    /// How often <out-dir>/registry.json and registry.csv are rewritten (also on shutdown);
    /// every write round first appends the dormant entries to registry_archive.jsonl and
    /// drops them from memory. Independent of --report-interval: the registry is the one
    /// file that grows with every wallet ever registered.
    #[arg(long, default_value = "1h", value_parser = parse_duration)]
    pub registry_interval: Duration,
    /// Hours without a trigger after which a registry entry is `dormant` (active up to 24 h,
    /// idle in between): dormant entries leave the follow list and the eviction shield, and
    /// the next registry write moves them to the append-only archive.
    #[arg(long, default_value_t = DEFAULT_DORMANT_HOURS)]
    pub registry_dormant_hours: f64,
    /// Entries written into follow_list.json / .csv after the grouping and ranking (0 = all);
    /// the counts block keeps the full totals so a reader knows how many were cut.
    #[arg(long, default_value_t = 500)]
    pub follow_top: usize,
    /// Wallet map cap (least-recently-seen eviction).
    #[arg(long, default_value_t = 300_000)]
    pub max_wallets: usize,
    /// Creator map cap (least-recently-seen eviction).
    #[arg(long, default_value_t = 100_000)]
    pub max_creators: usize,
    /// Socket-to-engine channel capacity (messages are dropped and counted when full).
    #[arg(long, default_value_t = 4096)]
    pub channel_capacity: usize,
    /// Wallets shown in the terminal table.
    #[arg(long, default_value_t = 20)]
    pub top_wallets: usize,
    /// Creators shown in the terminal table.
    #[arg(long, default_value_t = 10)]
    pub top_creators: usize,
    /// Follow-list entries shown in the terminal table.
    #[arg(long, default_value_t = 10)]
    pub top_follow: usize,
    /// Timestamped snapshot files kept per kind (older ones are deleted): 24 at the default
    /// report interval is six hours of ranking history.
    #[arg(long, default_value_t = 24)]
    pub snapshot_keep: usize,
    /// Listed entries written into each timestamped snapshot (0 = all). The snapshots are
    /// compact JSON of the top of the ranking; wallets_latest.json always holds everything.
    #[arg(long, default_value_t = 500)]
    pub snapshot_top: usize,
    /// WebSocket endpoint (the key is appended).
    #[arg(long, default_value = DEFAULT_WS_URL)]
    pub ws_url: String,
    /// Put the Mayhem autotrader program in accountExclude. Saves about 8% of bytes but
    /// ALSO DROPS EVERY create_v2 TRANSACTION (they reference that program), so no creator
    /// is ever scored. Off by default; mayhem trades are filtered by their event flag instead.
    #[arg(long)]
    pub exclude_mayhem_program: bool,
    /// Decode a getTransaction (encoding base64) JSON file, print its pump.fun events and exit.
    #[arg(long, value_name = "FILE")]
    pub decode_file: Option<PathBuf>,
    /// Test hook: endpoint used for the very first connection attempt only.
    #[arg(long, hide = true)]
    pub first_attempt_url: Option<String>,
    /// Test hook: drop the socket once after this many seconds of streaming.
    #[arg(long, hide = true)]
    pub chaos_disconnect_after_secs: Option<u64>,
}

impl Cli {
    /// Rejects configurations the engine cannot honour.
    pub fn validate(&self) -> Result<()> {
        if !matches!(self.commitment.as_str(), "processed" | "confirmed" | "finalized") {
            bail!("--commitment must be processed, confirmed or finalized");
        }
        if self.horizon < 10 || self.horizon > MAX_HORIZON {
            bail!("--horizon must be between 10 and {MAX_HORIZON} slots");
        }
        if self.credit_budget <= 0.0 {
            bail!("--credit-budget must be positive");
        }
        if self.min_samples == 0 {
            bail!("--min-samples must be at least 1");
        }
        if self.channel_capacity == 0 {
            bail!("--channel-capacity must be at least 1");
        }
        if self.max_wallets < 1000 || self.max_creators < 1000 {
            bail!("--max-wallets and --max-creators must be at least 1000");
        }
        if self.registry_dormant_hours <= 0.0 || !self.registry_dormant_hours.is_finite() {
            bail!("--registry-dormant-hours must be a positive number of hours");
        }
        if !self.ws_url.starts_with("wss://") && !self.ws_url.starts_with("ws://") {
            bail!("--ws-url must start with wss:// or ws://");
        }
        Ok(())
    }

    /// Slots of trade log kept per mint: enough for the horizon and the rug window.
    pub fn retain_slots(&self) -> u64 {
        MINT_LOG_SLOTS.max(self.horizon + 2).max(RUG_WINDOW_SLOTS + 2)
    }
}

/// Parses `30`, `30s`, `5m`, `1.5h`.
pub fn parse_duration(s: &str) -> std::result::Result<Duration, String> {
    let s = s.trim();
    let split = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let n: f64 = num
        .parse()
        .map_err(|_| format!("'{s}' is not a duration (use 30s, 5m, 1h)"))?;
    let mult = match unit.trim() {
        "" | "s" | "sec" | "secs" => 1.0,
        "m" | "min" | "mins" => 60.0,
        "h" | "hr" | "hours" => 3600.0,
        other => return Err(format!("unknown duration unit '{other}'")),
    };
    if n <= 0.0 || !n.is_finite() {
        return Err(format!("duration '{s}' must be positive"));
    }
    Ok(Duration::from_secs_f64(n * mult))
}

/// Reads `HELIUS_API_KEY` from the environment, then from `./.env` (`KEY=value` lines,
/// optional `export` prefix and quotes). The value is never logged.
pub fn load_api_key() -> Result<String> {
    if let Ok(k) = std::env::var("HELIUS_API_KEY") {
        let k = k.trim();
        if !k.is_empty() {
            return Ok(k.to_string());
        }
    }
    if let Ok(text) = std::fs::read_to_string(".env") {
        for line in text.lines() {
            let line = line.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            if let Some((k, v)) = line.split_once('=')
                && k.trim() == "HELIUS_API_KEY"
            {
                let v = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !v.is_empty() {
                    return Ok(v.to_string());
                }
            }
        }
    }
    bail!(
        "HELIUS_API_KEY is not set: export it or put HELIUS_API_KEY=<key> into ./.env (see .env.example)"
    )
}

/// Ensures the output and log directories exist.
pub fn prepare_dirs(cli: &Cli) -> Result<()> {
    std::fs::create_dir_all(&cli.out_dir)
        .with_context(|| format!("creating {}", cli.out_dir.display()))?;
    std::fs::create_dir_all(&cli.log_dir)
        .with_context(|| format!("creating {}", cli.log_dir.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_parse() {
        assert_eq!(parse_duration("30"), Ok(Duration::from_secs(30)));
        assert_eq!(parse_duration("30s"), Ok(Duration::from_secs(30)));
        assert_eq!(parse_duration("5m"), Ok(Duration::from_secs(300)));
        assert_eq!(parse_duration("1.5h"), Ok(Duration::from_secs(5400)));
        assert!(parse_duration("0s").is_err());
        assert!(parse_duration("abc").is_err());
        assert!(parse_duration("5d").is_err());
    }

    #[test]
    fn defaults_bound_the_disk_footprint() {
        let cli = Cli::parse_from(["pump-scorer"]);
        assert_eq!(cli.snapshot_keep, 24);
        assert_eq!(cli.snapshot_top, 500);
        assert_eq!(cli.checkpoint_interval, Duration::from_secs(600));
        assert_eq!(cli.report_interval, Duration::from_secs(900));
        assert_eq!(cli.min_followers, 0);
        assert!(!cli.confirmed_only && !cli.fresh && !cli.resume);
        assert_eq!(cli.registry_bar, RegistryBar::Confirmed);
        assert_eq!(cli.registry_interval, Duration::from_secs(3600));
        assert_eq!(cli.registry_dormant_hours, DEFAULT_DORMANT_HOURS);
        assert_eq!(cli.follow_top, 500);
        assert!(cli.validate().is_ok());
        let cli = Cli::parse_from(["pump-scorer", "--registry-bar", "listed", "--registry-interval", "30s", "--registry-dormant-hours", "0.001", "--follow-top", "0"]);
        assert_eq!(cli.registry_bar, RegistryBar::Listed);
        assert_eq!(cli.registry_interval, Duration::from_secs(30));
        assert!((cli.registry_dormant_hours - 0.001).abs() < 1e-12 && cli.follow_top == 0);
        assert!(cli.validate().is_ok());
        assert!(Cli::parse_from(["pump-scorer", "--registry-dormant-hours", "0"]).validate().is_err());
        assert!(Cli::try_parse_from(["pump-scorer", "--registry-bar", "hot"]).is_err());
        let cli = Cli::parse_from(["pump-scorer", "--fresh", "--confirmed-only", "--min-followers", "2"]);
        assert!(cli.fresh && cli.confirmed_only && cli.min_followers == 2);
        assert!(!cli.fresh_registry, "--fresh leaves the registry alone");
        assert!(Cli::parse_from(["pump-scorer", "--fresh-registry"]).fresh_registry);
        assert!(Cli::parse_from(["pump-scorer", "--resume"]).resume, "accepted as a no-op alias");
        assert!(Cli::try_parse_from(["pump-scorer", "--resume", "--fresh"]).is_err());
    }
}
