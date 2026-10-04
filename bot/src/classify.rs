//! The error classifier (bot/SPEC.md §6.4; `bot/facts/templates.md` §7; `program/SPEC_CORE.md`
//! §8; `docs/DECISIONS.md` 39 item 5): keyed on `(Template, Role at that index, code)`, never on
//! the code alone — the index shifts with the envelope and the optional instructions, so the
//! role comes from the build-time `IndexMap`.
//!
//! Codes 201–226 are ours (`program/src/error.rs:15-58`), 6000–6093 pump's, 6000–6073 the
//! AMM's; a CPI failure surfaces at OUR index with the callee's code (SPEC_CORE §2).  A code at
//! an index whose role the map does not name is `Alarm(4, "unmapped index")`, position unchanged.

use crate::templates::{IndexMap, Role, Template};
use crate::wire::{self, code};

/// The instruction-level error of `meta.err = {"InstructionError": [index, err]}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IxError {
    Custom(u32),
    NotRentExempt,
    InvalidAccountData,
    ComputationalBudgetExceeded,
    ProgramFailedToComplete,
    IncorrectProgramId,
    /// any other `InstructionError` variant, by its Debug name
    Other(String),
}

impl IxError {
    /// A non-`Custom` `InstructionError` by the name the chain prints.
    fn from_name(name: &str) -> IxError {
        match name {
            "AccountNotRentExempt" => IxError::NotRentExempt,
            "InvalidAccountData" => IxError::InvalidAccountData,
            "ComputationalBudgetExceeded" => IxError::ComputationalBudgetExceeded,
            "ProgramFailedToComplete" => IxError::ProgramFailedToComplete,
            "IncorrectProgramId" => IxError::IncorrectProgramId,
            other => IxError::Other(other.to_string()),
        }
    }
}

/// Pump's 6004 `MintDoesNotMatchBondingCurve` (`program/facts/pump_idl_sdk_2.0.0.json`): at our
/// `sell_keep` it means the account list we built is wrong — a template bug, never the slippage
/// the AMM's own 6004 (`code::AMM_EXCEEDED_SLIPPAGE`) is (review D1, 2026-10-03).
const PUMP_MINT_DOES_NOT_MATCH_BONDING_CURVE: u32 = 6004;

/// `meta.err` as the bot receives it — the JSON-RPC shape `getSignatureStatuses` and
/// `getTransaction` return, and the one `streams/laser.rs` `decode_tx_error` renders LaserStream's
/// bincode into (`{"InstructionError":[3,{"Custom":6003}]}`, `{"InstructionError":[1,"InvalidAccountData"]}`)
/// — as the table's `(index, IxError)` key (review D3, 2026-10-03).  `None` for a
/// transaction-level error (`InsufficientFundsForRent`, …), which names no instruction.
pub fn instruction_error(err: &str) -> Option<(u8, IxError)> {
    let v: serde_json::Value = serde_json::from_str(err).ok()?;
    let pair = v.get("InstructionError")?.as_array()?;
    let index = u8::try_from(pair.first()?.as_u64()?).ok()?;
    let inner = pair.get(1)?;
    let e = match inner.get("Custom").and_then(|c| c.as_u64()) {
        Some(c) => IxError::Custom(u32::try_from(c).ok()?),
        // a unit variant is its name; a variant with a payload (`{"BorshIoError": "…"}`) its key
        None => IxError::from_name(inner.as_str().or_else(|| inner.as_object().and_then(|o| o.keys().next()).map(|k| k.as_str()))?),
    };
    Some((index, e))
}

/// The live path's entry (review D3, 2026-10-03): one landed-failed copy's `meta.err` text against
/// its intent's build-time map — the row of `(template, role at the index, code)`, never the code
/// alone (live used to read `Custom(0)` from `InitializeAccount3` as the create's
/// `AccountAlreadyInUse`).  A transaction-level error names no instruction, so no row: alarm 4,
/// position unchanged, like an index the map does not name.
pub fn classify_failed(map: &IndexMap, err: &str) -> BotAction {
    match instruction_error(err) {
        Some((index, err)) => classify(map, &Outcome::Failed { index, err }),
        None => BotAction::Alarm { level: 4, what: "transaction-level error" },
    }
}

/// Why a copy was never in a block (pre-execution; costs nothing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotIncludedKind {
    /// the nonce was already consumed (a BUY copy) or the blockhash expired (a sell)
    BlockhashNotFound,
    Expired,
    AlreadyProcessed,
    /// dropped / never seen / a transaction-level error before execution
    Other,
}

/// What the chain (or the paper book) said about one copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// in a block with `err == null`
    Landed,
    NotIncluded(NotIncludedKind),
    /// in a block with `err != null` at instruction `index`
    Failed { index: u8, err: IxError },
}

/// The bot's action per row of `templates.md` §7 / SPEC §7.4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotAction {
    // ---- BUY
    /// opened; size = TradeEvent `token_amount` = seeded `data[64..72]`
    Opened,
    /// not opened by this copy; the verdict belongs to the nonce account (§7.3) — cost 0
    VerdictByNonce,
    /// 211: every copy of the intent is dead, no re-issue; 212: re-issue at most once as a NEW
    /// intent (new nonce, new seed) after the lead's buy is confirmed and while `slot ≤ deadline − 2`
    IntentDead { reissue_once: bool },
    /// a template bug at the guard / create: stop the buy lane, alarm; `audit_signatures` on
    /// `AccountAlreadyInUse` (two copies on different nonces, or a reused seed)
    StopBuyLane { alarm: u8, audit_signatures: bool },
    /// not opened; alarm (init3 stale rent / unfiltered mint; buy budget / venue / list bug)
    NotOpenedAlarm { why: &'static str },
    /// 6005 at the buy: mark the coin migrated; not opened; alarm
    MarkMigratedNotOpened,
    /// 6042: filled ahead of the projection — no re-quote, no chase
    NoChase,
    /// `ComputationalBudgetExceeded`: raise the template's CU limit from measurement; alarm
    RaiseCuLimit,
    // ---- SELL / FALLBACK / MIGRATED
    /// closed (keep 0) or reduced to keep; the loop ends
    SellLanded,
    /// not included: the next send of the loop; the allowance does NOT widen
    NextSend,
    /// 6003 / 6004: still open — re-price with the next allowance, keep sending, never a stop
    RePriceWiden,
    /// 214: reconcile from the book (a) keep-0 landed → closed (b) buy unconfirmed → §7.3 (c)
    /// confirmed, no sell → read the account: balance > 0 → FALLBACK + alarm, absent → closed + alarm
    Reconcile214,
    /// 223: balance ≤ keep — keep 0: the account is empty → SWEEP; alarm if unpredicted
    Sweep223,
    /// one of OUR codes 201 / 202 / 203 / 204 / 213 / 221 / 222 (and 224 / 225 / 226, or pump's
    /// 6004 `MintDoesNotMatchBondingCurve` — review D1, 2026-10-03) landed at `sell_keep`: the
    /// transaction we built is wrong, not the market — `Paused{TemplateBug(code)}`, alarm 4, and
    /// **NO further automatic send of any form** (`program/SPEC_CORE.md:308`, binding: "template
    /// bug: stop the lane, alarm, no further send of any kind"; the FALLBACK carries the SAME
    /// account list, so it cannot succeed and only pays a fee per attempt).  The operator repairs
    /// the template and resumes the position through the book; it never leaves the book, and the
    /// orphan sweep keeps seeing it.  Supersedes `program/SPEC.md:914` and step 1b's
    /// `UseFallback` row [design, 2026-09-19, `docs/DECISIONS.md` 43; SPEC §7.4].
    PauseTemplateBug { code: u32, alarm: u8 },
    /// 215: a frozen SPL account is unsellable by any template — `Paused{Frozen215}`, NO further send
    PauseFrozen215,
    /// 225 / 226 / 204 / 213 / 221 / 222 / 224 at `sell_keep_amm`: `Paused{AmmPersistent}`, alarm 4,
    /// NEVER re-send in any form (the program-free twin has no pool check)
    PauseAmmPersistent,
    /// 6053 `BuybackFeeRecipientNotAuthorized` at an AMM sell (AMM IDL error 6053,
    /// `pump_amm_idl_sdk_1.20.0.json:5912-5914`): the code alone is ambiguous — a dust sale
    /// returns it with EVERY recipient (`cu.md:39-45`), and so does a buyback recipient that the
    /// on-chain `GlobalConfig` no longer lists (the builder checks the CACHED config,
    /// `templates/amm.rs`).  The caller resolves it with `resolve_amm_buyback_rejected(remainder)`
    /// — SPEC §7.4: `SellingAmm --6053 (remainder ≤ 1,000 base units)--> Paused{Dust6053}`.
    AmmBuybackRejected,
    /// 6053 with `remainder = balance − keep ≤ 1,000` base units — `Paused{Dust6053}`, the dust
    /// is written off
    PauseDust6053,
    /// 6053 with a remainder above the dust bound: NOT dust — refresh the AMM `GlobalConfig`
    /// from chain, re-pick the buyback recipient from the fresh list, then `OperatorCheck`
    /// at `alarm`; the position stays open
    RefreshAmmConfig { alarm: u8 },
    /// 6005 at a curve sell: still open on the AMM → MIGRATED SELL from then on
    SwitchToAmm,
    /// account-list codes (6062 / 6074 / 6057 / 6072 / 6073 / 2006): template bug; alarm;
    /// operator check before the fallback (same list); slow cadence meanwhile
    OperatorCheck { alarm: u8 },
    /// a non-`Custom` error at our sell instruction: program bug or CU; alarm; FALLBACK from the
    /// next send — the AMM twin only after the canonical-pool assertion passed on a fresh read
    FallbackAfterPoolCheck,
    /// a `CloseAccount` error: the whole sell reverted; next send without the close; SWEEP later
    DropClose,
    /// FALLBACK 6023: the explicit amount was stale — re-read the confirmed balance before the next send
    RefreshAmount,
    // ---- RECLAIM / SWEEP
    /// RECLAIM landed: no copy was ever included; intent dead, nonce back to the pool
    Reclaimed,
    /// RECLAIM `BlockhashNotFound`: a copy consumed the nonce → §7.3 step 5 (`getSignatureStatuses`)
    NonceMovedByCopy,
    /// SWEEP landed: the empty account is closed, rent back to hot
    Swept,
    /// SWEEP `NonNativeHasBalance`: the account is not empty — an orphan with a balance: book it
    SweepNotEmpty,
    /// anything the table does not name: alarm at `level`, position unchanged
    Alarm { level: u8, what: &'static str },
}

const UNMAPPED: BotAction = BotAction::Alarm { level: 4, what: "unmapped index" };

/// The `Custom` code of an error, for the rows that carry it on their action (the template-bug
/// pause names the code the operator must repair).  0 for a non-`Custom` error, which those
/// rows never match.
fn our_code(err: &IxError) -> u32 {
    match err {
        IxError::Custom(c) => *c,
        _ => 0,
    }
}

/// The second half of the 6053 row (`AmmBuybackRejected`): `remainder` = the position's
/// confirmed balance minus its keep, in base units.  ≤ `AMM_DUST_MAX_BASE_UNITS` (1,000,
/// measured `cu.md:39-45`) is dust and is written off; anything larger is a recipient the chain
/// no longer authorises — the config is refreshed and an operator looks before the next send.
pub fn resolve_amm_buyback_rejected(remainder_base_units: u64) -> BotAction {
    if remainder_base_units <= wire::AMM_DUST_MAX_BASE_UNITS {
        BotAction::PauseDust6053
    } else {
        BotAction::RefreshAmmConfig { alarm: 4 }
    }
}

/// The table.  `map` is the intent's build-time record (SPEC §6.4).
pub fn classify(map: &IndexMap, outcome: &Outcome) -> BotAction {
    match map.template {
        Template::Buy => classify_buy(map, outcome),
        Template::Sell | Template::Fallback | Template::AmmSell => classify_sell(map, outcome),
        Template::Reclaim => classify_reclaim(map, outcome),
        Template::Sweep => classify_sweep(map, outcome),
    }
}

fn classify_buy(map: &IndexMap, outcome: &Outcome) -> BotAction {
    let (index, err) = match outcome {
        Outcome::Landed => return BotAction::Opened,
        Outcome::NotIncluded(_) => return BotAction::VerdictByNonce,
        Outcome::Failed { index, err } => (*index, err),
    };
    if *err == IxError::ComputationalBudgetExceeded {
        return BotAction::RaiseCuLimit;
    }
    let Some(role) = map.role_at(index) else { return UNMAPPED };
    match (role, err) {
        (Role::Guard, IxError::Custom(code::DEADLINE_PASSED)) => BotAction::IntentDead { reissue_once: false },
        (Role::Guard, IxError::Custom(code::TRACKED_NOT_HOLDING)) => BotAction::IntentDead { reissue_once: true },
        // `program/SPEC_CORE.md` §8: 213 / 215 / 216 / 203 / 201 / 202 at the guard — a template
        // bug, stop the lane.  204 joins them (review D2, 2026-10-03): the guard forwards nothing
        // and cannot return it today, so one there is a transaction we did not build
        (
            Role::Guard,
            IxError::Custom(
                code::BAD_TOKEN_ACCOUNT
                | code::TOKEN_ACCOUNT_FROZEN
                | code::DEADLINE_TOO_FAR
                | code::NOT_ENOUGH_ACCOUNTS
                | code::TOO_MANY_ACCOUNTS
                | code::BAD_DATA_LENGTH
                | code::UNKNOWN_OPCODE,
            ),
        ) => BotAction::StopBuyLane { alarm: 4, audit_signatures: false },
        (Role::Guard, _) => BotAction::Alarm { level: 4, what: "guard: unexpected error" },
        (Role::CreateSeed, IxError::Custom(code::SYSTEM_ACCOUNT_ALREADY_IN_USE)) => {
            BotAction::StopBuyLane { alarm: 4, audit_signatures: true }
        }
        (Role::CreateSeed, _) => BotAction::NotOpenedAlarm { why: "create_account_with_seed failed" },
        (Role::Init3, _) => BotAction::NotOpenedAlarm { why: "init3: stale rent or an unfiltered mint" },
        (Role::Buy, IxError::Custom(code::PUMP_TOO_LITTLE_TOKENS_RECEIVED)) => BotAction::NoChase,
        (Role::Buy, IxError::Custom(code::PUMP_BONDING_CURVE_COMPLETE)) => BotAction::MarkMigratedNotOpened,
        (Role::Buy, _) => BotAction::NotOpenedAlarm { why: "buy: budget / venue / list bug" },
        (Role::Tip, _) => BotAction::NotOpenedAlarm { why: "tip transfer failed" },
        (Role::AdvanceNonce | Role::CuLimit | Role::CuPrice, _) => BotAction::Alarm { level: 4, what: "buy: system instruction failed" },
        _ => UNMAPPED,
    }
}

fn classify_sell(map: &IndexMap, outcome: &Outcome) -> BotAction {
    let (index, err) = match outcome {
        Outcome::Landed => return BotAction::SellLanded,
        Outcome::NotIncluded(_) => return BotAction::NextSend,
        Outcome::Failed { index, err } => (*index, err),
    };
    // No early `RaiseCuLimit` here: on a sell, `ComputationalBudgetExceeded` at our index is the
    // table's non-`Custom` row (`templates.md:289`; `SPEC_CORE.md:312`) — alarm, FALLBACK from
    // the next send, the AMM twin only after a fresh canonical-pool check; at any other index
    // the role's own row applies.
    let Some(role) = map.role_at(index) else { return UNMAPPED };
    match (role, err) {
        // --- OUR.sell_keep (curve)
        (Role::SellKeep, IxError::Custom(code::PUMP_TOO_LITTLE_SOL_RECEIVED)) => BotAction::RePriceWiden,
        (Role::SellKeep, IxError::Custom(code::TOKEN_ACCOUNT_ABSENT)) => BotAction::Reconcile214,
        (Role::SellKeep, IxError::Custom(code::NOTHING_TO_SELL)) => BotAction::Sweep223,
        (Role::SellKeep, IxError::Custom(code::TOKEN_ACCOUNT_FROZEN)) => BotAction::PauseFrozen215,
        // review D1 (2026-10-03): 224 / 225 / 226 are `sell_keep_amm`'s checks, so one at
        // `sell_keep` is a transaction we did not build; pump's 6004 here is
        // `MintDoesNotMatchBondingCurve`, the account list we built is wrong — all template bugs
        // (`program/SPEC_CORE.md` §8: "stop the lane, alarm, no further send of any kind")
        (
            Role::SellKeep,
            IxError::Custom(
                code::BAD_TOKEN_ACCOUNT
                | code::NOT_ENOUGH_ACCOUNTS
                | code::TOO_MANY_ACCOUNTS
                | code::WRONG_PUMP_PROGRAM
                | code::MISSING_SIGNATURE
                | code::BAD_DATA_LENGTH
                | code::UNKNOWN_OPCODE
                | code::WRONG_AMM_PROGRAM
                | code::BASE_MINT_IS_WSOL
                | code::QUOTE_MINT_NOT_WSOL
                | PUMP_MINT_DOES_NOT_MATCH_BONDING_CURVE,
            ),
        ) => BotAction::PauseTemplateBug { code: our_code(err), alarm: 4 },
        (Role::SellKeep, IxError::Custom(code::PUMP_BONDING_CURVE_COMPLETE)) => BotAction::SwitchToAmm,
        (Role::SellKeep, IxError::Custom(6062 | 6074 | 6057 | 6072 | 6073 | 2006)) => BotAction::OperatorCheck { alarm: 4 },
        (Role::SellKeep, IxError::Custom(_)) => BotAction::Alarm { level: 4, what: "sell_keep: unexpected code" },
        (Role::SellKeep, _) => BotAction::FallbackAfterPoolCheck,
        // --- FALLBACK: top-level PUMP.sell with an explicit amount
        (Role::PumpSell, IxError::Custom(code::PUMP_TOO_LITTLE_SOL_RECEIVED)) => BotAction::RePriceWiden,
        (Role::PumpSell, IxError::Custom(code::PUMP_BONDING_CURVE_COMPLETE)) => BotAction::SwitchToAmm,
        (Role::PumpSell, IxError::Custom(6023)) => BotAction::RefreshAmount,
        (Role::PumpSell, IxError::Custom(6062 | 6074 | 6057 | 6072 | 6073 | 2006)) => BotAction::OperatorCheck { alarm: 4 },
        (Role::PumpSell, _) => BotAction::Alarm { level: 4, what: "pump.sell fallback: unexpected error" },
        // --- OUR.sell_keep_amm (PumpSwap)
        (Role::SellKeepAmm, IxError::Custom(code::AMM_EXCEEDED_SLIPPAGE)) => BotAction::RePriceWiden,
        (Role::SellKeepAmm, IxError::Custom(code::TOKEN_ACCOUNT_ABSENT)) => BotAction::Reconcile214,
        (Role::SellKeepAmm, IxError::Custom(code::NOTHING_TO_SELL)) => BotAction::Sweep223,
        (Role::SellKeepAmm, IxError::Custom(code::TOKEN_ACCOUNT_FROZEN)) => BotAction::PauseFrozen215,
        (
            Role::SellKeepAmm,
            IxError::Custom(
                code::BASE_MINT_IS_WSOL
                | code::QUOTE_MINT_NOT_WSOL
                | code::TOO_MANY_ACCOUNTS
                | code::BAD_TOKEN_ACCOUNT
                | code::WRONG_PUMP_PROGRAM
                | code::MISSING_SIGNATURE
                | code::WRONG_AMM_PROGRAM
                | code::NOT_ENOUGH_ACCOUNTS
                | code::BAD_DATA_LENGTH
                | code::UNKNOWN_OPCODE,
            ),
        ) => BotAction::PauseAmmPersistent,
        (Role::SellKeepAmm, IxError::Custom(code::AMM_BUYBACK_RECIPIENT_NOT_AUTHORIZED)) => BotAction::AmmBuybackRejected,
        (Role::SellKeepAmm, IxError::Custom(_)) => BotAction::Alarm { level: 4, what: "sell_keep_amm: unexpected code" },
        (Role::SellKeepAmm, _) => BotAction::FallbackAfterPoolCheck,
        // --- the program-free AMM twin (top-level PAMM.sell), used only after the pool check
        (Role::AmmSellDirect, IxError::Custom(code::AMM_EXCEEDED_SLIPPAGE)) => BotAction::RePriceWiden,
        (Role::AmmSellDirect, IxError::Custom(code::AMM_BUYBACK_RECIPIENT_NOT_AUTHORIZED)) => BotAction::AmmBuybackRejected,
        (Role::AmmSellDirect, _) => BotAction::Alarm { level: 4, what: "pamm.sell twin: unexpected error" },
        // --- the closes: the sell reverted with them
        (Role::Close | Role::CloseWsol, _) => BotAction::DropClose,
        (Role::CreateAta | Role::ExtendAccount, _) => BotAction::Alarm { level: 4, what: "amm: ata / extend failed, sell reverted" },
        (Role::Tip, _) => BotAction::Alarm { level: 4, what: "tip transfer failed, sell reverted" },
        (Role::CuLimit | Role::CuPrice | Role::AdvanceNonce, _) => BotAction::Alarm { level: 4, what: "sell: system instruction failed" },
        _ => UNMAPPED,
    }
}

fn classify_reclaim(map: &IndexMap, outcome: &Outcome) -> BotAction {
    match outcome {
        Outcome::Landed => BotAction::Reclaimed,
        Outcome::NotIncluded(NotIncludedKind::BlockhashNotFound) => BotAction::NonceMovedByCopy,
        Outcome::NotIncluded(_) => BotAction::NextSend,
        Outcome::Failed { index, .. } => {
            if map.role_at(*index).is_some() {
                BotAction::Alarm { level: 4, what: "reclaim: advance_nonce failed" }
            } else {
                UNMAPPED
            }
        }
    }
}

fn classify_sweep(map: &IndexMap, outcome: &Outcome) -> BotAction {
    match outcome {
        Outcome::Landed => BotAction::Swept,
        Outcome::NotIncluded(_) => BotAction::NextSend,
        Outcome::Failed { index, err } => match (map.role_at(*index), err) {
            (Some(Role::Close), IxError::Custom(code::TOKEN_NON_NATIVE_HAS_BALANCE)) => BotAction::SweepNotEmpty,
            (Some(_), IxError::ComputationalBudgetExceeded) => BotAction::RaiseCuLimit,
            (Some(_), _) => BotAction::Alarm { level: 4, what: "sweep: unexpected error" },
            (None, _) => UNMAPPED,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::EnvelopeKind;

    fn map(template: Template, envelope: EnvelopeKind, roles: &[Role]) -> IndexMap {
        IndexMap { template, envelope, roles: roles.iter().enumerate().map(|(i, r)| (*r, i as u8)).collect() }
    }

    fn buy_legacy() -> IndexMap {
        map(
            Template::Buy,
            EnvelopeKind::Legacy,
            &[Role::AdvanceNonce, Role::CuLimit, Role::CuPrice, Role::Guard, Role::CreateSeed, Role::Init3, Role::Buy, Role::Tip],
        )
    }

    fn buy_v1() -> IndexMap {
        map(Template::Buy, EnvelopeKind::V1, &[Role::AdvanceNonce, Role::Guard, Role::CreateSeed, Role::Init3, Role::Buy, Role::Tip])
    }

    fn sell_keep0() -> IndexMap {
        map(Template::Sell, EnvelopeKind::Legacy, &[Role::CuLimit, Role::CuPrice, Role::SellKeep, Role::Close, Role::Tip])
    }

    fn fallback() -> IndexMap {
        map(Template::Fallback, EnvelopeKind::Legacy, &[Role::CuLimit, Role::CuPrice, Role::PumpSell, Role::Close, Role::Tip])
    }

    fn amm_extend() -> IndexMap {
        map(
            Template::AmmSell,
            EnvelopeKind::Legacy,
            &[Role::CuLimit, Role::CuPrice, Role::ExtendAccount, Role::CreateAta, Role::SellKeepAmm, Role::CloseWsol, Role::Close, Role::Tip],
        )
    }

    fn failed(index: u8, code: u32) -> Outcome {
        Outcome::Failed { index, err: IxError::Custom(code) }
    }

    #[test]
    fn buy_rows_follow_the_index_map_not_the_code() {
        assert_eq!(classify(&buy_legacy(), &Outcome::Landed), BotAction::Opened);
        assert_eq!(classify(&buy_legacy(), &Outcome::NotIncluded(NotIncludedKind::BlockhashNotFound)), BotAction::VerdictByNonce);
        // guard at 3 (legacy) / 1 (v1): the same code at a different index is the same row
        assert_eq!(classify(&buy_legacy(), &failed(3, 211)), BotAction::IntentDead { reissue_once: false });
        assert_eq!(classify(&buy_v1(), &failed(1, 211)), BotAction::IntentDead { reissue_once: false });
        assert_eq!(classify(&buy_v1(), &failed(1, 212)), BotAction::IntentDead { reissue_once: true });
        assert_eq!(classify(&buy_legacy(), &failed(3, 215)), BotAction::StopBuyLane { alarm: 4, audit_signatures: false });
        assert_eq!(classify(&buy_legacy(), &failed(3, 216)), BotAction::StopBuyLane { alarm: 4, audit_signatures: false });
        // 211 at the BUY's index (6) is not the guard row: unexpected → alarm, not "dead"
        assert_eq!(classify(&buy_legacy(), &failed(6, 211)), BotAction::NotOpenedAlarm { why: "buy: budget / venue / list bug" });
        // create: AccountAlreadyInUse → audit
        assert_eq!(classify(&buy_legacy(), &failed(4, 0)), BotAction::StopBuyLane { alarm: 4, audit_signatures: true });
        assert_eq!(
            classify(&buy_legacy(), &Outcome::Failed { index: 5, err: IxError::NotRentExempt }),
            BotAction::NotOpenedAlarm { why: "init3: stale rent or an unfiltered mint" }
        );
        assert_eq!(classify(&buy_legacy(), &failed(6, 6042)), BotAction::NoChase);
        assert_eq!(classify(&buy_v1(), &failed(4, 6042)), BotAction::NoChase);
        assert_eq!(classify(&buy_legacy(), &failed(6, 6005)), BotAction::MarkMigratedNotOpened);
        assert_eq!(classify(&buy_legacy(), &failed(6, 6020)), BotAction::NotOpenedAlarm { why: "buy: budget / venue / list bug" });
        assert_eq!(
            classify(&buy_legacy(), &Outcome::Failed { index: 6, err: IxError::ComputationalBudgetExceeded }),
            BotAction::RaiseCuLimit
        );
        // an index the map does not name
        assert_eq!(classify(&buy_v1(), &failed(7, 211)), BotAction::Alarm { level: 4, what: "unmapped index" });
    }

    #[test]
    fn sell_rows() {
        assert_eq!(classify(&sell_keep0(), &Outcome::Landed), BotAction::SellLanded);
        assert_eq!(classify(&sell_keep0(), &Outcome::NotIncluded(NotIncludedKind::Expired)), BotAction::NextSend);
        assert_eq!(classify(&sell_keep0(), &failed(2, 6003)), BotAction::RePriceWiden);
        assert_eq!(classify(&sell_keep0(), &failed(2, 214)), BotAction::Reconcile214);
        assert_eq!(classify(&sell_keep0(), &failed(2, 223)), BotAction::Sweep223);
        assert_eq!(classify(&sell_keep0(), &failed(2, 215)), BotAction::PauseFrozen215);
        // DECISIONS 43 / SPEC §7.4: OUR codes at `sell_keep` are a template bug — paused for
        // good, never a FALLBACK (the fallback carries the same account list)
        for c in [201u32, 202, 203, 204, 213, 221, 222] {
            assert_eq!(classify(&sell_keep0(), &failed(2, c)), BotAction::PauseTemplateBug { code: c, alarm: 4 }, "code {c} at sell_keep");
        }
        assert_eq!(classify(&sell_keep0(), &failed(2, 6005)), BotAction::SwitchToAmm);
        assert_eq!(classify(&sell_keep0(), &failed(2, 6062)), BotAction::OperatorCheck { alarm: 4 });
        assert_eq!(
            classify(&sell_keep0(), &Outcome::Failed { index: 2, err: IxError::ProgramFailedToComplete }),
            BotAction::FallbackAfterPoolCheck
        );
        // close errors: the sell reverted with them
        assert_eq!(classify(&sell_keep0(), &failed(3, 11)), BotAction::DropClose);
        assert_eq!(classify(&sell_keep0(), &Outcome::Failed { index: 3, err: IxError::IncorrectProgramId }), BotAction::DropClose);
        // 214 at the close's index is not the 214 row
        assert_eq!(classify(&sell_keep0(), &failed(3, 214)), BotAction::DropClose);
    }

    #[test]
    fn fallback_rows() {
        assert_eq!(classify(&fallback(), &Outcome::Landed), BotAction::SellLanded);
        assert_eq!(classify(&fallback(), &failed(2, 6003)), BotAction::RePriceWiden);
        assert_eq!(classify(&fallback(), &failed(2, 6005)), BotAction::SwitchToAmm);
        assert_eq!(classify(&fallback(), &failed(2, 6023)), BotAction::RefreshAmount);
        assert_eq!(classify(&fallback(), &failed(2, 6062)), BotAction::OperatorCheck { alarm: 4 });
        // our codes cannot come from pump's own instruction: alarm, not a program row
        assert_eq!(classify(&fallback(), &failed(2, 214)), BotAction::Alarm { level: 4, what: "pump.sell fallback: unexpected error" });
    }

    #[test]
    fn amm_rows_including_never_resend() {
        let m = amm_extend();
        assert_eq!(m.index_of(Role::SellKeepAmm), Some(4));
        assert_eq!(classify(&m, &Outcome::Landed), BotAction::SellLanded);
        assert_eq!(classify(&m, &failed(4, 6004)), BotAction::RePriceWiden);
        assert_eq!(classify(&m, &failed(4, 225)), BotAction::PauseAmmPersistent);
        assert_eq!(classify(&m, &failed(4, 226)), BotAction::PauseAmmPersistent);
        assert_eq!(classify(&m, &failed(4, 224)), BotAction::PauseAmmPersistent);
        assert_eq!(classify(&m, &failed(4, 213)), BotAction::PauseAmmPersistent);
        assert_eq!(classify(&m, &failed(4, 215)), BotAction::PauseFrozen215);
        // 6053 is ambiguous on its own (dust, or a rotated recipient list): never a write-off here
        assert_eq!(classify(&m, &failed(4, 6053)), BotAction::AmmBuybackRejected);
        assert_eq!(classify(&m, &failed(4, 214)), BotAction::Reconcile214);
        assert_eq!(classify(&m, &failed(4, 223)), BotAction::Sweep223);
        assert_eq!(classify(&m, &Outcome::Failed { index: 4, err: IxError::ProgramFailedToComplete }), BotAction::FallbackAfterPoolCheck);
        assert_eq!(classify(&m, &failed(5, 11)), BotAction::DropClose, "the WSOL close");
        assert_eq!(classify(&m, &failed(6, 11)), BotAction::DropClose, "the seeded close");
        assert_eq!(classify(&m, &failed(2, 1)), BotAction::Alarm { level: 4, what: "amm: ata / extend failed, sell reverted" });
        // without extend the same code sits at 3; the map, not the index, names the row
        let no_extend = map(
            Template::AmmSell,
            EnvelopeKind::Legacy,
            &[Role::CuLimit, Role::CuPrice, Role::CreateAta, Role::SellKeepAmm, Role::CloseWsol, Role::Close, Role::Tip],
        );
        assert_eq!(classify(&no_extend, &failed(3, 225)), BotAction::PauseAmmPersistent);
        assert_eq!(classify(&no_extend, &failed(4, 225)), BotAction::DropClose);
        // the program-free twin's 6053 is the same ambiguous row
        let twin = map(Template::AmmSell, EnvelopeKind::Legacy, &[Role::CuLimit, Role::CuPrice, Role::CreateAta, Role::AmmSellDirect, Role::CloseWsol, Role::Tip]);
        assert_eq!(classify(&twin, &failed(3, 6053)), BotAction::AmmBuybackRejected);
    }

    #[test]
    fn amm_6053_resolves_on_the_remainder_not_the_code() {
        // ≤ 1,000 base units: dust with every recipient (cu.md:39-45) → written off
        assert_eq!(resolve_amm_buyback_rejected(0), BotAction::PauseDust6053);
        assert_eq!(resolve_amm_buyback_rejected(1), BotAction::PauseDust6053);
        assert_eq!(resolve_amm_buyback_rejected(1_000), BotAction::PauseDust6053);
        // above it the sale is real: the recipient list moved on chain → refresh, operator check, stay open
        assert_eq!(resolve_amm_buyback_rejected(1_001), BotAction::RefreshAmmConfig { alarm: 4 });
        assert_eq!(resolve_amm_buyback_rejected(1_000_000), BotAction::RefreshAmmConfig { alarm: 4 });
        // the fixture-pool position of the review (5e12 units ≈ 3.2 SOL) is never dust
        assert_eq!(resolve_amm_buyback_rejected(5_000_000_000_000), BotAction::RefreshAmmConfig { alarm: 4 });
    }

    #[test]
    fn sell_cu_exceeded_is_the_non_custom_row() {
        // templates.md:289 / SPEC_CORE.md:312: at our index → alarm + FALLBACK after the pool check;
        // at the close's index the sell reverted with it (the close row); a BUY still raises the limit
        let cu = |i: u8| Outcome::Failed { index: i, err: IxError::ComputationalBudgetExceeded };
        assert_eq!(classify(&sell_keep0(), &cu(2)), BotAction::FallbackAfterPoolCheck);
        assert_eq!(classify(&amm_extend(), &cu(4)), BotAction::FallbackAfterPoolCheck);
        assert_eq!(classify(&fallback(), &cu(2)), BotAction::Alarm { level: 4, what: "pump.sell fallback: unexpected error" });
        assert_eq!(classify(&sell_keep0(), &cu(3)), BotAction::DropClose);
        assert_eq!(classify(&sell_keep0(), &cu(9)), BotAction::Alarm { level: 4, what: "unmapped index" });
        assert_eq!(classify(&buy_legacy(), &cu(6)), BotAction::RaiseCuLimit);
    }

    /// Review D3 (2026-10-03): the live path reads `meta.err` at its (index, code) — the JSON-RPC
    /// shape and LaserStream's rendering of it are one form; a transaction-level error names no
    /// instruction; `Custom(0)` is the create's `AccountAlreadyInUse` only AT the create.
    #[test]
    fn meta_err_is_read_at_its_instruction() {
        assert_eq!(instruction_error(r#"{"InstructionError":[3,{"Custom":6003}]}"#), Some((3, IxError::Custom(6003))));
        assert_eq!(instruction_error(r#"{"InstructionError": [5, {"Custom": 0}]}"#), Some((5, IxError::Custom(0))));
        assert_eq!(instruction_error(r#"{"InstructionError":[1,"InvalidAccountData"]}"#), Some((1, IxError::InvalidAccountData)));
        assert_eq!(instruction_error(r#"{"InstructionError":[6,"ComputationalBudgetExceeded"]}"#), Some((6, IxError::ComputationalBudgetExceeded)));
        assert_eq!(instruction_error(r#"{"InstructionError":[0,{"BorshIoError":"x"}]}"#), Some((0, IxError::Other("BorshIoError".into()))));
        assert_eq!(instruction_error(r#"{"InsufficientFundsForRent":{"account_index":2}}"#), None);
        assert_eq!(instruction_error("BlockhashNotFound"), None);
        assert_eq!(instruction_error("custom program error: 0x1773"), None, "a log line is not meta.err");
        // the same code, two rows: the map names the instruction
        assert_eq!(classify_failed(&buy_legacy(), r#"{"InstructionError":[4,{"Custom":0}]}"#), BotAction::StopBuyLane { alarm: 4, audit_signatures: true });
        assert_eq!(classify_failed(&buy_legacy(), r#"{"InstructionError":[5,{"Custom":0}]}"#), BotAction::NotOpenedAlarm { why: "init3: stale rent or an unfiltered mint" });
        assert_eq!(classify_failed(&buy_v1(), r#"{"InstructionError":[1,{"Custom":213}]}"#), BotAction::StopBuyLane { alarm: 4, audit_signatures: false }, "v1: the guard at 1");
        assert_eq!(classify_failed(&buy_legacy(), r#"{"InstructionError":[1,{"Custom":213}]}"#), BotAction::Alarm { level: 4, what: "buy: system instruction failed" }, "legacy: 1 is the CU limit");
        assert_eq!(classify_failed(&buy_legacy(), r#"{"InsufficientFundsForRent":{"account_index":2}}"#), BotAction::Alarm { level: 4, what: "transaction-level error" });
    }

    /// Review D1 / D2 (2026-10-03): the rows the live verdicts act on — every program code the
    /// guard or `sell_keep` cannot return in a transaction we built is a template bug, and pump's
    /// 6004 is slippage only at the AMM.
    #[test]
    fn our_codes_and_pump_6004_are_template_bugs_at_sell_keep() {
        for c in [224u32, 225, 226, 6004] {
            assert_eq!(classify(&sell_keep0(), &failed(2, c)), BotAction::PauseTemplateBug { code: c, alarm: 4 }, "code {c} at sell_keep");
        }
        assert_eq!(classify(&amm_extend(), &failed(4, 6004)), BotAction::RePriceWiden, "the AMM's 6004 is its slippage");
        for c in [201u32, 202, 203, 204, 213, 215, 216] {
            assert_eq!(classify(&buy_legacy(), &failed(3, c)), BotAction::StopBuyLane { alarm: 4, audit_signatures: false }, "code {c} at the guard");
        }
    }

    #[test]
    fn reclaim_and_sweep_rows() {
        let r = map(Template::Reclaim, EnvelopeKind::Legacy, &[Role::AdvanceNonce]);
        assert_eq!(classify(&r, &Outcome::Landed), BotAction::Reclaimed);
        assert_eq!(classify(&r, &Outcome::NotIncluded(NotIncludedKind::BlockhashNotFound)), BotAction::NonceMovedByCopy);
        assert_eq!(classify(&r, &Outcome::NotIncluded(NotIncludedKind::Other)), BotAction::NextSend);
        let s = map(Template::Sweep, EnvelopeKind::Legacy, &[Role::CuLimit, Role::Close, Role::Tip]);
        assert_eq!(classify(&s, &Outcome::Landed), BotAction::Swept);
        assert_eq!(classify(&s, &failed(1, 11)), BotAction::SweepNotEmpty);
        assert_eq!(classify(&s, &failed(9, 11)), BotAction::Alarm { level: 4, what: "unmapped index" });
    }
}
