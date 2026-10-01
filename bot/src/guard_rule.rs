//! The per-lead guard reference (step 3E, 2026-09-30; `docs/NEXT_SESSION.md` step 3E bullet 2,
//! plan `bot/plan_2026-09-30/S3_transaction_guard_parity.md` §2).  **Plumbed, not enabled**: the
//! config's `landing.guard_rule` is `tight` in every shipped file, and `per_lead` must first be
//! replayed on the archive (`research/docs/study_final/results/21_placement_levers`) and match
//! the study's P2 rows before it is ever set on a run that spends SOL — the BUILD_LOG entry of
//! this date says so in full.
//!
//! What it does, in plain words.  The buy's slippage floor (`min_tokens_out`, `buy_slippage_bps`
//! under the quote behind the trigger) is the position guard: a copy that lands behind a real
//! buyer gets fewer tokens than the floor and reverts (`6042`) instead of filling.  The study
//! measured two things the flat floor ignores (`RESULT_arrival_by_tercile.md`,
//! `RESULT_heldout_arrival_sight.md`):
//!   (a) the lead's own side wallets buy right behind it — a fill behind them is the study's
//!       position 1, the one the edge was measured at — so the reference price should include
//!       their typical SOL (`side_sol_p50` from the scorer's `registry.csv`, the 2026-09-22 path
//!       that `templates::price_buy_with_side` already prices);
//!   (b) on the most-contested third of leads one stranger ahead still pays (the position-2
//!       flip +0.1168 per SOL held out; at index gap 5, P2 fills 0.94 of sends for +0.1379 per
//!       send against P1's 0.74 and +0.1063), while on the other two thirds it does not clear
//!       the bar.
//! The rule projects (a) and then (b) on the reserves before the quote
//! (`templates::price_buy_with_reference`); `0` for both is byte-identical to today's tight guard.
//!
//! Every number is an engine key (`landing.guard_rule`); the per-lead inputs are the scorer's
//! `bot_hints` (`contention_tercile`, `contention_share`, `expected_g_sol_p50`; the first two are
//! required exports the scorer does not emit yet, `bot/facts/scorer_changes.md` §14) and the
//! registry's `side_sol_p50`.  This module holds no constant that moves money; a lead without a
//! measured contention is never widened (`unknown` → 0 strangers).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::fee_rule::Tercile;

/// The config's `landing.guard_rule`: which reference price the buy's floor is set on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GuardMode {
    /// today's floor: `buy_slippage_bps` behind the trigger alone (the default; every shipped
    /// config); the engine's `landing.guard_rule` block is not read
    #[default]
    Tight,
    /// the engine's `landing.guard_rule` block applied per lead (refused at start when the
    /// engine carries no block)
    PerLead,
}

impl GuardMode {
    pub fn as_str(self) -> &'static str {
        match self {
            GuardMode::Tight => "tight",
            GuardMode::PerLead => "per_lead",
        }
    }
}

/// `side_reference`: where the lead's side-wallet volume comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideReference {
    /// nothing projected (the tight default)
    None,
    /// the scorer's `side_sol_p50` of the lead from `registry.csv` beside the list
    /// (`list::side_volumes_from_registry`), capped at `side_cap_sol`
    Registry,
}

/// `stranger_sol_source`: where the admitted stranger's size comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrangerSolSource {
    /// the scorer's `bot_hints.expected_g_sol_p50` of the lead: the median SOL of
    /// non-affiliated inflow behind the reachable fill in the trigger slot
    /// (`scorer/src/registry.rs` `BOT_HINTS_DEF`), capped at `stranger_cap_sol`.  The study's
    /// P2 used the actual second buyer's size, which the bot cannot know ahead of the slot; the
    /// archive replay is what decides whether this proxy reproduces the P2 rows.
    ExpectedGSolP50,
}

/// `tercile_bounds`: the share → tercile fallback when the scorer sends `contention_share`
/// without `contention_tercile`.  `share >= high_min` → high, `>= mid_min` → mid, else low.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TercileBounds {
    pub mid_min: f64,
    pub high_min: f64,
}

impl TercileBounds {
    pub fn tercile_of(&self, share: f64) -> Tercile {
        if share >= self.high_min {
            Tercile::High
        } else if share >= self.mid_min {
            Tercile::Mid
        } else {
            Tercile::Low
        }
    }
}

/// The most strangers the rule may admit per tercile: the study priced fill positions 1–4 and
/// "late" (`arrival_by_tercile.py:62`), so a floor set behind more than three strangers is a
/// fill it never measured.
pub const MAX_ADMIT_STRANGERS: u8 = 3;

const KEYS: [&str; 7] = ["side_reference", "side_cap_sol", "admit_strangers", "stranger_sol_source", "stranger_cap_sol", "tercile_bounds", "derivation"];

/// `landing.guard_rule` of the engine file.  Every key but `derivation` is optional and
/// defaults to the value that reproduces today's tight guard exactly, so a bare block
/// `{ "derivation": … }` and an absent block both price as today.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuardRule {
    pub side_reference: SideReference,
    /// the most side volume projected, lamports
    pub side_cap_lamports: u64,
    /// strangers admitted ahead per tercile `[low, mid, high]`, each ≤ `MAX_ADMIT_STRANGERS`
    pub admit_strangers: [u8; 3],
    pub stranger_sol_source: StrangerSolSource,
    /// the most one stranger is projected at, lamports
    pub stranger_cap_lamports: u64,
    /// absent = a share alone never yields a tercile (the lead stays unknown)
    pub tercile_bounds: Option<TercileBounds>,
    pub derivation: String,
}

/// What the rule reads about one lead — the scorer's hints (`list::FollowEntry`) and the
/// registry's side volume, all optional.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LeadHints {
    pub side_sol_registry: Option<u64>,
    pub contention_tercile: Option<Tercile>,
    pub contention_share: Option<f64>,
    pub expected_g_sol_lamports: Option<u64>,
}

/// The reference the buy is priced on: what is projected on the reserves behind the trigger
/// before the quote and the floor (`templates::price_buy_with_reference`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GuardReference {
    pub side_sol_lamports: u64,
    pub strangers_sol_lamports: u64,
    /// the strangers the rule admitted for the lead's tercile (may be > 0 with
    /// `strangers_sol_lamports == 0` when the lead carries no size hint)
    pub strangers_admitted: u8,
    /// the tercile the rule keyed on; `None` = unknown (never widened)
    pub tercile: Option<Tercile>,
}

impl GuardReference {
    /// Today's tight guard: nothing projected.
    pub const TIGHT: GuardReference = GuardReference { side_sol_lamports: 0, strangers_sol_lamports: 0, strangers_admitted: 0, tercile: None };
}

/// The lead's tercile: the scorer's explicit `contention_tercile`, else its `contention_share`
/// through the engine's bounds, else unknown.  Shared by the guard rule and the fee rule's
/// premium (`decide.rs` fills `IntentPlan.contention` with it), so both key on one tercile.
pub fn resolve_tercile(explicit: Option<Tercile>, share: Option<f64>, bounds: Option<&TercileBounds>) -> Option<Tercile> {
    explicit.or_else(|| match (share, bounds) {
        (Some(s), Some(b)) if s.is_finite() => Some(b.tercile_of(s)),
        _ => None,
    })
}

fn sol_to_lamports(x: f64) -> u64 {
    (x * 1e9).round() as u64
}

impl GuardRule {
    /// The rule an absent block means: today's tight guard.
    pub fn tight() -> GuardRule {
        GuardRule {
            side_reference: SideReference::None,
            side_cap_lamports: 0,
            admit_strangers: [0; 3],
            stranger_sol_source: StrangerSolSource::ExpectedGSolP50,
            stranger_cap_lamports: 0,
            tercile_bounds: None,
            derivation: "absent: today's tight guard (nothing projected behind the trigger)".into(),
        }
    }

    /// Nothing is ever projected: the rule prices exactly as the tight guard.
    pub fn is_tight(&self) -> bool {
        self.side_reference == SideReference::None && self.admit_strangers == [0; 3]
    }

    /// Parses the block; every refusal names the key.  Missing keys take the tight default;
    /// an unknown key is refused (a typo must not silently price as tight); a block that
    /// names a source or admits a stranger with a zero cap is refused (it would project
    /// nothing while claiming to).
    pub fn parse(v: &Value) -> Result<GuardRule, String> {
        let o = v.as_object().ok_or("landing.guard_rule must be an object")?;
        if let Some(k) = o.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(format!("landing.guard_rule.{k} is not a key of the rule (known: {KEYS:?})"));
        }
        let side_reference = match o.get("side_reference").and_then(|s| s.as_str()) {
            None => SideReference::None,
            Some("none") => SideReference::None,
            Some("registry") => SideReference::Registry,
            Some(other) => return Err(format!("landing.guard_rule.side_reference must be \"none\" or \"registry\", got {other:?}")),
        };
        let sol_key = |name: &str| -> Result<u64, String> {
            match o.get(name) {
                None => Ok(0),
                Some(x) => {
                    let f = x.as_f64().ok_or_else(|| format!("landing.guard_rule.{name} must be a number of SOL"))?;
                    if !f.is_finite() || f < 0.0 {
                        return Err(format!("landing.guard_rule.{name} must be a finite SOL amount ≥ 0, got {f}"));
                    }
                    Ok(sol_to_lamports(f))
                }
            }
        };
        let side_cap_lamports = sol_key("side_cap_sol")?;
        let mut admit_strangers = [0u8; 3];
        if let Some(a) = o.get("admit_strangers") {
            let ao = a.as_object().ok_or("landing.guard_rule.admit_strangers must be an object {low, mid, high}")?;
            for (i, name) in ["low", "mid", "high"].iter().enumerate() {
                let n = ao.get(*name).and_then(|n| n.as_u64()).ok_or_else(|| format!("landing.guard_rule.admit_strangers.{name} must be a whole number"))?;
                if n > MAX_ADMIT_STRANGERS as u64 {
                    return Err(format!("landing.guard_rule.admit_strangers.{name} must be ≤ {MAX_ADMIT_STRANGERS} (the study priced fill positions 1–4 only), got {n}"));
                }
                admit_strangers[i] = n as u8;
            }
            if let Some(k) = ao.keys().find(|k| !["low", "mid", "high"].contains(&k.as_str())) {
                return Err(format!("landing.guard_rule.admit_strangers.{k} is not a tercile (low, mid, high)"));
            }
        }
        let stranger_sol_source = match o.get("stranger_sol_source").and_then(|s| s.as_str()) {
            None | Some("expected_g_sol_p50") => StrangerSolSource::ExpectedGSolP50,
            Some(other) => return Err(format!("landing.guard_rule.stranger_sol_source must be \"expected_g_sol_p50\", got {other:?}")),
        };
        let stranger_cap_lamports = sol_key("stranger_cap_sol")?;
        let tercile_bounds = match o.get("tercile_bounds") {
            None => None,
            Some(b) => {
                let bo = b.as_object().ok_or("landing.guard_rule.tercile_bounds must be an object {mid_min, high_min}")?;
                let read = |name: &str| -> Result<f64, String> {
                    let f = bo.get(name).and_then(|f| f.as_f64()).ok_or_else(|| format!("landing.guard_rule.tercile_bounds.{name} must be a number"))?;
                    if !f.is_finite() || !(0.0..=1.0).contains(&f) {
                        return Err(format!("landing.guard_rule.tercile_bounds.{name} must be a share in 0..=1, got {f}"));
                    }
                    Ok(f)
                };
                let (mid_min, high_min) = (read("mid_min")?, read("high_min")?);
                if mid_min > high_min {
                    return Err(format!("landing.guard_rule.tercile_bounds: mid_min {mid_min} is above high_min {high_min}"));
                }
                Some(TercileBounds { mid_min, high_min })
            }
        };
        let derivation = o.get("derivation").and_then(|s| s.as_str()).unwrap_or("").trim().to_string();
        if derivation.is_empty() {
            return Err("landing.guard_rule.derivation is required (where the numbers come from)".into());
        }
        if side_reference == SideReference::Registry && side_cap_lamports == 0 {
            return Err("landing.guard_rule.side_reference is registry but side_cap_sol is 0: nothing would be projected".into());
        }
        if admit_strangers.iter().any(|n| *n > 0) && stranger_cap_lamports == 0 {
            return Err("landing.guard_rule.admit_strangers admits a stranger but stranger_cap_sol is 0: nothing would be projected".into());
        }
        Ok(GuardRule { side_reference, side_cap_lamports, admit_strangers, stranger_sol_source, stranger_cap_lamports, tercile_bounds, derivation })
    }

    /// The reference for one lead.  Side volume from the registry when the rule says so, capped;
    /// strangers by the lead's tercile (unknown → 0), each at the lead's expected inflow, capped.
    pub fn reference(&self, h: &LeadHints) -> GuardReference {
        let side_sol_lamports = match self.side_reference {
            SideReference::None => 0,
            SideReference::Registry => h.side_sol_registry.unwrap_or(0).min(self.side_cap_lamports),
        };
        let tercile = resolve_tercile(h.contention_tercile, h.contention_share, self.tercile_bounds.as_ref());
        let strangers_admitted = tercile.map(|t| self.admit_strangers[t.index()]).unwrap_or(0);
        let per_stranger = match self.stranger_sol_source {
            StrangerSolSource::ExpectedGSolP50 => h.expected_g_sol_lamports.unwrap_or(0).min(self.stranger_cap_lamports),
        };
        GuardReference { side_sol_lamports, strangers_sol_lamports: per_stranger.saturating_mul(strangers_admitted as u64), strangers_admitted, tercile }
    }

    /// One phrase for the start-up line.
    pub fn summary(&self) -> String {
        format!(
            "side {} cap {} SOL; strangers [low {}, mid {}, high {}] at {} cap {} SOL; tercile bounds {}",
            match self.side_reference {
                SideReference::None => "none",
                SideReference::Registry => "registry side_sol_p50",
            },
            self.side_cap_lamports as f64 / 1e9,
            self.admit_strangers[0],
            self.admit_strangers[1],
            self.admit_strangers[2],
            match self.stranger_sol_source {
                StrangerSolSource::ExpectedGSolP50 => "expected_g_sol_p50",
            },
            self.stranger_cap_lamports as f64 / 1e9,
            match self.tercile_bounds {
                Some(b) => format!("mid ≥ {} high ≥ {}", b.mid_min, b.high_min),
                None => "none (explicit tercile only)".into(),
            }
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The block every shipped engine file carries (the values of `bot/engine/*.json`).
    pub(crate) fn shipped_json() -> Value {
        serde_json::json!({
            "side_reference": "registry",
            "side_cap_sol": 5.0,
            "admit_strangers": {"low": 0, "mid": 0, "high": 1},
            "stranger_sol_source": "expected_g_sol_p50",
            "stranger_cap_sol": 5.0,
            "tercile_bounds": {"mid_min": 0.62, "high_min": 0.80},
            "derivation": "test"
        })
    }

    fn hints(tercile: Option<Tercile>, share: Option<f64>, g_sol: Option<f64>, side_sol: Option<f64>) -> LeadHints {
        LeadHints {
            side_sol_registry: side_sol.map(sol_to_lamports),
            contention_tercile: tercile,
            contention_share: share,
            expected_g_sol_lamports: g_sol.map(sol_to_lamports),
        }
    }

    /// An absent block, a bare block and `tight()` all project nothing, whatever the lead carries.
    #[test]
    fn absent_and_bare_blocks_are_the_tight_guard() {
        let bare = GuardRule::parse(&serde_json::json!({"derivation": "x"})).expect("bare block");
        assert!(bare.is_tight() && GuardRule::tight().is_tight());
        assert_eq!((bare.side_reference, bare.side_cap_lamports, bare.admit_strangers, bare.stranger_cap_lamports, bare.tercile_bounds), (SideReference::None, 0, [0; 3], 0, None));
        let loaded = hints(Some(Tercile::High), Some(0.95), Some(3.0), Some(2.0));
        assert_eq!(bare.reference(&loaded), GuardReference { side_sol_lamports: 0, strangers_sol_lamports: 0, strangers_admitted: 0, tercile: Some(Tercile::High) }, "the tercile is known, nothing is projected");
        assert_eq!(GuardRule::tight().reference(&LeadHints::default()), GuardReference::TIGHT);
        assert!(!GuardRule::parse(&shipped_json()).expect("shipped").is_tight());
        assert_eq!(GuardMode::default(), GuardMode::Tight);
        assert_eq!((GuardMode::Tight.as_str(), GuardMode::PerLead.as_str()), ("tight", "per_lead"));
    }

    #[test]
    fn tercile_from_share_by_bounds_and_the_explicit_hint_wins() {
        let b = TercileBounds { mid_min: 0.62, high_min: 0.80 };
        assert_eq!(b.tercile_of(0.0), Tercile::Low);
        assert_eq!(b.tercile_of(0.6199), Tercile::Low);
        assert_eq!(b.tercile_of(0.62), Tercile::Mid);
        assert_eq!(b.tercile_of(0.7999), Tercile::Mid);
        assert_eq!(b.tercile_of(0.80), Tercile::High);
        assert_eq!(b.tercile_of(1.0), Tercile::High);
        assert_eq!(resolve_tercile(Some(Tercile::Low), Some(0.95), Some(&b)), Some(Tercile::Low), "the scorer's own tercile wins");
        assert_eq!(resolve_tercile(None, Some(0.95), Some(&b)), Some(Tercile::High));
        assert_eq!(resolve_tercile(None, Some(0.95), None), None, "no bounds: a share alone is not a tercile");
        assert_eq!(resolve_tercile(None, Some(f64::NAN), Some(&b)), None);
        assert_eq!(resolve_tercile(None, None, Some(&b)), None);
    }

    /// The shipped rule on synthetic hints: side volume from the registry, capped; one stranger
    /// only on a high lead, at its expected inflow, capped; nothing on mid, low or unknown; a
    /// high lead without a size hint is admitted one stranger of 0 SOL (recorded, not widened).
    #[test]
    fn reference_admits_one_stranger_only_on_high_and_caps_both_sides() {
        let r = GuardRule::parse(&shipped_json()).expect("shipped");
        let high = r.reference(&hints(Some(Tercile::High), None, Some(3.0), Some(2.0)));
        assert_eq!(high, GuardReference { side_sol_lamports: 2_000_000_000, strangers_sol_lamports: 3_000_000_000, strangers_admitted: 1, tercile: Some(Tercile::High) });
        let capped = r.reference(&hints(Some(Tercile::High), None, Some(9.0), Some(12.0)));
        assert_eq!((capped.side_sol_lamports, capped.strangers_sol_lamports), (5_000_000_000, 5_000_000_000), "both caps at 5 SOL");
        let mid = r.reference(&hints(Some(Tercile::Mid), None, Some(3.0), Some(2.0)));
        assert_eq!(mid, GuardReference { side_sol_lamports: 2_000_000_000, strangers_sol_lamports: 0, strangers_admitted: 0, tercile: Some(Tercile::Mid) });
        let low = r.reference(&hints(Some(Tercile::Low), None, Some(3.0), None));
        assert_eq!(low, GuardReference { side_sol_lamports: 0, strangers_sol_lamports: 0, strangers_admitted: 0, tercile: Some(Tercile::Low) });
        let unknown = r.reference(&hints(None, None, Some(3.0), Some(2.0)));
        assert_eq!(unknown, GuardReference { side_sol_lamports: 2_000_000_000, strangers_sol_lamports: 0, strangers_admitted: 0, tercile: None }, "no contention measured: never widened");
        let by_share = r.reference(&hints(None, Some(0.85), Some(3.0), None));
        assert_eq!((by_share.tercile, by_share.strangers_sol_lamports), (Some(Tercile::High), 3_000_000_000), "the share through the engine's bounds");
        let no_size = r.reference(&hints(Some(Tercile::High), None, None, None));
        assert_eq!((no_size.strangers_admitted, no_size.strangers_sol_lamports), (1, 0));
        // two strangers admitted on high: twice the inflow, still capped per stranger
        let mut two = shipped_json();
        two["admit_strangers"]["high"] = serde_json::json!(2);
        let r2 = GuardRule::parse(&two).expect("two");
        assert_eq!(r2.reference(&hints(Some(Tercile::High), None, Some(4.0), None)).strangers_sol_lamports, 8_000_000_000);
        assert!(r.summary().contains("registry side_sol_p50") && r.summary().contains("high 1"));
    }

    #[test]
    fn parse_refuses_bad_keys() {
        let bad = |why: &str, edit: fn(&mut Value)| {
            let mut v = shipped_json();
            edit(&mut v);
            let err = GuardRule::parse(&v).expect_err(why);
            assert!(err.starts_with("landing.guard_rule"), "{why}: {err}");
        };
        bad("unknown key", |v| v["side_volume_cap_sol"] = serde_json::json!(5.0));
        bad("side_reference spelling", |v| v["side_reference"] = serde_json::json!("hints"));
        bad("negative cap", |v| v["side_cap_sol"] = serde_json::json!(-1.0));
        bad("cap not a number", |v| v["stranger_cap_sol"] = serde_json::json!("5"));
        bad("too many strangers", |v| v["admit_strangers"]["high"] = serde_json::json!(4));
        bad("a fourth tercile", |v| v["admit_strangers"]["top"] = serde_json::json!(1));
        bad("a missing tercile", |v| v["admit_strangers"] = serde_json::json!({"low": 0, "high": 1}));
        bad("stranger source", |v| v["stranger_sol_source"] = serde_json::json!("trigger_size"));
        bad("bounds out of range", |v| v["tercile_bounds"]["high_min"] = serde_json::json!(1.2));
        bad("bounds inverted", |v| v["tercile_bounds"]["mid_min"] = serde_json::json!(0.9));
        bad("no derivation", |v| v["derivation"] = serde_json::json!(""));
        bad("registry with a zero cap", |v| v["side_cap_sol"] = serde_json::json!(0.0));
        bad("strangers with a zero cap", |v| v["stranger_cap_sol"] = serde_json::json!(0));
        assert!(GuardRule::parse(&serde_json::json!([])).is_err());
        assert!(GuardRule::parse(&serde_json::json!({})).is_err(), "derivation is required even on a bare block");
    }
}
