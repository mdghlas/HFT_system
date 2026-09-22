//! Mollusk environments built from the mainnet fixtures — SPEC_CORE.md §9.
//!
//! Everything a `sell_keep` / `sell_keep_amm` / `guard` case needs: the real pump,
//! PumpSwap, fee-program and token-program ELFs, the real dumped accounts at their
//! snapshot slot, and one synthetic token account of ours whose balance the test chooses.

use std::{cell::RefCell, rc::Rc};

use mollusk_svm::{
    program::{create_program_account_loader_v2, create_program_account_loader_v3,
              keyed_account_for_system_program, loader_keys},
    result::{InstructionResult, ProgramResult},
    Mollusk,
};
use solana_account::Account;
use solana_instruction::{AccountMeta, Instruction};
use solana_program_error::ProgramError;
use solana_pubkey::Pubkey;
use solana_svm_log_collector::LogCollector;

use crate::*;

/// Our hot key — the fee payer / signer / owner of every token account we create.
pub const HOT: Pubkey = Pubkey::new_from_array([0xA0; 32]);
/// The per-intent `CreateAccountWithSeed` token account.
pub const SEEDED: Pubkey = Pubkey::new_from_array([0xB0; 32]);
/// `hot`'s WSOL ATA — `user_quote_token_account` on a migrated sell (§7.3 ix3 creates it,
/// ix5 closes it).  The AMM IDL puts no PDA constraint on index 6, so the tests may use a
/// plain address of their own.
pub const WSOL_ATA: Pubkey = Pubkey::new_from_array([0xC0; 32]);

/// Starting lamports of `hot`, so a test can measure what a sell paid it.
pub const HOT_START_LAMPORTS: u64 = 50_000_000_000;

pub fn hot_account() -> Account {
    Account {
        lamports: HOT_START_LAMPORTS,
        data: Vec::new(),
        owner: SYSTEM,
        executable: false,
        rent_epoch: 0,
    }
}

/// A Mollusk with our ELF and every mainnet binary a sell can reach, warped to `slot`.
pub fn mollusk(slot: u64) -> Mollusk {
    let mut m = Mollusk::default();
    m.add_program_with_loader_and_elf(&EXECUTOR, &loader_keys::LOADER_V3, executor_elf());
    m.add_program_with_loader_and_elf(&PUMP, &loader_keys::LOADER_V3, elf_cached("pump.so"));
    m.add_program_with_loader_and_elf(&PAMM, &loader_keys::LOADER_V3, elf_cached("pamm.so"));
    m.add_program_with_loader_and_elf(&PFEE, &loader_keys::LOADER_V3, elf_cached("pfee.so"));
    m.add_program_with_loader_and_elf(&TOKEN, &loader_keys::LOADER_V3, elf_cached("token.so"));
    m.add_program_with_loader_and_elf(
        &TOKEN22,
        &loader_keys::LOADER_V3,
        elf_cached("token2022.so"),
    );
    m.add_program_with_loader_and_elf(&ATA_PROGRAM, &loader_keys::LOADER_V2, elf_cached("ata.so"));
    m.warp_to_slot(slot);
    set_live_rent(&mut m);
    m.logger = Some(Rc::new(RefCell::new(LogCollector::default())));
    m
}

/// Mollusk ships the PROTOCOL DEFAULT rent (3,480 lamports per byte-year at an exemption
/// threshold of 2.0 = 6,960 per byte); live mainnet on 2026-09-17 charges **5,080 per
/// byte-year at threshold 1.0** (SPEC_CORE §10, and the dumped bonding curves prove it:
/// `DVL2mEFg…`'s curve holds its reserves plus exactly (128+151)·5,080 = 1,417,320).
///
/// This is not cosmetic.  pump's `sell` tops the bonding curve back up to
/// `Rent::minimum_balance(151)` **out of the seller's lamports**, so with Mollusk's
/// default rate every sale of a curve funded at today's rate charges `hot` a phantom
/// 1,941,840 − 1,417,320 = 524,520 lamports that mainnet would never charge.  Measured
/// here, constant across sale sizes, and zero once the live rate is set.
fn set_live_rent(m: &mut Mollusk) {
    // `solana-rent` 4.3 carries the flat post-threshold field; 5,080 per byte is the live
    // mainnet rate, so `minimum_balance(151) = (128 + 151) · 5,080 = 1,417,320`.
    m.sysvars.rent.lamports_per_byte = 5_080;
}

/// `guard` issues no CPI, so its cases need nothing loaded but our own ELF.
pub fn mollusk_guard(slot: u64) -> Mollusk {
    let mut m = Mollusk::default();
    m.add_program_with_loader_and_elf(&EXECUTOR, &loader_keys::LOADER_V3, executor_elf());
    m.warp_to_slot(slot);
    set_live_rent(&mut m);
    m.logger = Some(Rc::new(RefCell::new(LogCollector::default())));
    m
}

pub fn program_accounts(token_programs: &[Pubkey]) -> Vec<(Pubkey, Account)> {
    let mut v = vec![
        keyed_account_for_system_program(),
        (PUMP, create_program_account_loader_v3(&PUMP)),
        (PAMM, create_program_account_loader_v3(&PAMM)),
        (PFEE, create_program_account_loader_v3(&PFEE)),
        (
            ATA_PROGRAM,
            create_program_account_loader_v2(elf_cached("ata.so")),
        ),
    ];
    for tp in token_programs {
        v.push((*tp, create_program_account_loader_v3(tp)));
    }
    v
}

pub fn logs(m: &Mollusk) -> Vec<String> {
    m.logger
        .as_ref()
        .map(|l| l.borrow().get_recorded_content().to_vec())
        .unwrap_or_default()
}

/// The `Custom(n)` code at our instruction, if the program failed with one.
pub fn custom(r: &InstructionResult) -> Option<u32> {
    match &r.program_result {
        ProgramResult::Failure(ProgramError::Custom(c)) => Some(*c),
        _ => None,
    }
}

#[track_caller]
pub fn assert_code(r: &InstructionResult, want: u32, case: &str) {
    match custom(r) {
        Some(got) if got == want => {}
        other => panic!(
            "{case}: expected Custom({want}), got {:?} (program_result {:?}, raw {:?})",
            other, r.program_result, r.raw_result
        ),
    }
    // SPEC_CORE §9: every failing case also asserts the program did not panic.
    assert!(
        !matches!(
            r.raw_result,
            Err(solana_instruction_error::InstructionError::ProgramFailedToComplete)
        ),
        "{case}: ProgramFailedToComplete — the program panicked or overran its stack"
    );
}

#[track_caller]
pub fn assert_success(r: &InstructionResult, case: &str) {
    assert!(
        matches!(r.program_result, ProgramResult::Success),
        "{case}: expected success, got {:?} / raw {:?}",
        r.program_result,
        r.raw_result
    );
}

/// One line naming what an instruction did, for the cases whose outcome the spec asks the
/// tests to RECORD rather than assert.
pub fn describe(r: &InstructionResult) -> String {
    match &r.program_result {
        ProgramResult::Success => format!("Success(cu={})", r.compute_units_consumed),
        ProgramResult::Failure(ProgramError::Custom(c)) => {
            format!("Custom({c}) cu={}", r.compute_units_consumed)
        }
        other => format!("{other:?} raw={:?} cu={}", r.raw_result, r.compute_units_consumed),
    }
}

/// SPEC_CORE §9: "every failing case also asserts no `ProgramFailedToComplete`" — a panic,
/// a stack overflow or an unhandled syscall error.  Asserted on EVERY case, not only the
/// ones with an expected code.
#[track_caller]
pub fn assert_no_panic(r: &InstructionResult, case: &str) {
    assert!(
        !matches!(
            r.raw_result,
            Err(solana_instruction_error::InstructionError::ProgramFailedToComplete)
        ),
        "{case}: ProgramFailedToComplete — the program panicked or overran its stack"
    );
    assert!(
        !matches!(
            r.raw_result,
            Err(solana_instruction_error::InstructionError::ComputationalBudgetExceeded)
        ),
        "{case}: ComputationalBudgetExceeded"
    );
}

/// Records a compute-unit measurement and, once the constant is filled in from that
/// record, pins it: a later change that moves the hot path by one CU fails here.
#[track_caller]
pub fn pin_cu(r: &InstructionResult, expected: u64, case: &str) {
    record("cu", &format!("{case} cu={}", r.compute_units_consumed));
    if expected != 0 {
        assert_eq!(
            r.compute_units_consumed, expected,
            "{case}: compute units moved"
        );
    }
}

/// A token account exactly as `token_account` builds it, then one byte patched — the
/// classifier's state / account-type cases.
pub fn with_byte(mut a: Account, offset: usize, value: u8) -> Account {
    a.data[offset] = value;
    a
}

/// Token-shaped bytes under a NON-token owner: the "system account that looks like a token
/// account" case (a bot-side index bug, never a race).
pub fn lookalike(mint: &Pubkey, owner: &Pubkey, amount: u64, len: usize, owner_program: Pubkey) -> Account {
    Account {
        lamports: rent_exempt(len),
        data: token_account_data(mint, owner, amount, len),
        owner: owner_program,
        executable: false,
        rent_epoch: 0,
    }
}

/// A token account of `len` bytes owned by `token_program`, whatever `len` is — the
/// classifier's length cases (164 / 166 / 182 / 355, legacy at 182, …).
pub fn sized_token_account(
    mint: &Pubkey,
    owner: &Pubkey,
    amount: u64,
    len: usize,
    token_program: Pubkey,
) -> Account {
    Account {
        lamports: rent_exempt(len.max(1)),
        data: token_account_data(mint, owner, amount, len),
        owner: token_program,
        executable: false,
        rent_epoch: 0,
    }
}

/// Appends read-only duplicates of the system program until the list is `n` long — the
/// `MAX_FWD` boundary cases (28 forwards, 29 is 204).  A duplicate account key is legal in
/// an instruction and adds no new account to seed.
pub fn pad_to(mut metas: Vec<AccountMeta>, n: usize) -> Vec<AccountMeta> {
    while metas.len() < n {
        metas.push(AccountMeta::new_readonly(SYSTEM, false));
    }
    metas
}

/// The raw data of every inner instruction, in order.
pub fn inner_datas(r: &InstructionResult) -> Vec<Vec<u8>> {
    r.inner_instructions
        .iter()
        .map(|ii| ii.instruction.data.clone())
        .collect()
}

/// Every inner instruction with its stack height, its program and the accounts it names —
/// what a lamport flow has to be explained against.
pub fn inner_detail(r: &InstructionResult) -> Vec<String> {
    let message = r.message.as_ref();
    let keys = message.map(|m| m.account_keys());
    let name = |i: usize| -> String {
        keys.as_ref()
            .and_then(|k| k.get(i))
            .map(|p| p.to_string())
            .unwrap_or_else(|| format!("#{i}"))
    };
    r.inner_instructions
        .iter()
        .map(|ii| {
            let d = &ii.instruction.data;
            let n = d.len().min(8);
            let accounts: Vec<String> = ii
                .instruction
                .accounts
                .iter()
                .map(|i| name(*i as usize))
                .collect();
            format!(
                "h{:?} {} {}({}) {:?}",
                ii.stack_height,
                name(ii.instruction.program_id_index as usize),
                hex(&d[..n]),
                d.len(),
                accounts
            )
        })
        .collect()
}

pub fn has_inner_prefix(r: &InstructionResult, prefix: &[u8]) -> bool {
    inner_datas(r).iter().any(|d| d.starts_with(prefix))
}

/// Every pump `sell` inner instruction's TradeEvent, if one was emitted.
pub fn trade_event(r: &InstructionResult) -> Option<TradeEvent> {
    r.inner_instructions
        .iter()
        .find_map(|ii| TradeEvent::decode(&ii.instruction.data))
}

/// The discriminator prefixes of the inner instructions, in order — used to prove the
/// fee CPI, the token transfer and the event self-CPI all ran (svm_harness.md §6).
pub fn inner_prefixes(r: &InstructionResult) -> Vec<String> {
    r.inner_instructions
        .iter()
        .map(|ii| {
            let d = &ii.instruction.data;
            let n = d.len().min(8);
            format!("{}({})", hex(&d[..n]), d.len())
        })
        .collect()
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn account_of(r: &InstructionResult, key: &Pubkey) -> Option<Account> {
    r.resulting_accounts
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, a)| a.clone())
}

pub fn token_balance(a: &Account) -> u64 {
    if a.data.len() < 72 {
        return 0;
    }
    u64::from_le_bytes(a.data[64..72].try_into().unwrap())
}

// ---------------------------------------------------------------- the curve env

/// One open bonding-curve coin, ready for `sell_keep` (SPEC_CORE §4).
pub struct CurveEnv {
    pub fixture: Fixture,
    pub token_program: Pubkey,
    pub mint: Pubkey,
    pub fee_recipient_index: usize,
    pub buyback_index: usize,
}

impl CurveEnv {
    pub fn load(file: &str) -> Self {
        let fixture = Fixture::load(file);
        let token_program = parse_pubkey(&fixture.str_field("token_program"));
        let mint = parse_pubkey(&fixture.str_field("mint"));
        Self {
            fixture,
            token_program,
            mint,
            fee_recipient_index: 7, // G5UZAV… — the one on his landed sell
            buyback_index: 4,       // 5cjcW9w… — likewise
        }
    }

    pub fn slot(&self) -> u64 {
        self.fixture.slot
    }

    pub fn virtual_reserves(&self) -> (u128, u128) {
        (
            self.fixture.u64_at(&["curve_state", "virtual_sol_reserves"]) as u128,
            self.fixture.u64_at(&["curve_state", "virtual_token_reserves"]) as u128,
        )
    }

    /// The 16-account list, with our seeded account at 5 and `hot` at 6.
    pub fn metas(&self) -> Vec<AccountMeta> {
        let f = &self.fixture;
        sell_keep_metas(
            f.key("global"),
            f.key(&format!("fee_recipient_{}", self.fee_recipient_index)),
            f.key("mint"),
            f.key("bonding_curve"),
            f.key("associated_bonding_curve"),
            SEEDED,
            HOT,
            f.key("creator_vault"),
            self.token_program,
            f.key("event_authority"),
            f.key("fee_config"),
            f.key("bonding_curve_v2"),
            f.key(&format!("buyback_fee_recipient_{}", self.buyback_index)),
        )
    }

    /// Every account the 16-account list names, plus the CPI programs.  `seeded` is
    /// supplied by the caller so a case can make it absent, frozen, wrong-mint, …
    pub fn accounts(&self, seeded: Account) -> Vec<(Pubkey, Account)> {
        let f = &self.fixture;
        let mut v: Vec<(Pubkey, Account)> = vec![
            f.keyed("global"),
            f.keyed(&format!("fee_recipient_{}", self.fee_recipient_index)),
            f.keyed("mint"),
            f.keyed("bonding_curve"),
            f.keyed("associated_bonding_curve"),
            (SEEDED, seeded),
            (HOT, hot_account()),
            f.keyed("creator_vault"),
            f.keyed("event_authority"),
            f.keyed("fee_config"),
            f.keyed("bonding_curve_v2"),
            f.keyed(&format!("buyback_fee_recipient_{}", self.buyback_index)),
        ];
        // BOTH token programs: a case that puts the wrong one at index 9 needs it seeded.
        v.extend(program_accounts(&[TOKEN, TOKEN22]));
        v
    }

    pub fn our_token_account(&self, amount: u64) -> Account {
        token_account(&self.mint, &HOT, amount, &self.token_program)
    }

    pub fn ix(&self, keep: u64, min_sol_out: u64) -> Instruction {
        instruction(ix_data(OP_SELL_KEEP, keep, min_sol_out), self.metas())
    }
}

// ---------------------------------------------------------------- the completed curve

/// `curve_completed.json` — a real bonding curve whose `complete` flag is set.  Only the
/// mint, the curve and its token account were dumped, so the coin-independent accounts
/// (global, fee config, fee recipients, event authority) are borrowed from an open-curve
/// fixture, and the two per-coin PDAs are derived.
pub struct CompletedCurve {
    pub completed: Fixture,
    pub shared: Fixture,
    pub token_program: Pubkey,
}

impl CompletedCurve {
    /// `PDA(PUMP, ["creator-vault", J3WaY5yc…])`, bump 254 — derived from the fixture's
    /// `curve_state.creator` while writing this file and re-checked against the open
    /// fixture's own dumped `creator_vault` with the same derivation.
    pub const CREATOR_VAULT: Pubkey = crate::pk("G76wkDSjgGeuLva1KcMaA94tQBD53VceyN8N2d4ksKZa");
    /// `PDA(PUMP, ["bonding-curve-v2", ExY678iD…])` — absent on chain, passed anyway.
    pub const BONDING_CURVE_V2: Pubkey = crate::pk("Cm6ayB8VRpK9YBQsjJsRtohhhE8vNsp9CyCR9oHT2qEe");

    pub fn load(shared: &str) -> Self {
        let completed = Fixture::load("curve_completed.json");
        let shared = Fixture::load(shared);
        let token_program = parse_pubkey(&completed.str_field("token_program"));
        Self {
            completed,
            shared,
            token_program,
        }
    }

    pub fn slot(&self) -> u64 {
        self.completed.slot
    }

    pub fn mint(&self) -> Pubkey {
        self.completed.key("mint")
    }

    pub fn metas(&self) -> Vec<AccountMeta> {
        sell_keep_metas(
            self.shared.key("global"),
            self.shared.key("fee_recipient_7"),
            self.completed.key("mint"),
            self.completed.key("bonding_curve"),
            self.completed.key("associated_bonding_curve"),
            SEEDED,
            HOT,
            Self::CREATOR_VAULT,
            self.token_program,
            self.shared.key("event_authority"),
            self.shared.key("fee_config"),
            Self::BONDING_CURVE_V2,
            self.shared.key("buyback_fee_recipient_4"),
        )
    }

    pub fn accounts(&self, seeded: Account) -> Vec<(Pubkey, Account)> {
        let mut v: Vec<(Pubkey, Account)> = vec![
            self.shared.keyed("global"),
            self.shared.keyed("fee_recipient_7"),
            self.completed.keyed("mint"),
            self.completed.keyed("bonding_curve"),
            self.completed.keyed("associated_bonding_curve"),
            (SEEDED, seeded),
            (HOT, hot_account()),
            (Self::CREATOR_VAULT, Account::default()),
            self.shared.keyed("event_authority"),
            self.shared.keyed("fee_config"),
            (Self::BONDING_CURVE_V2, Account::default()),
            self.shared.keyed("buyback_fee_recipient_4"),
        ];
        v.extend(program_accounts(&[TOKEN, TOKEN22]));
        v
    }

    pub fn our_token_account(&self, amount: u64) -> Account {
        token_account(&self.mint(), &HOT, amount, &self.token_program)
    }

    pub fn ix(&self, keep: u64, min_sol_out: u64) -> Instruction {
        instruction(ix_data(OP_SELL_KEEP, keep, min_sol_out), self.metas())
    }
}

// ---------------------------------------------------------------- the AMM env

/// One real migrated PumpSwap pool, ready for `sell_keep_amm` (SPEC_CORE §5).
pub struct AmmEnv {
    pub fixture: Fixture,
    pub base_token_program: Pubkey,
    pub quote_token_program: Pubkey,
    pub mint: Pubkey,
    pub fee_index: usize,
    pub buyback_index: usize,
}

impl AmmEnv {
    pub fn load() -> Self {
        let fixture = Fixture::load_by_prefix("amm_");
        let base_token_program = parse_pubkey(&fixture.str_field("base_token_program"));
        let quote_token_program = parse_pubkey(&fixture.str_field("quote_token_program"));
        let mint = parse_pubkey(&fixture.str_field("mint"));
        Self {
            fixture,
            base_token_program,
            quote_token_program,
            mint,
            fee_index: 0,
            buyback_index: 3,
        }
    }

    pub fn slot(&self) -> u64 {
        self.fixture.slot
    }

    pub fn reserves(&self) -> (u128, u128) {
        (
            self.fixture.u64_at(&["pool_base_reserve", "amount"]) as u128,
            self.fixture.u64_at(&["pool_quote_reserve", "amount"]) as u128,
        )
    }

    pub fn keys(&self) -> AmmAccounts {
        let f = &self.fixture;
        AmmAccounts {
            pool: f.key("pool"),
            hot: HOT,
            global_config: f.key("global_config"),
            base_mint: f.key("base_mint"),
            quote_mint: f.key("quote_mint"),
            user_base: SEEDED,
            user_quote: WSOL_ATA,
            pool_base: f.key("pool_base_token_account"),
            pool_quote: f.key("pool_quote_token_account"),
            protocol_fee_recipient: f.key(&format!("protocol_fee_recipient_{}", self.fee_index)),
            protocol_fee_recipient_ta: f.key(&format!(
                "protocol_fee_recipient_token_account_{}",
                self.fee_index
            )),
            base_token_program: self.base_token_program,
            quote_token_program: self.quote_token_program,
            event_authority: f.key("amm_event_authority"),
            coin_creator_vault_ata: f.key("coin_creator_vault_ata"),
            coin_creator_vault_authority: f.key("coin_creator_vault_authority"),
            fee_config: f.key("amm_fee_config"),
            pool_v2: f.key("pool_v2"),
            buyback_fee_recipient: f.key(&format!("buyback_fee_recipient_{}", self.buyback_index)),
            buyback_fee_recipient_ta: f.key(&format!(
                "buyback_fee_recipient_token_account_{}",
                self.buyback_index
            )),
        }
    }

    pub fn metas(&self) -> Vec<AccountMeta> {
        self.keys().metas()
    }

    /// Every account the 24-account list names, plus the CPI programs.  `user_base` and
    /// `user_quote` are supplied by the caller so a case can make either absent, frozen,
    /// wrong-mint, …
    pub fn accounts(&self, user_base: Account, user_quote: Account) -> Vec<(Pubkey, Account)> {
        let f = &self.fixture;
        let mut v: Vec<(Pubkey, Account)> = vec![
            f.keyed("pool"),
            (HOT, hot_account()),
            f.keyed("global_config"),
            f.keyed("base_mint"),
            f.keyed("quote_mint"),
            (SEEDED, user_base),
            (WSOL_ATA, user_quote),
            f.keyed("pool_base_token_account"),
            f.keyed("pool_quote_token_account"),
            f.keyed(&format!("protocol_fee_recipient_{}", self.fee_index)),
            f.keyed(&format!(
                "protocol_fee_recipient_token_account_{}",
                self.fee_index
            )),
            f.keyed("amm_event_authority"),
            f.keyed("coin_creator_vault_ata"),
            f.keyed("coin_creator_vault_authority"),
            f.keyed("amm_fee_config"),
            f.keyed("pool_v2"),
            f.keyed(&format!("buyback_fee_recipient_{}", self.buyback_index)),
            f.keyed(&format!(
                "buyback_fee_recipient_token_account_{}",
                self.buyback_index
            )),
        ];
        v.extend(program_accounts(&[TOKEN, TOKEN22]));
        v
    }

    /// Our seeded base-token account — the coin, owned by `hot`.
    pub fn our_token_account(&self, amount: u64) -> Account {
        token_account(&self.mint, &HOT, amount, &self.base_token_program)
    }

    /// `hot`'s WSOL account: a legacy 165-byte token account of the native mint, in its
    /// NATIVE form — `is_native = Some(rent_exempt(165))` at `data[109..121]`, lamports =
    /// that reserve plus the balance, exactly as `ATA.CreateIdempotent` leaves it
    /// (`token_layout.md` §6).  The AMM pays the quote out into it and §7.3's ix5 closes
    /// it, which is what turns the payout into lamports on `hot`.
    pub fn wsol_account(&self) -> Account {
        let reserve = rent_exempt(165);
        let mut data = token_account_data(&WSOL, &HOT, 0, 165);
        data[109..113].copy_from_slice(&1u32.to_le_bytes()); // COption::Some
        data[113..121].copy_from_slice(&reserve.to_le_bytes());
        Account {
            lamports: reserve,
            data,
            owner: TOKEN,
            executable: false,
            rent_epoch: 0,
        }
    }

    pub fn ix(&self, keep: u64, min_quote_out: u64) -> Instruction {
        instruction(ix_data(OP_SELL_KEEP_AMM, keep, min_quote_out), self.metas())
    }
}
