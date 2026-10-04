//! The detector (bot/SPEC.md §4.2–§4.5; `bot/facts/terminals.md`): tier 1 says WHO and on which
//! VENUE, tier 2 (`tier2`) says side, size and coin per terminal; what tier 2 cannot decode
//! is DISCARDED and counted per terminal — never entered late, never at a default size
//! (directive 4, `docs/DECISIONS.md:201-208`).  `mint` holds the mint-extension refusal inputs
//! of §4.4.  The detector never scores wallets: it reads the list snapshot it is given.
//!
//! Output is one `Outcome` per transaction.  Nothing here allocates per byte on the hot path
//! beyond the `TxView` it is handed; the Padre dedup ring is bounded.

pub mod mint;
pub mod routers;
pub mod tier2;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use solana_pubkey::Pubkey;

use crate::envelope::{CompiledIx, TxView};
use crate::list::{ListSnapshot, Role2};
use crate::types::{EnvelopeKind, Lane, Side, StreamId, Venue};
use crate::wire::{self, events::Event, PAMM, PUMP, TOKEN, TOKEN22};

pub use tier2::{terminal_of, Terminal};

/// The row join key (SPEC §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggerKey {
    pub lane: Lane,
    #[serde(with = "crate::types::pk58")]
    pub mint: Pubkey,
    pub slot: u64,
    #[serde(with = "crate::types::pk58")]
    pub lead: Pubkey,
    pub lead_txi: u32,
}

/// Lane C launch arguments (SPEC §2, §4.2; `program/SPEC.md:596-602`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchArgs {
    /// the `creator` argument of the instruction
    #[serde(with = "crate::types::pk58")]
    pub creator: Pubkey,
    /// `create` → `TOKEN`, `create_v2` → `TOKEN22` (`terminals.md:129-133`)
    #[serde(with = "crate::types::pk58")]
    pub token_program: Pubkey,
    pub is_mayhem: bool,
    /// **Read from the instruction's own bytes** — the last of `create_v2`'s three EOF-tolerant
    /// trailing arguments (`tier2::create_tail`, `program/SPEC.md:1033`), so a pre-confirmation
    /// frame carries it in full (DECISIONS 52(d) corrects the older "no pre-confirmation source"
    /// reading).  Bytes that ran out are `Some(false)`, never `None`
    /// (`bot/facts/holder_rewards.md` §4(2) item 1); `None` survives only where the bytes are
    /// there but do not decode as a Borsh bool, or where a terminal's own wrapper layout has
    /// grown past what was verified.  `ingest::detect_and_log` then CHECKS it against the
    /// `CreateEvent` of the same mint when the frame carries events (§4(2) item 2).
    ///
    /// **`None` stays fail-closed for a lane-C BUY** (`decide.rs` §5 item 4): the curve's creator
    /// of a holder-reward coin is `PDA(PUMP, ["holder-rewards", mint])` (`program/SPEC.md:598`),
    /// so an unknown flag would derive the wrong `creator_vault`.  `Some(true)` is acted on, with
    /// that PDA (T-B9h, `program/SPEC.md:1151`).
    pub is_holder_reward: Option<bool>,
    /// the first EOF-tolerant trailing `OptionBool` of `create_v2` (IDL `:2445-2451`); "deprecated
    /// and must be false" (`spec_evidence.md:290`), carried for the record only
    pub is_cashback_enabled: Option<bool>,
    /// any account beyond the IDL's 16 on `create_v2` (a non-SOL quote venue)
    pub non_sol_quote: bool,
    /// the dev buy in the same transaction when tier 2 decoded it, else 0
    pub dev_buy_lamports: u64,
    /// the dev buy's exact token amount when `dev_buy_lamports` is only a bound (2026-09-22)
    #[serde(default)]
    pub dev_buy_tokens: Option<u64>,

}

impl LaunchArgs {
    /// The creator the curve will STORE — which is the only creator that matters, because
    /// `creator_vault = PDA(PUMP, ["creator-vault", BondingCurve.creator])`.
    ///
    /// On a holder-reward coin that is `PDA(PUMP, ["holder-rewards", mint])`, **not** the
    /// `creator` argument (`program/SPEC.md:598`, Q-C2 `:1296`; DECISIONS 52(a); measured on the
    /// T-B9h fixture and on 6,316 of 6,316 landed trades — `bot/facts/holder_rewards.md` §3).
    /// DECISIONS 52(d): matching the PDA against the `creator` ARGUMENT matches 0 of 53, because
    /// the argument stays the launcher — the flag must be read, never inferred.
    ///
    /// `None` (we could not read the flag) can never reach here: `decide.rs` §5 item 4 refuses
    /// the launch first, so this falls back to the argument only when the flag is a decoded false.
    pub fn curve_creator(&self, mint: &Pubkey) -> Pubkey {
        if self.is_holder_reward == Some(true) {
            wire::holder_rewards(mint)
        } else {
            self.creator
        }
    }
}

/// A detected trigger (SPEC §2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    pub key: TriggerKey,
    #[serde(with = "crate::types::sig64")]
    pub sig: [u8; 64],
    pub first_seen: StreamId,
    pub recv_unix_ns: u64,
    pub recv_mono_ns: u64,
    pub preconf_status: Option<u8>,
    pub envelope: EnvelopeKind,
    pub terminal: Terminal,
    pub side: Side,
    pub venue: Venue,
    pub ix_index: u8,
    /// buy: SOL in, fee-inclusive; sell: tokens
    pub size_lamports: u64,
    /// false = a declared upper bound (pump / PAMM `buy` max cost, Axiom sells)
    pub size_exact: bool,
    /// pump `buy` amount / PAMM `base_amount_out` (u64@8) when `!size_exact`
    pub tokens_out: Option<u64>,
    #[serde(with = "crate::types::pk58")]
    pub curve_or_pool: Pubkey,
    #[serde(with = "crate::types::pk58_opt")]
    pub token_program: Option<Pubkey>,
    /// the lead's own token account from its instruction (guard account 2, §4.3)
    #[serde(with = "crate::types::pk58_opt")]
    pub lead_token_account: Option<Pubkey>,
    /// Padre: (fee payer, ValidateNonce u16)
    #[serde(with = "dedup58")]
    pub dedup: Option<(Pubkey, u16)>,
    pub creator_launch: Option<LaunchArgs>,
}

/// serde for the Padre dedup key as `["<payer base58>", nonce]`.
mod dedup58 {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use solana_pubkey::Pubkey;

    pub fn serialize<S: Serializer>(v: &Option<(Pubkey, u16)>, s: S) -> Result<S::Ok, S::Error> {
        v.map(|(p, n)| (p.to_string(), n)).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<(Pubkey, u16)>, D::Error> {
        let v: Option<(String, u16)> = Option::deserialize(d)?;
        match v {
            Some((p, n)) => p.parse::<Pubkey>().map(|p| Some((p, n))).map_err(|e| serde::de::Error::custom(format!("{e:?}"))),
            None => Ok(None),
        }
    }
}

/// Why a listed wallet's pump transaction produced no trigger (counted per terminal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscardReason {
    /// the bytes did not parse (`envelope::EnvelopeError`)
    Envelope,
    /// an account or program index is ALT-loaded and the cache is off (§4.1, pre-decision-46
    /// behaviour); the two named counters below replace it wherever the cache ran
    AltUnresolved,
    /// the message cites a lookup table we have never fetched.  Benign and self-healing: the
    /// table key is in the wire bytes of every frame, so the off-hot-path `getMultipleAccounts`
    /// picks it up and the NEXT trigger on that table resolves (DECISIONS 46(f),
    /// `bot/facts/lookup_tables.md:108-112`).
    AltUnknownTable,
    /// a cached table was shorter than the index asked of it — the table was EXTENDED since our
    /// last fetch.  Append-only (46(a)) means this is a miss, never a wrong address
    /// (`lookup_tables.md:26-40`).
    AltIndexOob,
    /// DECISIONS 46(e), the rule that makes a cached resolution un-dangerous: the trigger's
    /// **mint** or its **curve/pool** came out of a lookup table, so a cached resolution could in
    /// principle name the wrong coin.  It costs nothing today — 0 of the 83 addresses ever
    /// ALT-loaded in the 10-minute window was a coin mint and Padre keeps its mint in the static
    /// keys 67 of 67 (`lookup_tables.md:64-70`) — and it is the tripwire for the day a terminal
    /// puts mints in its table.
    AltCoinFromTable,
    /// a buy and a sell of one coin in one transaction (arb / MM, `terminals.md:178-180`)
    TwoSided,
    /// a decoded size of 0 is "unavailable", never zero (`terminals.md:336`)
    SizeZero,
    /// a form the tables do not cover (unknown discriminator, length, route)
    Unknown,
    /// `buy_v2` / a USDC-quoted route
    UsdcQuote,
    /// a v2 form whose quote mint is not WSOL (`terminals.md:345`)
    NonWsolQuote,
    /// PumpSwap pool with base = WSOL or quote ≠ WSOL (`terminals.md:188-190`)
    Inverted,
    /// the pool is not the canonical pool PDA of (mint, WSOL) [design: distinct from drift]
    NonCanonicalPool,
    /// the curve is not `PDA(PUMP, ["bonding-curve", mint])`, or an anchor account is not the
    /// program the route says (`terminals.md:119-122`)
    LayoutDrift,
    /// an aggregator / unlabelled router (`terminals.md` §5)
    Router,
    /// exact-out forms: the token amount is not in the bytes
    ExactOut,
    /// settled in USDC (`settle_asset = 1`, Padre Wsol forms)
    UsdcSettled,
    /// pump mobile percentage sells: no balance cache
    PercentageSell,
    /// the instruction's user is not a listed signer
    UserNotListed,
    /// the form is decoded and the coin is right, but the declared amount denominates ANOTHER
    /// leg of the route, so no size may be published (DECISIONS 50(c)(d); `bot/facts/axiom_v3.md`
    /// §5, §10.4: on a route whose pump hop is not `route[0]`, `p1` over-stated the pump leg by
    /// 8.85× on one SOL-quoted buy and has no consistent direction at all on `2e`, 41 of 42).
    SizeUnknown,
    /// a Padre `Route` with no `ValidateNonce` to deduplicate it by: Padre multicasts 2–3 copies
    /// per intent and 59.6% of its signatures fail, so a trigger that cannot be deduplicated
    /// would size the position ~2.5× the wallet's (DECISIONS 47, `bot/facts/padre_route.md` §8)
    NoDedupKey,
}

/// The detector's answer for one transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// no listed signer
    NotListed,
    /// a listed signer, no instruction touching pump (the frame matched on something else)
    NoPumpIx,
    /// a trade or a launch by a listed wallet / creator (a `Sell` never opens anything, §4.2 step 4)
    Trigger(Box<Trigger>),
    Discard { terminal: Terminal, why: DiscardReason },
    /// a pump instruction that is not a trade (`Ignore(NonTrade)`, §4.3): its own counter
    Ignore { terminal: Terminal },
    /// a Padre copy under a `(fee payer, nonce)` that needs no second look (`Skip(Duplicate)`):
    /// another transaction of an intent ingest already DECIDED (`Detector::mark_decided`), or a
    /// later copy of a transaction that was discarded.  A copy of an intent that was only SIGHTED
    /// is a `Trigger` — the copy that carries the outcome must reach ingest (review A1, 2026-10-03)
    Duplicate { terminal: Terminal, dedup: (Pubkey, u16) },
}

/// What the frame knows about itself (the stream, the clocks, the slot, the index).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameCtx {
    pub first_seen: StreamId,
    pub recv_unix_ns: u64,
    pub recv_mono_ns: u64,
    pub slot: u64,
    /// the transaction's index in its block (WS `transactionIndex`, preconf `tx_index`); `u32::MAX` unknown
    pub txi: u32,
    pub preconf_status: Option<u8>,
}

/// Padre dedup keys remembered (`terminals.md:215-218`): copies arrive within a slot or two;
/// 4,096 keys cover minutes of Padre traffic.
const DEDUP_RING: usize = 4_096;

/// The detector.
pub struct Detector {
    dedup_set: HashSet<(Pubkey, u16)>,
    dedup_order: VecDeque<(Pubkey, u16)>,
    /// Padre intents a DECISION was taken on, with the signature of the transaction it was taken
    /// on (`mark_decided`, called by ingest; review A1, 2026-10-03).  A key that was only SEEN —
    /// a sighting with no outcome that ingest holds — is in the ring above and not here.
    decided: HashMap<(Pubkey, u16), [u8; 64]>,
    decided_order: VecDeque<(Pubkey, u16)>,
    /// The lookup-table cache (DECISIONS 46).  It sits BELOW both tiers — it runs before the
    /// instruction loop — because in 74 of 81 venue-blind cases the address the table hides is the
    /// pump.fun / PumpSwap program tier 1 looks for (`bot/facts/lookup_tables.md:60-61`).
    pub alt: crate::alt::AltCache,
}

impl Default for Detector {
    fn default() -> Self {
        Self::new()
    }
}

impl Detector {
    pub fn new() -> Self {
        Self::with_alt(crate::alt::AltCache::new(true))
    }

    pub fn with_alt(alt: crate::alt::AltCache) -> Self {
        Self {
            dedup_set: HashSet::with_capacity(DEDUP_RING),
            dedup_order: VecDeque::with_capacity(DEDUP_RING),
            decided: HashMap::with_capacity(DEDUP_RING),
            decided_order: VecDeque::with_capacity(DEDUP_RING),
            alt,
        }
    }

    /// Tier 1 + tier 2 on one parsed transaction against the list snapshot.
    ///
    /// `view` is `&mut` because the ALT cache fills `view.loaded` in step 1b — after the listed
    /// test, which is exact on the static keys alone (an ALT address can never be a signer
    /// [doc, `bot/facts/lookup_tables.md:19-22`]), so the ~99.7% of frames that are not by a
    /// listed wallet never pay for the resolution at all.
    pub fn detect(&mut self, view: &mut TxView, list: &Arc<ListSnapshot>, ctx: &FrameCtx) -> Outcome {
        // 1. S ∩ L (§4.2 step 1): every listed signer, in signer order
        let mut listed: Vec<Pubkey> = view.signers().iter().filter(|k| list.contains(k)).copied().collect();
        if listed.is_empty() {
            // a launch keyed on a listed `creator` ARGUMENT whose signer is not listed (the
            // scorer's key, `terminals.md:136-138`): the creator stands in as the lead
            match tier2::listed_creator_arg(view, list) {
                Some(c) => listed.push(c),
                None => return Outcome::NotListed,
            }
        }
        // 1b. resolve the ALT-loaded addresses from the CACHE ALONE (DECISIONS 46, and its
        // refinement (ii): never from `meta.loadedAddresses`, or shadow would overstate what the
        // live pre-confirmation lane — which carries no meta at all — can see).  A miss is carried
        // as `Discard`, never a blocking fetch and never a guess.
        let alt = self.alt.resolve_into(view);
        let alt_short = match alt {
            crate::alt::Resolution::Short { unknown_table, index_oob } => {
                if !self.alt.enabled {
                    Some(DiscardReason::AltUnresolved)
                } else if unknown_table {
                    Some(DiscardReason::AltUnknownTable)
                } else if index_oob {
                    Some(DiscardReason::AltIndexOob)
                } else {
                    Some(DiscardReason::AltUnresolved)
                }
            }
            _ => None,
        };
        // Padre marker pre-pass: the dedup key of the whole transaction (`terminals.md:215-219`)
        let dedup = tier2::padre_nonce(view).and_then(|n| view.payer().map(|p| (*p, n)));

        let mut trades: Vec<tier2::TradeDecode> = Vec::new();
        let mut launches: Vec<tier2::LaunchDecode> = Vec::new();
        // a tier-2 discard (a terminal's own form) outranks a router / unresolved one
        let mut discard: Option<(Terminal, DiscardReason)> = None;
        let mut weak: Option<(Terminal, DiscardReason)> = None;
        let mut non_trade: Option<Terminal> = None;
        let mut usdc_quote_seen = false;
        for (i, ix) in view.ixs.iter().enumerate() {
            let Some(program) = view.program_of(ix).copied() else {
                // the program index itself is ALT-loaded and the cache could not name it.  (In the
                // 10-minute window NO top-level program id was ever ALT-loaded — 0 of 690 frames,
                // `lookup_tables.md:57-59` — so this is the rarer half; the common one is the
                // venue program inside a router's account list, below.)
                weak.get_or_insert((Terminal::Unresolved, alt_short.unwrap_or(DiscardReason::AltUnresolved)));
                continue;
            };
            let term = terminal_of(&program);
            let is_terminal = !matches!(term, Terminal::Router(_) | Terminal::Unresolved);
            if !is_terminal {
                // a router or an unrelated program: a pump trade only when it references
                // pump in its resolved accounts; a known router with ALT-loaded accounts is
                // counted as a router (its pump reference may sit in the table)
                if touches_pump(view, ix) {
                    weak.get_or_insert((term, DiscardReason::Router));
                } else if tier2::is_known_router(&program) && !view.fully_resolved(ix) {
                    // a known router whose pump reference may sit in a table the cache could not
                    // name: the ALT reason is the one the drift alarm and the fetcher need, and it
                    // is what tells `router` (an aggregator we chose not to trade) apart from
                    // `the venue is hidden` (DECISIONS 46(c))
                    weak.get_or_insert((term, alt_short.unwrap_or(DiscardReason::Router)));
                }
                continue;
            }
            // the program id names the terminal: tier 2 decides from the accounts it reads
            // (an ALT-loaded one it needs → `AltUnresolved`)
            match tier2::decode(view, i as u8, ix, &program, &listed, list, dedup) {
                tier2::Tier2::Trade(t) => trades.push(t),
                tier2::Tier2::Launch(l) => launches.push(l),
                tier2::Tier2::NonTrade => {
                    non_trade.get_or_insert(term);
                }
                tier2::Tier2::Discard(why) => {
                    if why == DiscardReason::UsdcQuote {
                        usdc_quote_seen = true;
                    }
                    // tier 2 says only "an account I need is ALT-loaded"; the CACHE knows which of
                    // the two named counters of decision 46(f) it is — a table we have never
                    // fetched (benign, self-healing) or one that was EXTENDED past our copy.  The
                    // fetcher and the operator need that distinction, so it is substituted here.
                    let why = if why == DiscardReason::AltUnresolved { alt_short.unwrap_or(why) } else { why };
                    discard.get_or_insert((term, why));
                }
            }
        }

        // 2. resolve (§4.2 steps 2–3): a launch wins the lane; else the first trade
        if let Some(mut l) = launches.into_iter().next() {
            // the dev buy of the launch's own mint, by the lead OR by the launcher: when the
            // launch was keyed on the `creator` ARGUMENT the buy is signed by the unlisted
            // launcher, so `check_user` refused it and it is not in `trades` — decode it once
            // more with the launcher accepted, else `R0` would stay at the untouched initial
            // reserves and every lane-C `min_tokens_out` would be too high (SPEC §4.2 step 3,
            // §5 item 6; `program/SPEC.md:606`)
            // 2026-09-22 (pre-flight audit): the dev buy's `buy(amount, max_sol_cost)` form carries
            // a SOL upper bound, not the spend — projecting the bound as exact loosened every
            // lane-C `min_tokens_out` by the terminal's slippage (~1%).  The token amount is the
            // exact quantity: it is carried beside the bound and the projection prefers it.
            let mut dev_buy = trades.iter().find(|t| t.mint == l.mint && t.side == Side::Buy && (t.user == l.lead || t.user == l.launcher)).map(|t| (t.size, if t.size_exact { None } else { t.tokens_out }));
            if dev_buy.is_none() && !listed.contains(&l.launcher) {
                dev_buy = self.dev_buy_of_launcher(view, list, &l, dedup);
            }
            let (dev_buy, dev_buy_tokens) = dev_buy.unwrap_or((l.dev_buy_lamports, None));
            l.dev_buy_tokens = dev_buy_tokens;
            if usdc_quote_seen {
                // a `buy_v2` (USDC) dev buy in the same transaction names the quote the
                // instruction's account count did not [design]
                l.args.non_sol_quote = true;
            }
            // DECISIONS 46(e): a launch whose mint came out of a table is refused, like a buy
            if crate::alt::AltCache::coin_from_table(view, &l.mint, &l.curve) {
                self.alt.note_coin_refusal();
                return Outcome::Discard { terminal: l.terminal.clone(), why: DiscardReason::AltCoinFromTable };
            }
            return Outcome::Trigger(Box::new(l.into_trigger(view, ctx, dev_buy)));
        }
        if let Some(first) = trades.first() {
            // Padre multicasts 2–3 byte-identical copies per intent (DECISIONS 47; 536 of 1,000
            // signatures are duplicates, `terminals.md:215-219`), so the ring is consulted FIRST —
            // before the validity checks below, which used to return past it and count every copy
            // of a two-sided / drifted / non-canonical / ALT-coin transaction separately, ~2.6×
            // inflating the very per-terminal discard counter the layout alarm is calibrated on
            // (SPEC §11 "detector discards").  A Padre trade with NO dedup key **fails closed**,
            // exactly as its `Route` form already does (`routers.rs` `padre_route`): decision 47's
            // condition of shipping is that dedup comes before sizing, for *any* Padre trigger —
            // without the key our position would be ~2.5× the wallet's.
            //
            // Review A1 (2026-10-03): the ring used to answer `Duplicate` for EVERY copy after the
            // first, whatever had been done with the first.  Under the outcome rule (DECISIONS
            // 91(m)) the first copy is often a sighting with no outcome that ingest only holds —
            // a decoded-shred frame, a raw shred, a BAM pre-confirmation — and the backbone's copy
            // of the same transaction then came back `Duplicate`: never decided, never confirmed,
            // swept as a transaction that did not land (`run_7`: 11 signatures `discard Preproc`
            // → `duplicate Ws`).  So a trade copy is a `Duplicate` only when its intent was
            // DECIDED (`mark_decided`), and only when it is ANOTHER transaction of it — Padre's
            // multicast, a different signature under the same nonce.  The decided transaction
            // itself on a second feed is not a multicast copy: it goes to ingest's per-signature
            // rule like any other terminal's (`duplicate_feed`, its lead measured, the backbone's
            // copy the confirmation).  One decision per nonce still holds, and is ingest's to
            // keep: it decides once per intent and tells the ring.
            let mut padre_copy: Option<(Pubkey, u16)> = None;
            if first.terminal == Terminal::Padre {
                let Some(key) = dedup else {
                    return Outcome::Discard { terminal: Terminal::Padre, why: DiscardReason::NoDedupKey };
                };
                let seen = !self.remember(key);
                if self.decided.get(&key).is_some_and(|sig| *sig != view.signature) {
                    return Outcome::Duplicate { terminal: Terminal::Padre, dedup: key };
                }
                if seen {
                    padre_copy = Some(key);
                }
            }
            // a later copy of a Padre trade that the checks below REJECT still counts once (the
            // ring's first purpose, above): its first copy was the discard, this one a duplicate
            let reject = |terminal: Terminal, why: DiscardReason| match padre_copy {
                Some(key) => Outcome::Duplicate { terminal: Terminal::Padre, dedup: key },
                None => Outcome::Discard { terminal, why },
            };
            let two_sided = trades.iter().any(|t| t.mint == first.mint && t.side != first.side);
            if two_sided {
                return reject(first.terminal.clone(), DiscardReason::TwoSided);
            }
            // validity (§4.3): the curve / pool must be the PDA the mint implies
            match first.venue {
                Venue::Curve => {
                    if wire::bonding_curve(&first.mint) != first.curve_or_pool {
                        return reject(first.terminal.clone(), DiscardReason::LayoutDrift);
                    }
                }
                Venue::Amm => {
                    if wire::canonical_pool(&first.mint) != first.curve_or_pool {
                        return reject(first.terminal.clone(), DiscardReason::NonCanonicalPool);
                    }
                }
            }
            // DECISIONS 46(e), the rule that makes the cache un-dangerous: a trigger whose mint or
            // curve/pool came out of a lookup table is DISCARDED, so a cached resolution can never
            // name the wrong coin.  **Stricter than 46(e) as written, deliberately**: the decision
            // names "a real-SOL buy", and this refuses a SELL trigger too — a lead's sell is what
            // the protect rule fires on (SPEC §7.4), and decision 50(c) already measured what a
            // mis-read lead sell costs (a sell read 3× too large fires a spurious exit).  It costs
            // nothing today: 0 of the 83 ever-loaded addresses was a coin mint.
            if crate::alt::AltCache::coin_from_table(view, &first.mint, &first.curve_or_pool) {
                if padre_copy.is_none() {
                    self.alt.note_coin_refusal();
                }
                return reject(first.terminal.clone(), DiscardReason::AltCoinFromTable);
            }
            let t = trades.swap_remove(0);
            return Outcome::Trigger(Box::new(t.into_trigger(view, ctx)));
        }
        if let Some((terminal, why)) = discard {
            // a Padre copy is deduplicated whatever tier 2 made of it: Padre multicasts
            // byte-identical copies (536 of 1,000 signatures are duplicates, `terminals.md:215-219`),
            // so a discard counter that does not consult the ring over-counts ~2.6×
            if terminal == Terminal::Padre {
                if let Some(key) = dedup {
                    if !self.remember(key) {
                        return Outcome::Duplicate { terminal: Terminal::Padre, dedup: key };
                    }
                }
            }
            return Outcome::Discard { terminal, why };
        }
        if let Some(terminal) = non_trade {
            return Outcome::Ignore { terminal };
        }
        if let Some((terminal, why)) = weak {
            return Outcome::Discard { terminal, why };
        }
        Outcome::NoPumpIx
    }

    /// The dev buy of a launch whose launcher is not listed: one extra tier-2 pass over the
    /// same transaction with the launcher as the only accepted user.  Runs on launch
    /// transactions only (rare), never on the trade path.
    /// `(sol, tokens)`: the SOL figure and, when that figure is only a bound (`buy(amount,
    /// max_sol_cost)`), the exact token amount the projection should use instead.
    fn dev_buy_of_launcher(&self, view: &TxView, list: &Arc<ListSnapshot>, l: &tier2::LaunchDecode, dedup: Option<(Pubkey, u16)>) -> Option<(u64, Option<u64>)> {
        let solo = [l.launcher];
        view.ixs.iter().enumerate().find_map(|(i, ix)| {
            let program = view.program_of(ix).copied()?;
            if matches!(terminal_of(&program), Terminal::Router(_) | Terminal::Unresolved) {
                return None;
            }
            match tier2::decode(view, i as u8, ix, &program, &solo, list, dedup) {
                tier2::Tier2::Trade(t) if t.mint == l.mint && t.side == Side::Buy && t.user == l.launcher => Some((t.size, if t.size_exact { None } else { t.tokens_out })),
                _ => None,
            }
        })
    }

    /// `true` when the key is new (inserted); `false` when it was seen (a duplicate copy).
    fn remember(&mut self, key: (Pubkey, u16)) -> bool {
        if self.dedup_set.contains(&key) {
            return false;
        }
        if self.dedup_order.len() >= DEDUP_RING {
            if let Some(old) = self.dedup_order.pop_front() {
                self.dedup_set.remove(&old);
            }
        }
        self.dedup_order.push_back(key);
        self.dedup_set.insert(key);
        true
    }

    /// Ingest DECIDED a trigger of this Padre intent, on the transaction `sig` (review A1,
    /// 2026-10-03): from here on every OTHER transaction that carries the key is a `Duplicate`.
    /// The first decision stands; bounded like the ring.
    pub fn mark_decided(&mut self, key: (Pubkey, u16), sig: &[u8; 64]) {
        if self.decided.contains_key(&key) {
            return;
        }
        if self.decided_order.len() >= DEDUP_RING {
            if let Some(old) = self.decided_order.pop_front() {
                self.decided.remove(&old);
            }
        }
        self.decided_order.push_back(key);
        self.decided.insert(key, *sig);
    }

    pub fn dedup_len(&self) -> usize {
        self.dedup_set.len()
    }
}

/// An instruction is a pump instruction when its program is `PUMP` / `PAMM` (direct) or one of
/// them appears in its resolved account list (routed) — §4.2 step 2.
pub fn touches_pump(view: &TxView, ix: &CompiledIx) -> bool {
    if let Some(p) = view.program_of(ix) {
        if *p == PUMP || *p == PAMM {
            return true;
        }
    }
    ix.accounts.iter().filter_map(|&a| view.key(a)).any(|k| *k == PUMP || *k == PAMM)
}

/// The listed role of a key (wallet vs creator), for the log line.
pub fn role_of(list: &ListSnapshot, key: &Pubkey) -> Option<Role2> {
    list.get(key).map(|e| e.role)
}

/// The token program a launch fixes (`terminals.md:299-301`).
pub fn launch_token_program(v2: bool) -> Pubkey {
    if v2 {
        TOKEN22
    } else {
        TOKEN
    }
}

// ------------------------------------------------------------------ the tier-2 cross-check (§4.5)

/// The cross-check of a tier-2 decode against the `TradeEvent` in the same WS frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "xcheck", rename_all = "snake_case")]
pub enum CrossCheck {
    /// side, mint and size agree (exact buy within ±2 lamports, exact sell equal)
    Match,
    SideMismatch,
    SizeMismatch { decoded: u64, event: u64 },
    /// `size_exact == false` and the event exceeded the declared bound
    BoundViolated { bound: u64, event: u64 },
    /// the frame carried no pump event for this instruction / mint (a PumpSwap trade: its
    /// BuyEvent / SellEvent is not decoded in Phase 2; or a frame without meta)
    NoEvent,
    /// a launch: the `CreateEvent` names the same mint and creator
    LaunchMatch,
    LaunchMismatch,
}

/// Compares the trigger with the events of its frame (`(top-level index, event)`).
pub fn cross_check(t: &Trigger, events: &[(u32, Event)]) -> CrossCheck {
    if let Some(l) = &t.creator_launch {
        let create = events.iter().find_map(|(_, e)| match e {
            Event::Create(c) => Some(c),
            _ => None,
        });
        return match create {
            Some(c) if c.mint == t.key.mint && (c.creator == l.creator || c.user == t.key.lead) => CrossCheck::LaunchMatch,
            Some(_) => CrossCheck::LaunchMismatch,
            None => CrossCheck::NoEvent,
        };
    }
    if t.venue == Venue::Amm {
        return CrossCheck::NoEvent;
    }
    // the event under the same top-level instruction, else the first on the same mint + user
    let same_ix = events.iter().find_map(|(i, e)| match e {
        Event::Trade(tr) if *i == t.ix_index as u32 && tr.mint == t.key.mint => Some(tr),
        _ => None,
    });
    let ev = same_ix.or_else(|| {
        events.iter().find_map(|(_, e)| match e {
            Event::Trade(tr) if tr.mint == t.key.mint && tr.user == t.key.lead => Some(tr),
            _ => None,
        })
    });
    let Some(ev) = ev else { return CrossCheck::NoEvent };
    if ev.is_buy != (t.side == Side::Buy) {
        return CrossCheck::SideMismatch;
    }
    let event = if ev.is_buy { ev.buy_total() } else { ev.token_amount };
    if t.size_exact {
        let tol = if ev.is_buy { 2 } else { 0 };
        if event.abs_diff(t.size_lamports) <= tol {
            CrossCheck::Match
        } else {
            CrossCheck::SizeMismatch { decoded: t.size_lamports, event }
        }
    } else if event <= t.size_lamports {
        CrossCheck::Match
    } else {
        CrossCheck::BoundViolated { bound: t.size_lamports, event }
    }
}
