# SVM test harness for the executor program — facts and recommendation

Written 2026-09-17 by fact-finder SVM_HARNESS. Every claim cites the file or URL it was read from.
Sources were downloaded to the session scratchpad (`/tmp/claude-1000/-home-mdghlas-HFT-system/d7c30540-.../scratchpad/docs/`)
from the raw GitHub URLs named below; published-crate sources were read from
`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/` after a `cargo tree` (dependency resolution only,
no compile). No cargo build was run. No key was used: all RPC reads went to the public
`https://api.mainnet-beta.solana.com` endpoint.

Tags: **[verified]** = read in source/docs or observed on chain; **[inferred]** = my conclusion from verified facts.

---

## 0. The answer in three lines

1. **LiteSVM 0.16.0 for the end-to-end transaction tests (b)** — it is the only one of the two that processes a
   *transaction* (signatures, blockhash / durable nonce, compute-budget instructions, fee payer, the **version-1
   envelope with `TransactionConfig`**), and it returns logs, CU, return data and inner instructions per transaction.
2. **Mollusk 0.15.1 for the instruction-level tests (a)** — CU per single instruction with `Check::compute_units`,
   `Sysvars.warp_to_slot`, and a smaller dependency tree (248 crates vs 387; no zk-proof / vote programs).
3. Both can load the real pump.fun and fee-program ELFs under the upgradeable loader and seed the real
   bonding-curve accounts. If the build must stay to **one** harness on this 3.7 GB box, use **LiteSVM alone**: it
   covers (a) too (`meta.compute_units_consumed` on a one-instruction transaction gives the instruction's CU
   plus nothing else, because a transaction with one instruction runs exactly that instruction), and it is the only
   one that can run the real sell/buy *transactions* the bot will send. Mollusk cannot do (b) at all.

---

## 1. Versions [verified]

| crate | version on docs.rs | release tag / date | rust-version |
|---|---|---|---|
| `mollusk-svm` | 0.15.1 (https://docs.rs/mollusk-svm/latest/mollusk_svm/) | GitHub release `0.15.1`, 2026-08-29 (api.github.com/repos/anza-xyz/mollusk/releases/latest) | not declared in workspace `Cargo.toml` |
| `litesvm` | 0.16.0 (https://docs.rs/litesvm/latest/litesvm/) | GitHub release `v0.16.0`, 2026-08-24 (api.github.com/repos/LiteSVM/litesvm/releases/latest) | `rust-version = "1.89.0"` (workspace `Cargo.toml` line 10) |

Both resolve to the same Agave runtime line: `solana-program-runtime 4.2.2`, `solana-bpf-loader-program 4.2.2`,
`solana-sbpf 0.21.1`, `solana-system-program 4.2.2`, `solana-account 4.3.2`, `solana-pubkey 4.2.1`
(`cargo tree` output, scratchpad `deps_mollusk/tree_u.txt`, `deps_litesvm/tree_u.txt`). Local toolchain:
`cargo 1.95.0`, `solana-cli 3.0.15` (Agave) — satisfies LiteSVM's 1.89 floor.

---

## 2. Mollusk 0.15.1 — what it is and what it does [verified unless marked]

Source: `harness/src/lib.rs`, `harness/src/program.rs`, `harness/src/sysvar.rs`, `harness/src/file.rs`,
`harness/Cargo.toml`, `README.md` at https://github.com/anza-xyz/mollusk (main, matches 0.15.1),
`result/src/{types,check}.rs` from the published 0.15.1 crate.

**Model.** "It does not create any semblance of a validator runtime … creates minified instances of Agave's program
cache, transaction context, and invoke context … Because it does not use AccountsDB, Bank, or any other large Agave
components … it does require the user to provide an explicit list of accounts to use" (README lines 7–19).
Instruction chains "should not be considered equivalent to Solana transactions. Mollusk does not impose constraints
on instruction chains, such as loaded account keys or size" (README 268–272).

**Adding a program from an ELF file / bytes, and under which loader.**
- `Mollusk::new(&program_id, "name")` / `add_program(&id, "name")` — searches `tests/fixtures`, `$BPF_OUT_DIR`,
  `$SBF_OUT_DIR`, cwd for `name.so` (lib.rs 617–635, file.rs 30–86); loader = `DEFAULT_LOADER_KEY =
  bpf_loader_upgradeable` (lib.rs 507, 662–664).
- `add_program_with_loader(&id, "name", &loader_key)` (lib.rs 669–677).
- `add_program_with_loader_and_elf(&id, &loader_key, &elf_bytes)` (lib.rs 683–690) — **this is the one for a
  dumped mainnet ELF**; loader keys in `mollusk_svm::program::loader_keys::{LOADER_V1, LOADER_V2, LOADER_V3,
  NATIVE_LOADER}` (program.rs 30–35).
- A CPI *target* program must also appear in the instruction's account list as a program account:
  `create_program_account_loader_v3(&id)` / `create_program_account_pair_loader_v3` (program.rs 356–410; harness test
  `tests/bpf_program.rs` 399–436 supplies `(cpi_target_program_id, create_program_account_loader_v3(&cpi_target_program_id))`).
  Top-level program ids not in the list get a stub automatically (`get_account_fallbacks`, lib.rs 709–735).

**Builtins available.** Default `BUILTINS`: **System program + BPF loaders v1/v2/v3 only** (program.rs 256–276).
`zk_elgamal_proof`, **`compute_budget_program`** and `vote` only with feature `all-builtins` (program.rs 277–295,
Cargo.toml `all-builtins`). Helper accounts: `keyed_account_for_system_program()`,
`keyed_account_for_bpf_loader_v3_program()` (program.rs 315–330).
- **SPL Token / Token-2022 / ATA**: not built in. The companion crate `mollusk-svm-programs-token` 0.15.1 embeds
  `token.so` (loader v2), `associated_token.so` (loader v2), `token_2022.so` — header "Last updated at mainnet-beta
  slot height: 347196212" (programs/token/src/{lib,token,associated_token}.rs, programs/token-2022/src/lib.rs).
  **Do not use it for CU-faithful tests**: mainnet `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` is now owned by
  `BPFLoaderUpgradeab1e…` (p-token; observed via `getMultipleAccounts`, §7), and the live buy logs show
  `Tokenkeg… consumed 179 / 37 / 229 / 201 / 118 CU` — p-token numbers, not the old 4.6k-CU SPL Token. Load your own
  mainnet dumps of Token, Token-2022 (both loader v3) and ATA (`BPFLoader2…`, 105,032-byte raw ELF account) with
  `add_program_with_loader_and_elf`. Pulling `mollusk-svm-programs-token` also drags a second, older Solana SDK
  stack (`solana-pubkey 3.0.0` via `spl-token-interface 2.0.0`): 450 unique crates vs 248 for `mollusk-svm` alone
  (`cargo tree -i solana-pubkey@3.0.0`).

**Seeding arbitrary accounts.** Every call takes `accounts: &[(Pubkey, Account)]` where `Account { lamports, data,
owner, executable, rent_epoch }` is `solana_account::Account` — anything goes, no runtime checks (README 54–71,
lib.rs 1017–1021). `MolluskContext` + `HashMap<Pubkey, Account>` (implements `AccountStore`) keeps state across calls
(README 274–345, lib.rs 1601–1790).

**Transactions vs instructions.** Instruction-level only:
- `process_instruction`, `process_instruction_chain` (fresh transaction context per instruction, state carried
  forward; lib.rs 1116–1152), and `process_transaction_instructions(&[Instruction], &accounts, payer:
  Option<&Pubkey>) -> TransactionResult` — "the closest Mollusk offers to a transaction … same message, same
  transaction context … atomic" (lib.rs 1154–1220).
- **No signatures** (signer flags in `AccountMeta` are trusted), **no blockhash**, **no durable nonce**, **no fee
  payer debit**, **no transaction-size / account-lock limits** (README 268–272; `process_transaction_message`
  lib.rs 820–940 builds `InvokeContext` directly with `Hash::default()` and `blockhash_lamports_per_signature 5000`).
- **Compute-budget instructions are NOT interpreted.** The CU limit is `mollusk.compute_budget.compute_unit_limit`
  (default `ComputeBudget::new_with_defaults(true)`, lib.rs 571; set it as in `tests/transaction_instructions.rs`
  151–152). A `SetComputeUnitLimit` instruction in a chain would just be *executed* by the compute-budget builtin,
  which only exists with `all-builtins` (program.rs 283–288); otherwise the top-level program is not cached and
  `get_loader_key` panics `ProgramNotCached` (lib.rs 697–706).

**Results.** `InstructionResult { compute_units_consumed, execution_time, program_result, raw_result,
return_data: Vec<u8>, resulting_accounts, inner_instructions (feature `inner-instructions`), message }`
(result/types.rs 51–83, lib.rs 1050–1065). `TransactionResult` has `inner_instructions: Vec<Vec<InnerInstruction>>`
per top-level instruction (types.rs 152–184). `inner_instructions` items are
`solana_transaction_status_client_types::InnerInstruction { instruction: CompiledInstruction, stack_height:
Option<u32> }`, indices resolved via `result.message.account_keys()` (tests/bpf_program.rs 448–460).
**Logs: no `logs` field.** `Mollusk.logger: Option<Rc<RefCell<LogCollector>>>` is `None` by default (lib.rs 518,
593) and is handed to `InvokeContext::new` (864); set `mollusk.logger = Some(LogCollector::new_ref())` and read
`logger.borrow().get_recorded_content()` / `.messages` (`solana-svm-log-collector 4.2.2/src/lib.rs` 7–59).
Checks: `Check::success() / err / instruction_err / compute_units(u64) / return_data(&[u8]) /
account(&k).lamports().data().owner().space().build() / inner_instruction_count(n) / all_rent_exempt()`
(result/check.rs 44–91). CU bencher: `mollusk-svm-bencher` writes a markdown table (README 347–406).

**Sysvars / Clock.** `Mollusk.sysvars: Sysvars { clock, epoch_rewards, epoch_schedule, last_restart_slot, rent,
slot_hashes, stake_history, recent_blockhashes }` (sysvar.rs 24–33); `mollusk.warp_to_slot(slot)` rewrites Clock
(slot, epoch, leader_schedule_epoch) **and** SlotHashes (sysvar.rs 214–252); set `mollusk.sysvars.clock = Clock {..}`
directly for a full Clock. A program that takes Clock as an *account* gets it from
`mollusk.sysvars.keyed_account_for_clock_sysvar()` (sysvar.rs 144); programs using `Clock::get()` read the sysvar
cache filled from `self.sysvars` (`setup_sysvar_cache`, sysvar.rs 254+).

**Feature set.** `SVMFeatureSet::all_enabled()` (lib.rs 582) — not a mainnet snapshot; SBPF v3 enabled
(tests/elf_loading.rs 36–39).

**Dependency weight.** 248 unique crates for `mollusk-svm` 0.15.1 with default features (measured `cargo tree`,
scratchpad `deps_mollusk`). No `solana-zk-*`, no `solana-vote-program`, no `solana-builtins`. Optional heavy
features: `all-builtins` adds `solana-zk-elgamal-proof-program`, `fuzz`/`fuzz-fd` add protobuf fixture crates
(harness/Cargo.toml). Compile time / RAM: **not documented anywhere I found** (docs.rs, README, GitHub search for
issues returned nothing on the subject).

---

## 3. LiteSVM 0.16.0 — what it is and what it does [verified unless marked]

Source: `crates/litesvm/src/lib.rs`, `types.rs`, `accounts_db.rs`, `error.rs`, `programs/mod.rs`, `features.rs`,
`crates/litesvm/Cargo.toml`, root `Cargo.toml`, `README.md` at https://github.com/LiteSVM/litesvm (master, matches
0.16.0; published 0.16.0 sources cross-checked in the cargo registry).

**Model.** "an in-process Solana VM optimized for program developers" with an accounts DB, a program cache, a
transaction history and a fee structure (`struct LiteSVM`, lib.rs 443–468). `LiteSVM::new()` =
`with_mainnet_features().with_builtins().with_lamports(1e6 SOL).with_sysvars().with_feature_accounts()
.with_default_programs().with_sigverify(true).with_blockhash_check(true)` (lib.rs 517–537).

**Adding a program from an ELF file / bytes, and under which loader.**
- `add_program_from_file(program_id, path) -> Result<(), LiteSVMError>` (lib.rs 1045–1053) and
  `add_program(program_id, &bytes)` — "Uses `BPFLoaderUpgradeable` by default" (1164–1173).
- `add_program_with_loader(program_id, &bytes, loader_id)` — "Adds an SBF program with a specific loader to match
  mainnet CU behavior. Use `bpf_loader::id()` for BPFLoader2, `bpf_loader_deprecated::id()` for BPFLoader1, or
  `bpf_loader_upgradeable::id()`" (1175–1186). For loader v3 it synthesises the program account (36 bytes) **and** the
  programdata account (`UpgradeableLoaderState::ProgramData { slot, upgrade_authority_address: None }` +
  bytes), rent-exempt, and sets `effective_slot = current_slot` so there is no deploy delay (1069–1110, 1155).
- README: "if you want to pull a Solana program from mainnet or devnet, use the `solana program dump` command"
  (lib.rs doc line 60; README 62).
- **Do not `set_account` a dumped 36-byte loader-v3 program account**: `add_account` tries to load any executable
  non-native account as a program and would fail (accounts_db.rs 123–137).

**Builtins available.** `with_builtins()` installs Agave's `solana_builtins::BUILTINS` gated by the feature set
(lib.rs 708–743): system, vote, BPF loaders v1/v2/v3, **compute_budget**, zk_token_proof, zk_elgamal_proof
(agave `builtins/src/lib.rs` v4.2.1 lines 33–106). `with_default_programs()` adds real SPL ELFs from
`programs/elf/`: **Token = `pinocchio_token_program.so` under loader v3 when
`replace_spl_token_with_p_token` is active (it is in LiteSVM's mainnet list, features.rs 680)**, else
`spl_token-3.5.0.so` under loader v2; **Token-2022 `spl_token_2022-11.0.0.so` (loader v3)**; Memo v1/v4;
**ATA `spl_associated_token_account-1.1.1.so` (loader v2)**; address-lookup-table; core-BPF stake 5.0.0
(programs/mod.rs 10–71). Precompiles (ed25519/secp256k1) only with feature `precompiles`. Mainnet feature set is a
snapshot "sourced from the cluster on 2026-08-24" (features.rs 3–4) — **it does not contain `enable_tx_v1`**
(`grep enable_tx_v1 features.rs` → none), see §5.

**Seeding arbitrary accounts.** `set_account(address, Account { lamports, data, owner, executable, rent_epoch })
-> Result<(), LiteSVMError>` — "write any account state bypassing runtime checks" (README 65; lib.rs 840–843,
USDC example lib.rs 171–231). Rules in `accounts_db.rs` 123–144: executable non-native accounts are loaded as
programs (must be a raw ELF, loader v1/v2 style); sysvar ids are validated; **`lamports == 0` removes the account**
(handy for "account does not exist" placeholders, §6). `get_account`, `get_balance`, `get_program_accounts`.

**Transactions — the whole envelope.** `send_transaction(impl Into<VersionedTransaction>) -> TransactionResult`
(lib.rs 1691–1741); `simulate_transaction` is the read-only twin (1744–1787). The pipeline
(`sanitize_transaction_*`, `check_and_process_transaction`, `process_transaction`, lib.rs 1218–1520):
- **Signatures** verified when `sigverify` (default on; `with_sigverify(false)` to skip, 572–575).
- **Blockhash** checked when `blockhash_check` (default on): `recent_blockhash == latest_blockhash` **or a valid
  durable nonce** — `check_transaction_for_nonce` verifies the nonce account and that a signer is the nonce
  authority (1825–1867, uses `solana_nonce_account::verify_nonce_account` and `NONCED_TX_MARKER_IX_INDEX`).
  `expire_blockhash()` rotates the blockhash (1790–1798). Duplicate signatures → `AlreadyProcessed` when history is
  on (1647–1658; `with_transaction_history(0)` disables).
- **Compute-budget instructions ARE interpreted**: `TransactionConfiguration::try_from_sanitized_message` (lib.rs
  2093–2101, `solana-runtime-transaction 4.2.2/src/transaction_meta.rs`) yields `compute_unit_limit`, heap,
  loaded-accounts limit, priority fee; the CU limit used is the transaction's **unless `with_compute_budget` was
  set, which then overrides every transaction** (lib.rs 1289–1296). Fee = base 5,000 lamports/signature ×
  signatures + priority fee (`solana_fee::calculate_fee`, 1308–1313); the fee payer is validated and debited even
  on failure (1372–1383, 1570–1575).
- **Version-1 envelope**: `VersionedMessage::{Legacy, V0, V1}` in `solana-message 4.4.1/src/versions/mod.rs`
  63–67; `v1::Message { header, config: TransactionConfig { priority_fee, compute_unit_limit,
  loaded_accounts_data_size_limit, heap_size }, lifetime_specifier, account_keys, instructions }`
  (versions/v1/message.rs 88–118, v1/config.rs 21–33); `SanitizedTransaction::try_create` accepts V1
  (`solana-transaction 4.1.5/src/sanitized.rs` 82–83) and `TransactionConfiguration` reads `from_v1_config`
  (transaction_meta.rs 98, 111). **So LiteSVM executes exactly the v1 transaction the bot will send, config
  included.** No `enable_tx_v1` gate exists in litesvm / solana-transaction / solana-runtime-transaction
  (`grep -rn enable_tx_v1` → only in `agave-feature-set`) [verified]; the gate lives in the validator's ingest
  path, not in these crates [inferred]. To be faithful, still activate it:
  `svm.with_feature_set({ let mut f = LiteSVM::mainnet_feature_set(); f.activate(&agave_feature_set::enable_tx_v1::ID, 447_054_464); f })`
  — mainnet feature account `txv1aq4pp281K9um3tnPgkfX8UqtFT6wcVW3hNezGLL` reads `activated_at = 0x1aa68280 =
  447,054,464` (getMultipleAccounts, §7).

**Results.** `TransactionMetadata { signature, logs: Vec<String>, inner_instructions: InnerInstructionsList,
compute_units_consumed: u64, return_data: TransactionReturnData, fee: u64 }` and `pretty_logs()` (types.rs 13–29);
failures return `FailedTransactionMetadata { err: TransactionError, meta }` with the same metadata (types.rs 38–43).
`InnerInstructionsList = Vec<Vec<InnerInstruction { instruction: CompiledInstruction, stack_height: u8 }>>`
(`solana-message 4.4.1/src/inner_instruction.rs`), indexed by top-level instruction. Logs are capped at 10,000 bytes
by default — `with_log_bytes_limit(None)` lifts it (lib.rs 499, 789–793). Transaction-level CU = the sum over
instructions (`accumulated_consume_units`, lib.rs 1305, 1495–1501), so a one-instruction transaction gives that
instruction's CU exactly [inferred from those lines].

**Sysvars / Clock.** `set_sysvar::<Clock>(&clock)` / `get_sysvar::<Clock>()` (lib.rs 968–989; README 64, example
lib.rs 108–169); `warp_to_slot(slot)` sets **only `clock.slot`** (lib.rs 1800–1805 — not SlotHashes, not epoch).
Default Clock slot = `MAINNET_DEFAULT_SLOT` (latest activation slot in the feature table, lib.rs 430–440, 590–593).

**Dependency weight.** 387 unique crates (measured `cargo tree`, scratchpad `deps_litesvm/tree_u.txt`). Beyond
Mollusk's set it adds `solana-builtins` → `solana-zk-elgamal-proof-program`, `solana-zk-token-proof-program`,
`solana-zk-sdk 5.0.1`, `solana-vote-program`, plus `solana-fee`, `solana-runtime-transaction`,
`agave-transaction-view`, `ed25519-dalek`, `aes-gcm-siv`, `merlin` (diff of the two trees). Compile time / RAM: **not
documented** (README, docs.rs, GitHub issue search). [inferred] the zk crates are the single heaviest addition;
on this box compile the test crate alone (`cargo test --jobs 2 -p <tests-crate>`), never together with the bot.

---

## 4. Side-by-side [verified from §2–3]

| need | Mollusk 0.15.1 | LiteSVM 0.16.0 |
|---|---|---|
| load mainnet ELF by bytes, choose loader | `add_program_with_loader_and_elf(&id,&LOADER_V3,&elf)` | `add_program_with_loader(id,&elf,bpf_loader_upgradeable::id())` / `add_program_from_file` |
| System / loaders | builtin | builtin |
| ComputeBudget program | only `all-builtins` feature | builtin |
| SPL Token / Token-2022 / ATA | none by default; companion crate is stale (slot 347196212, loader v2); use own dumps | real ELFs bundled, p-token under loader v3 when mainnet feature on; or add own dumps |
| seed any account | `&[(Pubkey, Account)]` per call | `set_account` (0 lamports = delete) |
| whole transaction: signatures, blockhash, nonce, fee payer, CU-limit ix, v1 envelope | **no** (instruction / instruction-chain only) | **yes**, all of them |
| CU consumed | `result.compute_units_consumed`, `Check::compute_units` | `meta.compute_units_consumed` |
| logs | only if you install `mollusk.logger = Some(LogCollector::new_ref())` | `meta.logs` always |
| return data | `result.return_data: Vec<u8>` | `meta.return_data: TransactionReturnData` |
| inner instructions (TradeEvent self-CPI) | feature `inner-instructions` | always |
| Clock / slot | `warp_to_slot` (Clock + SlotHashes) or `sysvars.clock = …` | `warp_to_slot` (slot only) or `set_sysvar::<Clock>` |
| feature set | all enabled | mainnet snapshot 2026-08-24 (+ manual activations) |
| unique crates | 248 | 387 (+zk, vote) |

---

## 5. Recommendation

**(a) Instruction-level tests of `guard` and `sell_keep` with CU counts → Mollusk.** One instruction, explicit
accounts, `Check::compute_units(n)` pins the CU number in the test, `MolluskComputeUnitBencher` writes the CU table
into the repo (`target/benches/compute_units.md`, README 347–406). `warp_to_slot` drives the deadline cases.
`sell_keep` CPIs the real pump ELF, which CPIs the fee program, Token(-2022) and itself (event) — all four must be
`add_program_with_loader_and_elf`'d and present in the account list as loader-v3 program accounts (§6).

**(b) End-to-end transaction tests → LiteSVM.** The buy transaction (compute budget + guard + CreateAccountWithSeed
+ InitializeAccount3 + `buy_exact_sol_in` + tip) and the sell transaction (`sell_keep` + CloseAccount) exist only as
*transactions*: signatures, the durable-nonce lane (`AdvanceNonceAccount` first, `docs/PROGRAM_AND_BOT_DESIGN.md`
§5(c)), the CU-limit instruction and the v1 `TransactionConfig`, the fee payer, and the "duplicate copy collides on
CreateAccountWithSeed with Custom(0)" behaviour. Mollusk has no signatures, no nonce, no blockhash, and does not
interpret compute-budget instructions, so it cannot test any of that.

**Two harnesses or one?** Two crates are fine (they share `solana-program-runtime 4.2.2`, `solana-sbpf 0.21.1`,
`solana-account 4.3.2`, `solana-pubkey 4.2.1` — same lockfile line, `cargo tree`), and they can live in one `tests/`
crate. **If the box forces one, keep LiteSVM**: it does (a) to the CU (one-instruction transaction with
`with_sigverify(false)` and no compute-budget ix; CU = that instruction's CU) and it is the only one that does (b).
Dropping Mollusk loses only `Check::compute_units` ergonomics and the bencher table. [inferred]

**Fixtures live outside git**: `pump.so` dumps as 10,485,715 bytes (the whole padded programdata; real ELF ends at
1,642,768 = section-header table end); `pfee.so` 948,944 bytes. Keep a `tests/fixtures/` that a script re-dumps, and
`.gitignore` the `.so`/`.bin` files. Load the dump **untrimmed** — that is what mainnet's loader sees (the programdata
account carries the same trailing zeros) [inferred]; trimming at the section-header end is an optimisation to verify
separately.

---

## 6. Accounts a real pump.fun `sell` needs in the SVM [verified on chain 2026-09-17, slot 447796599]

Observed on two successful sells (`2Ptj3V8RvzmMwH28pzV92YaFg5intM7arARqnNENYMiiSgPfKdoMkFXqEZe2Kiob9REdkmRpM93RHuRFzBKuD2Lz`,
`2EJ1yiYrrhT5qa7bkdUXVVtUfsGPQ8nBcs8E24ju8dYRd4pprqF7fLc1xWc2SDECRALhQNxmK7qHzKqpecT8nnSP`, both Token-2022 coins
`5uLiZEN6DBeeki9vqwiQqgn6MtYnAtw6qo2osymYpump`, both CPI'd by router `FLASHX8Dr…`), `getTransaction` with
`maxSupportedTransactionVersion: 1` on the public RPC; account owners/sizes via `getMultipleAccounts`.

**The live `sell` has 16 accounts; the local IDL (`research/docs/idls/pumpfunbondingcurve_idl`, dated 2026-09-05)
lists 14.** Order observed (IDL names for 0–13):

| # | name (IDL) | live example | on-chain state to seed |
|---|---|---|---|
| 0 | global | `4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf` | owner pump, 1,087 bytes, disc `a7e8e8b1c86c727f` (Global); PDA `["global"]` |
| 1 | fee_recipient (w) | `CebN5WGQ4jvEPvsVU4EoHEpgzq1VV7AbicfhtW4xC9iM` / `FWsW1xNtWscw…` | system account, 0 data; any of `Global.fee_recipients` |
| 2 | mint | the coin | Token or Token-2022 mint (this coin: Token-2022) |
| 3 | bonding_curve (w) | `BntedHF4cZF19RK2yARFGwvvFd1RiiWMBawhxQwEthPC` | owner pump, 151 bytes, disc `17b7f83760d8ac60`; PDA `["bonding-curve", mint]` |
| 4 | associated_bonding_curve (w) | `FJG2jrjMwRJtcPRo4BLBXDqgqX4vvkd9UVjSFajsgGH4` | token account of the curve; ATA `[bonding_curve, token_program, mint]` under `ATokenGP…` |
| 5 | associated_user (w) | our token account | seeded token account (CreateAccountWithSeed + InitializeAccount3) |
| 6 | user (w, signer) | our hot key | system account with lamports |
| 7 | system_program | `1111…` | builtin |
| 8 | creator_vault (w) | `B5AvBhfWuFChvGVVFPRr4EudjafEHQwSQ3hHP4ihbpJJ` | system-owned, 0 data; PDA `["creator-vault", bonding_curve.creator]` |
| 9 | token_program | `TokenzQd…` here / `Tokenkeg…` for classic coins | real ELF under loader v3 (both are `BPFLoaderUpgradeab1e…` on mainnet now) |
| 10 | event_authority | `Ce6TQqeHC9p8KetsN6JsjHK7UTZk7nasjjnr7XxXp9F1` | system-owned, 0 data (168,261,611 lamports); PDA `["__event_authority"]` — target of the event self-CPI |
| 11 | program | `6EF8rrec…` | pump ELF under loader v3 |
| 12 | fee_config | `8Wf5TiAheLUqBrKXeYg2JtAFFMWtKdG2BSFgqUcPVwTt` | owner `pfee…`, 4,097 bytes, disc `8f3492bbdb7b4c9b` (FeeConfig); PDA `["fee_config", pump_program_id]` under `pfee…` |
| 13 | fee_program | `pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ` | **pump CPIs it** (see below) — ELF under loader v3 |
| 14 | *(not in local IDL)* | `es1znJU3akHkToHtPn9xFqf3pxRQ8m7tpDgKYs2P7t9` | **does not exist on chain** (getMultipleAccounts → null); same key on both sells; passed as a placeholder — in LiteSVM simply do not seed it (or `set_account` with 0 lamports, which deletes) |
| 15 | *(not in local IDL)* | `A7hAgCzFw14fejgCp387JUJRMNyz4j89JKnhtKU8piqW` / `3BpXnfJaUTiwXnJNe7Ej1rcbzqTTQUvLShZaWazebsVR` | owner `pfee…`, 208 bytes, disc `99a64790b3bd89fb` = **`BuybackVault`** (fee IDL `research/docs/idls/pumfunfees_idl` accounts list); the key differs between the two sells (paired with the fee_recipient chosen) |

**pump CPIs during a sell** (inner instructions of the same transactions):
1. `pfee…` with 2 accounts `[fee_config, pump_program]`, data disc `9aed8a5ca202a2bb`, 57 bytes, 3,360 CU, sets
   return data (`Program return: pfee… AAAAAAAAAABfAAAAAAAAAB4AAAAAAAAA` = three u64: 0, 95, 30). This discriminator
   is **not** in the local fee IDL (`get_fees` there is `e7257e55cf5b3f34`) → the local IDLs are older than the live
   programs.
2. `token_program.TransferChecked` (`0x0c`, 4 accounts: user ATA, mint, curve ATA, user).
3. pump self-CPI to `event_authority` (1 account), data `e445a52e51cb9a1d` + 383 bytes = the **TradeEvent**
   (`bddb7fd34ee661ee` inside). This is where the harness reads the TradeEvent: LiteSVM `meta.inner_instructions`,
   Mollusk `result.inner_instructions` with feature `inner-instructions`.
No System CPIs on a sell (SOL leaves the curve by direct lamport moves). A live `buy` (sig `59Pi1aA1vJbZkh5w…`,
slot 447796456) showed 18 accounts (IDL: 16) with the same pattern: pfee CPI, token transfer, four System
transfers, event self-CPI; extra accounts at 16 (missing on chain) and 17 (a `BuybackVault`).

Therefore the **program ELFs the SVM must hold for a sell**: our program, pump (`6EF8rrec…`, loader v3), the fee
program (`pfee…`, loader v3), the coin's token program (Token or Token-2022, loader v3). ATA (`ATokenGP…`) is only
needed if the transaction under test creates an ATA (our design uses seeded accounts, not ATAs —
`docs/PROGRAM_AND_BOT_DESIGN.md` §5(a)). The Clock sysvar must exist (TradeEvent carries a timestamp; both harnesses
provide it).

**Consequence for `sell_keep`**: the design's "every remaining account forwarded verbatim" (§13) is what makes the
two undocumented trailing accounts harmless; the bot must copy the sell account list from a **live sell on the same
token program** (Token vs Token-2022), never from the 09-05 IDL. Verify against the current on-chain IDL before
the build (open question 1).

---

## 7. Dumping mainnet fixtures [verified: commands run 2026-09-17 against `-u m`]

```sh
# programs (writes the full programdata bytes; pump = 10,485,715 B, pfee = 948,944 B)
solana program dump 6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P tests/fixtures/pump.so -u m
solana program dump pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ tests/fixtures/pfee.so -u m
solana program dump TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA tests/fixtures/token.so -u m       # p-token, loader v3
solana program dump TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb tests/fixtures/token2022.so -u m   # loader v3
# ATA is a raw loader-v2 program account (105,032 B ELF); `solana account ATokenGP… -o ata.so -u m` gives the ELF

# accounts: JSON (base64 data + lamports/owner/executable/rentEpoch) or raw data bytes
solana account 4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf --output json -u m > tests/fixtures/global.json
solana account 4wTV1YmiEkRvAtNtsSGPtUrqRYQMe5SKy2uB4Jjaxnjf -o tests/fixtures/global.bin -u m    # raw 1,087 B
```
`solana account --output json` prints `{ "pubkey", "account": { "lamports", "data": ["<base64>", "base64"], "owner",
"executable", "rentEpoch", "space" } }` (observed). The same via RPC:
`getAccountInfo(pubkey, {"encoding":"base64"})` / `getMultipleAccounts([...], {"encoding":"base64"})`. Loader
ownership observed: pump, pfee, Tokenkeg, TokenzQd, pAMMBay = `BPFLoaderUpgradeab1e…` (36-byte program accounts);
ATA = `BPFLoader2…` (raw ELF). **Snapshot all curve-side accounts of one coin in one `getMultipleAccounts` call**
(same slot) so the curve, its token account and the mint are consistent: mint, bonding_curve,
associated_bonding_curve, creator_vault, plus global, fee_config, fee_recipient, event_authority, the BuybackVault
seen in a live sell, and the `Clock` slot of that snapshot for `warp_to_slot`.

---

## 8. Minimal skeletons (adapted from the sources cited; not compiled here)

### 8.1 Mollusk — `sell_keep` instruction with real pump + fee + token ELFs, CU pinned

```rust
// tests/mollusk_sell_keep.rs  — mollusk-svm = { version = "0.15.1", features = ["inner-instructions"] }
use mollusk_svm::{Mollusk, result::Check, program::{loader_keys::LOADER_V3, create_program_account_loader_v3, keyed_account_for_system_program}};
use solana_account::Account;
use solana_instruction::{AccountMeta, Instruction};
use solana_pubkey::{pubkey, Pubkey};
use solana_svm_log_collector::LogCollector;

const PUMP: Pubkey = pubkey!("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P");
const PFEE: Pubkey = pubkey!("pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ");
const TOKEN22: Pubkey = pubkey!("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");

fn acct(json: &str) -> (Pubkey, Account) { /* parse `solana account --output json`: lamports, base64 data, owner */ unimplemented!() }

#[test]
fn sell_keep_real_curve() {
    let our_id = pubkey!("<our program id>");
    let mut m = Mollusk::default();                       // System + loaders only (program.rs 256–276)
    m.add_program_with_loader_and_elf(&our_id,  &LOADER_V3, &std::fs::read("tests/fixtures/our_program.so").unwrap());
    m.add_program_with_loader_and_elf(&PUMP,    &LOADER_V3, &std::fs::read("tests/fixtures/pump.so").unwrap());
    m.add_program_with_loader_and_elf(&PFEE,    &LOADER_V3, &std::fs::read("tests/fixtures/pfee.so").unwrap());
    m.add_program_with_loader_and_elf(&TOKEN22, &LOADER_V3, &std::fs::read("tests/fixtures/token2022.so").unwrap());
    m.warp_to_slot(447_796_599);                          // Clock + SlotHashes (sysvar.rs 214–252)
    m.logger = Some(LogCollector::new_ref());             // logs are off unless installed (lib.rs 518, 593)

    let (global, g) = acct(include_str!("fixtures/global.json"));
    /* … mint, bonding_curve, associated_bonding_curve, creator_vault, fee_config, fee_recipient, event_authority,
         buyback_vault (idx 15), user (system account with lamports), our token account (Token-2022 account with
         `amount` at byte 64) … */
    let mut data = vec![/* sell_keep tag */]; data.extend(tokens_to_keep.to_le_bytes()); data.extend(min_sol_out.to_le_bytes());
    let ix = Instruction::new_with_bytes(our_id, &data, vec![
        AccountMeta::new_readonly(global, false), AccountMeta::new(fee_recipient, false), AccountMeta::new_readonly(mint, false),
        AccountMeta::new(bonding_curve, false), AccountMeta::new(assoc_curve, false), AccountMeta::new(our_ata, false),
        AccountMeta::new(user, true), AccountMeta::new_readonly(solana_sdk_ids::system_program::ID, false),
        AccountMeta::new(creator_vault, false), AccountMeta::new_readonly(TOKEN22, false),
        AccountMeta::new_readonly(event_authority, false), AccountMeta::new_readonly(PUMP, false),
        AccountMeta::new_readonly(fee_config, false), AccountMeta::new_readonly(PFEE, false),
        AccountMeta::new_readonly(placeholder_14, false), AccountMeta::new_readonly(buyback_vault, false),
    ]);
    let accounts = vec![
        (global, g), /* …all seeded accounts… */
        (placeholder_14, Account::default()),                       // 0 lamports, 0 data = "does not exist"
        keyed_account_for_system_program(),
        (PUMP, create_program_account_loader_v3(&PUMP)),           // CPI targets must be in the list (tests/bpf_program.rs 430–433)
        (PFEE, create_program_account_loader_v3(&PFEE)),
        (TOKEN22, create_program_account_loader_v3(&TOKEN22)),
    ];
    let r = m.process_and_validate_instruction(&ix, &accounts, &[
        Check::success(),
        Check::compute_units(/* measured, then pinned */ 0),
        Check::account(&our_ata).data_slice(64, &tokens_to_keep.to_le_bytes()).build(),
    ]);
    // TradeEvent: last inner instruction whose program is PUMP, data[0..8] == e445a52e51cb9a1d, data[8..16] == bddb7fd34ee661ee
    let keys = r.message.as_ref().unwrap().account_keys();
    for ii in &r.inner_instructions { let _ = keys[ii.instruction.program_id_index as usize]; }
    for l in m.logger.as_ref().unwrap().borrow().get_recorded_content() { println!("{l}"); }
}
```
(`Check::account(..).data_slice` — verify the exact builder method name in `mollusk-svm-result 0.15.1/src/check.rs`
lines 126–200 at build time; `.data(&[u8])` and `.lamports(u64)` are verified.)

### 8.2 LiteSVM — full sell transaction (`sell_keep` + `CloseAccount`), logs/CU/inner ixs

```rust
// tests/litesvm_sell_tx.rs — litesvm = "0.16.0"
use litesvm::LiteSVM;
use solana_account::Account;
use solana_address::{address, Address};
use solana_keypair::Keypair;
use solana_message::{Message, VersionedMessage};
use solana_sdk_ids::bpf_loader_upgradeable;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

#[test]
fn sell_tx_real_curve() {
    let mut f = LiteSVM::mainnet_feature_set();                       // snapshot 2026-08-24 (features.rs)
    f.activate(&agave_feature_set::enable_tx_v1::ID, 447_054_464);   // mainnet activation slot, feature account txv1aq…
    let mut svm = LiteSVM::default().with_feature_set(f).with_builtins().with_lamports(1_000_000 * 1_000_000_000)
        .with_sysvars().with_feature_accounts().with_default_programs()   // = LiteSVM::new() with our feature set (lib.rs 517–532)
        .with_sigverify(true).with_blockhash_check(true).with_log_bytes_limit(None);
    svm.add_program_with_loader(OUR_ID, &std::fs::read("tests/fixtures/our_program.so").unwrap(), bpf_loader_upgradeable::id()).unwrap();
    svm.add_program_with_loader(PUMP,   &std::fs::read("tests/fixtures/pump.so").unwrap(),   bpf_loader_upgradeable::id()).unwrap();
    svm.add_program_with_loader(PFEE,   &std::fs::read("tests/fixtures/pfee.so").unwrap(),   bpf_loader_upgradeable::id()).unwrap();
    // Token / Token-2022 / ATA come from with_default_programs(); replace with own dumps via add_program_with_loader if desired.
    for (k, a) in load_fixture_accounts("tests/fixtures/curve_<mint>.json") { svm.set_account(k, a).unwrap(); } // 0-lamport entries are removed = absent
    svm.warp_to_slot(447_796_599);                                     // slot only (lib.rs 1800–1805); set_sysvar::<Clock> for the rest

    let user = Keypair::new();
    svm.airdrop(&user.pubkey(), 5_000_000_000).unwrap();
    svm.set_account(our_ata, Account { lamports: 2_039_280, data: token22_account_bytes(&user.pubkey(), mint, amount), owner: TOKEN22, executable: false, rent_epoch: 0 }).unwrap();

    let ixs = [set_compute_unit_limit(60_000), set_compute_unit_price(1_000), sell_keep_ix(/* 16 pump accounts verbatim */), close_account_ix()];
    let msg = Message::new_with_blockhash(&ixs, Some(&user.pubkey()), &svm.latest_blockhash());
    let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&user]).unwrap();
    // v1 lane: build `solana_message::v1::Message` with `TransactionConfig { compute_unit_limit, priority_fee, .. }`
    // and wrap in VersionedMessage::V1 (solana-message 4.4.1 versions/v1/message.rs 753+ MessageBuilder).

    let sim = svm.simulate_transaction(tx.clone()).unwrap();          // no state change
    let meta = svm.send_transaction(tx).unwrap();                     // or .unwrap_err() -> FailedTransactionMetadata { err, meta }
    assert_eq!(sim.meta, meta);
    println!("{}", meta.pretty_logs());
    let cu = meta.compute_units_consumed; let fee = meta.fee;
    let trade_event = meta.inner_instructions[2].iter()                // index 2 = sell_keep in `ixs`
        .find(|ii| ii.instruction.data.starts_with(&[0xe4,0x45,0xa5,0x2e,0x51,0xcb,0x9a,0x1d])).unwrap();
    assert_eq!(svm.get_account(&our_ata), None);                      // CloseAccount with keep == 0
}
```

### 8.3 LiteSVM — buy transaction on the nonce lane (durable nonce + collision on the second copy)

```rust
// nonce account: seed it via set_account with `solana_nonce::state::{State, Data}` (versioned, 80 bytes, owner System),
// authority = user, durable nonce = DurableNonce::from_blockhash(&svm.latest_blockhash()).
let ixs = [advance_nonce_account(&nonce, &user.pubkey()), set_compute_unit_limit(..), set_compute_unit_price(..),
           guard_ix(deadline_slot, tracked_min), create_account_with_seed(..), initialize_account3(..),
           buy_exact_sol_in_ix(/* 18 live accounts */), transfer(&user.pubkey(), &tip_account, tip_lamports)];
let msg = Message::new_with_blockhash(&ixs, Some(&user.pubkey()), &nonce_hash);   // recent_blockhash = the nonce
let tx = VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[&user]).unwrap();
let first  = svm.send_transaction(tx.clone()).unwrap();                             // lands
svm.expire_blockhash();                                                            // nonce advanced by ix 0 → the copy is now stale
let second = svm.send_transaction(tx).unwrap_err();                                 // expect BlockhashNotFound; with history=0 and a fresh nonce
                                                                                    // instead expect Custom(0) at CreateAccountWithSeed
svm.warp_to_slot(deadline_slot + 1);  /* rebuild with a fresh nonce */               // expect the guard's error
```
Blockhash/nonce rule: lib.rs 1825–1867 (`check_transaction_for_nonce`); duplicate-signature rule 1647–1658.

---

## 9. Open questions (need a decision or a live check before the build stage)

1. **Live IDL.** The local `pumpfunbondingcurve_idl` / `pumfunfees_idl` (2026-09-05) are behind the live programs:
   sell has 16 accounts (IDL 14), buy 18 (IDL 16), and the fee CPI discriminator `9aed8a5ca202a2bb` is not in the
   local fee IDL. Fetch the current IDLs (on-chain IDL account or pump's published source) and record the names of
   sell accounts 14–15 / buy 16–17 before `sell_keep`'s account forwarding is finalised. Until then, copy account
   lists from live transactions of the same token program.
2. **Which token program for our first coins.** The two sells observed were Token-2022 coins; classic Tokenkeg
   coins exist too. Fixtures must cover both (`Tokenkeg…` is p-token now, loader v3).
3. **Compile budget on 3.7 GB.** No documented compile-time/RAM numbers for either harness. Measured only crate
   counts (248 / 387). The build stage should compile the test crate alone with `--jobs 2` and record peak RSS in
   `BUILD_LOG.md`; if LiteSVM's zk crates do not fit, fall back to Mollusk-only for (a) and defer (b) to the
   Frankfurt box.
4. **`enable_tx_v1` fidelity.** LiteSVM executes V1 without the gate; verify at build time that a V1 transaction with
   `TransactionConfig.compute_unit_limit` is honoured (`meta.compute_units_consumed` bounded) and that the feature
   activation line above compiles against `agave-feature-set 4.2.2`.
5. **`Check::account(..)` builder names** in `mollusk-svm-result 0.15.1` (`data`, `lamports`, `owner`, `space`
   verified; slice-based checks not verified).
6. **Trimmed vs padded ELF.** Confirm the loader accepts the 10 MB padded `pump.so` dump in both harnesses (expected
   yes — mainnet loads the same bytes) or trim at the section-header end (1,642,768 B) and re-verify CU equality.
