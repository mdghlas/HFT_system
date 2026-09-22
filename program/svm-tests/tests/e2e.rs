//! LiteSVM end-to-end transaction tests — SPEC_CORE.md §9, the "LiteSVM end-to-end"
//! block, against the §7 transaction contracts.
//!
//! Everything here is a WHOLE transaction: real signatures, the durable-nonce lane, the
//! compute-budget instructions and the fee they imply, the top-level `CreateAccountWithSeed`
//! / `InitializeAccount3` / `CloseAccount` / `ATA.CreateIdempotent` / tip transfer that the
//! program deliberately does not do, and the v1 envelope.  The binaries are the real
//! mainnet ELFs in `fixtures/elf/` and the accounts are the real dumps in `fixtures/`.
//!
//! Nothing here moves real SOL; no key, no deploy, no network call.
//!
//!   cd program/svm-tests && CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 \
//!     nice -n 10 cargo test --jobs 1 --features e2e -- --test-threads=1
#![cfg(feature = "e2e")]

use litesvm::{types::TransactionMetadata, LiteSVM};
use solana_account::{Account, AccountSharedData, ReadableAccount};
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_message::{legacy::Message as LegacyMessage, v1, VersionedMessage};
use solana_pubkey::Pubkey;
use solana_rent::Rent;
use solana_sdk_ids::{bpf_loader, bpf_loader_upgradeable};
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;
use solana_transaction_error::TransactionError;

use svm_tests::*;

// ---------------------------------------------------------------- constants of the run

/// The Token-2022 open-curve coin every BUY/SELL case runs on.
const T22_FIXTURE: &str = "curve_DVL2mEFgtnyFL6m2HG2RCiRCaxazKkQ7kuTiCt4rpump.json";

/// The fee recipient / buyback recipient pair that appears on his landed transactions, and
/// that the Mollusk suite proved pump accepts.
const FEE_RECIPIENT_INDEX: usize = 7;
const BUYBACK_INDEX: usize = 4;

/// §7.1: the per-intent seed.  12 characters, exactly the length the spec's 104-byte
/// `CreateAccountWithSeed` payload assumes.
const SEED: &str = "i0000000002a";

/// Relay tips — his own constants (§4): 1,100,000 on a buy, 1,000,000 on a sell.
const TIP_BUY: u64 = 1_100_000;
const TIP_SELL: u64 = 1_000_000;

/// §6's starting limits.
const CU_LIMIT_BUY: u32 = 100_000;
const CU_LIMIT_SELL: u32 = 100_000;
const CU_LIMIT_AMM_SELL: u32 = 150_000;
/// Chosen so `ceil(price · limit / 1e6)` is NOT an exact division — it pins the rounding in
/// the fee identity `5,000 × signers + ceil(cu_price × cu_limit / 1e6)`.
const CU_PRICE: u64 = 33_333;

/// The buy size: 0.5 SOL against 53.5 SOL of real reserves on the fixture.
const SOL_IN: u64 = 500_000_000;

/// Our balance in the migrated pool's base token: 5 × 10^12 of 170 × 10^12.
const B: u64 = 5_000_000_000_000;

/// Anchor `sell` on both venues, and pump's `buy_exact_sol_in`.
const SELL_DISC: [u8; 8] = [0x33, 0xe6, 0x85, 0xa4, 0x01, 0x7f, 0x83, 0xad];
const BUY_EXACT_SOL_IN_DISC: [u8; 8] = [0x38, 0xfc, 0x74, 0x08, 0x9e, 0xdf, 0xcd, 0x5f];
/// PumpSwap `extend_account` = `sha256("global:extend_account")[..8]` (SPEC_CORE §7 byte
/// layouts; AMM IDL discriminator `[234,102,194,203,150,72,62,229]`).
const EXTEND_ACCOUNT_DISC: [u8; 8] = [0xea, 0x66, 0xc2, 0xcb, 0x96, 0x48, 0x3e, 0xe5];

/// Solana's wire limit for one transaction (§7).
const MTU: usize = 1_232;

/// pump's `TooLittleTokensReceived` — "someone filled ahead of the projected position".
const PUMP_TOO_LITTLE_TOKENS: u32 = 6042;
/// pump's `BuyZeroAmount` — what a `min_tokens_out` of 0 returns (found by this suite).
const PUMP_BUY_ZERO_AMOUNT: u32 = 6020;

// ---------------------------------------------------------------- the environment

/// `LiteSVM::new()` minus `with_default_programs()`: we load the REAL mainnet token / ATA
/// binaries from `fixtures/elf/`, not LiteSVM's bundled ones, so what runs is what mainnet
/// runs.  `enable_tx_v1` is activated at its real mainnet slot so the v1 envelope is judged
/// by the same gate the validator applies.
fn svm_at(slot: u64) -> LiteSVM {
    let mut fs = LiteSVM::mainnet_feature_set();
    fs.activate(&agave_feature_set::enable_tx_v1::id(), 447_054_464);
    // Read before the set is moved: `LiteSVM::get_feature_set` is behind an internal
    // cargo feature, and the rent sysvar's representation depends on this one gate.
    let simd0194 = fs.is_active(&agave_feature_set::deprecate_rent_exemption_threshold::id());

    let mut svm = LiteSVM::default()
        .with_feature_set(fs)
        .with_builtins()
        .with_lamports(1_000_000 * solana_native_token::LAMPORTS_PER_SOL)
        .with_sysvars()
        .with_feature_accounts()
        .with_sigverify(true)
        .with_blockhash_check(true)
        .with_log_bytes_limit(None);

    let up = bpf_loader_upgradeable::id();
    svm.add_program_with_loader(EXECUTOR, executor_elf(), up).unwrap();
    svm.add_program_with_loader(PUMP, elf_cached("pump.so"), up).unwrap();
    svm.add_program_with_loader(PAMM, elf_cached("pamm.so"), up).unwrap();
    svm.add_program_with_loader(PFEE, elf_cached("pfee.so"), up).unwrap();
    svm.add_program_with_loader(TOKEN, elf_cached("token.so"), up).unwrap();
    svm.add_program_with_loader(TOKEN22, elf_cached("token2022.so"), up).unwrap();
    svm.add_program_with_loader(ATA_PROGRAM, elf_cached("ata.so"), bpf_loader::id())
        .unwrap();

    svm.warp_to_slot(slot);
    set_live_rent(&mut svm, simd0194);
    svm
}

/// The LIVE RENT fix, the LiteSVM twin of `mollusk_env::set_live_rent`.
///
/// Mainnet on 2026-09-17 charges **5,080 lamports per byte** (SIMD-0194: threshold 1.0);
/// both harnesses ship 6,960.  pump's `sell` tops the bonding curve back up to
/// `Rent::minimum_balance(151)` **out of the seller's lamports**, so at the shipped rate
/// every sale of a curve funded at today's rate charges `hot` a phantom 524,520 lamports.
/// LiteSVM's feature snapshot may still carry the pre-SIMD-0194 representation (threshold
/// 2.0, half the per-byte rate); both forms are set to the same `minimum_balance`, which is
/// the only thing anything observes.
fn set_live_rent(svm: &mut LiteSVM, simd0194: bool) {
    #[allow(deprecated)]
    let rent = if simd0194 {
        Rent {
            lamports_per_byte: 5_080,
            exemption_threshold: 1.0f64.to_le_bytes(),
            burn_percent: 50,
        }
    } else {
        Rent {
            lamports_per_byte: 2_540,
            exemption_threshold: 2.0f64.to_le_bytes(),
            burn_percent: 50,
        }
    };
    assert_eq!(rent.minimum_balance(165), rent_exempt(165), "live rent for 165");
    assert_eq!(rent.minimum_balance(182), rent_exempt(182), "live rent for 182");
    assert_eq!(rent.minimum_balance(0), rent_exempt(0), "live rent for 0");
    svm.set_sysvar(&rent);
}

/// Every account a fixture dumped, seeded verbatim.  An account the dump marked absent
/// carries nothing and is simply not written (LiteSVM deletes a zero-lamport account).
fn seed_fixture(svm: &mut LiteSVM, f: &Fixture) {
    for (key, account) in &f.accounts {
        if account.lamports == 0 && account.data.is_empty() {
            continue;
        }
        svm.set_account(*key, account.clone()).unwrap();
    }
}

// ---------------------------------------------------------------- small helpers

/// A DETERMINISTIC throw-away hot key.  Not a secret and never used anywhere else: it is
/// fixed only so that every derived address (`CreateAccountWithSeed`, the
/// `user_volume_accumulator` PDA, the WSOL ATA and its bump) — and therefore every compute
/// number this file records — is reproducible run to run.  With `Keypair::new()` the ATA
/// program's bump search alone moved the migrated sell by ~1,500 CU between runs.
fn hot_keypair() -> Keypair {
    Keypair::new_from_array([0xA0; 32])
}

/// Likewise for the per-intent nonce accounts: a counter, not randomness.
fn nonce_keypair() -> Keypair {
    use std::sync::atomic::{AtomicU8, Ordering};
    static N: AtomicU8 = AtomicU8::new(0);
    let mut seed = [0x4E; 32];
    seed[0] = N.fetch_add(1, Ordering::SeqCst);
    Keypair::new_from_array(seed)
}

fn token_balance_of(svm: &LiteSVM, key: &Pubkey) -> u64 {
    svm.get_account(key)
        .filter(|a| a.data.len() >= 72)
        .map(|a| u64::from_le_bytes(a.data[64..72].try_into().unwrap()))
        .unwrap_or(0)
}

/// A simulation reports post-accounts instead of committing them.
fn sim_token_balance(post: &[(Pubkey, AccountSharedData)], key: &Pubkey) -> u64 {
    post.iter()
        .find(|(k, _)| k == key)
        .map(|(_, a)| {
            let d = a.data();
            if d.len() >= 72 {
                u64::from_le_bytes(d[64..72].try_into().unwrap())
            } else {
                0
            }
        })
        .unwrap_or(0)
}

/// An account is "gone" when LiteSVM has no record of it or it holds nothing at all.
fn is_closed(svm: &LiteSVM, key: &Pubkey) -> bool {
    match svm.get_account(key) {
        None => true,
        Some(a) => a.lamports == 0 && a.data.is_empty(),
    }
}

fn balance(svm: &LiteSVM, key: &Pubkey) -> u64 {
    svm.get_account(key).map(|a| a.lamports).unwrap_or(0)
}

/// The exact wire size of a signed transaction: `short_vec<Signature>` ‖ message.
fn tx_bytes(tx: &VersionedTransaction) -> usize {
    let n = tx.signatures.len();
    let prefix = if n < 0x80 { 1 } else { 2 };
    prefix + 64 * n + tx.message.serialize().len()
}

/// `5,000 × signers + ceil(cu_price × cu_limit / 1e6)` — the identity that holds on
/// 11,277 of 11,277 of the target's landed transactions (E §E1).
fn expected_fee(signers: u64, cu_price: u64, cu_limit: u32) -> u64 {
    5_000 * signers + (cu_price * cu_limit as u64).div_ceil(1_000_000)
}

fn legacy_tx(
    ixs: &[Instruction],
    payer: &Keypair,
    blockhash: solana_hash::Hash,
) -> VersionedTransaction {
    let msg = LegacyMessage::new_with_blockhash(ixs, Some(&payer.pubkey()), &blockhash);
    VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[payer]).unwrap()
}

fn v1_tx(
    ixs: &[Instruction],
    payer: &Keypair,
    blockhash: solana_hash::Hash,
    config: v1::TransactionConfig,
) -> VersionedTransaction {
    let msg = v1::Message::try_compile_with_config(&payer.pubkey(), ixs, blockhash, config)
        .expect("v1 compile");
    VersionedTransaction::try_new(VersionedMessage::V1(msg), &[payer]).unwrap()
}

/// The `(instruction index, Custom code)` a failed transaction reports.
fn custom_at(err: &TransactionError) -> Option<(u8, u32)> {
    match err {
        TransactionError::InstructionError(i, e) => match e {
            solana_instruction_error::InstructionError::Custom(c) => Some((*i, *c)),
            _ => None,
        },
        _ => None,
    }
}

#[track_caller]
fn assert_custom(err: &TransactionError, index: u8, code: u32, case: &str) {
    assert_eq!(
        custom_at(err),
        Some((index, code)),
        "{case}: expected Custom({code}) at instruction {index}, got {err:?}"
    );
}

/// SPEC_CORE §9: no failing case may be a panic or a budget overrun.
#[track_caller]
fn assert_no_panic(err: &TransactionError, case: &str) {
    if let TransactionError::InstructionError(_, e) = err {
        assert!(
            !matches!(
                e,
                solana_instruction_error::InstructionError::ProgramFailedToComplete
                    | solana_instruction_error::InstructionError::ComputationalBudgetExceeded
            ),
            "{case}: {e:?}"
        );
    }
}

fn trade_event(meta: &TransactionMetadata) -> Option<TradeEvent> {
    meta.inner_instructions
        .iter()
        .flatten()
        .find_map(|ii| TradeEvent::decode(&ii.instruction.data))
}

fn inner_prefixes(meta: &TransactionMetadata, top: usize) -> Vec<String> {
    meta.inner_instructions
        .get(top)
        .map(|v| {
            v.iter()
                .map(|ii| {
                    let d = &ii.instruction.data;
                    let n = d.len().min(8);
                    format!(
                        "{}({})",
                        d[..n].iter().map(|x| format!("{x:02x}")).collect::<String>(),
                        d.len()
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn inner_count(meta: &TransactionMetadata, top: usize) -> usize {
    meta.inner_instructions.get(top).map(|v| v.len()).unwrap_or(0)
}

// ---------------------------------------------------------------- instruction builders

fn cu_limit_ix(n: u32) -> Instruction {
    solana_compute_budget_interface::ComputeBudgetInstruction::set_compute_unit_limit(n)
}

fn cu_price_ix(n: u64) -> Instruction {
    solana_compute_budget_interface::ComputeBudgetInstruction::set_compute_unit_price(n)
}

/// §7.1 ix3.  With `tracked_min == 0` the bot passes NO accounts (§3 G4).
fn guard_ix(deadline_slot: u64, tracked_min: u64, metas: Vec<AccountMeta>) -> Instruction {
    Instruction {
        program_id: EXECUTOR,
        accounts: metas,
        data: ix_data(OP_GUARD, deadline_slot, tracked_min),
    }
}

/// `InitializeAccount3`: `12 ‖ owner[32]`, accounts `[account (w), mint (r)]`.
fn initialize_account3(
    token_program: Pubkey,
    account: Pubkey,
    mint: Pubkey,
    owner: &Pubkey,
) -> Instruction {
    let mut data = Vec::with_capacity(33);
    data.push(0x12);
    data.extend_from_slice(owner.as_ref());
    Instruction {
        program_id: token_program,
        accounts: vec![
            AccountMeta::new(account, false),
            AccountMeta::new_readonly(mint, false),
        ],
        data,
    }
}

/// `CloseAccount`: `09`, accounts `[account (w), destination (w), authority (s)]`.
fn close_account(
    token_program: Pubkey,
    account: Pubkey,
    destination: Pubkey,
    authority: Pubkey,
) -> Instruction {
    Instruction {
        program_id: token_program,
        accounts: vec![
            AccountMeta::new(account, false),
            AccountMeta::new(destination, false),
            AccountMeta::new_readonly(authority, true),
        ],
        data: vec![0x09],
    }
}

/// `ATA.CreateIdempotent`: enum index `01`, six accounts
/// (`facts/ata_interface_instruction.rs`).
fn ata_create_idempotent(
    payer: Pubkey,
    ata: Pubkey,
    owner: Pubkey,
    mint: Pubkey,
    token_program: Pubkey,
) -> Instruction {
    Instruction {
        program_id: ATA_PROGRAM,
        accounts: vec![
            AccountMeta::new(payer, true),
            AccountMeta::new(ata, false),
            AccountMeta::new_readonly(owner, false),
            AccountMeta::new_readonly(mint, false),
            AccountMeta::new_readonly(SYSTEM, false),
            AccountMeta::new_readonly(token_program, false),
        ],
        data: vec![0x01],
    }
}

/// The LIVE 18-account `buy_exact_sol_in` list (`facts/pump_wire.md` §1 and §6), with ours
/// substituted at 5 (`associated_user`), 6 (`user`) and 13 (`user_volume_accumulator`).
fn buy_metas(
    f: &Fixture,
    token_program: Pubkey,
    seeded: Pubkey,
    hot: Pubkey,
    uva: Pubkey,
) -> Vec<AccountMeta> {
    vec![
        AccountMeta::new_readonly(f.key("global"), false), // 0
        AccountMeta::new(f.key(&format!("fee_recipient_{FEE_RECIPIENT_INDEX}")), false), // 1 (w)
        AccountMeta::new_readonly(f.key("mint"), false),   // 2
        AccountMeta::new(f.key("bonding_curve"), false),   // 3 (w)
        AccountMeta::new(f.key("associated_bonding_curve"), false), // 4 (w)
        AccountMeta::new(seeded, false),                   // 5 (w) OURS
        AccountMeta::new(hot, true),                       // 6 (w, s) OURS
        AccountMeta::new_readonly(SYSTEM, false),          // 7
        AccountMeta::new_readonly(token_program, false),   // 8
        AccountMeta::new(f.key("creator_vault"), false),   // 9 (w)
        AccountMeta::new_readonly(f.key("event_authority"), false), // 10
        AccountMeta::new_readonly(PUMP, false),            // 11
        AccountMeta::new_readonly(f.key("global_volume_accumulator"), false), // 12
        AccountMeta::new(uva, false),                      // 13 (w) OURS
        AccountMeta::new_readonly(f.key("fee_config"), false), // 14
        AccountMeta::new_readonly(PFEE, false),            // 15
        AccountMeta::new_readonly(f.key("bonding_curve_v2"), false), // 16 remaining 0
        AccountMeta::new(f.key(&format!("buyback_fee_recipient_{BUYBACK_INDEX}")), false), // 17 (w)
    ]
}

fn buy_ix(metas: Vec<AccountMeta>, spendable_sol_in: u64, min_tokens_out: u64) -> Instruction {
    let mut data = Vec::with_capacity(24);
    data.extend_from_slice(&BUY_EXACT_SOL_IN_DISC);
    data.extend_from_slice(&spendable_sol_in.to_le_bytes());
    data.extend_from_slice(&min_tokens_out.to_le_bytes());
    Instruction {
        program_id: PUMP,
        accounts: metas,
        data,
    }
}

/// §7.2: the curve sell list, built from the buy's by the documented mapping.
fn sell_metas(f: &Fixture, token_program: Pubkey, seeded: Pubkey, hot: Pubkey) -> Vec<AccountMeta> {
    sell_keep_metas(
        f.key("global"),
        f.key(&format!("fee_recipient_{FEE_RECIPIENT_INDEX}")),
        f.key("mint"),
        f.key("bonding_curve"),
        f.key("associated_bonding_curve"),
        seeded,
        hot,
        f.key("creator_vault"),
        token_program,
        f.key("event_authority"),
        f.key("fee_config"),
        f.key("bonding_curve_v2"),
        f.key(&format!("buyback_fee_recipient_{BUYBACK_INDEX}")),
    )
}

/// pump's own SOL → tokens quote (`facts/pump_wire.md` §1, reproduced exactly on his landed
/// buy `3oQb8b6U…`).
fn buy_quote(spendable: u128, vsr: u128, vtr: u128, protocol_bps: u128, creator_bps: u128) -> u128 {
    let total = protocol_bps + creator_bps;
    let mut net = spendable * 10_000 / (10_000 + total);
    let fees = (net * protocol_bps).div_ceil(10_000) + (net * creator_bps).div_ceil(10_000);
    if net + fees > spendable {
        net -= net + fees - spendable;
    }
    (net - 1) * vtr / (vsr + net - 1)
}

// ---------------------------------------------------------------- the nonce lane

struct Nonce {
    key: Pubkey,
    hash: solana_hash::Hash,
}

/// §7.1: "the nonce lane is mandatory; there is no blockhash lane for buys".  Created with
/// the real System program, then read back from the account (bincode `Versions::Current`:
/// 4 version ‖ 4 state ‖ 32 authority ‖ 32 durable nonce ‖ 8 fee calculator = 80 bytes).
fn create_nonce(svm: &mut LiteSVM, hot: &Keypair) -> Nonce {
    let kp = nonce_keypair();
    let ixs = solana_system_interface::instruction::create_nonce_account(
        &hot.pubkey(),
        &kp.pubkey(),
        &hot.pubkey(),
        rent_exempt(80),
    );
    let msg = LegacyMessage::new_with_blockhash(&ixs, Some(&hot.pubkey()), &svm.latest_blockhash());
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[hot, &kp]).unwrap();
    svm.send_transaction(tx).expect("nonce account created");

    // The stored nonce is derived from the CURRENT blockhash, and the runtime refuses to
    // advance a nonce equal to the next durable nonce ("already used in this block"), so the
    // blockhash must move on before the nonce lane can be used at all.
    svm.expire_blockhash();
    Nonce {
        key: kp.pubkey(),
        hash: nonce_hash(svm, &kp.pubkey()),
    }
}

fn nonce_hash(svm: &LiteSVM, key: &Pubkey) -> solana_hash::Hash {
    let data = svm.get_account(key).expect("nonce account").data;
    assert_eq!(data.len(), 80, "nonce account is 80 bytes");
    let mut h = [0u8; 32];
    h.copy_from_slice(&data[40..72]);
    solana_hash::Hash::new_from_array(h)
}

fn advance_nonce_ix(nonce: &Nonce, authority: &Pubkey) -> Instruction {
    solana_system_interface::instruction::advance_nonce_account(&nonce.key, authority)
}

// ---------------------------------------------------------------- a BUY, assembled

struct BuyTemplate {
    ixs: Vec<Instruction>,
    seeded: Pubkey,
    uva: Pubkey,
}

#[allow(clippy::too_many_arguments)]
fn build_buy(
    f: &Fixture,
    token_program: Pubkey,
    hot: &Keypair,
    nonce: &Nonce,
    deadline_slot: u64,
    tracked_min: u64,
    guard_accounts: Vec<AccountMeta>,
    min_tokens_out: u64,
    tip: Pubkey,
    with_compute_budget: bool,
) -> BuyTemplate {
    build_buy_with(
        f,
        token_program,
        hot,
        nonce,
        deadline_slot,
        tracked_min,
        guard_accounts,
        min_tokens_out,
        tip,
        with_compute_budget,
        &BuyParams {
            seed: SEED,
            cu_limit: CU_LIMIT_BUY,
            cu_price: CU_PRICE,
            tip_lamports: TIP_BUY,
        },
    )
}

/// The per-run knobs of a BUY that the golden vectors (SPEC.md §10.5) fix differently from
/// this file's constants; `build_buy` passes the constants, nothing else changes.
struct BuyParams<'a> {
    seed: &'a str,
    cu_limit: u32,
    cu_price: u64,
    tip_lamports: u64,
}

#[allow(clippy::too_many_arguments)]
fn build_buy_with(
    f: &Fixture,
    token_program: Pubkey,
    hot: &Keypair,
    nonce: &Nonce,
    deadline_slot: u64,
    tracked_min: u64,
    guard_accounts: Vec<AccountMeta>,
    min_tokens_out: u64,
    tip: Pubkey,
    with_compute_budget: bool,
    p: &BuyParams,
) -> BuyTemplate {
    let space = seeded_space(&token_program);
    let seeded = Pubkey::create_with_seed(&hot.pubkey(), p.seed, &token_program).unwrap();
    let (uva, _) =
        Pubkey::find_program_address(&[b"user_volume_accumulator", hot.pubkey().as_ref()], &PUMP);

    let mut ixs: Vec<Instruction> = Vec::with_capacity(8);
    ixs.push(advance_nonce_ix(nonce, &hot.pubkey()));
    if with_compute_budget {
        ixs.push(cu_limit_ix(p.cu_limit));
        ixs.push(cu_price_ix(p.cu_price));
    }
    ixs.push(guard_ix(deadline_slot, tracked_min, guard_accounts));
    ixs.push(
        solana_system_interface::instruction::create_account_with_seed(
            &hot.pubkey(),
            &seeded,
            &hot.pubkey(),
            p.seed,
            rent_exempt(space),
            space as u64,
            &token_program,
        ),
    );
    ixs.push(initialize_account3(
        token_program,
        seeded,
        f.key("mint"),
        &hot.pubkey(),
    ));
    ixs.push(buy_ix(
        buy_metas(f, token_program, seeded, hot.pubkey(), uva),
        SOL_IN,
        min_tokens_out,
    ));
    ixs.push(solana_system_interface::instruction::transfer(
        &hot.pubkey(),
        &tip,
        p.tip_lamports,
    ));

    BuyTemplate { ixs, seeded, uva }
}

/// The shared setup of every curve case: fixtures seeded, `hot` funded, tip pre-funded.
struct CurveWorld {
    svm: LiteSVM,
    f: Fixture,
    token_program: Pubkey,
    hot: Keypair,
    tip: Pubkey,
    slot: u64,
}

fn curve_world() -> CurveWorld {
    curve_world_for(T22_FIXTURE)
}

fn curve_world_for(fixture_file: &str) -> CurveWorld {
    let f = Fixture::load(fixture_file);
    let token_program = parse_pubkey(&f.str_field("token_program"));
    let slot = f.slot;
    let mut svm = svm_at(slot);
    seed_fixture(&mut svm, &f);

    let hot = hot_keypair();
    svm.airdrop(&hot.pubkey(), 50 * solana_native_token::LAMPORTS_PER_SOL)
        .expect("airdrop");

    // The tip account is pre-funded to rent exemption so "the tip was not paid" is a clean
    // equality rather than an argument about rent-paying accounts.
    let tip = Pubkey::new_from_array([0x7D; 32]);
    svm.set_account(
        tip,
        Account {
            lamports: rent_exempt(0),
            data: Vec::new(),
            owner: SYSTEM,
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();

    CurveWorld { svm, f, token_program, hot, tip, slot }
}

/// §7.2's template as one signed transaction.  `close` appends the top-level `CloseAccount`
/// the bot adds only when `keep == 0`.
#[allow(clippy::too_many_arguments)]
fn sell_tx(
    svm: &LiteSVM,
    f: &Fixture,
    token_program: Pubkey,
    hot: &Keypair,
    seeded: Pubkey,
    tip: Pubkey,
    keep: u64,
    min_sol_out: u64,
    close: bool,
) -> VersionedTransaction {
    let sell = Instruction {
        program_id: EXECUTOR,
        accounts: sell_metas(f, token_program, seeded, hot.pubkey()),
        data: ix_data(OP_SELL_KEEP, keep, min_sol_out),
    };
    let ixs = sell_ixs(
        token_program,
        hot.pubkey(),
        seeded,
        tip,
        sell,
        close,
        CU_LIMIT_SELL,
        CU_PRICE,
        TIP_SELL,
    );
    legacy_tx(&ixs, hot, svm.latest_blockhash())
}

/// The §7.2 instruction list around any sell instruction at index 2 (`sell_keep`, or the
/// FALLBACK's top-level `PUMP.sell`): limit · price · sell · [close] · tip.
#[allow(clippy::too_many_arguments)]
fn sell_ixs(
    token_program: Pubkey,
    hot: Pubkey,
    seeded: Pubkey,
    tip: Pubkey,
    sell: Instruction,
    close: bool,
    cu_limit: u32,
    cu_price: u64,
    tip_lamports: u64,
) -> Vec<Instruction> {
    let mut ixs = vec![cu_limit_ix(cu_limit), cu_price_ix(cu_price), sell];
    if close {
        ixs.push(close_account(token_program, seeded, hot, hot));
    }
    ixs.push(solana_system_interface::instruction::transfer(
        &hot,
        &tip,
        tip_lamports,
    ));
    ixs
}

// ================================================================== T-B1 + T-S1

/// **T-B1 BUY** on the nonce lane, then **T-S1 SELL** of the position it opened — the two
/// §7 templates back to back on one chain, which is the only way the sell's payout can be
/// checked against a real fill rather than against a seeded balance.
#[test]
fn t_b1_buy_then_t_s1_sell() {
    let CurveWorld { mut svm, f, token_program, hot, tip, slot } = curve_world();
    let nonce = create_nonce(&mut svm, &hot);
    let deadline = slot + 8; // his own rule: landing slot + 7/8

    // pump refuses a zero `min_tokens_out` outright — found here, and it is a BUILDER rule
    // the spec did not carry: unlike `min_sol_out` on a sell (which pump accepts at 0), a
    // buy with no floor never lands.
    let zero_floor = build_buy(&f, token_program, &hot, &nonce, deadline, 0, vec![], 0, tip, true);
    let failed = svm
        .send_transaction(legacy_tx(&zero_floor.ixs, &hot, nonce.hash))
        .expect_err("min_tokens_out = 0");
    assert_no_panic(&failed.err, "T-B1 min_tokens_out = 0");
    let (index, code_) = custom_at(&failed.err).expect("a Custom code at the buy");
    record("e2e/T-B1/min_tokens_out_zero", &format!("index={index} code={code_}"));
    assert_eq!((index, code_), (6, PUMP_BUY_ZERO_AMOUNT), "min_tokens_out = 0 is pump's 6020");
    assert!(is_closed(&svm, &zero_floor.seeded), "6020 creates no seeded account");

    // ---- what pump would fill, asked of pump itself (a simulation changes nothing) ----
    let probe = build_buy(&f, token_program, &hot, &nonce, deadline, 0, vec![], 1, tip, true);
    let probe_tx = legacy_tx(&probe.ixs, &hot, nonce.hash);
    let sim = svm
        .simulate_transaction(probe_tx)
        .expect("the probe buy simulates");
    let ev = trade_event(&sim.meta).expect("TradeEvent on the buy");
    assert!(ev.is_buy, "the probe is a buy");
    let quote = ev.token_amount;

    // pump's published quote formula reproduces its own fill to the unit.
    let (vsr, vtr) = (
        f.u64_at(&["curve_state", "virtual_sol_reserves"]) as u128,
        f.u64_at(&["curve_state", "virtual_token_reserves"]) as u128,
    );
    let formula = buy_quote(
        SOL_IN as u128,
        vsr,
        vtr,
        ev.fee_basis_points as u128,
        ev.creator_fee_basis_points as u128,
    );
    record(
        "e2e/T-B1/quote",
        &format!(
            "sol_in={SOL_IN} fee_bps={} creator_bps={} event_tokens={quote} idl_formula={formula} \
             event_sol_amount={} fee={} creator_fee={}",
            ev.fee_basis_points, ev.creator_fee_basis_points, ev.sol_amount, ev.fee, ev.creator_fee
        ),
    );
    assert_eq!(formula, quote as u128, "the IDL quote formula must equal pump's own fill");

    // ---- T-B1 proper: min_tokens_out = the exact quote ----
    let buy = build_buy(&f, token_program, &hot, &nonce, deadline, 0, vec![], quote, tip, true);
    let tx = legacy_tx(&buy.ixs, &hot, nonce.hash);
    let size = tx_bytes(&tx);
    record(
        "e2e/T-B1/size",
        &format!(
            "legacy_nonce_lane bytes={size} keys={} instructions={}",
            tx.message.static_account_keys().len(),
            buy.ixs.len()
        ),
    );
    assert!(size <= MTU, "T-B1 is {size} bytes, over the {MTU}-byte limit");

    let hot_before = balance(&svm, &hot.pubkey());
    let tip_before = balance(&svm, &tip);
    let meta = svm.send_transaction(tx.clone()).expect("T-B1 lands");

    record(
        "e2e/T-B1/tx",
        &format!(
            "cu={} fee={} size={size}",
            meta.compute_units_consumed, meta.fee
        ),
    );
    assert!(
        meta.compute_units_consumed <= CU_LIMIT_BUY as u64,
        "the buy consumed {} CU against a {CU_LIMIT_BUY} limit",
        meta.compute_units_consumed
    );
    assert_eq!(
        meta.fee,
        expected_fee(1, CU_PRICE, CU_LIMIT_BUY),
        "fee identity: 5,000 × signers + ceil(cu_price × cu_limit / 1e6)"
    );

    // The seeded account exists, at the derived address, owned by the MINT's token program,
    // with the space §7.1 ix4 gives it.
    let seeded_account = svm.get_account(&buy.seeded).expect("the seeded account exists");
    assert_eq!(seeded_account.owner, token_program, "seeded owner = the mint's token program");
    assert_eq!(seeded_account.data.len(), seeded_space(&token_program), "seeded space");
    assert_eq!(seeded_account.data.len(), 182, "the Token-2022 coin takes 182 bytes");
    assert_eq!(seeded_account.data[165], 2, "AccountType::Account");
    assert_eq!(seeded_account.lamports, rent_exempt(182), "seeded funded at the live rate");

    let ev = trade_event(&meta).expect("TradeEvent");
    let received = token_balance_of(&svm, &buy.seeded);
    assert_eq!(received, ev.token_amount, "tokens received == the TradeEvent's token_amount");
    assert_eq!(received, quote, "…and the fill equals the quote we floored on");

    // Where every lamport of `hot` went.
    let uva_lamports = balance(&svm, &buy.uva);
    let spent = hot_before - balance(&svm, &hot.pubkey());
    record(
        "e2e/T-B1/lamports",
        &format!(
            "spent={spent} = fee={} + sol_in={SOL_IN} + tip={TIP_BUY} + seeded_rent={} + uva_rent={uva_lamports}",
            meta.fee,
            rent_exempt(182)
        ),
    );
    assert_eq!(
        spent,
        meta.fee + SOL_IN + TIP_BUY + rent_exempt(182) + uva_lamports,
        "hot's lamport delta is exactly fee + sol_in + tip + the two rents it funded"
    );
    assert_eq!(balance(&svm, &tip) - tip_before, TIP_BUY, "the tip was paid");
    assert!(uva_lamports > 0, "a fresh hot key pays for its own user_volume_accumulator");
    record(
        "e2e/T-B1/uva_rent",
        &format!("user_volume_accumulator rent = {uva_lamports} lamports"),
    );

    // The nonce advanced: the very same signed bytes cannot land twice, and the second
    // attempt costs nothing.
    let hot_before_replay = balance(&svm, &hot.pubkey());
    let err = svm
        .send_transaction(tx)
        .expect_err("the second copy of a nonce intent must not land");
    record("e2e/T-B1/nonce_replay", &format!("{:?}", err.err));
    assert_eq!(
        balance(&svm, &hot.pubkey()),
        hot_before_replay,
        "a copy dropped at validation costs no fee"
    );
    assert_eq!(token_balance_of(&svm, &buy.seeded), received, "…and opened nothing");

    // ================================ T-S1 ================================
    svm.expire_blockhash();
    let probe = sell_tx(&svm, &f, token_program, &hot, buy.seeded, tip, 0, 0, true);
    let sim = svm.simulate_transaction(probe).expect("the probe sell simulates");
    let sev = trade_event(&sim.meta).expect("TradeEvent on the sell");
    assert!(!sev.is_buy);
    assert_eq!(sev.token_amount, received, "keep 0 sells the whole position");
    let net = sev.net();

    let tx = sell_tx(&svm, &f, token_program, &hot, buy.seeded, tip, 0, net, true);
    let size = tx_bytes(&tx);
    record(
        "e2e/T-S1/size",
        &format!(
            "legacy_blockhash_lane bytes={size} keys={} instructions=5",
            tx.message.static_account_keys().len()
        ),
    );
    assert!(size <= MTU, "T-S1 is {size} bytes");

    let hot_before = balance(&svm, &hot.pubkey());
    let tip_before = balance(&svm, &tip);
    let meta = svm.send_transaction(tx).expect("T-S1 lands");
    record(
        "e2e/T-S1/tx",
        &format!("cu={} fee={} size={size}", meta.compute_units_consumed, meta.fee),
    );
    assert!(meta.compute_units_consumed <= CU_LIMIT_SELL as u64);
    assert_eq!(meta.fee, expected_fee(1, CU_PRICE, CU_LIMIT_SELL), "fee identity on the sell");

    // pump's own inner CPIs, under OUR instruction (index 2).
    record("e2e/T-S1/inner", &format!("{:?}", inner_prefixes(&meta, 2)));
    let ev = trade_event(&meta).expect("TradeEvent");
    assert_eq!(ev.token_amount, received, "sold exactly the position");
    assert_eq!(ev.mint, f.key("mint"));
    assert_eq!(ev.user, hot.pubkey());

    // The seeded account is closed by the top-level CloseAccount, and its rent comes back.
    assert!(is_closed(&svm, &buy.seeded), "keep 0 + CloseAccount closes the seeded account");
    let delta = balance(&svm, &hot.pubkey()) as i128 - hot_before as i128;
    record(
        "e2e/T-S1/lamports",
        &format!(
            "delta={delta} = net={net} + seeded_rent={} − fee={} − tip={TIP_SELL}",
            rent_exempt(182),
            meta.fee
        ),
    );
    assert_eq!(
        delta,
        net as i128 + rent_exempt(182) as i128 - meta.fee as i128 - TIP_SELL as i128,
        "hot receives the net payout plus the seeded account's rent, less fee and tip"
    );
    assert_eq!(balance(&svm, &tip) - tip_before, TIP_SELL, "the sell's tip was paid");
}

// ================================================================== T-B1 twins: the guard

/// The guard's whole job at transaction level: past its deadline it kills the WHOLE
/// transaction — the seeded account is never created and the tip is never paid, although the
/// fee is charged.  Plus the other guard verdicts the bot's error map keys on, each on its
/// own fresh nonce so no case depends on what a failed nonce transaction does to the nonce.
#[test]
fn t_b1_guard_aborts_the_whole_transaction() {
    let CurveWorld { mut svm, f, token_program, hot, tip, slot } = curve_world();

    // The guard sits at instruction index 3 on the nonce lane (nonce, limit, price, guard).
    const GUARD_IX: u8 = 3;

    // --- 211: the deadline has passed ---
    let nonce = create_nonce(&mut svm, &hot);
    let before_hash = nonce_hash(&svm, &nonce.key);
    let buy = build_buy(&f, token_program, &hot, &nonce, slot - 1, 0, vec![], 0, tip, true);
    let tx = legacy_tx(&buy.ixs, &hot, nonce.hash);
    let hot_before = balance(&svm, &hot.pubkey());
    let tip_before = balance(&svm, &tip);
    let failed = svm.send_transaction(tx).expect_err("a stale copy must not land");
    assert_no_panic(&failed.err, "T-B1 deadline");
    assert_custom(&failed.err, GUARD_IX, code::DEADLINE_PASSED, "T-B1 past the deadline");
    assert!(is_closed(&svm, &buy.seeded), "211 leaves NO seeded account behind");
    assert_eq!(balance(&svm, &tip), tip_before, "211 pays no tip");
    assert_eq!(
        hot_before - balance(&svm, &hot.pubkey()),
        failed.meta.fee,
        "only the fee is charged"
    );
    assert_eq!(
        failed.meta.fee,
        expected_fee(1, CU_PRICE, CU_LIMIT_BUY),
        "a failed transaction still pays the priority fee on the LIMIT"
    );
    // Mainnet advances the nonce even when execution fails (SPEC_CORE §8) — whether this
    // harness models that is a fidelity fact the report must carry, not an assertion.
    let after_hash = nonce_hash(&svm, &nonce.key);
    record(
        "e2e/T-B1/nonce_after_failed_execution",
        &format!(
            "advanced={} fee={} cu={}",
            after_hash != before_hash,
            failed.meta.fee,
            failed.meta.compute_units_consumed
        ),
    );

    // Deadline 0 is not "disabled": it is the fail-safe reading of a bot bug.
    let nonce = create_nonce(&mut svm, &hot);
    let buy0 = build_buy(&f, token_program, &hot, &nonce, 0, 0, vec![], 0, tip, true);
    let failed = svm
        .send_transaction(legacy_tx(&buy0.ixs, &hot, nonce.hash))
        .expect_err("deadline 0");
    assert_custom(&failed.err, GUARD_IX, code::DEADLINE_PASSED, "deadline 0 is not a disable");

    // --- 216: a deadline further than 64 slots ahead is a builder bug ---
    let nonce = create_nonce(&mut svm, &hot);
    let far = build_buy(&f, token_program, &hot, &nonce, slot + 65, 0, vec![], 0, tip, true);
    let failed = svm
        .send_transaction(legacy_tx(&far.ixs, &hot, nonce.hash))
        .expect_err("deadline too far");
    assert_custom(&failed.err, GUARD_IX, code::DEADLINE_TOO_FAR, "deadline slot + 65");

    // --- 212: the tracked wallet is not holding what the snapshot said ---
    let tracked = Pubkey::new_from_array([0x11; 32]);
    let tracked_ta = Pubkey::new_from_array([0x12; 32]);
    let amount = 1_000_000u64;
    svm.set_account(
        tracked_ta,
        token_account(&f.key("mint"), &tracked, amount, &token_program),
    )
    .unwrap();
    let guard_accounts = vec![
        AccountMeta::new_readonly(f.key("mint"), false),
        AccountMeta::new_readonly(tracked, false),
        AccountMeta::new_readonly(tracked_ta, false),
    ];
    let nonce = create_nonce(&mut svm, &hot);
    let over = build_buy(
        &f,
        token_program,
        &hot,
        &nonce,
        slot + 8,
        amount + 1,
        guard_accounts.clone(),
        0,
        tip,
        true,
    );
    let failed = svm
        .send_transaction(legacy_tx(&over.ixs, &hot, nonce.hash))
        .expect_err("tracked_min above the balance");
    assert_custom(&failed.err, GUARD_IX, code::TRACKED_NOT_HOLDING, "tracked_min = A + 1");

    // --- 213: the superseded account order (the wallet passed at index 2) is LOUD ---
    svm.set_account(
        tracked,
        Account {
            lamports: 2_000_000_000,
            data: Vec::new(),
            owner: SYSTEM,
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();
    let wrong_order = vec![
        AccountMeta::new_readonly(f.key("mint"), false),
        AccountMeta::new_readonly(tracked, false),
        AccountMeta::new_readonly(tracked, false),
    ];
    let nonce = create_nonce(&mut svm, &hot);
    let bad = build_buy(&f, token_program, &hot, &nonce, slot + 8, 1, wrong_order, 0, tip, true);
    let failed = svm
        .send_transaction(legacy_tx(&bad.ixs, &hot, nonce.hash))
        .expect_err("the wallet at index 2");
    assert_custom(&failed.err, GUARD_IX, code::BAD_TOKEN_ACCOUNT, "the wallet at index 2 is 213");

    // --- and the same template with a satisfied guard lands ---
    let nonce = create_nonce(&mut svm, &hot);
    let ok = build_buy(
        &f,
        token_program,
        &hot,
        &nonce,
        slot + 8,
        amount,
        guard_accounts,
        1,
        tip,
        true,
    );
    let tx = legacy_tx(&ok.ixs, &hot, nonce.hash);
    let size = tx_bytes(&tx);
    record("e2e/T-B1/size_with_guard_accounts", &format!("bytes={size}"));
    assert!(size <= MTU, "the 3-guard-account BUY is {size} bytes");
    let meta = svm.send_transaction(tx).expect("a satisfied guard lands");
    record(
        "e2e/T-B1/guarded_buy",
        &format!("cu={} fee={} size={size}", meta.compute_units_consumed, meta.fee),
    );
    assert!(token_balance_of(&svm, &ok.seeded) > 0, "the guarded buy opened the position");
}

/// `min_tokens_out` one unit above the fill is pump's own 6042 at the buy's index — the
/// "someone filled ahead of us" verdict the bot must never chase.
#[test]
fn t_b1_min_tokens_out_above_the_fill() {
    let CurveWorld { mut svm, f, token_program, hot, tip, slot } = curve_world();
    let nonce = create_nonce(&mut svm, &hot);

    let probe = build_buy(&f, token_program, &hot, &nonce, slot + 8, 0, vec![], 1, tip, true);
    let probe_tx = legacy_tx(&probe.ixs, &hot, nonce.hash);
    let sim = svm.simulate_transaction(probe_tx).expect("probe");
    let quote = trade_event(&sim.meta).expect("TradeEvent").token_amount;

    let greedy = build_buy(
        &f,
        token_program,
        &hot,
        &nonce,
        slot + 8,
        0,
        vec![],
        quote + 1,
        tip,
        true,
    );
    let failed = svm
        .send_transaction(legacy_tx(&greedy.ixs, &hot, nonce.hash))
        .expect_err("quote + 1 must not fill");
    assert_no_panic(&failed.err, "T-B1 6042");
    let (index, code_) = custom_at(&failed.err).expect("a Custom code at the buy");
    record("e2e/T-B1/min_out_plus_one", &format!("index={index} code={code_}"));
    // The buy is instruction 6: nonce, limit, price, guard, create, init, buy.
    assert_eq!(index, 6, "the buy is instruction 6 of the nonce-lane template");
    assert_eq!(code_, PUMP_TOO_LITTLE_TOKENS, "pump's TooLittleTokensReceived");
    assert!(is_closed(&svm, &greedy.seeded), "a failed buy creates no account");
}

// ================================================================== T-S1 twins

/// The sell verdicts the bot's error map keys on, at transaction level, on a position seeded
/// directly (none of them needs a buy to be proven).
#[test]
fn t_s1_twins() {
    let CurveWorld { mut svm, f, token_program, hot, tip, .. } = curve_world();
    let seeded = Pubkey::create_with_seed(&hot.pubkey(), SEED, &token_program).unwrap();
    let amount = 5_000_000_000_000u64;
    svm.set_account(
        seeded,
        token_account(&f.key("mint"), &hot.pubkey(), amount, &token_program),
    )
    .unwrap();

    // pump's net for the whole balance.
    let probe = sell_tx(&svm, &f, token_program, &hot, seeded, tip, 0, 0, true);
    let sim = svm.simulate_transaction(probe).expect("probe");
    let net = trade_event(&sim.meta).expect("TradeEvent").net();

    // --- min = net + 1 → pump's 6003 at OUR index (2) ---
    let tx = sell_tx(&svm, &f, token_program, &hot, seeded, tip, 0, net + 1, true);
    let failed = svm.send_transaction(tx).expect_err("min above the net");
    assert_no_panic(&failed.err, "T-S1 6003");
    assert_custom(&failed.err, 2, code::PUMP_TOO_LITTLE_SOL_RECEIVED, "min = net + 1");
    assert_eq!(token_balance_of(&svm, &seeded), amount, "a rejected sell holds the position");

    // --- keep K > 0 WITH the close appended: the close fails and the sell reverts with it ---
    let keep = amount / 2;
    let tx = sell_tx(&svm, &f, token_program, &hot, seeded, tip, keep, 0, true);
    let failed = svm.send_transaction(tx).expect_err("CloseAccount on a non-empty account");
    record("e2e/T-S1/close_with_keep", &format!("{:?}", failed.err));
    assert_eq!(
        token_balance_of(&svm, &seeded),
        amount,
        "the whole transaction reverted — the tokens are still there"
    );

    // --- keep K > 0 WITHOUT the close: balance is exactly K ---
    let tx = sell_tx(&svm, &f, token_program, &hot, seeded, tip, keep, 0, false);
    let meta = svm.send_transaction(tx).expect("keep K without the close");
    assert_eq!(token_balance_of(&svm, &seeded), keep, "keep K leaves exactly K");
    record("e2e/T-S1/keep_k", &format!("cu={} keep={keep}", meta.compute_units_consumed));

    // --- keep 0 + close: closed; a SECOND copy of the same exit is 214, not a panic ---
    svm.expire_blockhash();
    let probe = sell_tx(&svm, &f, token_program, &hot, seeded, tip, 0, 0, true);
    let sim = svm.simulate_transaction(probe).expect("probe 2");
    let net2 = trade_event(&sim.meta).expect("TradeEvent").net();
    let tx = sell_tx(&svm, &f, token_program, &hot, seeded, tip, 0, net2, true);
    svm.send_transaction(tx).expect("the winner lands");
    assert!(is_closed(&svm, &seeded), "the winner closed the account");

    svm.expire_blockhash();
    let tx = sell_tx(&svm, &f, token_program, &hot, seeded, tip, 0, 0, true);
    let failed = svm.send_transaction(tx).expect_err("a late copy after the winner");
    assert_no_panic(&failed.err, "T-S1 214");
    assert_custom(&failed.err, 2, code::TOKEN_ACCOUNT_ABSENT, "a copy after the close is 214");
}

// ================================================================== the v1 envelope

/// The **v1 envelope**: the two ComputeBudget instructions disappear and the limit, the
/// priority fee and the loaded-accounts-data-size limit move into the message's
/// `TransactionConfig` — so every instruction index the bot's error map carries shifts by
/// two, and an unset `loaded_accounts_data_size_limit` defaults to ZERO.
#[test]
fn t_b1_v1_envelope() {
    let CurveWorld { mut svm, f, token_program, hot, tip, slot } = curve_world();
    const PRIORITY_FEE: u64 = 3_334; // the same absolute total the legacy lane pays

    let config = v1::TransactionConfig::empty()
        .with_compute_unit_limit(CU_LIMIT_BUY)
        .with_priority_fee(PRIORITY_FEE)
        .with_loaded_accounts_data_size_limit(64 * 1024 * 1024);

    // No ComputeBudget instructions: guard is now instruction 1, the buy instruction 4.
    let nonce = create_nonce(&mut svm, &hot);
    let probe = build_buy(&f, token_program, &hot, &nonce, slot + 8, 0, vec![], 1, tip, false);
    assert_eq!(probe.ixs.len(), 6, "the v1 BUY is six instructions");
    let probe_tx = v1_tx(&probe.ixs, &hot, nonce.hash, config);
    let sim = svm
        .simulate_transaction(probe_tx)
        .expect("the v1 probe simulates — LiteSVM executes the v1 envelope");
    let quote = trade_event(&sim.meta).expect("TradeEvent").token_amount;

    let buy = build_buy(&f, token_program, &hot, &nonce, slot + 8, 0, vec![], quote, tip, false);
    let tx = v1_tx(&buy.ixs, &hot, nonce.hash, config);
    let size = tx_bytes(&tx);
    let meta = svm.send_transaction(tx).expect("the v1 BUY lands");
    record(
        "e2e/T-B1/v1",
        &format!(
            "bytes={size} cu={} fee={}",
            meta.compute_units_consumed, meta.fee
        ),
    );
    assert!(size <= MTU, "the v1 BUY is {size} bytes");
    assert_eq!(meta.fee, 5_000 + PRIORITY_FEE, "v1 fee = base + the absolute priority fee");
    assert_eq!(token_balance_of(&svm, &buy.seeded), quote, "the v1 buy filled");

    // The guard's index in the v1 envelope: 1, not 3.
    let nonce2 = create_nonce(&mut svm, &hot);
    let stale = build_buy(&f, token_program, &hot, &nonce2, slot - 1, 0, vec![], 0, tip, false);
    let failed = svm
        .send_transaction(v1_tx(&stale.ixs, &hot, nonce2.hash, config))
        .expect_err("stale v1 buy");
    assert_custom(&failed.err, 1, code::DEADLINE_PASSED, "the guard is instruction 1 in v1");

    // An unset loaded-accounts-data-size limit is ZERO, not "unlimited".
    let no_limit = v1::TransactionConfig::empty()
        .with_compute_unit_limit(CU_LIMIT_BUY)
        .with_priority_fee(PRIORITY_FEE);
    let nonce3 = create_nonce(&mut svm, &hot);
    let probe2 = build_buy(&f, token_program, &hot, &nonce3, slot + 8, 0, vec![], 1, tip, false);
    let result = svm.send_transaction(v1_tx(&probe2.ixs, &hot, nonce3.hash, no_limit));
    record(
        "e2e/T-B1/v1_no_loaded_accounts_limit",
        &match &result {
            Ok(m) => format!("LANDED cu={} fee={}", m.compute_units_consumed, m.fee),
            Err(e) => format!("{:?}", e.err),
        },
    );
    assert!(
        result.is_err(),
        "a v1 message with no loaded_accounts_data_size_limit must not land"
    );
}

// ================================================================== T-M1 / T-M1b / T-M2

struct AmmWorld {
    svm: LiteSVM,
    f: Fixture,
    base_token_program: Pubkey,
    quote_token_program: Pubkey,
    hot: Keypair,
    seeded: Pubkey,
    wsol_ata: Pubkey,
    tip: Pubkey,
}

/// The migrated-position world: the real pool, our base-token position at the
/// `CreateAccountWithSeed` address the BUY would have used, and `hot`'s WSOL ATA at its
/// canonical address (the ATA program derives it, so it cannot be an address of our own).
fn amm_world(with_existing_wsol_ata: bool) -> AmmWorld {
    amm_world_with(Fixture::load_by_prefix("amm_"), with_existing_wsol_ata, B, SEED)
}

fn amm_world_with(f: Fixture, with_existing_wsol_ata: bool, base_balance: u64, seed: &str) -> AmmWorld {
    let base_token_program = parse_pubkey(&f.str_field("base_token_program"));
    let quote_token_program = parse_pubkey(&f.str_field("quote_token_program"));
    let mint = parse_pubkey(&f.str_field("mint"));
    let mut svm = svm_at(f.slot);
    seed_fixture(&mut svm, &f);
    // The WSOL and USDC mint accounts are not part of the pool dump.
    seed_fixture(&mut svm, &Fixture::load("misc.json"));

    let hot = hot_keypair();
    svm.airdrop(&hot.pubkey(), 50 * solana_native_token::LAMPORTS_PER_SOL)
        .unwrap();

    let seeded = Pubkey::create_with_seed(&hot.pubkey(), seed, &base_token_program).unwrap();
    svm.set_account(
        seeded,
        token_account(&mint, &hot.pubkey(), base_balance, &base_token_program),
    )
    .unwrap();

    let (wsol_ata, _) = Pubkey::find_program_address(
        &[
            hot.pubkey().as_ref(),
            quote_token_program.as_ref(),
            WSOL.as_ref(),
        ],
        &ATA_PROGRAM,
    );
    if with_existing_wsol_ata {
        // Exactly what `ATA.CreateIdempotent` leaves: a NATIVE account whose is_native
        // reserve is its rent (`token_layout.md` §6).
        let reserve = rent_exempt(165);
        let mut data = token_account_data(&WSOL, &hot.pubkey(), 0, 165);
        data[109..113].copy_from_slice(&1u32.to_le_bytes());
        data[113..121].copy_from_slice(&reserve.to_le_bytes());
        svm.set_account(
            wsol_ata,
            Account {
                lamports: reserve,
                data,
                owner: quote_token_program,
                executable: false,
                rent_epoch: 0,
            },
        )
        .unwrap();
    }

    let tip = Pubkey::new_from_array([0x7D; 32]);
    svm.set_account(
        tip,
        Account {
            lamports: rent_exempt(0),
            data: Vec::new(),
            owner: SYSTEM,
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();

    AmmWorld {
        svm,
        f,
        base_token_program,
        quote_token_program,
        hot,
        seeded,
        wsol_ata,
        tip,
    }
}

impl AmmWorld {
    fn amm_keys(&self) -> AmmAccounts {
        let f = &self.f;
        AmmAccounts {
            pool: f.key("pool"),
            hot: self.hot.pubkey(),
            global_config: f.key("global_config"),
            base_mint: f.key("base_mint"),
            quote_mint: f.key("quote_mint"),
            user_base: self.seeded,
            user_quote: self.wsol_ata,
            pool_base: f.key("pool_base_token_account"),
            pool_quote: f.key("pool_quote_token_account"),
            protocol_fee_recipient: f.key("protocol_fee_recipient_0"),
            protocol_fee_recipient_ta: f.key("protocol_fee_recipient_token_account_0"),
            base_token_program: self.base_token_program,
            quote_token_program: self.quote_token_program,
            event_authority: f.key("amm_event_authority"),
            coin_creator_vault_ata: f.key("coin_creator_vault_ata"),
            coin_creator_vault_authority: f.key("coin_creator_vault_authority"),
            fee_config: f.key("amm_fee_config"),
            pool_v2: f.key("pool_v2"),
            buyback_fee_recipient: f.key("buyback_fee_recipient_3"),
            buyback_fee_recipient_ta: f.key("buyback_fee_recipient_token_account_3"),
        }
    }

    /// §7.3's template.  `extend_account` is omitted (the fixture pool is already 301
    /// bytes); `ATA.CreateIdempotent` is UNCONDITIONAL, so the indices are fixed:
    /// 0 limit · 1 price · 2 CreateIdempotent · 3 `sell_keep_amm` · 4 close WSOL ·
    /// 5 close seeded (keep 0 only) · 6 tip.
    fn migrated_sell(
        &self,
        keep: u64,
        min_quote_out: u64,
        metas: Option<Vec<AccountMeta>>,
    ) -> VersionedTransaction {
        let ixs = self.migrated_sell_ixs(keep, min_quote_out, metas, false, CU_LIMIT_AMM_SELL, CU_PRICE);
        legacy_tx(&ixs, &self.hot, self.svm.latest_blockhash())
    }

    /// The §7.3 list.  `extend` prepends `PAMM.extend_account [pool (w), hot (s,w), system,
    /// amm_event_authority, PAMM]` `ea66c2cb96483ee5` (SPEC_CORE §7.3 ix2; the AMM IDL's
    /// `extend_account`: account (w), user (s), system_program, event_authority, program)
    /// — only for a pool shorter than 300 bytes.
    fn migrated_sell_ixs(
        &self,
        keep: u64,
        min_quote_out: u64,
        metas: Option<Vec<AccountMeta>>,
        extend: bool,
        cu_limit: u32,
        cu_price: u64,
    ) -> Vec<Instruction> {
        let hot = self.hot.pubkey();
        let mut ixs = vec![cu_limit_ix(cu_limit), cu_price_ix(cu_price)];
        if extend {
            ixs.push(Instruction {
                program_id: PAMM,
                accounts: vec![
                    AccountMeta::new(self.f.key("pool"), false),
                    AccountMeta::new(hot, true),
                    AccountMeta::new_readonly(SYSTEM, false),
                    AccountMeta::new_readonly(self.f.key("amm_event_authority"), false),
                    AccountMeta::new_readonly(PAMM, false),
                ],
                data: EXTEND_ACCOUNT_DISC.to_vec(),
            });
        }
        ixs.push(ata_create_idempotent(hot, self.wsol_ata, hot, WSOL, self.quote_token_program));
        ixs.push(Instruction {
            program_id: EXECUTOR,
            accounts: metas.unwrap_or_else(|| self.amm_keys().metas()),
            data: ix_data(OP_SELL_KEEP_AMM, keep, min_quote_out),
        });
        ixs.push(close_account(self.quote_token_program, self.wsol_ata, hot, hot));
        if keep == 0 {
            ixs.push(close_account(self.base_token_program, self.seeded, hot, hot));
        }
        ixs.push(solana_system_interface::instruction::transfer(
            &hot,
            &self.tip,
            TIP_SELL,
        ));
        ixs
    }

    /// The same trade with the two `CloseAccount`s and the tip dropped, so a simulation can
    /// read the quote payout out of the WSOL account before it is unwrapped.
    fn migrated_probe(&self, keep: u64) -> VersionedTransaction {
        let hot = self.hot.pubkey();
        let ixs = vec![
            cu_limit_ix(CU_LIMIT_AMM_SELL),
            cu_price_ix(CU_PRICE),
            ata_create_idempotent(hot, self.wsol_ata, hot, WSOL, self.quote_token_program),
            Instruction {
                program_id: EXECUTOR,
                accounts: self.amm_keys().metas(),
                data: ix_data(OP_SELL_KEEP_AMM, keep, 0),
            },
        ];
        legacy_tx(&ixs, &self.hot, self.svm.latest_blockhash())
    }

    /// T-M1b: the identical trade with a **top-level `PumpSwap.sell`** and an explicit
    /// amount — the program-free twin, the exit of last resort while a redeploy waits for
    /// the cold key.
    fn program_free_sell(&self, base_amount_in: u64, min_quote_out: u64) -> VersionedTransaction {
        let hot = self.hot.pubkey();
        let mut data = Vec::with_capacity(24);
        data.extend_from_slice(&SELL_DISC);
        data.extend_from_slice(&base_amount_in.to_le_bytes());
        data.extend_from_slice(&min_quote_out.to_le_bytes());
        let ixs = vec![
            cu_limit_ix(CU_LIMIT_AMM_SELL),
            cu_price_ix(CU_PRICE),
            ata_create_idempotent(hot, self.wsol_ata, hot, WSOL, self.quote_token_program),
            Instruction {
                program_id: PAMM,
                accounts: self.amm_keys().metas(),
                data,
            },
            close_account(self.quote_token_program, self.wsol_ata, hot, hot),
            close_account(self.base_token_program, self.seeded, hot, hot),
            solana_system_interface::instruction::transfer(&hot, &self.tip, TIP_SELL),
        ];
        legacy_tx(&ixs, &self.hot, self.svm.latest_blockhash())
    }
}

/// **T-M1 MIGRATED SELL through `0x03`** — the WSOL ATA absent, created idempotently in the
/// same transaction, the payout unwrapped to `hot`, both accounts closed.
#[test]
fn t_m1_migrated_sell() {
    let mut w = amm_world(false);
    assert!(
        w.f.account("pool").data.len() >= 300,
        "the fixture pool is already at POOL_ACCOUNT_NEW_SIZE — extend_account is not exercised"
    );
    assert!(w.svm.get_account(&w.wsol_ata).is_none(), "the WSOL ATA starts absent");

    // The AMM's own net quote for the whole position, read before the unwrap.
    let probe = w.migrated_probe(0);
    let sim = w
        .svm
        .simulate_transaction(probe)
        .expect("the probe migrated sell simulates");
    let net = sim_token_balance(&sim.post_accounts, &w.wsol_ata);
    assert!(net > 0, "the probe must produce a positive quote payout");
    record("e2e/T-M1/quote", &format!("base_in={B} net_quote={net}"));

    let tx = w.migrated_sell(0, net, None);
    let size = tx_bytes(&tx);
    record(
        "e2e/T-M1/size",
        &format!(
            "bytes={size} keys={} instructions=7 (extend_account omitted)",
            tx.message.static_account_keys().len()
        ),
    );
    assert!(size <= MTU, "T-M1 is {size} bytes, over the {MTU}-byte limit");

    let hot_before = balance(&w.svm, &w.hot.pubkey());
    let tip_before = balance(&w.svm, &w.tip);
    let meta = w.svm.send_transaction(tx).expect("T-M1 lands");
    record(
        "e2e/T-M1/tx",
        &format!("cu={} fee={} size={size}", meta.compute_units_consumed, meta.fee),
    );
    record("e2e/T-M1/inner_create_idempotent", &format!("{:?}", inner_prefixes(&meta, 2)));
    record("e2e/T-M1/inner_sell_keep_amm", &format!("{:?}", inner_prefixes(&meta, 3)));
    assert!(
        meta.compute_units_consumed <= CU_LIMIT_AMM_SELL as u64,
        "the migrated sell consumed {} CU against a {CU_LIMIT_AMM_SELL} limit",
        meta.compute_units_consumed
    );
    assert_eq!(meta.fee, expected_fee(1, CU_PRICE, CU_LIMIT_AMM_SELL), "fee identity");
    assert!(
        inner_count(&meta, 3) > 1,
        "PumpSwap's own inner instructions are missing: {:?}",
        inner_prefixes(&meta, 3)
    );

    // Both accounts are gone and the payout is plain lamports on `hot`.
    assert!(is_closed(&w.svm, &w.wsol_ata), "the WSOL ATA was closed by ix4");
    assert!(is_closed(&w.svm, &w.seeded), "the seeded base account was closed by ix5");
    let delta = balance(&w.svm, &w.hot.pubkey()) as i128 - hot_before as i128;
    record(
        "e2e/T-M1/lamports",
        &format!(
            "delta={delta} = net={net} + base_rent={} − fee={} − tip={TIP_SELL}",
            rent_exempt(182),
            meta.fee
        ),
    );
    assert_eq!(
        delta,
        net as i128 + rent_exempt(182) as i128 - meta.fee as i128 - TIP_SELL as i128,
        "hot receives the unwrapped quote plus the base account's rent, less fee and tip"
    );
    assert_eq!(balance(&w.svm, &w.tip) - tip_before, TIP_SELL);

    // A second copy after the winner: 214, never a panic.
    w.svm.expire_blockhash();
    let late = w.migrated_sell(0, 0, None);
    let failed = w.svm.send_transaction(late).expect_err("a copy after the winner");
    assert_no_panic(&failed.err, "T-M1 214");
    assert_custom(&failed.err, 3, code::TOKEN_ACCOUNT_ABSENT, "a copy after the close is 214");

    // 6004 is the AMM's 6003: one lamport above the payout, at OUR index 3, on a fresh pool.
    let mut w2 = amm_world(false);
    let greedy = w2.migrated_sell(0, net + 1, None);
    let failed = w2.svm.send_transaction(greedy).expect_err("min_quote_out = net + 1");
    assert_no_panic(&failed.err, "T-M1 6004");
    assert_custom(&failed.err, 3, code::AMM_EXCEEDED_SLIPPAGE, "min_quote_out above the payout");
    assert!(
        w2.svm.get_account(&w2.wsol_ata).is_none(),
        "a failed migrated sell rolls the idempotent ATA back"
    );
    assert_eq!(token_balance_of(&w2.svm, &w2.seeded), B, "…and the position is intact");
}

/// The other half of "ix3 is unconditional": with the WSOL ATA ALREADY there,
/// `CreateIdempotent` is a no-op and the same template lands unchanged — the index map does
/// not move and the race of review finding B3 cannot happen.
#[test]
fn t_m1_existing_wsol_ata_and_keep_k() {
    let mut w = amm_world(true);
    assert!(w.svm.get_account(&w.wsol_ata).is_some(), "the WSOL ATA starts present");

    let probe = w.migrated_probe(0);
    let sim = w
        .svm
        .simulate_transaction(probe)
        .expect("probe with an existing ATA");
    let net = sim_token_balance(&sim.post_accounts, &w.wsol_ata);
    assert!(net > 0);

    let hot_before = balance(&w.svm, &w.hot.pubkey());
    let wsol_rent_before = balance(&w.svm, &w.wsol_ata);
    let tx = w.migrated_sell(0, net, None);
    let size = tx_bytes(&tx);
    let meta = w
        .svm
        .send_transaction(tx)
        .expect("the template lands with the ATA already present");
    record(
        "e2e/T-M1/existing_ata",
        &format!("bytes={size} cu={} net={net}", meta.compute_units_consumed),
    );
    assert!(is_closed(&w.svm, &w.wsol_ata));
    assert!(is_closed(&w.svm, &w.seeded));
    let delta = balance(&w.svm, &w.hot.pubkey()) as i128 - hot_before as i128;
    assert_eq!(
        delta,
        net as i128 + rent_exempt(182) as i128 + wsol_rent_before as i128
            - meta.fee as i128
            - TIP_SELL as i128,
        "with the ATA pre-existing, its rent comes back to hot as well"
    );

    // keep K: the base account survives with exactly K and ix5 is omitted.
    let mut w = amm_world(true);
    let keep = B / 2;
    let tx = w.migrated_sell(keep, 0, None);
    let meta = w.svm.send_transaction(tx).expect("keep K migrated sell");
    assert_eq!(token_balance_of(&w.svm, &w.seeded), keep, "keep K leaves exactly K");
    assert!(is_closed(&w.svm, &w.wsol_ata), "the WSOL ATA is closed on every migrated sell");
    record(
        "e2e/T-M1/keep_k",
        &format!("keep={keep} cu={}", meta.compute_units_consumed),
    );
}

/// **T-M1b** — the same trade as a top-level `PumpSwap.sell` with an explicit amount, our
/// program absent from the transaction: the same payout.
#[test]
fn t_m1b_program_free_twin() {
    let a = amm_world(false);
    let probe = a.migrated_probe(0);
    let sim = a.svm.simulate_transaction(probe).expect("probe through 0x03");
    let through_program = sim_token_balance(&sim.post_accounts, &a.wsol_ata);
    assert!(through_program > 0);

    let mut b = amm_world(false);
    let tx = b.program_free_sell(B, 0);
    let size = tx_bytes(&tx);
    assert!(
        !tx.message.static_account_keys().contains(&EXECUTOR),
        "the program-free twin must not name our program"
    );
    let hot_before = balance(&b.svm, &b.hot.pubkey());
    let meta = b.svm.send_transaction(tx).expect("T-M1b lands");
    record(
        "e2e/T-M1b/tx",
        &format!("bytes={size} cu={} fee={}", meta.compute_units_consumed, meta.fee),
    );
    assert!(size <= MTU, "T-M1b is {size} bytes");
    assert!(is_closed(&b.svm, &b.wsol_ata));
    assert!(is_closed(&b.svm, &b.seeded));

    let delta = balance(&b.svm, &b.hot.pubkey()) as i128 - hot_before as i128;
    let payout = delta + meta.fee as i128 + TIP_SELL as i128 - rent_exempt(182) as i128;
    record(
        "e2e/T-M1b/payout",
        &format!("through_0x03={through_program} program_free={payout}"),
    );
    assert_eq!(
        payout, through_program as i128,
        "the program-free twin pays exactly what 0x03 pays"
    );
}

/// **T-M2 at transaction level** — the codes that exist to stop `0x03` selling the wrong
/// asset, each at the instruction index the bot's error map expects (3: the `sell_keep_amm`
/// slot of §7.3 with `extend_account` omitted).
#[test]
fn t_m2_error_cases_at_transaction_level() {
    let mut w = amm_world(false);
    let base = w.amm_keys().metas();
    let misc = Fixture::load("misc.json");

    // 224: index 16 is not PumpSwap.
    for (name, wrong) in [("pump.fun", PUMP), ("the fee program", PFEE), ("system", SYSTEM)] {
        let mut metas = base.clone();
        metas[16] = AccountMeta::new_readonly(wrong, false);
        let tx = w.migrated_sell(0, 0, Some(metas));
        let failed = w.svm.send_transaction(tx).unwrap_err();
        assert_no_panic(&failed.err, "T-M2 224");
        assert_custom(&failed.err, 3, code::WRONG_AMM_PROGRAM, &format!("index 16 = {name}"));
    }

    // 222: index 1 is not a signer.
    {
        let mut metas = base.clone();
        metas[1] = AccountMeta::new(Pubkey::new_from_array([0x21; 32]), false);
        let tx = w.migrated_sell(0, 0, Some(metas));
        let failed = w.svm.send_transaction(tx).unwrap_err();
        assert_no_panic(&failed.err, "T-M2 222");
        assert_custom(&failed.err, 3, code::MISSING_SIGNATURE, "index 1 not a signer");
    }

    // 225: the inverted pool — base_mint is WSOL, on which `sell(base_in)` BUYS the token.
    {
        let mut metas = base.clone();
        metas[3] = AccountMeta::new_readonly(WSOL, false);
        let tx = w.migrated_sell(0, 0, Some(metas));
        let failed = w.svm.send_transaction(tx).unwrap_err();
        assert_no_panic(&failed.err, "T-M2 225");
        assert_custom(&failed.err, 3, code::BASE_MINT_IS_WSOL, "index 3 = WSOL");
        assert_eq!(inner_count(&failed.meta, 3), 0, "225 never reaches the AMM");
    }

    // 226: a non-WSOL quote — the payout would land in USDC, priced with a lamport floor.
    for (name, mint) in [
        ("USDC", misc.key("usdc_mint")),
        ("the base mint itself", w.f.key("base_mint")),
        ("the system program", SYSTEM),
    ] {
        let mut metas = base.clone();
        metas[4] = AccountMeta::new_readonly(mint, false);
        let tx = w.migrated_sell(0, 0, Some(metas));
        let failed = w.svm.send_transaction(tx).unwrap_err();
        assert_no_panic(&failed.err, "T-M2 226");
        assert_custom(&failed.err, 3, code::QUOTE_MINT_NOT_WSOL, &format!("index 4 = {name}"));
        assert_eq!(inner_count(&failed.meta, 3), 0, "226 never reaches the AMM");
    }

    // Nothing any of them did survived: no ATA, no tip, the position untouched.
    assert!(w.svm.get_account(&w.wsol_ata).is_none(), "no failing case created the WSOL ATA");
    assert_eq!(balance(&w.svm, &w.tip), rent_exempt(0), "no failing case paid a tip");
    assert_eq!(token_balance_of(&w.svm, &w.seeded), B, "no failing case touched the position");
    record(
        "e2e/T-M2/indices",
        "224/222/225/226 all at instruction index 3 (§7.3 with extend_account omitted)",
    );
}

// ================================================================== golden template vectors
//
// bot/SPEC.md §10.5: `dump_template_vectors` (ignored; run on demand) builds every bot
// template with FIXED inputs through the same builders the passing tests above use, executes
// each one in LiteSVM, and writes `results/template_vectors.json`.  The bot's test
// `templates_equal_harness_vectors` asserts byte equality of `unsigned_message_hex` and
// equality of `index_map` per vector.  Nothing here moves real SOL.
//
//   cd program/svm-tests && nice -n 10 cargo test --jobs 1 --features e2e --test e2e -- \
//     --ignored dump_template_vectors --test-threads=1

/// The fixed inputs (bot/SPEC.md §10.5; the W-B 1a task text).  Money-shaped values here are
/// TEST inputs, not the engine's: the bot reads its own from the engine JSON and the config.
mod vec_in {
    /// `Intent.seed`: 12 characters (SPEC_CORE §7.1 ix4's 104-byte payload).
    pub const SEED: &str = "000000000001";
    /// The nonce account = `create_with_seed(hot, "nonce0", System)` (bot/SPEC.md §6.7).
    pub const NONCE_SEED: &str = "nonce0";
    /// The durable nonce written into the account's bytes 40..72 (`nonce_hash`, this file).
    pub const NONCE_VALUE: [u8; 32] = [0x11; 32];
    pub const TIP_ACCOUNT: [u8; 32] = [0x7A; 32];
    /// Tips: buy 1,100,000 / sell 1,000,000 (bot/facts/templates.md:31).
    pub const TIP_BUY: u64 = 1_100_000;
    pub const TIP_SELL: u64 = 1_000_000;
    /// CU limits to request (bot/facts/templates.md:30 = SPEC_CORE §6 × 1.33); SWEEP 50,000
    /// (bot/SPEC.md §6.1).
    pub const CU_BUY: u32 = 105_000;
    pub const CU_SELL: u32 = 81_000;
    pub const CU_AMM_SELL: u32 = 127_000;
    pub const CU_SWEEP: u32 = 50_000;
    /// `CuPrice` micro-lamports per CU (0: the engine's absolute priority fee is 0 today,
    /// bot/SPEC.md §6.1).  On v1 the absolute fee itself, also 0.
    pub const CU_PRICE: u64 = 0;
    pub const PRIORITY_FEE_V1: u64 = 0;
    pub const KEEP_K: u64 = 1_000_000;
    /// `deadline_slot = trigger_slot + 8` (SPEC_CORE §7.1).
    pub const DEADLINE_OFFSET: u64 = 8;
    /// v1 `loaded_accounts_data_size_limit`: the value `t_b1_v1_envelope` uses (64 MiB).
    /// [design] a fixed input for the vector; the bot computes its own live value per
    /// bot/SPEC.md §6.1 and the equality test passes this one.
    pub const LOADED_DATA_LIMIT: u32 = 64 * 1024 * 1024;
    pub const TRACKED_WALLET: [u8; 32] = [0x21; 32];
    pub const TRACKED_TA: [u8; 32] = [0x22; 32];
    pub const TRACKED_BALANCE: u64 = 1_000_000;
    pub const TRACKED_MIN: u64 = 1;
    /// A on the two open curves (= `t_s1_twins`).
    pub const SELL_BALANCE: u64 = 5_000_000_000_000;
    /// 1e12 on the cashback curve: payout ≈ 28M lamports against 126.8M of real reserves.
    pub const CASHBACK_SELL_BALANCE: u64 = 1_000_000_000_000;
    /// The migrated position on the 301-byte pool (= `B`).
    pub const AMM_BALANCE: u64 = 5_000_000_000_000;
    /// Tiny sales tried in order on the 245-byte pool (quote depth 49,520 lamports; ≤ 1,000
    /// units is 6053, `cu.md:39-40`); the first whose probe pays ≥ 1 lamport is the vector.
    pub const AMM_SHORT_CANDIDATES: [u64; 4] = [100_000, 200_000, 300_000, 400_000];
    pub const AMM_SHORT_MIN_QUOTE_OUT: u64 = 1;
    pub const LEGACY_FIXTURE: &str = "curve_26qm8f8znEwnr4ShayDj4JrXnT4H4BngwedJAWNdmYXJ.json";
    pub const CASHBACK_FIXTURE: &str =
        "curve_cashback_EuorDTUinx8eWQjLbpFtqiGR7P83LFP86AR3TrYppump.json";
    pub const AMM_FIXTURE: &str = "amm_hb7QGttC8sXSQVAymn7aRdtbN3kdDwbQyihtHiipump.json";
    pub const AMM_SHORT_FIXTURE: &str =
        "amm_short_1sWPLSZ3DUgwTe2Q12Vf1V9WcCyomvxptbrRd8JP57V.json";
}

use litesvm::types::FailedTransactionMetadata;
use serde_json::{json, Value};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The exact wire bytes: `short_vec<Signature>` ‖ message (what `tx_bytes` counts).
fn wire_bytes(tx: &VersionedTransaction) -> Vec<u8> {
    let n = tx.signatures.len();
    assert!(n < 0x80, "one-byte short_vec prefix");
    let mut out = Vec::with_capacity(1 + 64 * n + 1_232);
    out.push(n as u8);
    for s in &tx.signatures {
        out.extend_from_slice(s.as_ref());
    }
    out.extend_from_slice(&tx.message.serialize());
    out
}

/// `[[pubkey, writable, signer], …]` in message order, from the header (the wire's own
/// flags: signed-writable, signed-readonly, unsigned-writable, unsigned-readonly).
fn message_accounts(tx: &VersionedTransaction) -> Value {
    let h = tx.message.header();
    let keys = tx.message.static_account_keys();
    let n = keys.len();
    let nrs = h.num_required_signatures as usize;
    let nros = h.num_readonly_signed_accounts as usize;
    let nrou = h.num_readonly_unsigned_accounts as usize;
    Value::Array(
        keys.iter()
            .enumerate()
            .map(|(i, k)| {
                let signer = i < nrs;
                let writable = if signer { i < nrs - nros } else { i < n - nrou };
                json!([k.to_string(), writable, signer])
            })
            .collect(),
    )
}

fn executed_json(r: &Result<TransactionMetadata, FailedTransactionMetadata>) -> Value {
    match r {
        Ok(m) => json!({ "ok": true, "cu": m.compute_units_consumed, "err": Value::Null }),
        Err(e) => json!({
            "ok": false,
            "cu": e.meta.compute_units_consumed,
            "err": format!("{:?}", e.err),
        }),
    }
}

fn check(problems: &mut Vec<String>, cond: bool, what: String) {
    if !cond {
        problems.push(what);
    }
}

/// `executed_json` plus the post-execution checks that failed (empty = as expected).
fn executed_with(
    r: &Result<TransactionMetadata, FailedTransactionMetadata>,
    problems: &[String],
) -> Value {
    let mut v = executed_json(r);
    v["checks_failed"] = json!(problems);
    v
}

/// The `inputs` object with every key of the schema present (null where the template has
/// no such input), then the per-vector values.
fn inputs(values: Vec<(&str, Value)>) -> Value {
    const KEYS: [&str; 26] = [
        "mint", "seeded", "nonce_account", "nonce_value_hex", "seed", "deadline_slot",
        "tracked_min", "tracked_wallet", "tracked_token_account", "sol_in", "min_tokens_out",
        "keep", "min_sol_out", "min_quote_out", "amount", "cu_limit", "cu_price", "tip_lamports",
        "tip_account", "rent_lamports", "space", "token_program", "fee_recipient",
        "buyback_fee_recipient", "loaded_accounts_data_size_limit", "recent_blockhash_hex",
    ];
    let mut m = serde_json::Map::new();
    for k in KEYS {
        m.insert(k.to_string(), Value::Null);
    }
    for (k, v) in values {
        m.insert(k.to_string(), v);
    }
    Value::Object(m)
}

#[allow(clippy::too_many_arguments)]
fn vector_json(
    name: &str,
    template: &str,
    envelope: &str,
    lane: &str,
    fixture_file: &str,
    slot: u64,
    hot: &Pubkey,
    tx: &VersionedTransaction,
    ixs: &[Instruction],
    roles: &[&str],
    inputs: Value,
    expected: Value,
    executed: Value,
) -> Value {
    assert_eq!(ixs.len(), roles.len(), "{name}: one role per instruction");
    assert_eq!(tx.message.instructions().len(), ixs.len(), "{name}: compiled count");
    let unsigned = tx.message.serialize();
    let wire = wire_bytes(tx);
    assert!(wire.len() <= MTU, "{name}: {} bytes over the MTU", wire.len());
    if envelope == "v1" {
        assert_eq!(unsigned[0], 0x81, "{name}: the v1 prefix byte");
    }
    json!({
        "name": name,
        "template": template,
        "envelope": envelope,
        "lane": lane,
        "fixture_file": fixture_file,
        "slot": slot,
        "hot": hot.to_string(),
        "unsigned_message_hex": hex(&unsigned),
        "signed_tx_hex": hex(&wire),
        "wire_bytes": wire.len(),
        "index_map": roles.iter().enumerate().map(|(i, r)| json!([r, i])).collect::<Vec<_>>(),
        "accounts": message_accounts(tx),
        "data_by_role": roles.iter().zip(ixs).map(|(r, ix)| json!([r, hex(&ix.data)])).collect::<Vec<_>>(),
        "inputs": inputs,
        "expected": expected,
        "executed": executed,
    })
}

/// The tip account of every vector: `[0x7A; 32]`, pre-funded to rent exemption like the
/// worlds' own `[0x7D; 32]`.
fn seed_vector_tip(svm: &mut LiteSVM) -> Pubkey {
    let tip = Pubkey::new_from_array(vec_in::TIP_ACCOUNT);
    svm.set_account(
        tip,
        Account {
            lamports: rent_exempt(0),
            data: Vec::new(),
            owner: SYSTEM,
            executable: false,
            rent_epoch: 0,
        },
    )
    .unwrap();
    tip
}

/// The vectors' nonce: `create_with_seed(hot, "nonce0", System)`, created by the real
/// System program (`create_nonce_account_with_seed`), then its durable nonce at bytes
/// 40..72 overwritten with the fixed `NONCE_VALUE` so the signed bytes are reproducible.
/// The runtime validates a nonce transaction by `recent_blockhash == bytes 40..72`
/// (`nonce_hash`, this file), so the fixed value is as good as a derived one.
fn fixed_nonce(svm: &mut LiteSVM, hot: &Keypair) -> Nonce {
    let key = Pubkey::create_with_seed(&hot.pubkey(), vec_in::NONCE_SEED, &SYSTEM).unwrap();
    let ixs = solana_system_interface::instruction::create_nonce_account_with_seed(
        &hot.pubkey(),
        &key,
        &hot.pubkey(),
        vec_in::NONCE_SEED,
        &hot.pubkey(),
        rent_exempt(80),
    );
    svm.send_transaction(legacy_tx(&ixs, hot, svm.latest_blockhash()))
        .expect("nonce account created with seed");
    let mut account = svm.get_account(&key).expect("nonce account");
    assert_eq!(account.data.len(), 80, "nonce account is 80 bytes");
    account.data[40..72].copy_from_slice(&vec_in::NONCE_VALUE);
    svm.set_account(key, account).unwrap();
    let hash = nonce_hash(svm, &key);
    assert_eq!(hash.to_bytes(), vec_in::NONCE_VALUE, "the fixed nonce value is in place");
    Nonce { key, hash }
}

fn fixture_curve(f: &Fixture) -> (u128, u128) {
    (
        f.u64_at(&["curve_state", "virtual_sol_reserves"]) as u128,
        f.u64_at(&["curve_state", "virtual_token_reserves"]) as u128,
    )
}

/// One BUY vector: legacy or v1, guard with the three accounts (`tracked_min` 1) or none
/// (`tracked_min` 0), on the fixture's curve at its slot.
fn buy_vector(name: &str, fixture_file: &str, v1_envelope: bool, with_accounts: bool) -> (Value, bool) {
    let CurveWorld { mut svm, f, token_program, hot, tip: _, slot } = curve_world_for(fixture_file);
    let tip = seed_vector_tip(&mut svm);
    let nonce = fixed_nonce(&mut svm, &hot);
    let deadline = slot + vec_in::DEADLINE_OFFSET;
    let tracked = Pubkey::new_from_array(vec_in::TRACKED_WALLET);
    let tracked_ta = Pubkey::new_from_array(vec_in::TRACKED_TA);
    let (guard_accounts, tracked_min) = if with_accounts {
        svm.set_account(
            tracked_ta,
            token_account(&f.key("mint"), &tracked, vec_in::TRACKED_BALANCE, &token_program),
        )
        .unwrap();
        (
            vec![
                AccountMeta::new_readonly(f.key("mint"), false),
                AccountMeta::new_readonly(tracked, false),
                AccountMeta::new_readonly(tracked_ta, false),
            ],
            vec_in::TRACKED_MIN,
        )
    } else {
        (vec![], 0)
    };
    let params = BuyParams {
        seed: vec_in::SEED,
        cu_limit: vec_in::CU_BUY,
        cu_price: vec_in::CU_PRICE,
        tip_lamports: vec_in::TIP_BUY,
    };
    let config = v1::TransactionConfig::empty()
        .with_compute_unit_limit(vec_in::CU_BUY)
        .with_priority_fee(vec_in::PRIORITY_FEE_V1)
        .with_loaded_accounts_data_size_limit(vec_in::LOADED_DATA_LIMIT);
    let sign = |ixs: &[Instruction]| {
        if v1_envelope {
            v1_tx(ixs, &hot, nonce.hash, config)
        } else {
            legacy_tx(ixs, &hot, nonce.hash)
        }
    };

    // The fill, asked of pump itself, and pinned to the IDL formula (as T-B1 does).
    let probe = build_buy_with(
        &f, token_program, &hot, &nonce, deadline, tracked_min, guard_accounts.clone(), 1, tip,
        !v1_envelope, &params,
    );
    let sim = svm.simulate_transaction(sign(&probe.ixs)).expect("the probe buy simulates");
    let ev = trade_event(&sim.meta).expect("TradeEvent on the probe buy");
    let quote = ev.token_amount;
    let (vsr, vtr) = fixture_curve(&f);
    let formula = buy_quote(
        SOL_IN as u128, vsr, vtr, ev.fee_basis_points as u128, ev.creator_fee_basis_points as u128,
    );
    assert_eq!(formula, quote as u128, "{name}: IDL quote == pump's fill");

    let buy = build_buy_with(
        &f, token_program, &hot, &nonce, deadline, tracked_min, guard_accounts, quote, tip,
        !v1_envelope, &params,
    );
    let tx = sign(&buy.ixs);
    let roles: Vec<&str> = if v1_envelope {
        vec!["AdvanceNonce", "Guard", "CreateSeed", "Init3", "Buy", "Tip"]
    } else {
        vec!["AdvanceNonce", "CuLimit", "CuPrice", "Guard", "CreateSeed", "Init3", "Buy", "Tip"]
    };
    let result = svm.send_transaction(tx.clone());
    let mut problems = Vec::new();
    if result.is_ok() {
        let filled = token_balance_of(&svm, &buy.seeded);
        check(&mut problems, filled == quote, format!("fill {filled} != quote {quote}"));
    }
    let executed = executed_with(&result, &problems);
    let ok = result.is_ok() && problems.is_empty();
    let space = seeded_space(&token_program);
    let v = vector_json(
        name,
        "BUY",
        if v1_envelope { "v1" } else { "legacy" },
        "nonce",
        fixture_file,
        slot,
        &hot.pubkey(),
        &tx,
        &buy.ixs,
        &roles,
        inputs(vec![
            ("mint", json!(f.key("mint").to_string())),
            ("seeded", json!(buy.seeded.to_string())),
            ("nonce_account", json!(nonce.key.to_string())),
            ("nonce_value_hex", json!(hex(&vec_in::NONCE_VALUE))),
            ("recent_blockhash_hex", json!(hex(&vec_in::NONCE_VALUE))),
            ("seed", json!(vec_in::SEED)),
            ("deadline_slot", json!(deadline)),
            ("tracked_min", json!(tracked_min)),
            ("tracked_wallet", if with_accounts { json!(tracked.to_string()) } else { Value::Null }),
            ("tracked_token_account", if with_accounts { json!(tracked_ta.to_string()) } else { Value::Null }),
            ("tracked_balance", if with_accounts { json!(vec_in::TRACKED_BALANCE) } else { Value::Null }),
            ("sol_in", json!(SOL_IN)),
            ("min_tokens_out", json!(quote)),
            ("cu_limit", json!(vec_in::CU_BUY)),
            ("cu_price", json!(vec_in::CU_PRICE)),
            ("priority_fee_lamports", json!(vec_in::PRIORITY_FEE_V1)),
            ("tip_lamports", json!(vec_in::TIP_BUY)),
            ("tip_account", json!(tip.to_string())),
            ("rent_lamports", json!(rent_exempt(space))),
            ("space", json!(space)),
            ("token_program", json!(token_program.to_string())),
            ("fee_recipient", json!(f.key(&format!("fee_recipient_{FEE_RECIPIENT_INDEX}")).to_string())),
            ("buyback_fee_recipient", json!(f.key(&format!("buyback_fee_recipient_{BUYBACK_INDEX}")).to_string())),
            ("user_volume_accumulator", json!(buy.uva.to_string())),
            ("loaded_accounts_data_size_limit", if v1_envelope { json!(vec_in::LOADED_DATA_LIMIT) } else { Value::Null }),
            ("virtual_sol_reserves", json!(vsr as u64)),
            ("virtual_token_reserves", json!(vtr as u64)),
            ("protocol_fee_bps", json!(ev.fee_basis_points)),
            ("creator_fee_bps", json!(ev.creator_fee_basis_points)),
        ]),
        json!({ "fill_tokens": quote }),
        executed,
    );
    record(
        &format!("e2e/vectors/{name}"),
        &format!("bytes={} ok={ok} fill={quote} problems={problems:?}", v["wire_bytes"]),
    );
    (v, ok)
}

/// One curve SELL vector — `sell_keep` (or the FALLBACK's top-level `PUMP.sell` with the
/// explicit amount) on a position seeded directly with `balance`, as `t_s1_twins` does.
#[allow(clippy::too_many_arguments)]
fn sell_vector(
    name: &str,
    fixture_file: &str,
    balance: u64,
    keep: u64,
    close: bool,
    cashback: bool,
    fallback: bool,
) -> (Value, bool) {
    let CurveWorld { mut svm, f, token_program, hot, tip: _, slot } = curve_world_for(fixture_file);
    let tip = seed_vector_tip(&mut svm);
    let seeded = Pubkey::create_with_seed(&hot.pubkey(), vec_in::SEED, &token_program).unwrap();
    svm.set_account(seeded, token_account(&f.key("mint"), &hot.pubkey(), balance, &token_program))
        .unwrap();
    let (uva, _) =
        Pubkey::find_program_address(&[b"user_volume_accumulator", hot.pubkey().as_ref()], &PUMP);
    let mut metas = sell_metas(&f, token_program, seeded, hot.pubkey());
    if cashback {
        // SPEC_CORE §4: 17 accounts on a cashback coin — OUR user_volume_accumulator (w)
        // at 14, bonding_curve_v2 / buyback shifted to 15 / 16.
        assert_eq!(f.u64_at(&["curve_state", "is_cashback_coin"]), 1, "{name}: cashback fixture");
        metas.insert(14, AccountMeta::new(uva, false));
        assert_eq!(metas.len(), 17);
    }
    let amount = balance - keep;

    // pump's net for `amount`, from a probe (keep, min 0, no close), pinned to the lib formula.
    let probe_sell = Instruction {
        program_id: EXECUTOR,
        accounts: metas.clone(),
        data: ix_data(OP_SELL_KEEP, keep, 0),
    };
    let probe_ixs = sell_ixs(
        token_program, hot.pubkey(), seeded, tip, probe_sell, false, vec_in::CU_SELL,
        vec_in::CU_PRICE, vec_in::TIP_SELL,
    );
    let hot_pre_probe = balance_of(&svm, &hot.pubkey());
    let sim = svm
        .simulate_transaction(legacy_tx(&probe_ixs, &hot, svm.latest_blockhash()))
        .expect("the probe sell simulates");
    let sev = trade_event(&sim.meta).expect("TradeEvent on the probe sell");
    assert!(!sev.is_buy);
    assert_eq!(sev.token_amount, amount, "{name}: the probe sells balance − keep");
    let event_net = sev.net();
    let (vsr, vtr) = fixture_curve(&f);
    let net_formula = curve_net(
        curve_sell_gross(vsr, vtr, amount as u128),
        sev.fee_basis_points as u128,
        sev.creator_fee_basis_points as u128,
    );
    assert_eq!(net_formula, event_net as u128, "{name}: lib net formula == pump's event net");
    // What hot is actually PAID (the probe has no close: delta + fee + tip), and the event's
    // cashback fields — on a cashback coin the two nets differ (measured here).
    let hot_post_probe = sim
        .post_accounts
        .iter()
        .find(|(k, _)| *k == hot.pubkey())
        .map(|(_, a)| a.lamports())
        .expect("hot in the probe's post accounts");
    let paid_lamports = (hot_post_probe as i128 - hot_pre_probe as i128 + sim.meta.fee as i128
        + vec_in::TIP_SELL as i128) as u64;
    let event_cashback = sim
        .meta
        .inner_instructions
        .iter()
        .flatten()
        .find_map(|ii| trade_event_cashback(&ii.instruction.data));
    // Where pump compares `min_sol_output` on a cashback coin: at the event net it is 6003
    // (measured); try `event_net − cashback` and one above it, and floor the vector on the
    // highest that lands.  On a non-cashback coin the three coincide.
    let floor_probe = |min: u64| -> bool {
        let ix = Instruction {
            program_id: EXECUTOR,
            accounts: metas.clone(),
            data: ix_data(OP_SELL_KEEP, keep, min),
        };
        let ixs = sell_ixs(
            token_program, hot.pubkey(), seeded, tip, ix, false, vec_in::CU_SELL,
            vec_in::CU_PRICE, vec_in::TIP_SELL,
        );
        svm.simulate_transaction(legacy_tx(&ixs, &hot, svm.latest_blockhash())).is_ok()
    };
    let cb = event_cashback.map(|(_, c)| c).unwrap_or(0);
    let floor_verdicts = [event_net, event_net - cb + 1, event_net - cb, paid_lamports]
        .map(|m| (m, floor_probe(m)));
    let net = floor_verdicts
        .iter()
        .filter(|(_, ok)| *ok)
        .map(|(m, _)| *m)
        .max()
        .expect("some floor lands");

    let sell = if fallback {
        // bot/SPEC.md §6.1 FALLBACK: `33e685a4017f83ad ‖ amount ‖ min_sol_output`, the
        // same 16/17 accounts, close iff amount == the confirmed balance.
        let mut data = Vec::with_capacity(24);
        data.extend_from_slice(&SELL_DISC);
        data.extend_from_slice(&amount.to_le_bytes());
        data.extend_from_slice(&net.to_le_bytes());
        Instruction { program_id: PUMP, accounts: metas, data }
    } else {
        Instruction {
            program_id: EXECUTOR,
            accounts: metas,
            data: ix_data(OP_SELL_KEEP, keep, net),
        }
    };
    let ixs = sell_ixs(
        token_program, hot.pubkey(), seeded, tip, sell, close, vec_in::CU_SELL, vec_in::CU_PRICE,
        vec_in::TIP_SELL,
    );
    let blockhash = svm.latest_blockhash();
    let tx = legacy_tx(&ixs, &hot, blockhash);
    let mut roles = vec!["CuLimit", "CuPrice", if fallback { "PumpSell" } else { "SellKeep" }];
    if close {
        roles.push("Close");
    }
    roles.push("Tip");

    let hot_before = balance_of(&svm, &hot.pubkey());
    let result = svm.send_transaction(tx.clone());
    let mut problems = Vec::new();
    if let Ok(meta) = &result {
        let paid = trade_event(meta).map(|ev| ev.net());
        let left = token_balance_of(&svm, &seeded);
        let closed = is_closed(&svm, &seeded);
        let delta = balance_of(&svm, &hot.pubkey()) as i128 - hot_before as i128;
        let rent_back = if close { rent_exempt(seeded_space(&token_program)) as i128 } else { 0 };
        let expected_delta = paid_lamports as i128 + rent_back - meta.fee as i128 - vec_in::TIP_SELL as i128;
        check(&mut problems, paid == Some(event_net), format!("event net {paid:?} != {event_net}"));
        check(&mut problems, left == keep, format!("left {left} != keep {keep}"));
        check(&mut problems, closed == close, format!("closed {closed} != close {close}"));
        check(&mut problems, delta == expected_delta, format!("hot delta {delta} != {expected_delta}"));
    }
    let executed = executed_with(&result, &problems);
    let ok = result.is_ok() && problems.is_empty();
    let v = vector_json(
        name,
        if fallback { "FALLBACK" } else { "SELL" },
        "legacy",
        "blockhash",
        fixture_file,
        slot,
        &hot.pubkey(),
        &tx,
        &ixs,
        &roles,
        inputs(vec![
            ("mint", json!(f.key("mint").to_string())),
            ("seeded", json!(seeded.to_string())),
            ("seed", json!(vec_in::SEED)),
            ("recent_blockhash_hex", json!(hex(&blockhash.to_bytes()))),
            ("balance", json!(balance)),
            ("keep", if fallback { Value::Null } else { json!(keep) }),
            ("amount", if fallback { json!(amount) } else { Value::Null }),
            ("min_sol_out", json!(net)),
            ("cu_limit", json!(vec_in::CU_SELL)),
            ("cu_price", json!(vec_in::CU_PRICE)),
            ("tip_lamports", json!(vec_in::TIP_SELL)),
            ("tip_account", json!(tip.to_string())),
            ("space", json!(seeded_space(&token_program))),
            ("rent_lamports", json!(rent_exempt(seeded_space(&token_program)))),
            ("token_program", json!(token_program.to_string())),
            ("fee_recipient", json!(f.key(&format!("fee_recipient_{FEE_RECIPIENT_INDEX}")).to_string())),
            ("buyback_fee_recipient", json!(f.key(&format!("buyback_fee_recipient_{BUYBACK_INDEX}")).to_string())),
            ("user_volume_accumulator", if cashback { json!(uva.to_string()) } else { Value::Null }),
            ("cashback", json!(cashback)),
            ("close", json!(close)),
            ("virtual_sol_reserves", json!(vsr as u64)),
            ("virtual_token_reserves", json!(vtr as u64)),
            ("protocol_fee_bps", json!(sev.fee_basis_points)),
            ("creator_fee_bps", json!(sev.creator_fee_basis_points)),
            ("event_sol_amount", json!(sev.sol_amount)),
            ("event_fee", json!(sev.fee)),
            ("event_creator_fee", json!(sev.creator_fee)),
            ("event_net", json!(event_net)),
            ("event_cashback", json!(event_cashback.map(|(bps, cb)| json!({"bps": bps, "lamports": cb})))),
            ("floor_probes", json!(floor_verdicts.iter().map(|(m, ok)| json!([m, ok])).collect::<Vec<_>>())),
        ]),
        json!({ "payout_lamports": paid_lamports, "event_net": event_net, "min_sol_out": net }),
        executed,
    );
    record(
        &format!("e2e/vectors/{name}"),
        &format!(
            "bytes={} ok={ok} min={net} paid={paid_lamports} event_net={event_net} cashback={event_cashback:?} floors={floor_verdicts:?} amount={amount} problems={problems:?}",
            v["wire_bytes"]
        ),
    );
    (v, ok)
}

fn balance_of(svm: &LiteSVM, key: &Pubkey) -> u64 {
    balance(svm, key)
}

/// `(cashback_fee_basis_points, cashback)` of a TradeEvent (`program/facts/pump_wire.md:109`
/// field order): after `creator_fee` @225 come `track_volume` bool @233, three u64 and an
/// i64 (@234..266), `ix_name` (u32 length ‖ bytes) @266, `mayhem_mode` bool, then the two.
fn trade_event_cashback(data: &[u8]) -> Option<(u64, u64)> {
    if data.len() < 16 + 233 || data[0..8] != EVENT_CPI_TAG || data[8..16] != TRADE_EVENT_DISC {
        return None;
    }
    let name_len = u32::from_le_bytes(data[266..270].try_into().ok()?) as usize;
    let o = 270 + name_len + 1; // past ix_name and mayhem_mode
    if data.len() < o + 16 {
        return None;
    }
    let u = |at: usize| u64::from_le_bytes(data[at..at + 8].try_into().unwrap());
    Some((u(o), u(o + 8)))
}

/// One MIGRATED SELL vector (keep 0) through `0x03`, on `fixture_file` with a position of
/// `base_balance`, in the `extend_account` form iff the pool is shorter than 300 bytes.
/// `Err` = the probe did not pay (the caller tries the next candidate size).
fn amm_vector(
    name: &str,
    fixture_file: &str,
    base_balance: u64,
    min_quote_out: Option<u64>,
) -> Result<(Value, bool), String> {
    let f = Fixture::load(fixture_file);
    let extend = f.account("pool").data.len() < 300; // SPEC_CORE §7.3 ix2, re-read per build
    // [measured, `explore_amm_short_pool`] PumpSwap consumes the `pool_v2` remaining account
    // only when `Pool.coin_creator` (byte 211) is set — the SDK's own rule
    // (`program/facts/spec_evidence.md:169`).  With a default creator the tail is
    // `[buyback (r), buyback_ata (w)]` (23 accounts); passing `pool_v2` there makes the AMM
    // read it as the buyback recipient → 6053 with every recipient.  A pump-graduated pool
    // always carries its creator, so the 24-account form of SPEC_CORE §5 stands for the bot.
    let creator_default = f.json["pool_state"]["coin_creator"].as_str()
        == Some("11111111111111111111111111111111");
    let mut w = amm_world_with(f, false, base_balance, vec_in::SEED);
    w.tip = seed_vector_tip(&mut w.svm);
    let slot = w.f.slot;
    let metas = {
        let mut m = w.amm_keys().metas();
        if creator_default {
            m.remove(21);
        }
        m
    };

    // The AMM's net quote, read from the WSOL account before the unwrap (as T-M1 does):
    // limit · price · [extend] · create_ata · sell_keep_amm, no closes, no tip.
    let probe_ixs: Vec<Instruction> = w
        .migrated_sell_ixs(0, 0, Some(metas.clone()), extend, vec_in::CU_AMM_SELL, vec_in::CU_PRICE)
        .into_iter()
        .take(if extend { 5 } else { 4 })
        .collect();
    let sim = w
        .svm
        .simulate_transaction(legacy_tx(&probe_ixs, &w.hot, w.svm.latest_blockhash()))
        .map_err(|e| format!("probe {base_balance}: {:?}", e.err))?;
    let net = sim_token_balance(&sim.post_accounts, &w.wsol_ata);
    if net == 0 {
        return Err(format!("probe {base_balance}: pays 0"));
    }
    let min_quote = min_quote_out.unwrap_or(net);

    let ixs = w.migrated_sell_ixs(0, min_quote, Some(metas), extend, vec_in::CU_AMM_SELL, vec_in::CU_PRICE);
    let blockhash = w.svm.latest_blockhash();
    let tx = legacy_tx(&ixs, &w.hot, blockhash);
    let mut roles = vec!["CuLimit", "CuPrice"];
    if extend {
        roles.push("ExtendAccount");
    }
    roles.extend(["CreateAta", "SellKeepAmm", "CloseWsol", "Close", "Tip"]);

    let hot_before = balance(&w.svm, &w.hot.pubkey());
    let pool_before = w.svm.get_account(&w.f.key("pool")).map(|a| a.lamports).unwrap_or(0);
    let result = w.svm.send_transaction(tx.clone());
    let mut problems = Vec::new();
    let mut payout_observed = Value::Null;
    if let Ok(meta) = &result {
        let closed = is_closed(&w.svm, &w.wsol_ata) && is_closed(&w.svm, &w.seeded);
        let pool_after = w.svm.get_account(&w.f.key("pool")).map(|a| a.lamports).unwrap_or(0);
        let pool_len = w.svm.get_account(&w.f.key("pool")).map(|a| a.data.len()).unwrap_or(0);
        let delta = balance(&w.svm, &w.hot.pubkey()) as i128 - hot_before as i128;
        // What hot received: delta + fee + tip + the pool's rent top-up − the base rent back.
        let payout = delta + meta.fee as i128 + vec_in::TIP_SELL as i128
            + (pool_after as i128 - pool_before as i128)
            - rent_exempt(182) as i128;
        payout_observed = json!({ "payout_lamports": payout, "pool_len_after": pool_len,
                                  "pool_rent_paid": pool_after as i128 - pool_before as i128 });
        check(&mut problems, closed, "both accounts closed".to_string());
        check(&mut problems, payout == net as i128, format!("payout {payout} != probe net {net}"));
        if extend {
            check(&mut problems, pool_len >= 300, format!("pool still {pool_len} bytes"));
        }
    }
    let executed = executed_with(&result, &problems);
    let ok = result.is_ok() && problems.is_empty();
    let keys = w.amm_keys();
    let v = vector_json(
        name,
        "AMM_SELL",
        "legacy",
        "blockhash",
        fixture_file,
        slot,
        &w.hot.pubkey(),
        &tx,
        &ixs,
        &roles,
        inputs(vec![
            ("mint", json!(keys.base_mint.to_string())),
            ("seeded", json!(w.seeded.to_string())),
            ("seed", json!(vec_in::SEED)),
            ("recent_blockhash_hex", json!(hex(&blockhash.to_bytes()))),
            ("balance", json!(base_balance)),
            ("keep", json!(0)),
            ("min_quote_out", json!(min_quote)),
            ("cu_limit", json!(vec_in::CU_AMM_SELL)),
            ("cu_price", json!(vec_in::CU_PRICE)),
            ("tip_lamports", json!(vec_in::TIP_SELL)),
            ("tip_account", json!(w.tip.to_string())),
            ("space", json!(182)),
            ("rent_lamports", json!(rent_exempt(182))),
            ("token_program", json!(w.base_token_program.to_string())),
            ("quote_token_program", json!(w.quote_token_program.to_string())),
            ("fee_recipient", json!(keys.protocol_fee_recipient.to_string())),
            ("fee_recipient_token_account", json!(keys.protocol_fee_recipient_ta.to_string())),
            ("buyback_fee_recipient", json!(keys.buyback_fee_recipient.to_string())),
            ("buyback_fee_recipient_token_account", json!(keys.buyback_fee_recipient_ta.to_string())),
            ("pool", json!(keys.pool.to_string())),
            ("pool_data_len", json!(w.f.account("pool").data.len())),
            ("extend_account", json!(extend)),
            ("pool_v2_passed", json!(!creator_default)),
            ("coin_creator_default", json!(creator_default)),
            ("sell_keep_amm_accounts", json!(if creator_default { 23 } else { 24 })),
            ("wsol_ata", json!(w.wsol_ata.to_string())),
            ("pool_base_reserve", json!(w.f.u64_at(&["pool_base_reserve", "amount"]))),
            ("pool_quote_reserve", json!(w.f.u64_at(&["pool_quote_reserve", "amount"]))),
        ]),
        json!({ "payout_lamports": net, "observed": payout_observed }),
        executed,
    );
    record(
        &format!("e2e/vectors/{name}"),
        &format!("bytes={} ok={ok} net={net} base_in={base_balance} extend={extend} problems={problems:?}", v["wire_bytes"]),
    );
    Ok((v, ok))
}

/// RECLAIM: `AdvanceNonceAccount` alone with `recent_blockhash = N` (bot/SPEC.md §7.3): it
/// validates only while no copy of the intent has landed, and moves the nonce on.
fn reclaim_vector(name: &str) -> (Value, bool) {
    let CurveWorld { mut svm, hot, slot, .. } = curve_world_for(T22_FIXTURE);
    let nonce = fixed_nonce(&mut svm, &hot);
    let ixs = vec![advance_nonce_ix(&nonce, &hot.pubkey())];
    let tx = legacy_tx(&ixs, &hot, nonce.hash);
    let before = nonce_hash(&svm, &nonce.key);
    let result = svm.send_transaction(tx.clone());
    let mut problems = Vec::new();
    if result.is_ok() {
        let after = nonce_hash(&svm, &nonce.key);
        check(&mut problems, after != before, "the nonce did not advance".to_string());
        // and the same bytes are now dead, at no cost.
        let again = svm.send_transaction(tx.clone());
        check(&mut problems, again.is_err(), "a second copy on the consumed nonce landed".to_string());
    }
    let executed = executed_with(&result, &problems);
    let ok = result.is_ok() && problems.is_empty();
    let v = vector_json(
        name, "RECLAIM", "legacy", "nonce", T22_FIXTURE, slot, &hot.pubkey(), &tx, &ixs,
        &["AdvanceNonce"],
        inputs(vec![
            ("nonce_account", json!(nonce.key.to_string())),
            ("nonce_value_hex", json!(hex(&vec_in::NONCE_VALUE))),
            ("recent_blockhash_hex", json!(hex(&vec_in::NONCE_VALUE))),
        ]),
        json!({ "code": Value::Null, "note": "lands (err null); the nonce value changes; a second copy is BlockhashNotFound" }),
        executed,
    );
    record(&format!("e2e/vectors/{name}"), &format!("bytes={} ok={ok} problems={problems:?}", v["wire_bytes"]));
    (v, ok)
}

/// SWEEP: `CuLimit 50,000 · CloseAccount [seeded (w), hot (w), hot (s)] · tip` on an EMPTY
/// token account the book did not close (bot/SPEC.md §7.5).
fn sweep_vector(name: &str) -> (Value, bool) {
    let CurveWorld { mut svm, f, token_program, hot, tip: _, slot } = curve_world_for(T22_FIXTURE);
    let tip = seed_vector_tip(&mut svm);
    let seeded = Pubkey::create_with_seed(&hot.pubkey(), vec_in::SEED, &token_program).unwrap();
    svm.set_account(seeded, token_account(&f.key("mint"), &hot.pubkey(), 0, &token_program))
        .unwrap();
    let ixs = vec![
        cu_limit_ix(vec_in::CU_SWEEP),
        close_account(token_program, seeded, hot.pubkey(), hot.pubkey()),
        solana_system_interface::instruction::transfer(&hot.pubkey(), &tip, vec_in::TIP_SELL),
    ];
    let blockhash = svm.latest_blockhash();
    let tx = legacy_tx(&ixs, &hot, blockhash);
    let hot_before = balance(&svm, &hot.pubkey());
    let result = svm.send_transaction(tx.clone());
    let mut problems = Vec::new();
    if let Ok(meta) = &result {
        let closed = is_closed(&svm, &seeded);
        let delta = balance(&svm, &hot.pubkey()) as i128 - hot_before as i128;
        let expected = rent_exempt(182) as i128 - meta.fee as i128 - vec_in::TIP_SELL as i128;
        check(&mut problems, closed, "the empty account was not closed".to_string());
        check(&mut problems, delta == expected, format!("hot delta {delta} != {expected}"));
    }
    let executed = executed_with(&result, &problems);
    let ok = result.is_ok() && problems.is_empty();
    let v = vector_json(
        name, "SWEEP", "legacy", "blockhash", T22_FIXTURE, slot, &hot.pubkey(), &tx, &ixs,
        &["CuLimit", "Close", "Tip"],
        inputs(vec![
            ("mint", json!(f.key("mint").to_string())),
            ("seeded", json!(seeded.to_string())),
            ("seed", json!(vec_in::SEED)),
            ("recent_blockhash_hex", json!(hex(&blockhash.to_bytes()))),
            ("cu_limit", json!(vec_in::CU_SWEEP)),
            ("tip_lamports", json!(vec_in::TIP_SELL)),
            ("tip_account", json!(tip.to_string())),
            ("space", json!(seeded_space(&token_program))),
            ("rent_lamports", json!(rent_exempt(seeded_space(&token_program)))),
            ("token_program", json!(token_program.to_string())),
        ]),
        json!({ "code": Value::Null, "note": "lands (err null); the seeded account is closed and its rent returns to hot" }),
        executed,
    );
    record(&format!("e2e/vectors/{name}"), &format!("bytes={} ok={ok} problems={problems:?}", v["wire_bytes"]));
    (v, ok)
}

/// bot/SPEC.md §10.5 — writes `results/template_vectors.json`.  Ignored: run on demand.
#[test]
#[ignore]
fn dump_template_vectors() {
    let mut vectors: Vec<Value> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    let mut push = |(v, ok): (Value, bool), vectors: &mut Vec<Value>| {
        if !ok {
            failed.push(v["name"].as_str().unwrap_or("?").to_string());
        }
        vectors.push(v);
    };

    // BUY × {legacy guard-with-accounts, legacy guard-no-accounts, v1} × {T22, legacy Token}.
    for (tag, file) in [("t22", T22_FIXTURE), ("legacytoken", vec_in::LEGACY_FIXTURE)] {
        push(buy_vector(&format!("buy_legacy_guard_accounts_{tag}"), file, false, true), &mut vectors);
        push(buy_vector(&format!("buy_legacy_guard_noaccounts_{tag}"), file, false, false), &mut vectors);
        push(buy_vector(&format!("buy_v1_{tag}"), file, true, false), &mut vectors);
    }
    // SELL keep 0 + close, keep K (no close), on both open curves.
    for (tag, file) in [("t22", T22_FIXTURE), ("legacytoken", vec_in::LEGACY_FIXTURE)] {
        push(sell_vector(&format!("sell_keep0_close_{tag}"), file, vec_in::SELL_BALANCE, 0, true, false, false), &mut vectors);
        push(sell_vector(&format!("sell_keepk_{tag}"), file, vec_in::SELL_BALANCE, vec_in::KEEP_K, false, false, false), &mut vectors);
    }
    // SELL keep 0 on the cashback coin: 17 accounts, a small position.
    push(sell_vector("sell_keep0_close_cashback", vec_in::CASHBACK_FIXTURE, vec_in::CASHBACK_SELL_BALANCE, 0, true, true, false), &mut vectors);
    // FALLBACK: top-level pump.sell, explicit amount = the whole balance, close.
    push(sell_vector("fallback_pump_sell_t22", T22_FIXTURE, vec_in::SELL_BALANCE, 0, true, false, true), &mut vectors);
    // MIGRATED SELL: the 301-byte pool (no extend) …
    push(
        amm_vector("amm_sell_keep0_hb7q", vec_in::AMM_FIXTURE, vec_in::AMM_BALANCE, None)
            .expect("the 301-byte pool probe pays"),
        &mut vectors,
    );
    // … and the 245-byte pool (extend_account form), the first tiny size whose probe pays.
    let mut short = None;
    let mut tried = Vec::new();
    for b in vec_in::AMM_SHORT_CANDIDATES {
        match amm_vector("amm_sell_keep0_extend_short", vec_in::AMM_SHORT_FIXTURE, b, Some(vec_in::AMM_SHORT_MIN_QUOTE_OUT)) {
            Ok(v) => {
                short = Some(v);
                break;
            }
            Err(e) => tried.push(e),
        }
    }
    record("e2e/vectors/amm_short_candidates", &format!("{tried:?}"));
    push(short.expect("one tiny size pays on the 245-byte pool"), &mut vectors);
    push(reclaim_vector("reclaim_advance_nonce"), &mut vectors);
    push(sweep_vector("sweep_close_empty_t22"), &mut vectors);

    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("results");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("template_vectors.json");
    std::fs::write(&path, serde_json::to_string_pretty(&Value::Array(vectors.clone())).unwrap())
        .unwrap();
    record(
        "e2e/vectors/written",
        &format!("{} vectors -> {}", vectors.len(), path.display()),
    );
    assert!(failed.is_empty(), "vectors that did not execute as expected: {failed:?}");
}

/// Exploration of the 245-byte pool (kept as the evidence for `amm_vector`'s `pool_v2` rule):
/// every (size, buyback recipient) with the 24-account list is 6053; 21/22 accounts are 6058;
/// the 23-account `[…, buyback, buyback_ata]` list (no `pool_v2`, creator default) pays.
#[test]
#[ignore]
fn explore_amm_short_pool() {
    let f0 = Fixture::load(vec_in::AMM_SHORT_FIXTURE);
    let reserve = f0.u64_at(&["pool_base_reserve", "amount"]);
    for b in [100_000u64, reserve, 1_000_000, reserve * 10, 100_000_000, 10_000_000_000] {
        let mut verdicts = Vec::new();
        for i in 0..8usize {
            let f = Fixture::load(vec_in::AMM_SHORT_FIXTURE);
            let w = amm_world_with(f, false, b, vec_in::SEED);
            let mut keys = w.amm_keys();
            keys.buyback_fee_recipient = w.f.key(&format!("buyback_fee_recipient_{i}"));
            keys.buyback_fee_recipient_ta = w.f.key(&format!("buyback_fee_recipient_token_account_{i}"));
            let ixs: Vec<Instruction> = w
                .migrated_sell_ixs(0, 0, Some(keys.metas()), true, vec_in::CU_AMM_SELL, vec_in::CU_PRICE)
                .into_iter()
                .take(5)
                .collect();
            let r = w.svm.simulate_transaction(legacy_tx(&ixs, &w.hot, w.svm.latest_blockhash()));
            match r {
                Ok(s) => verdicts.push(format!("{i}:ok net={}", sim_token_balance(&s.post_accounts, &w.wsol_ata))),
                Err(e) => verdicts.push(format!("{i}:{:?} logs={:?}", e.err, e.meta.logs.iter().filter(|l| l.contains("Error") || l.contains("failed") || l.contains("rror")).collect::<Vec<_>>())),
            }
        }
        record("e2e/explore/amm_short", &format!("b={b} {verdicts:?}"));
    }
    // remaining-account variants on the 245-byte pool (b = 1e6, extend on): 21, 22, 23 accounts.
    for n in [21usize, 22, 23] {
        let f = Fixture::load(vec_in::AMM_SHORT_FIXTURE);
        let w = amm_world_with(f, false, 1_000_000, vec_in::SEED);
        let mut metas = w.amm_keys().metas();
        metas.truncate(n);
        let ixs: Vec<Instruction> = w
            .migrated_sell_ixs(0, 0, Some(metas), true, vec_in::CU_AMM_SELL, vec_in::CU_PRICE)
            .into_iter()
            .take(5)
            .collect();
        let r = w.svm.simulate_transaction(legacy_tx(&ixs, &w.hot, w.svm.latest_blockhash()));
        record(
            &format!("e2e/explore/amm_short_{n}_accounts"),
            &match r {
                Ok(s) => format!("ok net={}", sim_token_balance(&s.post_accounts, &w.wsol_ata)),
                Err(e) => format!("{:?} logs={:?}", e.err, e.meta.logs.iter().filter(|l| l.contains("Error")).collect::<Vec<_>>()),
            },
        );
    }
    // the SDK's shape for a pool whose coin_creator is default: NO pool_v2, remaining =
    // [buyback (r), buyback_ata (w)] — 23 accounts.
    for b in [100_000u64, 1_000_000, reserve] {
        let f = Fixture::load(vec_in::AMM_SHORT_FIXTURE);
        let w = amm_world_with(f, false, b, vec_in::SEED);
        let mut metas = w.amm_keys().metas();
        metas.remove(21);
        let ixs: Vec<Instruction> = w
            .migrated_sell_ixs(0, 0, Some(metas), true, vec_in::CU_AMM_SELL, vec_in::CU_PRICE)
            .into_iter()
            .take(5)
            .collect();
        let r = w.svm.simulate_transaction(legacy_tx(&ixs, &w.hot, w.svm.latest_blockhash()));
        record(
            &format!("e2e/explore/amm_short_no_pool_v2_b{b}"),
            &match r {
                Ok(s) => format!("ok net={} cu={}", sim_token_balance(&s.post_accounts, &w.wsol_ata), s.meta.compute_units_consumed),
                Err(e) => format!("{:?} logs={:?}", e.err, e.meta.logs.iter().filter(|l| l.contains("Error")).collect::<Vec<_>>()),
            },
        );
    }
    // and the same without extend on the 245-byte pool, buyback #3, b = reserve
    let f = Fixture::load(vec_in::AMM_SHORT_FIXTURE);
    let w = amm_world_with(f, false, reserve, vec_in::SEED);
    let ixs: Vec<Instruction> = w
        .migrated_sell_ixs(0, 0, None, false, vec_in::CU_AMM_SELL, vec_in::CU_PRICE)
        .into_iter()
        .take(4)
        .collect();
    let r = w.svm.simulate_transaction(legacy_tx(&ixs, &w.hot, w.svm.latest_blockhash()));
    record(
        "e2e/explore/amm_short_no_extend",
        &match r {
            Ok(s) => format!("ok net={}", sim_token_balance(&s.post_accounts, &w.wsol_ata)),
            Err(e) => format!("{:?} logs={:?}", e.err, e.meta.logs),
        },
    );
}
