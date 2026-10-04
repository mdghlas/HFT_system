//! The outcome rule's switch, per source and per lane (review 2026-10-03, surface A question 8;
//! design `docs/review_2026-10-03/A_streams/design_act_without_outcome.md`; DECISIONS 91(m)).
//!
//! A copy of a transaction that carries no outcome — read from a shred, or a pre-confirmation
//! with status "unknown" (a BAM frame) — may have failed.  Whether such a copy may DECIDE is
//! `streams.act_without_outcome`.  It was one bool for four different cells:
//!
//! | cell | the copy | what a false one costs |
//! |---|---|---|
//! | `bam/W` | a BAM pre-confirmation of a listed wallet's buy | a position with no lead buy behind it |
//! | `bam/C` | a BAM pre-confirmation of a listed creator's launch | our buy finds no curve: a failed transaction's fee |
//! | `shred/W` | a shred copy (raw or Helius-decoded) of a listed wallet's buy | as `bam/W` |
//! | `shred/C` | a shred copy of a listed creator's launch | as `bam/C` |
//!
//! The config key is still a bool (`true` = every cell, as before) OR the four cells by name.
//! Until 2026-10-04 a config that sent refused any cell that was on (`Config::live_rules`,
//! DECISIONS 91(m)); the user then decided to act on the first sight of every trigger and the
//! live config switches all four on (DECISIONS 98).  The counters per cell are
//! `ingest::Counters::*_by_cell`.
//!
//! The file is its own module because `config.rs` is far past the project's ~900-line rule; the
//! type is the config's (`config::Streams::act_without_outcome`).

use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::types::{Lane, StreamId};

/// One cell of the outcome rule: the feed class that showed a copy with no outcome × the lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OutcomeCell {
    BamC,
    BamW,
    ShredC,
    ShredW,
}

impl OutcomeCell {
    pub const ALL: [OutcomeCell; 4] = [OutcomeCell::BamC, OutcomeCell::BamW, OutcomeCell::ShredC, OutcomeCell::ShredW];

    /// The key of the per-cell counters (`counters.json`).
    pub const fn key(self) -> &'static str {
        match self {
            OutcomeCell::BamC => "bam/C",
            OutcomeCell::BamW => "bam/W",
            OutcomeCell::ShredC => "shred/C",
            OutcomeCell::ShredW => "shred/W",
        }
    }

    /// The cell's own config path, for a refusal that names it.
    pub const fn field(self) -> &'static str {
        match self {
            OutcomeCell::BamC => "streams.act_without_outcome.bam_preconf.C",
            OutcomeCell::BamW => "streams.act_without_outcome.bam_preconf.W",
            OutcomeCell::ShredC => "streams.act_without_outcome.shreds.C",
            OutcomeCell::ShredW => "streams.act_without_outcome.shreds.W",
        }
    }

    /// The cell of one copy, `None` when the copy CARRIES an outcome (the backbone, a
    /// pre-confirmation with status 1) — the same test `ingest` has made since 2026-10-03:
    /// a feed that carries none (`StreamId::carries_outcome`: raw and decoded shreds) is the
    /// shred cell; a pre-confirmation whose status is not "success" is the BAM cell (status 2:
    /// "BAM never reports" 0 or 1, DECISIONS 91(q); status 0 never reaches the detector).
    pub fn of(stream: StreamId, preconf_status: Option<u8>, lane: Lane) -> Option<OutcomeCell> {
        let bam = if !stream.carries_outcome() {
            false
        } else if preconf_status.is_some_and(|s| s != 1) {
            true
        } else {
            return None;
        };
        Some(match (bam, lane) {
            (true, Lane::C) => OutcomeCell::BamC,
            (true, Lane::W) => OutcomeCell::BamW,
            (false, Lane::C) => OutcomeCell::ShredC,
            (false, Lane::W) => OutcomeCell::ShredW,
        })
    }
}

/// The two lanes of one feed class.  Absent = off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaneSwitch {
    /// lane C: a listed creator's launch
    #[serde(rename = "C", default)]
    pub c: bool,
    /// lane W: a listed wallet's buy
    #[serde(rename = "W", default)]
    pub w: bool,
}

/// The four cells by name (the object form of `streams.act_without_outcome`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutcomeCells {
    /// a pre-confirmation with status "unknown" (a BAM frame)
    #[serde(default)]
    pub bam_preconf: LaneSwitch,
    /// the shred tier: raw Shred Delivery (`StreamId::Shred`) and the Helius-decoded feed
    /// (`StreamId::Preproc`) — the same evidence class; split only if the box measures different
    /// false rates
    #[serde(default)]
    pub shreds: LaneSwitch,
}

/// `streams.act_without_outcome`: a bool, as every config written before 2026-10-03 has it
/// (`true` = every cell), or the cells by name.  It serialises as it was written, so
/// `config_effective.json` of an old config is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActWithoutOutcome {
    All(bool),
    Cells(OutcomeCells),
}

impl Default for ActWithoutOutcome {
    fn default() -> Self {
        ActWithoutOutcome::All(false)
    }
}

impl From<bool> for ActWithoutOutcome {
    fn from(all: bool) -> Self {
        ActWithoutOutcome::All(all)
    }
}

impl From<OutcomeCells> for ActWithoutOutcome {
    fn from(cells: OutcomeCells) -> Self {
        ActWithoutOutcome::Cells(cells)
    }
}

impl ActWithoutOutcome {
    /// May a copy with no outcome decide in this cell?
    pub fn allows(&self, cell: OutcomeCell) -> bool {
        match self {
            ActWithoutOutcome::All(all) => *all,
            ActWithoutOutcome::Cells(c) => match cell {
                OutcomeCell::BamC => c.bam_preconf.c,
                OutcomeCell::BamW => c.bam_preconf.w,
                OutcomeCell::ShredC => c.shreds.c,
                OutcomeCell::ShredW => c.shreds.w,
            },
        }
    }

    /// The cells that are on, in `OutcomeCell::ALL`'s order.
    pub fn cells_on(&self) -> Vec<OutcomeCell> {
        OutcomeCell::ALL.into_iter().filter(|c| self.allows(*c)).collect()
    }

    /// Is any cell on?
    pub fn any(&self) -> bool {
        OutcomeCell::ALL.into_iter().any(|c| self.allows(c))
    }
}

impl Serialize for ActWithoutOutcome {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            ActWithoutOutcome::All(all) => s.serialize_bool(*all),
            ActWithoutOutcome::Cells(c) => c.serialize(s),
        }
    }
}

impl<'de> Deserialize<'de> for ActWithoutOutcome {
    /// A bool or the object — written by hand rather than `serde(untagged)` so a mistyped cell
    /// is refused by NAME ("unknown field `shred`, expected `bam_preconf` or `shreds`") instead of
    /// "data did not match any variant".
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = ActWithoutOutcome;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str(r#"a bool, or {"bam_preconf": {"C": bool, "W": bool}, "shreds": {"C": bool, "W": bool}}"#)
            }

            fn visit_bool<E: de::Error>(self, all: bool) -> Result<Self::Value, E> {
                Ok(ActWithoutOutcome::All(all))
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                OutcomeCells::deserialize(de::value::MapAccessDeserializer::new(map)).map(ActWithoutOutcome::Cells)
            }
        }
        d.deserialize_any(V)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_has_a_cell_exactly_when_it_carries_no_outcome() {
        // the shred tier: raw and decoded, whatever the status field says
        for s in [StreamId::Shred, StreamId::Preproc] {
            assert_eq!(OutcomeCell::of(s, None, Lane::W), Some(OutcomeCell::ShredW), "{s:?}");
            assert_eq!(OutcomeCell::of(s, None, Lane::C), Some(OutcomeCell::ShredC), "{s:?}");
        }
        // a pre-confirmation: status 1 is an outcome, status 2 (BAM) is not
        assert_eq!(OutcomeCell::of(StreamId::Preconf, Some(1), Lane::W), None);
        assert_eq!(OutcomeCell::of(StreamId::Preconf, Some(2), Lane::W), Some(OutcomeCell::BamW));
        assert_eq!(OutcomeCell::of(StreamId::Preconf, Some(2), Lane::C), Some(OutcomeCell::BamC));
        // the backbone always carries one
        for s in [StreamId::Ws, StreamId::Laser] {
            assert_eq!(OutcomeCell::of(s, None, Lane::W), None, "{s:?}");
            assert_eq!(OutcomeCell::of(s, None, Lane::C), None, "{s:?}");
        }
        // the rule ingest has applied since 2026-10-03, for every stream and status
        for s in StreamId::ALL {
            for st in [None, Some(0u8), Some(1), Some(2)] {
                let has_outcome = s.carries_outcome() && st.is_none_or(|x| x == 1);
                assert_eq!(OutcomeCell::of(s, st, Lane::W).is_none(), has_outcome, "{s:?} {st:?}");
            }
        }
        let keys: Vec<&str> = OutcomeCell::ALL.iter().map(|c| c.key()).collect();
        assert_eq!(keys, ["bam/C", "bam/W", "shred/C", "shred/W"]);
    }

    #[test]
    fn the_switch_is_a_bool_or_the_four_cells_and_writes_back_what_it_read() {
        let parse = |s: &str| serde_json::from_str::<ActWithoutOutcome>(s);
        // the bool every config written so far carries
        assert_eq!(parse("false").unwrap(), ActWithoutOutcome::All(false));
        assert_eq!(parse("true").unwrap(), ActWithoutOutcome::All(true));
        assert!(!ActWithoutOutcome::All(false).any());
        assert_eq!(ActWithoutOutcome::All(true).cells_on(), OutcomeCell::ALL.to_vec(), "true = every cell, as before");
        assert_eq!(serde_json::to_string(&ActWithoutOutcome::All(true)).unwrap(), "true");
        assert_eq!(serde_json::to_string(&ActWithoutOutcome::default()).unwrap(), "false");
        // the cells by name
        let full = r#"{"bam_preconf":{"C":false,"W":false},"shreds":{"C":true,"W":false}}"#;
        let a = parse(full).unwrap();
        assert_eq!(a.cells_on(), vec![OutcomeCell::ShredC]);
        assert!(a.allows(OutcomeCell::ShredC) && !a.allows(OutcomeCell::ShredW) && !a.allows(OutcomeCell::BamC) && !a.allows(OutcomeCell::BamW));
        assert_eq!(serde_json::to_string(&a).unwrap(), full);
        // a cell left out is off
        let part = parse(r#"{"bam_preconf":{"W":true}}"#).unwrap();
        assert_eq!(part.cells_on(), vec![OutcomeCell::BamW]);
        assert!(!parse("{}").unwrap().any());
        // a mistyped name is refused, never read as "off"
        for bad in [r#"{"shred":{"C":true}}"#, r#"{"shreds":{"c":true}}"#, r#"{"shreds":{"C":1}}"#, r#""true""#, "1"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert!(parse(r#"{"shred":{"C":true}}"#).unwrap_err().to_string().contains("shred"), "the refusal names the key");
    }
}
