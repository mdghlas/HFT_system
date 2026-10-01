//! The buy's priority-fee rule (step 3B, 2026-09-30; `docs/NEXT_SESSION.md` step 3B bullet 2,
//! plan `bot/plan_2026-09-30/S3_transaction_guard_parity.md` §1.3).
//!
//! What it does, in plain words: today every buy bids the engine's flat rung
//! (`landing.priority_fee_lamports.buy`).  The target's landed bid grows with the slot's crowd
//! (his p50 1.30M / 10.38M / 21.92M / 47.36M µlamports per CU at 0 / 1 / 2–3 / 4+ rivals,
//! `RESULT_target_copies.md`, decision 72(a)).  This rule lets the bid start from Helius's fee
//! estimate for pump.fun transactions (polled off the hot path, a kind-5 record so a replay reads
//! the same value) and rise by a premium keyed to how contested the lead's slots usually are
//! (the scorer's `bot_hints.contention_tercile`, when it carries one).
//!
//! `fee = clamp(rung, base × premium[tercile], cap)`, where `base` is the fresh estimate
//! (µlamports/CU × the buy's CU limit) when the source is `helius_estimate` and the estimate is
//! younger than `estimate_max_age_ms`, else the rung.  **`enabled: false` (the shipped value)
//! yields the rung exactly** — every shipped engine file carries the block OFF, so nothing
//! changes until the user turns it on.  Every number is an engine key
//! (`landing.priority_fee_rule`); this module holds no constant that moves money.
//!
//! Why program-level estimate accounts and not the coin's curve: a lane-C coin is 0–1 slots old
//! and has no fee history, and a per-trigger fetch (100+ ms) would miss the slot; the estimate
//! is asked for the pump program's transactions every `landing.fee_estimate_poll_ms` from the
//! ops tick (`runtime::maybe_ask_fee_estimate`), never on the trigger path.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use solana_pubkey::Pubkey;

/// The scorer's contention tercile of a lead (`RESULT_heldout_arrival_sight.md:11-13`: the share
/// of the lead's hot triggers with ≥ 2 non-affiliated rivals in the trigger slot; low 0–0.62,
/// mid 0.62–0.80, high 0.80–1.00 on the first half).  Carried by `bot_hints.contention_tercile`
/// when the scorer emits it (a `scorer/` change, pending); absent = `unknown_tercile`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tercile {
    Low,
    Mid,
    High,
}

impl Tercile {
    pub fn parse(s: &str) -> Option<Tercile> {
        match s {
            "low" => Some(Tercile::Low),
            "mid" => Some(Tercile::Mid),
            "high" => Some(Tercile::High),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Tercile::Low => "low",
            Tercile::Mid => "mid",
            Tercile::High => "high",
        }
    }

    pub(crate) fn index(&self) -> usize {
        match self {
            Tercile::Low => 0,
            Tercile::Mid => 1,
            Tercile::High => 2,
        }
    }
}

/// Where the base of the bid comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeeSourceKind {
    /// the rung, then the premium
    Flat,
    /// Helius `getPriorityFeeEstimate` for `estimate_accounts`, at `estimate_level`
    HeliusEstimate,
}

/// The six levels Helius returns (`priorityFeeLevels`; low = 25th, medium = 50th, high = 75th,
/// veryHigh = 95th percentile of the looked-back slots' fees per CU).
pub const ESTIMATE_LEVELS: [&str; 6] = ["min", "low", "medium", "high", "veryHigh", "unsafeMax"];

/// `landing.priority_fee_rule` of the engine file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeeRule {
    pub enabled: bool,
    pub source: FeeSourceKind,
    /// the `accountKeys` of the estimate call (the pump program: the fee market our buys compete in)
    pub estimate_accounts: Vec<Pubkey>,
    /// one of `ESTIMATE_LEVELS`
    pub estimate_level: String,
    /// `lookbackSlots` of the call, 1..=150 (the API's range)
    pub estimate_lookback_slots: u16,
    /// an estimate older than this at build time is ignored (the rung is used)
    pub estimate_max_age_ms: u64,
    /// the most a buy bids in priority, lamports — at or above the rung; with a burst table it
    /// must keep the table inside its bar (`BurstTable::check_bar(cap)`)
    pub cap_lamports_buy: u64,
    /// the multiplier per tercile `[low, mid, high]`, each ≥ 1.0
    pub contention_premium: [f64; 3],
    /// the tercile a lead without a hint is priced as
    pub unknown_tercile: Tercile,
    pub derivation: String,
}

/// How one buy's priority was priced — written on the intent line when the rule is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeeDecision {
    pub lamports: u64,
    /// `rung` (the rule is off), `estimate` (a fresh estimate was the base), `flat_premium`
    /// (the rung was the base: flat source, or a stale / absent estimate)
    pub source: &'static str,
    pub estimate_micro_per_cu: Option<u64>,
    pub estimate_age_ms: Option<u64>,
    pub tercile: Option<Tercile>,
}

impl FeeDecision {
    /// The rule is off: the rung, and nothing else on the line.
    pub fn rung(lamports: u64) -> FeeDecision {
        FeeDecision { lamports, source: "rung", estimate_micro_per_cu: None, estimate_age_ms: None, tercile: None }
    }
}

/// The last `getPriorityFeeEstimate` reply the runtime holds (a kind-5 record, live or replayed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeeEstimate {
    /// µlamports per CU at the rule's level
    pub micro_per_cu: u64,
    /// the record clock when the reply arrived
    pub unix_ns: u64,
}

impl FeeEstimate {
    /// Reads the level out of the reply's `result` (`{"priorityFeeEstimate": …,
    /// "priorityFeeLevels": {"min": …, …}}`; the levels are floats in the API's own shape).
    /// `None` when the reply carries no such level (an error reply, a level name typo).
    pub fn from_rpc(response: &Value, level: &str, unix_ns: u64) -> Option<FeeEstimate> {
        let result = response.get("result").unwrap_or(response);
        let levels = result.get("priorityFeeLevels")?;
        let v = levels.get(level)?.as_f64()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        Some(FeeEstimate { micro_per_cu: v.round() as u64, unix_ns })
    }

    /// The estimate's age at `now_unix_ns` (record clock), ms; 0 when the clock went backwards.
    pub fn age_ms(&self, now_unix_ns: u64) -> u64 {
        now_unix_ns.saturating_sub(self.unix_ns) / 1_000_000
    }
}

impl FeeRule {
    /// Parses the block; every refusal names the key.  `rung` is the file's
    /// `landing.priority_fee_lamports.buy`, which the cap may not undercut.
    pub fn parse(v: &Value, rung: u64) -> Result<FeeRule, String> {
        let o = v.as_object().ok_or("landing.priority_fee_rule must be an object")?;
        let enabled = o.get("enabled").and_then(|b| b.as_bool()).ok_or("landing.priority_fee_rule.enabled must be a bool")?;
        let source = match o.get("source").and_then(|s| s.as_str()) {
            Some("flat") => FeeSourceKind::Flat,
            Some("helius_estimate") => FeeSourceKind::HeliusEstimate,
            other => return Err(format!("landing.priority_fee_rule.source must be \"flat\" or \"helius_estimate\", got {other:?}")),
        };
        let estimate_accounts: Vec<Pubkey> = o
            .get("estimate_accounts")
            .and_then(|a| a.as_array())
            .ok_or("landing.priority_fee_rule.estimate_accounts must be a list of pubkeys")?
            .iter()
            .map(|k| k.as_str().and_then(|s| s.parse::<Pubkey>().ok()).ok_or_else(|| format!("landing.priority_fee_rule.estimate_accounts: {k} is not a pubkey")))
            .collect::<Result<_, _>>()?;
        if source == FeeSourceKind::HeliusEstimate && estimate_accounts.is_empty() {
            return Err("landing.priority_fee_rule.estimate_accounts is empty with source helius_estimate".into());
        }
        let estimate_level = o.get("estimate_level").and_then(|s| s.as_str()).unwrap_or("").to_string();
        if !ESTIMATE_LEVELS.contains(&estimate_level.as_str()) {
            return Err(format!("landing.priority_fee_rule.estimate_level must be one of {ESTIMATE_LEVELS:?}, got {estimate_level:?}"));
        }
        let estimate_lookback_slots = o.get("estimate_lookback_slots").and_then(|n| n.as_u64()).ok_or("landing.priority_fee_rule.estimate_lookback_slots must be a number")?;
        if !(1..=150).contains(&estimate_lookback_slots) {
            return Err(format!("landing.priority_fee_rule.estimate_lookback_slots must be 1..=150 (the API's range), got {estimate_lookback_slots}"));
        }
        let estimate_max_age_ms = o.get("estimate_max_age_ms").and_then(|n| n.as_u64()).filter(|n| *n > 0).ok_or("landing.priority_fee_rule.estimate_max_age_ms must be ≥ 1")?;
        let cap_lamports_buy = o.get("cap_lamports").and_then(|c| c.get("buy")).and_then(|n| n.as_u64()).ok_or("landing.priority_fee_rule.cap_lamports.buy must be a number")?;
        if cap_lamports_buy < rung {
            return Err(format!("landing.priority_fee_rule.cap_lamports.buy {cap_lamports_buy} is under the rung landing.priority_fee_lamports.buy {rung}: the rule never bids below the rung, so the cap cannot either"));
        }
        let prem = o.get("contention_premium").and_then(|p| p.as_object()).ok_or("landing.priority_fee_rule.contention_premium must be an object {low, mid, high}")?;
        let mut contention_premium = [1.0f64; 3];
        for (i, name) in ["low", "mid", "high"].iter().enumerate() {
            let x = prem.get(*name).and_then(|f| f.as_f64()).ok_or_else(|| format!("landing.priority_fee_rule.contention_premium.{name} must be a number"))?;
            if !x.is_finite() || x < 1.0 {
                return Err(format!("landing.priority_fee_rule.contention_premium.{name} must be ≥ 1.0 (the rung is the floor), got {x}"));
            }
            contention_premium[i] = x;
        }
        let unknown_tercile = o.get("unknown_tercile").and_then(|s| s.as_str()).and_then(Tercile::parse).ok_or("landing.priority_fee_rule.unknown_tercile must be low, mid or high")?;
        let derivation = o.get("derivation").and_then(|s| s.as_str()).unwrap_or("").trim().to_string();
        if derivation.is_empty() {
            return Err("landing.priority_fee_rule.derivation is required (where the numbers come from)".into());
        }
        Ok(FeeRule { enabled, source, estimate_accounts, estimate_level, estimate_lookback_slots: estimate_lookback_slots as u16, estimate_max_age_ms, cap_lamports_buy, contention_premium, unknown_tercile, derivation })
    }

    /// The rule polls Helius: on, and the source is the estimate.
    pub fn polls_estimate(&self) -> bool {
        self.enabled && self.source == FeeSourceKind::HeliusEstimate
    }

    /// One buy's priority.  `rung` = `landing.priority_fee_lamports.buy`; `cu_limit` = the buy's
    /// CU limit (the estimate is per CU); `estimate` = the runtime's last reply with its age at
    /// the trigger's record time; `tercile` = the lead's hint.  Off → the rung, byte-identical to
    /// the flat bid.
    pub fn buy_fee(&self, rung: u64, cu_limit: u32, estimate: Option<(FeeEstimate, u64)>, tercile: Option<Tercile>) -> FeeDecision {
        if !self.enabled {
            return FeeDecision::rung(rung);
        }
        let t = tercile.unwrap_or(self.unknown_tercile);
        let premium = self.contention_premium[t.index()];
        let fresh = match (self.source, estimate) {
            (FeeSourceKind::HeliusEstimate, Some((e, age_ms))) if age_ms <= self.estimate_max_age_ms => Some((e, age_ms)),
            _ => None,
        };
        let (base, source) = match fresh {
            // µlamports/CU × CU / 1e6, rounded up: the lamports that buy that price per CU
            Some((e, _)) => ((e.micro_per_cu as u128 * cu_limit as u128).div_ceil(1_000_000) as u64, "estimate"),
            None => (rung, "flat_premium"),
        };
        let scaled = (base as f64 * premium).round();
        let scaled = if scaled.is_finite() && scaled > 0.0 { scaled as u64 } else { 0 };
        let lamports = scaled.clamp(rung, self.cap_lamports_buy.max(rung));
        FeeDecision {
            lamports,
            source,
            estimate_micro_per_cu: fresh.map(|(e, _)| e.micro_per_cu),
            estimate_age_ms: fresh.map(|(_, age)| age),
            tercile: Some(t),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn rule_json(enabled: bool, source: &str) -> Value {
        serde_json::json!({
            "enabled": enabled,
            "source": source,
            "estimate_accounts": ["6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P"],
            "estimate_level": "high",
            "estimate_lookback_slots": 150,
            "estimate_max_age_ms": 3000,
            "cap_lamports": {"buy": 8800000},
            "contention_premium": {"low": 1.0, "mid": 1.2, "high": 2.5},
            "unknown_tercile": "low",
            "derivation": "test"
        })
    }

    #[test]
    fn fee_rule_off_is_the_rung_exactly() {
        let r = FeeRule::parse(&rule_json(false, "helius_estimate"), 1_800_000).unwrap();
        let e = FeeEstimate { micro_per_cu: 50_000_000, unix_ns: 0 };
        let d = r.buy_fee(1_800_000, 105_000, Some((e, 10)), Some(Tercile::High));
        assert_eq!(d, FeeDecision::rung(1_800_000), "off: the rung, no estimate, no tercile on the line");
        assert!(!r.polls_estimate());
    }

    #[test]
    fn fee_rule_premium_by_tercile_and_unknown_is_low() {
        let r = FeeRule::parse(&rule_json(true, "flat"), 1_800_000).unwrap();
        assert_eq!(r.buy_fee(1_800_000, 105_000, None, Some(Tercile::Low)).lamports, 1_800_000);
        assert_eq!(r.buy_fee(1_800_000, 105_000, None, Some(Tercile::Mid)).lamports, 2_160_000);
        assert_eq!(r.buy_fee(1_800_000, 105_000, None, Some(Tercile::High)).lamports, 4_500_000);
        let unknown = r.buy_fee(1_800_000, 105_000, None, None);
        assert_eq!((unknown.lamports, unknown.tercile, unknown.source), (1_800_000, Some(Tercile::Low), "flat_premium"));
        assert!(!r.polls_estimate(), "flat never polls");
    }

    #[test]
    fn fee_rule_reads_a_fresh_estimate_and_ignores_a_stale_one() {
        let r = FeeRule::parse(&rule_json(true, "helius_estimate"), 1_800_000).unwrap();
        assert!(r.polls_estimate());
        // 30M µlamports/CU × 105,000 CU = 3.15M lamports; mid premium 1.2 → 3.78M
        let e = FeeEstimate { micro_per_cu: 30_000_000, unix_ns: 5_000_000_000 };
        let d = r.buy_fee(1_800_000, 105_000, Some((e, 2_999)), Some(Tercile::Mid));
        assert_eq!((d.lamports, d.source, d.estimate_micro_per_cu, d.estimate_age_ms), (3_780_000, "estimate", Some(30_000_000), Some(2_999)));
        // one ms too old: the rung is the base
        let stale = r.buy_fee(1_800_000, 105_000, Some((e, 3_001)), Some(Tercile::Mid));
        assert_eq!((stale.lamports, stale.source, stale.estimate_micro_per_cu), (2_160_000, "flat_premium", None));
        // absent: the same
        assert_eq!(r.buy_fee(1_800_000, 105_000, None, Some(Tercile::Mid)).lamports, 2_160_000);
    }

    #[test]
    fn fee_rule_clamps_to_the_rung_and_the_cap() {
        let r = FeeRule::parse(&rule_json(true, "helius_estimate"), 1_800_000).unwrap();
        // a tiny estimate never bids below the rung
        let low = FeeEstimate { micro_per_cu: 1_000, unix_ns: 0 };
        assert_eq!(r.buy_fee(1_800_000, 105_000, Some((low, 0)), Some(Tercile::High)).lamports, 1_800_000);
        // a huge one is capped
        let high = FeeEstimate { micro_per_cu: 900_000_000, unix_ns: 0 };
        assert_eq!(r.buy_fee(1_800_000, 105_000, Some((high, 0)), Some(Tercile::Low)).lamports, 8_800_000);
        assert_eq!(FeeEstimate::from_rpc(&serde_json::json!({"result": {"priorityFeeEstimate": 1.0, "priorityFeeLevels": {"min": 0.0, "low": 10.0, "medium": 120.5, "high": 500000.0, "veryHigh": 1e6, "unsafeMax": 5e6}}}), "high", 7).map(|e| (e.micro_per_cu, e.unix_ns)), Some((500_000, 7)));
        assert_eq!(FeeEstimate::from_rpc(&serde_json::json!({"error": "x"}), "high", 7), None);
        assert_eq!(FeeEstimate { micro_per_cu: 1, unix_ns: 2_000_000_000 }.age_ms(5_500_000_000), 3_500);
    }

    #[test]
    fn fee_rule_parse_refuses_bad_keys() {
        let ok = rule_json(true, "helius_estimate");
        let cases: Vec<(&str, Value)> = vec![
            ("cap under the rung", {
                let mut v = ok.clone();
                v["cap_lamports"]["buy"] = serde_json::json!(1_000);
                v
            }),
            ("premium under 1", {
                let mut v = ok.clone();
                v["contention_premium"]["mid"] = serde_json::json!(0.9);
                v
            }),
            ("bad level", {
                let mut v = ok.clone();
                v["estimate_level"] = serde_json::json!("High");
                v
            }),
            ("lookback over 150", {
                let mut v = ok.clone();
                v["estimate_lookback_slots"] = serde_json::json!(151);
                v
            }),
            ("no accounts with the estimate source", {
                let mut v = ok.clone();
                v["estimate_accounts"] = serde_json::json!([]);
                v
            }),
            ("bad tercile", {
                let mut v = ok.clone();
                v["unknown_tercile"] = serde_json::json!("middle");
                v
            }),
            ("no derivation", {
                let mut v = ok.clone();
                v["derivation"] = serde_json::json!("");
                v
            }),
            ("bad source", {
                let mut v = ok.clone();
                v["source"] = serde_json::json!("jito");
                v
            }),
        ];
        for (why, v) in cases {
            assert!(FeeRule::parse(&v, 1_800_000).is_err(), "{why} must refuse");
        }
        assert!(FeeRule::parse(&ok, 1_800_000).is_ok());
    }
}
