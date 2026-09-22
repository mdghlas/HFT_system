# Solana runtime rules the executor program depends on

Fact-finder: RUNTIME_RULES. Date: 2026-09-17. Machine: 3.7 GB laptop, no builds run.
Every claim below quotes the page or source file it came from. Sources are the official docs at
`solana.com/docs/core/*` (fetched as `.md` — the site serves the raw markdown at `<page>.md`), the
Anza docs, and the agave source on GitHub where the docs are silent. Doc quotes were taken from the
page text as served on 2026-09-17; agave line references are the ones the docs themselves cite
(agave tag `v3.1.8`).

Tags: **[doc]** = verbatim from an official page; **[source]** = verbatim from agave/solana-sdk
source read on GitHub; **[inferred]** = my reading of the above, marked as such.

Raw copies of every page read are in the session scratchpad
(`/tmp/claude-1000/-home-mdghlas-HFT-system/d7c30540-f3d9-4a8a-9a45-347dfe7d1615/scratchpad/*.md`);
they are not part of the project tree.

---

## 1. CPI signer privilege — a tx signer flag is forwarded through `invoke()` without seeds

Source: https://solana.com/docs/core/cpi and https://solana.com/docs/core/cpi/cpi-execution

[doc, /docs/core/cpi "Key facts"]
> **Privilege extension**: Account privileges (signer, writable) extend from caller to callee. A
> callee cannot escalate privileges beyond what the caller passed.

[doc, /docs/core/cpi "`invoke` vs `invoke_signed`"]
> | `invoke`        | CPIs where all required signers have already signed the original transaction | No |
> | `invoke_signed` | CPIs where the calling program needs to sign on behalf of a PDA it owns      | Yes, via signer seeds |
>
> Under the hood, `invoke` simply calls `invoke_signed` with an empty signer seeds array. Use
> `invoke` when you don't need PDA signing, and `invoke_signed` when the program must authorize an
> action on behalf of a PDA.

[doc, /docs/core/cpi/cpi-execution "Privilege rules" decision table]
> | Caller passes account as signer, callee marks signer | Yes | -- | -- |
> | Caller passes account as non-signer, callee marks signer, account is NOT a PDA from caller | No | `prepare_next_instruction` | `PrivilegeEscalation` |
> | Caller passes account as signer, callee marks non-signer | Yes | -- | -- |
>
> 2. **Signer privilege requires authorization.** An account can be a signer in the callee only if
>    (a) it was already a signer in the caller, OR (b) it is a PDA derived from the calling
>    program's seeds via `invoke_signed`.
> 3. **Privilege reduction is always allowed.** The callee may use fewer privileges than the caller
>    granted.

Enforcement point named by the docs: `prepare_next_instruction`,
https://github.com/anza-xyz/agave/blob/v3.1.8/program-runtime/src/invoke_context.rs#L293-L432
(signer check at L395-L399).

**What this means for `buy_guarded` / `sell_keep`** [inferred]: the hot trading key signs the
outer transaction; our program receives it as a signer `AccountInfo`; a plain `invoke()` of the
pump.fun `buy`/`sell` instruction (and of a System `transfer` for the tip) with that account marked
`is_signer = true` is allowed — no PDA, no seeds. This is exactly rule 2(a). The callee (pump.fun)
sees the user as a signer.

## 2. The invoked program must be in the transaction account list and executable

[doc, /docs/core/cpi/cpi-execution "Privilege rules" table]
> | Account not found in transaction | No | `prepare_next_instruction` (invoke_context.rs#L310-L321) | `MissingAccount` |

[doc, /docs/core/cpi/cpi-execution "Step 6: Check authorized program"]
> Before proceeding, the runtime calls `check_authorized_program` to verify the target program is
> allowed for CPI. The following programs are blocked:
> - The native loader
> - `bpf_loader` and `bpf_loader_deprecated`
> - `bpf_loader_upgradeable` (except specific management instructions: `upgrade`, `set_authority`,
>   `set_authority_checked` (feature-gated), `extend_program_checked` (feature-gated), `close`)
> - Precompile programs (ed25519, secp256k1, etc.)
> Violation returns `ProgramNotSupported`.

[doc, /docs/core/programs]
> A Solana program is an account that contains executable sBPF bytecode and has its `executable`
> flag set to `true`.

(The "program must be executable" check at CPI time is enforced in agave source, see §2a below,
filled from source.)

## 3. Limits: accounts per CPI, per transaction, instruction data, tx size

[doc, /docs/core/cpi "Limits" table]
> | Max instruction stack depth      | 5 (9 with SIMD-0268)           |
> | CPI invocation cost              | 1,000 CUs (946 with SIMD-0339) |
> | Max PDA signers per CPI          | 16                             |
> | Max CPI instruction data         | 10 KiB (10,240 bytes)          |
> | Max return data                  | 1,024 bytes                    |
> | Max CPI account infos            | 128 (255 with SIMD-0339)\*     |
> | CPI serialization cost           | 1 CU per 250 bytes             |
> | Max account data realloc per CPI | 10,240 bytes (10 KiB)          |

Sources the doc cites: `MAX_INSTRUCTION_STACK_DEPTH`
(agave v3.1.8 program-runtime/src/execution_budget.rs#L8), `MAX_CPI_ACCOUNT_INFOS`
(program-runtime/src/cpi.rs#L122), `MAX_INSTRUCTION_DATA_LEN` (transaction-context/src/lib.rs#L33).

[doc, /docs/core/cpi/cpi-execution, callout]
> Stack height 1 is the initial transaction instruction. Each CPI increments the height by 1. A
> maximum of 5 means a program can make CPIs up to 4 levels deep (8 levels deep with SIMD-0268).

[doc, /docs/core/cpi/cpi-execution "Step 10"]
> The callee runs with the same shared compute meter. All CU consumption by the callee reduces the
> caller's remaining budget.
> ... Calls `pop()` ... to remove the callee's frame and verify that lamport balances are unchanged
> (`UnbalancedInstruction` if not).

(Transaction-level limits — 1,232 bytes, accounts per tx — continue in §3b from /docs/core/transactions.)

### 3b. Transaction-level limits

Source: https://solana.com/docs/core/transactions

[doc, /docs/core/transactions "Key facts"]
> - **Atomic execution**: All instructions succeed or all revert. Fees are still charged on failure.
> - **Size limit**: 1,232 bytes maximum, derived from the IPv6 minimum MTU (1,280 bytes) minus 48
>   bytes for network headers. The v1 format raises this to 4,096 bytes.
> - **Signatures**: Each signer provides one 64-byte Ed25519 signature.
> - **Blockhash expiry**: A transaction's recent blockhash is valid for 150 slots.

[doc, /docs/core/transactions "Limits" table]
> | Max transaction size         | 1,232 bytes           | `PACKET_DATA_SIZE` (solana-sdk packet/src/lib.rs#L32) |
> | Max accounts per transaction | 64                    | Enforced limit (agave v3.1.8 runtime/src/bank.rs#L2942) (128 when `increase_tx_account_lock_limit` is activated, currently inactive) |
> | Blockhash expiry             | 150 slots             | `MAX_PROCESSING_AGE` |
> | Max executed instructions    | 64 (top-level + CPIs) | `MAX_INSTRUCTION_TRACE_LENGTH` (transaction-context/src/lib.rs#L41) |
> | Max signatures per packet    | 12                    | `MAX_SIGNATURES_PER_PACKET` |

Note [inferred]: "64 accounts per transaction" is the account-lock limit on the *resolved* account
list (static keys + lookup-table keys). The 1,232-byte packet is the binding constraint for a
legacy/v0 tx long before 64 accounts (each static key costs 32 bytes). The doc says the v1 format
raises the size to 4,096 bytes; see §10 for the v1 caveats the docs attach (compute-budget
instructions ignored, unset limits default to zero).

## 4. Read any account; write only what you own

Sources: https://solana.com/docs/core/accounts/modification-rules, https://solana.com/docs/core/accounts

[doc, /docs/core/accounts/modification-rules, summary callout]
> Runtime checks after each instruction: only the owner can debit lamports or modify data, data can
> grow max 10 KiB per instruction, owner changes require zero-initialized data, and the executable
> flag is irreversible.

[doc, /docs/core/accounts/modification-rules "Lamports rules"]
> | Only the owner can debit lamports | `set_lamports()` (transaction-context/src/lib.rs#L782-L785): checks `is_owned_by_current_program()` when `lamports < current` | `ExternalAccountLamportSpend` |
> | Read-only accounts cannot have lamports changed | `set_lamports()`: checks `is_writable()` | `ReadonlyLamportChange` |
> | Any program can credit lamports to a writable account | the ownership check only applies when the new balance is less than the current balance; the writable check still applies | `ReadonlyLamportChange` |
> | Lamports must balance across an instruction | `TransactionContext::pop()`: verifies `get_lamports_delta() == 0` | `UnbalancedInstruction` |

[doc, "Data rules"]
> | Only the owner can modify data | `can_data_be_changed()` (transaction-context/src/lib.rs#L1013-L1023): checks `is_owned_by_current_program()` | `ExternalAccountDataModified` |
> | Read-only accounts cannot have data modified | `can_data_be_changed()`: checks `is_writable()` | `ReadonlyDataModified` |

[doc, /docs/core/accounts "Key facts"]
> Only the account's owner program can modify its data or debit lamports.

Reading: the docs state no restriction on reads — the rules above are the complete set of
modification checks, and every account passed to an instruction is deserialised into the program's
input buffer (see /docs/core/programs/program-execution, quoted in §4a). The executor reads the
tracked wallet's token account (owned by the Token program) and the bonding curve (owned by
pump.fun) as plain read-only accounts; it never writes them. [inferred from the doc set; the
absence of a read check is confirmed from source in §4a]

## 5. Compute and fees

Sources: https://solana.com/docs/core/fees, https://solana.com/docs/core/fees/fee-structure,
https://solana.com/docs/core/fees/compute-budget

[doc, /docs/core/fees/fee-structure, summary callout]
> Total fee = base fee (5,000 lamports/signature, 50% burned) + priority fee (CU_price * CU_limit /
> 1M lamports, 100% to validator). Charged whether the transaction succeeds or fails.

[doc, /docs/core/fees/fee-structure "Fee calculation algorithm"]
> The total fee is deducted from the fee payer before execution begins. If the transaction fails,
> the fee is still charged.

[doc, /docs/core/fees/fee-structure "Prioritization fee formula"]
> micro_lamport_fee = compute_unit_price * compute_unit_limit
> prioritization_fee = ceil(micro_lamport_fee / 1,000,000)
>
> The priority fee is based on the requested CU limit, not actual CU usage. Setting a higher limit
> than needed means paying for unused compute units.

[doc, /docs/core/fees/compute-budget "Compute unit limit"]
> Each instruction is allocated a default of 200,000 CUs, and each transaction is capped at
> 1,400,000 CUs. When no explicit `SetComputeUnitLimit` instruction is present, the default is
> calculated based on instruction type:
> default_cu_limit = (num_non_migratable_builtin_instructions * 3,000)
>                  + (num_not_migrated_builtin_instructions * 3,000)
>                  + (num_non_builtin_instructions * 200,000)
>                  + (num_migrated_builtin_instructions * 200,000)
> The result is clamped to `MAX_COMPUTE_UNIT_LIMIT` (1,400,000).

[doc, /docs/core/fees/compute-budget "Constraints and error conditions"]
> - **One per type**: only one of each instruction variant is allowed per transaction. Including
>   duplicates causes a `DuplicateInstruction` error (the entire transaction fails).
> - **`SetComputeUnitLimit`**: any `u32` value is accepted. The effective limit is clamped to
>   `MAX_COMPUTE_UNIT_LIMIT` (1,400,000).

[doc, compute-budget, "Compute budget instructions" table] discriminators: `RequestHeapFrame`=1
(u32), `SetComputeUnitLimit`=2 (u32), `SetComputeUnitPrice`=3 (u64), `SetLoadedAccountsDataSizeLimit`=4 (u32).
Program id `ComputeBudget111111111111111111111111111111`.

[doc, compute-budget, warn callout — matters for the v1 envelope the target moved to]
> **ComputeBudget instructions do not apply to v1 transactions.** This page describes legacy and
> v0 transactions. In the v1 format, ComputeBudget instructions are ignored for configuration (they
> execute as no-ops that still cost 150 CUs and an instruction slot) — the limits and priority fee
> are set directly in the message config, and unset limits default to **zero**, not the values
> below.

[doc, /docs/core/fees "Key facts"]
> **Prioritization fee**: `ceil(compute_unit_price * compute_unit_limit / 1,000,000)` lamports.
> 100% to the validator. In the v1 format the fee is an absolute lamport total set in the message
> config instead.

Scheduler priority, which is what decides our index in the block [doc, fee-structure
"Transaction scheduling priority"]:
> Priority = reward * 1,000,000 / (cost + 1)
> - **reward**: the validator's fee income = prioritization fee + non-burned portion of the base fee.
> - **cost**: the scheduler's estimated CU cost (signature costs + write lock costs + instruction
>   data costs + program execution costs + loaded accounts data size cost).

Scheduler cost constants [doc, compute-budget]: `SIGNATURE_COST` 720 CU, `WRITE_LOCK_UNITS` 300 CU
per writable account, `INSTRUCTION_DATA_BYTES_COST` 4 (per byte), programs execution cost = the CU
limit requested (or default). Consequence [inferred]: a tight `SetComputeUnitLimit` raises priority
for the same lamports paid, because `cost` shrinks; a default 200k-per-instruction budget does the
opposite. The tip transfer (a System instruction, builtin) costs 3,000 CU of budget, not 200k.

### 2a. [source] What the CPI-time program check actually is (agave v3.1.8)

`program-runtime/src/invoke_context.rs`, `prepare_next_instruction`, L403-L419
(https://github.com/anza-xyz/agave/blob/v3.1.8/program-runtime/src/invoke_context.rs#L403-L419):
```rust
            // Find and validate executables / program accounts
            let callee_program_id = &instruction.program_id;
            let program_account_index_in_transaction = self
                .transaction_context
                .find_index_of_account(callee_program_id);
            let program_account_index_in_instruction = program_account_index_in_transaction
                .map(|index| instruction_context.get_index_of_account_in_instruction(index));

            // We first check if the account exists in the transaction, and then see if it is part
            // of the instruction.
            if program_account_index_in_instruction.is_none()
                || program_account_index_in_instruction.unwrap().is_err()
            {
                ic_msg!(self, "Unknown program {}", callee_program_id);
                return Err(InstructionError::MissingAccount);
            }
```
**Consequence for our program** [inferred, directly from the code above]: the pump.fun program
account (and the System program for the tip transfer, and the Token program if we CPI it) must be
passed **as an account of our own instruction**, not merely be present somewhere in the
transaction. The rule is stricter than "in the transaction account list".

The signer/writable checks, same function, L387-L400:
```rust
                // Readonly in caller cannot become writable in callee
                if instruction_account.is_writable() && !caller_instruction_account.is_writable() {
                    ic_msg!(self, "{}'s writable privilege escalated", account_key,);
                    return Err(InstructionError::PrivilegeEscalation);
                }

                // To be signed in the callee,
                // it must be either signed in the caller or by the program
                if instruction_account.is_signer()
                    && !(caller_instruction_account.is_signer() || signers.contains(account_key))
                {
                    ic_msg!(self, "{}'s signer privilege escalated", account_key,);
                    return Err(InstructionError::PrivilegeEscalation);
                }
```
(`signers` is the set of PDAs derived from the seeds passed to `invoke_signed`; with `invoke()` it
is empty, so the only way to be a signer in the callee is to have been a signer in the caller —
which the fee-payer / hot key is.)

There is **no `is_executable` check** in `prepare_next_instruction` in v3.1.8. What happens
instead (`process_executable_chain`, invoke_context.rs L507-L528): the callee's *owner* must be
the native loader or one of `bpf_loader_deprecated`, `bpf_loader`, `bpf_loader_upgradeable`,
`loader_v4`, otherwise `InstructionError::UnsupportedProgramId`; then the loader entry point
(`programs/bpf_loader/src/lib.rs` L420-L427) looks the program up in the program cache:
```rust
    let executor = invoke_context
        .program_cache_for_tx_batch
        .find(program_id)
        .ok_or_else(|| {
            ic_logger_msg!(log_collector, "Program is not cached");
            InstructionError::UnsupportedProgramId
        })?;
```
So "must be executable" in practice means: owned by a loader and deployed (cached as `Loaded`).
A closed or never-deployed program id fails with `UnsupportedProgramId`. The
`check_authorized_program` gate (cpi.rs L193-L222, quoted in §2 from the docs, verified in source)
blocks CPI *into* the loaders themselves and the precompiles.

## 6. Clock sysvar via syscall — no account needed — and its cost

Source: https://solana.com/docs/core/programs/syscall-reference and agave v3.1.8 source.

[doc, /docs/core/programs/syscall-reference "Sysvars" table]
> | `sol_get_clock_sysvar` | Writes the Clock sysvar to a program-provided buffer. | `SyscallGetClockSysvar` (syscalls/src/sysvar.rs#L44) |
> | `sol_get_sysvar` | Generic sysvar access: reads a byte slice from any cached sysvar by its pubkey, offset, and length (SIMD-0127). Feature-gated. | `SyscallGetSysvar` |

[doc, same page, "Syscall costs"]
> Each syscall's base compute unit cost constants are defined in `SVMTransactionExecutionCost`
> (program-runtime/src/execution_budget.rs#L198-L236). Some syscalls combine these constants into
> more complex formulas in their implementation (e.g., scaling with input size or adding
> `syscall_base_cost` overhead).

[source] `syscalls/src/sysvar.rs` L6-L19 (https://github.com/anza-xyz/agave/blob/v3.1.8/syscalls/src/sysvar.rs#L6-L19):
```rust
fn get_sysvar<T: std::fmt::Debug + SysvarSerialize + Clone>(
    sysvar: Result<Arc<T>, InstructionError>,
    var_addr: u64,
    check_aligned: bool,
    memory_mapping: &mut MemoryMapping,
    invoke_context: &mut InvokeContext,
) -> Result<u64, Error> {
    consume_compute_meter(
        invoke_context,
        invoke_context
            .get_execution_cost()
            .sysvar_base_cost
            .saturating_add(size_of::<T>() as u64),
    )?;
```
and `SyscallGetClockSysvar` (L44-L61) calls `get_sysvar(invoke_context.get_sysvar_cache().get_clock(), …)`
— it reads from the runtime's sysvar cache, so **the Clock account does not have to be in the
transaction**.

[source] `program-runtime/src/execution_budget.rs` L206: `sysvar_base_cost: 100,` (and L208
`syscall_base_cost: 100,`).

**Cost of one `sol_get_clock_sysvar`** = `sysvar_base_cost + size_of::<Clock>()` = 100 + 40 =
**140 CU** (Clock is five u64/i64 fields: slot, epoch_start_timestamp, epoch, leader_schedule_epoch,
unix_timestamp = 40 bytes; struct layout verified below in §6a from solana-sdk). The `deadline_slot`
check in `buy_guarded` costs 140 CU and zero accounts.

### 6a. [source] Clock layout (solana-sdk `clock@v2.2.3`, clock/src/lib.rs L149-L203)

`pub type Slot = u64;` (L149), `pub type Epoch = u64;` (L160), `pub type UnixTimestamp = i64;` (L175),
```rust
#[repr(C)]
pub struct Clock {
    pub slot: Slot,
    pub epoch_start_timestamp: UnixTimestamp,
    pub epoch: Epoch,
    pub leader_schedule_epoch: Epoch,
    pub unix_timestamp: UnixTimestamp,
}
```
= 5 × 8 = 40 bytes, `repr(C)`; `slot` is the first u64. So `sol_get_clock_sysvar` costs 140 CU
(§6) and the deadline check reads bytes 0..8 of the buffer. Also from the same file, L133:
`pub const MAX_PROCESSING_AGE: usize = MAX_RECENT_BLOCKHASHES / 2;` with
`const_assert_eq!(MAX_PROCESSING_AGE, 150)` (L131) — the 150-slot blockhash window.

## 7. A failing instruction reverts the whole transaction, including an earlier tip transfer

Sources: https://solana.com/docs/core/transactions,
https://solana.com/docs/core/transactions/transaction-pipeline

[doc, /docs/core/transactions, intro]
> The network processes all instructions in a transaction together. If any instruction fails, the
> entire transaction fails and all state changes are reverted.

[doc, /docs/core/transactions/transaction-pipeline "7. Execute instructions"]
> Instructions execute sequentially in the order they appear in the message. Each instruction
> invocation creates an `InvokeContext` and calls the target program.
> ...
> 5. If any instruction fails, the entire transaction is rolled back. No intermediate state
>    changes are committed.

[doc, same page, "5. Validate nonce and fee payer"]
> The fee is deducted from the fee payer at this stage. A snapshot of the fee-subtracted fee payer
> (and advanced nonce, if applicable) is saved as `RollbackAccounts`, which are the accounts that
> get committed even if execution fails.

[doc, same page, "8. Commit or rollback"]
> If execution succeeds, the modified account states from the `TransactionContext` are written
> back to the `AccountLoader`'s batch-local cache. If execution fails, only the `RollbackAccounts`
> (fee payer with fee deducted and advanced nonce) are written back. The fee is still collected,
> but all other account changes are discarded.

[doc, same page, "6. Load accounts"]
> If account loading fails but the fee payer was successfully validated, the transaction becomes
> a `FeesOnly` result: the fee is still collected but no instructions execute.

**Consequence** [inferred, and consistent with the target's measured behaviour in
`research/docs/target_live/CENSUS_RESULT.md`: "tips on failed transactions revert"]: a System
`transfer` to the relay's tip account placed *before* `buy_guarded` in the same transaction is
undone when `buy_guarded` aborts on its deadline / balance-snapshot / min-out guard. Only the base
fee + prioritization fee is lost on a guard abort. The tip is only paid on a landed, successful
copy — exactly the multicast property the design relies on (§3.3 item 3 of CLAUDE.md). This holds
whether the tip is a separate top-level instruction or a CPI from inside our program.

Two qualifications the docs attach:
- The transaction must *fail* — a guard that returns `Ok(())` without buying would still pay the
  tip. `buy_guarded` must return an error on every abort path. [inferred from the above]
- A Jito bundle is not a transaction; bundle atomicity is a Jito property, not a runtime one, and
  is out of scope of these docs. [open question, see end]

## 8. Durable nonces

Source: https://solana.com/docs/core/transactions/durable-nonces,
https://solana.com/docs/core/transactions/transaction-pipeline

[doc, durable-nonces, warn callout]
> Durable nonces may be deprecated in a future release. See SIMD discussion
> (solana-improvement-documents/discussions/415) for details.

[doc, durable-nonces "How nonce transactions work"]
> A nonce account is a System Program-owned account that stores a `State::Initialized` value
> containing three fields: an **authority** pubkey (who can advance the nonce), a **durable
> nonce** value (a hash derived from a recent blockhash), and **lamports per signature** (the fee
> rate when the nonce was last advanced).
>
> To use a durable nonce:
> 1. Create and initialize a nonce account using `CreateAccount` + `InitializeNonceAccount`
> 2. Build the transaction with `AdvanceNonceAccount` as the **first instruction** and the nonce
>    value as the `recent_blockhash`
> 3. Sign the transaction (can be done offline, since the nonce does not expire)
> 4. Submit when ready

[doc, durable-nonces "Nonce detection"]
> The runtime detects nonce transactions by checking whether the first instruction (index
> `NONCED_TX_MARKER_IX_INDEX` = 0) is a call to the System Program with the `AdvanceNonceAccount`
> instruction. The nonce account must be the first account of that instruction and must be
> writable. See `get_durable_nonce` (svm-transaction/src/svm_message.rs#L89-L121).

[doc, durable-nonces "Nonce validation flow"]
> 1. The nonce's stored `durable_nonce` must differ from the next durable nonce (derived from the
>    current blockhash). This ensures the nonce has not already been used in this block
> 2. The nonce account must be loaded and must parse as `State::Initialized`
> 3. The stored `durable_nonce` must match the transaction's `recent_blockhash`
> The nonce authority signing check is performed later (`validate_transaction_nonce`,
> svm/src/transaction_processor.rs#L676-L729).
> If all checks pass, the nonce is advanced to the next durable nonce value before execution
> begins. On execution failure, the advanced nonce and the fee-deducted fee payer are still
> committed (preventing replay while collecting fees).

[doc, durable-nonces "Nonce failure behavior"]
> If a nonce transaction **fails validation** (nonce already used, authority not signed, account
> not found), the entire transaction is dropped. No fees collected, no state changes.
>
> If a nonce transaction **passes validation but execution fails** (an instruction returns an
> error), the nonce is still advanced and fees are still collected. This prevents the transaction
> from being replayed while ensuring the validator is compensated.

[doc, transaction-pipeline "5. Validate nonce and fee payer"]
> **Nonce validation** (if applicable): For nonce transactions, the validator loads the nonce
> account and verifies:
> - The account is owned by the System Program
> - It parses as `State::Initialized`
> - The stored durable nonce matches the transaction's `recent_blockhash`
> - The nonce can be advanced (its current durable nonce differs from the next durable nonce,
>   i.e., the nonce has not already been used in the current block)
> - The nonce authority has signed the transaction

Also relevant [doc, transaction-pipeline "Fee payer validation"]: a nonce account may itself be
the fee payer ("Account must be a system account or nonce account, otherwise
`InvalidAccountForFee`"; min balance = `rent.minimum_balance(NonceState::size())`).

**Consequence for multicast** [inferred]: a nonce transaction is consumed on its *first* landing
(success or failed execution), so N copies of the same intent over one nonce cannot all land —
the second copy fails validation ("nonce already used") and is dropped with no fee. But that is
the same de-duplication a blockhash gives for free (status cache → `AlreadyProcessed`, pipeline
stage 4), because identical copies share a message hash. Durable nonces buy *no expiry*, which
the design does not want: a stale buy landing 10 minutes later is the failure mode the
`deadline_slot` guard exists to prevent. Also: the "nonce already used in this block" rule (item
1 of the validation flow) means two *different* transactions on the same nonce cannot land in the
same block. Recommendation: no durable nonces on the hot path; blockhash + `deadline_slot`.

## 10. Versioned transactions: v0 (address lookup tables) and v1

Source: https://solana.com/docs/core/transactions/versioned-transactions

[doc, summary callout]
> Solana has three transaction formats: legacy, v0, and v1. **v0** adds Address Lookup Tables
> (ALTs) for referencing accounts via 1-byte indices. **v1** raises the size limit to 4,096 bytes,
> moves resource limits into the message itself, and removes ALTs.

[doc, "v1 activation status" callout]
> The v1 format is active on mainnet, devnet, and testnet. Reading transactions is a breaking
> change: clients that do not opt in fail on v1 transactions.

[doc, "Format comparison"]
> | Limit                 | legacy                     | v0                         | v1                 |
> | Max transaction size  | 1,232 bytes                | 1,232 bytes                | **4,096 bytes**    |
> | Account addresses     | ~32, size-bound            | 64, via lookup tables      | **64, inline**     |
> | Address lookup tables | not supported              | supported                  | **not supported**  |
> | Resource limits       | ComputeBudget instructions | ComputeBudget instructions | **message config** |

[doc, "Accounts in legacy"]
> There is no way to reference an account that is not spelled out in the transaction, which is
> what bounds a legacy transaction to roughly 32 accounts before it runs out of its 1,232 bytes.

[doc, "Resource limits in legacy"]
> Each one costs an instruction slot and 150 compute units. Omitting them is safe: the runtime
> falls back to defaults of 200,000 CU per instruction (capped at 1.4M), a 64 MiB data size limit,
> a 32 KiB heap, and a priority fee of zero.

### 10a. v0 and address lookup tables

[doc, "V0 format"]
> v0 is a legacy message plus two things: a `0x80` version prefix byte and an
> `address_table_lookups` array appended after the instructions.

[doc, "Address lookup tables"]
> An ALT is an onchain account that stores up to 256 public keys. By referencing an ALT, a
> transaction can include additional accounts using 1-byte indices instead of 32-byte public keys,
> significantly reducing per-account overhead.
> At runtime, before execution begins, the validator resolves all ALT references into full public
> keys. The resolved addresses are appended to the static account keys to form the complete
> account keys list. ALT-resolved accounts follow the same ordering as static accounts: writable
> lookups come before read-only lookups.
>
> Address lookup tables only affect how accounts are referenced in the on-wire transaction. At
> execution time, the runtime resolves all indices to full account addresses. ALT-resolved
> accounts can only be writable or read-only (non-signer); they cannot be signers.

Each lookup entry [doc, table]: `account_key` 32 bytes (the ALT account), `writable_indexes`
compact-u16 + N × 1 byte, `readonly_indexes` compact-u16 + N × 1 byte. Overall account cap is
the 64-lock limit of §3b (`Max accounts per transaction: 64`, agave runtime/src/bank.rs#L2942).

### 10b. v1 — what the target moved to on 09-15 (CLAUDE.md §3.1) and what it means for us

[doc, "V1 wire layout"]
> | `0x81`                 | 1 byte       | Version prefix byte — the first byte of the transaction |
> | `header`               | 3 bytes      | MessageHeader (same as legacy)                          |
> | `config_mask`          | 4 bytes      | `u32` LE bitmask marking which config values are present |
> | `recent_blockhash`     | 32 bytes     | Lifetime specifier                                      |
> | `num_instructions`     | 1 byte       | Fixed-width count, max 64                               |
> | `num_addresses`        | 1 byte       | Fixed-width count, max 64                               |
> | `addresses`            | N x 32 bytes | Account addresses, all inline — no lookup table references |
> | `config_values`        | 0–20 bytes   | One value per set mask bit, in bit order (see below)    |
> | `instruction_headers`  | N x 4 bytes  | Per instruction: `program_id_index` (u8), `num_accounts` (u8), `data_len` (u16 LE) |
> | `instruction_payloads` | variable     | Per instruction: account indices, then instruction data |
> | `signatures`           | N x 64 bytes | At the tail, with no length prefix — the count comes from the header |
>
> Two structural differences from legacy and v0 are worth noting when writing a decoder. The
> counts are fixed-width `u8` fields rather than compact-u16, and the instructions are split into
> two runs: every fixed-size header first, then every variable-length payload, instead of each
> instruction being contiguous.

[doc, "Resource limits in v1: the transaction config"]
> | 0–1    | Priority fee                    | u64   | **Total lamports** — both bits set together |
> | 2      | Compute unit limit              | u32   |                                             |
> | 3      | Loaded accounts data size limit | u32   |                                             |
> | 4      | Requested heap size             | u32   |                                             |
> Unknown bits are rejected.
>
> In v1 it is an **absolute total in lamports** — no multiplication, no rounding. Do not carry
> the per-CU arithmetic across. The total fee formula is otherwise unchanged:
> `(signatures × lamports_per_signature) + priority_fee`.

[doc, "ComputeBudget instructions are no-ops in v1"]
> A v1 transaction does not reject ComputeBudget instructions — it **ignores** them for
> configuration. They still execute as successful no-ops, consuming 150 compute units and one of
> the 64 instruction slots while having no effect on the budget.

[doc, "Config fields must be set explicitly"]
> | Compute unit limit        | 200k per instruction, max 1.4M | **0 CU**    | Fails immediately, out of budget |
> | Loaded accounts data size | 64 MiB                         | **0 bytes** | `MaxLoadedAccountsDataSizeExceeded` on the first account loaded |

[doc, "Preparing for v1"]
> - Pass `maxSupportedTransactionVersion: 1` — the JSON **integer** `1`, not the string `"1"` —
>   to `getTransaction` and `getBlock`. Passing `0` fails on v1 transactions exactly like
>   omitting the parameter
> - `getTransaction` fails on a v1 transaction with error `-32015`, and one v1 transaction fails
>   an **entire** `getBlock` response with the same error — there is no partial result.
> - `blockSubscribe` emits `block: null` and stops advancing
> - `getSignaturesForAddress` never inspects transaction bodies, so v1 signatures list normally.
> - Opted-in responses include a `transactionConfig` object in the message for v1 transactions
>   (absent entirely for legacy and v0). Pipelines that derive priority fees or compute limits by
>   scanning for ComputeBudget instructions silently report **zero** for every v1 transaction.
> - Use `encoding: 'base64'` when you decode transactions client-side, and for
>   `sendTransaction`/`simulateTransaction` with transactions over 1,232 bytes — base58 encoding
>   remains capped at the old size.
> - Client library support requires recent versions: `@solana/kit` 8.0+, Agave 4.2.x-generation
>   Rust crates, or web3.js v3.

**Consequences for the program and the bot** [inferred from the quotes above]:
- The on-chain program is format-agnostic: it sees only its instruction and accounts. Nothing in
  §1–§7 changes with v1. (The Clock syscall, CPI rules, atomicity and fee-on-failure are runtime
  properties, not message-format properties.)
- The bot's landing engine gains a real choice: v1 gives 4,096 bytes and 64 inline addresses
  with no ALT, one fixed-offset priority fee in lamports, and no ComputeBudget instructions;
  legacy/v0 keep 1,232 bytes. A pump.fun buy (≈16 accounts) + tip + our program fits either.
- The target's 7-byte "compute-budget tail" signal tag (CLAUDE.md §3.4) is a ComputeBudget
  instruction data suffix; in a v1 transaction such instructions are no-ops, so his v1 traffic
  carries its config in the message instead — consistent with CLAUDE.md §3.1's note that
  "compute budget may sit in the message's `transactionConfig`". Detector tier 2 must read both.
- Sending v1 needs Agave 4.2.x-generation Rust SDK crates (doc quote above) — a build-time
  dependency choice for the bot, not the program.

## 9. `CreateAccountWithSeed` — derivation, signers, and the need for the owner program to initialise

Sources: https://solana.com/docs/core/programs/builtin-programs; solana-sdk `pubkey/src/lib.rs`
(tag `clock@v2.2.3`); agave v3.1.8 `programs/system/src/system_processor.rs`; solana-sdk
`system-interface/src/instruction.rs` (master).

[doc, builtin-programs "The System Program"]
> The System Program (`11111111111111111111111111111111`) is the only program that can create new
> accounts. All new accounts are initially owned by the System Program, though ownership is
> typically reassigned upon creation. The System Program consumes `DEFAULT_COMPUTE_UNITS` (150
> CUs) per instruction.

[doc, builtin-programs, instruction table]
> | `CreateAccountWithSeed` | Same as `CreateAccount`, but derives the new account's address from an account's pubkey, a seed string, and the owner program. The account whose pubkey was used to derive the address and the payer must sign. |
> | `Transfer` | Transfers lamports between accounts. The sender must sign. |

### 9a. [source] Derivation = sha256(base ‖ seed ‖ owner)

solana-sdk `pubkey/src/lib.rs` (https://github.com/anza-xyz/solana-sdk/blob/clock%40v2.2.3/pubkey/src/lib.rs#L522-L540):
```rust
    pub fn create_with_seed(
        base: &Pubkey,
        seed: &str,
        owner: &Pubkey,
    ) -> Result<Pubkey, PubkeyError> {
        if seed.len() > MAX_SEED_LEN {
            return Err(PubkeyError::MaxSeedLengthExceeded);
        }

        let owner = owner.as_ref();
        if owner.len() >= PDA_MARKER.len() {
            let slice = &owner[owner.len() - PDA_MARKER.len()..];
            if slice == PDA_MARKER {
                return Err(PubkeyError::IllegalOwner);
            }
        }
        let hash = solana_sha256_hasher::hashv(&[base.as_ref(), seed.as_ref(), owner]);
        Ok(Pubkey::from(hash.to_bytes()))
    }
```
with `pub const MAX_SEED_LEN: usize = 32;` (L45) and `const PDA_MARKER: &[u8; 21] =
b"ProgramDerivedAddress";` (L52). The seed is a UTF-8 `&str` of at most 32 bytes; the target's
12-hex-char seed (`facts/token_layout.md` §4) is well inside that. No bump, no curve check: the
address is a plain sha256 and *may* be on-curve, which is fine because only `base`'s signature
can ever act for it (next section).

### 9b. [source] Who must sign, and what the System program does (agave v3.1.8 system_processor.rs)

Handler, L318-L341:
```rust
        SystemInstruction::CreateAccountWithSeed { base, seed, lamports, space, owner } => {
            instruction_context.check_number_of_instruction_accounts(2)?;
            let to_address = Address::create(
                instruction_context.get_key_of_instruction_account(1)?,
                Some((&base, &seed, &owner)),
                invoke_context,
            )?;
            create_account(0, 1, &to_address, lamports, space, &owner, &signers, invoke_context, &instruction_context)
        }
```
`Address::create` (L40-L66) re-derives and rejects a mismatch:
```rust
            let address_with_seed = Pubkey::create_with_seed(base, seed, owner).map_err(|e| e as u64)?;
            // re-derive the address, must match the supplied address
            if *address != address_with_seed {
                ...
                return Err(SystemError::AddressWithSeedMismatch.into());
            }
```
`Address::is_signer` (L33-L39) — the **base** signs for a seeded address, not the address itself:
```rust
    fn is_signer(&self, signers: &HashSet<Pubkey>) -> bool {
        if let Some(base) = self.base {
            signers.contains(&base)
        } else {
            signers.contains(&self.address)
        }
    }
```
`create_account` (L147-L177) → `allocate_and_assign` (L134) → `allocate` (L72-L110) and `assign` (L114-L132):
```rust
    if !address.is_signer(signers) {
        ic_msg!(invoke_context, "Allocate: 'to' account {:?} must sign", address);
        return Err(InstructionError::MissingRequiredSignature);
    }
    // if it looks like the `to` account is already in use, bail
    if !account.get_data().is_empty() || !system_program::check_id(account.get_owner()) {
        ...
        return Err(SystemError::AccountAlreadyInUse.into());
    }
    ...
    account.set_data_length(space as usize)?;
```
and before that, in `create_account`:
```rust
        if to.get_lamports() > 0 {
            ic_msg!(invoke_context, "Create Account: account {:?} already in use", to_address);
            return Err(SystemError::AccountAlreadyInUse.into());
        }
```
then `transfer(0, 1, lamports, …)` (L209-L233) which requires account 0 (`from`, the payer) to be
a signer: `if !instruction_context.is_instruction_account_signer(from_account_index)? { … return
Err(InstructionError::MissingRequiredSignature); }`.

Builder, solana-sdk `system-interface/src/instruction.rs` L517-L545 (master):
```rust
pub fn create_account_with_seed(
    from_address: &Address,
    to_address: &Address, // must match create_with_seed(base, seed, owner)
    base: &Address, seed: &str, lamports: u64, space: u64, owner: &Address,
) -> Instruction {
    let mut account_metas = vec![
        AccountMeta::new(*from_address, true),
        AccountMeta::new(*to_address, false),
    ];
    if base != from_address {
        account_metas.push(AccountMeta::new_readonly(*base, true));
    }
```
Data layout: bincode of `SystemInstruction` (enum index as u32 LE; `CreateAccountWithSeed` is
variant **3** — the enum order at L99-L134 is `CreateAccount`=0 (L99), `Assign`=1 (L114), `Transfer`=2 (L124),
`CreateAccountWithSeed`=3 (L134)), then `base` 32 bytes, `seed` as u64 LE length + bytes, `lamports` u64,
`space` u64, `owner` 32 bytes. [source: enum order read from the file; bincode enum/string
encoding is the standard one; agave's own tests build the instruction with
`bincode::serialize(&SystemInstruction::CreateAccountWithSeed { … })` (system_processor.rs L638, L679),
so bincode is the wire encoding. Cross-check the byte offsets against a decoded target transaction in
`facts/pump_wire.md` / `his_semantics.md` before hard-coding them.]

**Facts the design needs** [inferred from the source above]:
1. Accounts: `[from (writable, signer), to (writable, not signer)]`, plus `base` (readonly,
   signer) only when `base != from`. When the hot key is both payer and base — the target's
   shape, `base = target`, `from = target` — the instruction carries two accounts and one signer.
2. The new account gets `space` zeroed bytes, `owner` set, `lamports` credited — **and nothing
   else**. The System program never writes token state. The Token program must then run
   `InitializeAccount3 { owner }` (discriminator byte 18 + 32-byte owner, Token-2022 same
   numbering — `facts/token_layout.md` §4) on it in the same transaction, or the pump.fun `buy`
   CPI will fail on an uninitialised token account. Token-2022's `InitializeAccount3` accepts a
   `data_len` ≥ the required length (`token_layout.md` §4), which is why the target's 182-byte
   one-size allocation works.
3. Duplicate copies of a multicast fail *cheaply and early* at `CreateAccountWithSeed` with
   `AccountAlreadyInUse` (lamports > 0 / data non-empty / owner not System), before any pump.fun
   CPI runs — matching the target's observed `0@CreateAccountWithSeed` failures
   (`token_layout.md` §4, 2,820 × 0x1c). Since the whole transaction reverts (§7), the tip in the
   losing copies is refunded; only base + priority fee is burned per losing copy.
4. Because the derived address is deterministic in (base, seed, owner), every multicast copy of
   one intent can name the same token account, and `sell_keep` later can find it without an ATA
   lookup. A **new seed per intent** is required to re-enter a mint whose seeded account still
   exists (or `CloseAccount` first).
5. A CPI from our program to `CreateAccountWithSeed` is allowed by §1 (the hot key is a tx
   signer; `invoke()` forwards it) and the System program is an authorised CPI target (§2: only
   the loaders and precompiles are blocked). Cost: 150 CU (doc) + the CPI invocation cost
   (1,000 CU, §3).

### 4a. Reads: every account of the instruction is serialised into the program's input, owner or not

Source: https://solana.com/docs/core/accounts/account-runtime

[doc, "BPF serialization format"]
> When a program is invoked, the runtime serializes accounts into a contiguous memory buffer and
> passes it to the BPF VM. ... The buffer begins with a `u64` (8 bytes, little-endian) containing
> the number of accounts. Then, for each account in the instruction, the buffer contains:
> | 0  | 1  | duplicate marker | `u8` (`0xFF` = unique, index = duplicate of that account) |
> | 1  | 1  | is_signer        | `u8` (0 or 1) |
> | 2  | 1  | is_writable      | `u8` (0 or 1) |
> | 3  | 1  | executable       | `u8` (0 or 1) |
> | 4  | 4  | original_data_len (reserved, always 0) | `[0u8; 4]` |
> | 8  | 32 | key              | `Pubkey` |
> | 40 | 32 | owner            | `Pubkey` |
> | 72 | 8  | lamports         | `u64` (little-endian) |
> | 80 | 8  | data_len         | `u64` (little-endian) |
> | 88 | data_len | data       | `[u8]` |
> | 88 + data_len | 10240 + padding | realloc space + alignment | Zero-filled to `MAX_PERMITTED_DATA_INCREASE` (10 KiB) + padding to align to `BPF_ALIGN_OF_U128` (8 bytes) |
> | ... | 8 | rent_epoch      | `u64` (little-endian) |

The data of every account in the instruction is handed to the program unconditionally — there is
no owner filter on the way in; the only owner checks are the modification checks of §4 applied on
the way *out* (`deserialize_parameters_aligned()`, and `can_data_be_changed()` /
`set_lamports()` per the modification-rules page). So `buy_guarded` may read the tracked
wallet's token account (owner: Token / Token-2022) and the bonding curve (owner: pump.fun)
as read-only accounts. [inferred from the two pages]

[doc, "Account deduplication"]
> For duplicate accounts, only 1 byte (the duplicate marker with the index of the original) plus
> 7 bytes of padding are written.
> ... only one mutable borrow can be held at a time. Attempting to borrow the same account
> mutably through two different instruction account indices simultaneously returns
> `InstructionError::AccountBorrowFailed`.

[doc, "Account loading" item 4 — matters for the balance-snapshot guard]
> **Non-existent accounts**: Accounts that do not exist onchain are loaded as default accounts (0
> lamports, empty data, owned by system program) with `rent_epoch` set to `u64::MAX`.

**Consequence** [inferred]: if the tracked wallet has already closed its token account for the
coin, the account our transaction names still loads — with `data_len = 0`, owner = System. The
guard must treat `data_len < 165` (or owner ∉ {Token, Token-2022}) as "balance 0" and abort,
never index into the data. This is the "already sold" case of `tracked_balance_min` in
CLAUDE.md §3.4, and it costs nothing extra: no account has to exist for the transaction to load.

[doc, "Account loading" item 3]
> **Program account validation**: Every program invoked by an instruction must exist and be
> owned by a valid loader: one of the `PROGRAM_OWNERS` (BPF Loader Upgradeable, BPF Loader, BPF
> Loader Deprecated, Loader V4) or the native loader. If the program account does not exist, the
> transaction fails with `TransactionError::ProgramAccountNotFound`. If it exists but has an
> invalid owner, the transaction fails with `TransactionError::InvalidProgramForExecution`.

(This is the transaction-level counterpart of the CPI-time check in §2a: for *top-level*
instructions the loader validates program ownership before execution; for a CPI target the check
is `MissingAccount` if absent from the caller instruction, then `UnsupportedProgramId` if not
loader-owned / not cached.)

---

## Summary table — the ten rules, with the shortest citation

| # | Rule | Verified value / wording | Where |
|---|---|---|---|
| 1 | tx signer forwarded through `invoke()` | "An account can be a signer in the callee only if (a) it was already a signer in the caller, OR (b) it is a PDA…" ; source: `caller_instruction_account.is_signer() \|\| signers.contains(account_key)` | /docs/core/cpi/cpi-execution; invoke_context.rs L395-L400 |
| 2 | callee program in the account list, executable | `MissingAccount` unless the program account is in the **calling instruction's** accounts; owner must be a loader and the program cached (`UnsupportedProgramId`); CPI into loaders/precompiles → `ProgramNotSupported` | invoke_context.rs L403-L419, L515-L528; bpf_loader lib.rs L421-L427; cpi.rs L193-L222 |
| 3 | limits | CPI account infos 128 (255 w/ SIMD-0339); CPI data 10,240 B; stack depth 5 (9); tx 1,232 B (v1: 4,096); 64 account locks per tx; 64 executed instructions; 12 signatures | /docs/core/cpi, /docs/core/transactions |
| 4 | read any, write owned | "Only the account's owner program can modify its data or debit lamports. Any program can credit lamports to any writable account." All instruction accounts serialised in | /docs/core/accounts, /accounts/modification-rules, /accounts/account-runtime |
| 5 | compute & fees | 200,000 CU default per non-builtin ix, 3,000 per builtin, 1,400,000 max; `prioritization_fee = ceil(cu_price × cu_limit / 1e6)`; "If the transaction fails, the fee is still charged."; v1: fee is a lamport total in the message config, CB instructions are no-ops, unset limits = 0 | /docs/core/fees/fee-structure, /fees/compute-budget, /transactions/versioned-transactions |
| 6 | Clock via syscall | `sol_get_clock_sysvar` reads the sysvar cache, no account; cost `sysvar_base_cost(100) + size_of::<Clock>()(40)` = 140 CU | syscall-reference; syscalls/src/sysvar.rs L6-L19; execution_budget.rs L206 |
| 7 | failure reverts all incl. tip | "If execution fails, only the `RollbackAccounts` (fee payer with fee deducted and advanced nonce) are written back. The fee is still collected, but all other account changes are discarded." | /docs/core/transactions/transaction-pipeline §8 |
| 8 | durable nonce | `AdvanceNonceAccount` first instruction (index 0), nonce account first account and writable; authority must sign; "the nonce does not expire"; advanced + fee charged when execution fails; dropped with no fee when validation fails; may be deprecated (SIMD discussion 415) | /docs/core/transactions/durable-nonces |
| 9 | `CreateAccountWithSeed` | `sha256(base ‖ seed ‖ owner)`, seed ≤ 32 B, owner must not end in `ProgramDerivedAddress`; base signs (`Address::is_signer`), payer signs; account gets zeroed `space` + `owner`; token init is the Token program's `InitializeAccount3` (byte 18) | pubkey/src/lib.rs L522-L540; system_processor.rs L33-L39, L72-L132, L147-L177, L318-L341 |
| 10 | ALT / v0 / v1 | ALT = up to 256 keys, 1-byte indices, resolved before execution, "they cannot be signers"; v1 = 0x81, 4,096 B, 64 inline addresses, **no ALTs**, config in message | /docs/core/transactions/versioned-transactions |

## Open questions (not answerable from the docs read)

1. **Jito bundles**: bundle atomicity ("all land or none") and tip-on-failure semantics are Jito
   relay properties, not Solana runtime properties. The docs above say nothing about them; the
   target's multicast relies on the runtime revert (§7) per transaction. Needs the Jito docs.
2. **Which SIMD feature gates are live on mainnet today** (SIMD-0268 depth 9, SIMD-0339 255
   account infos / 946 CU invoke, `increase_tx_account_lock_limit`, `stricter_abi_and_runtime_constraints`):
   the docs state the pre- and post-values but not activation status except "currently inactive"
   for the 128-lock feature. The bot should not assume the higher limits; the program never gets
   near them (a pump.fun buy is ≈16 accounts).
3. **v1 sending path**: the doc says building v1 needs "Agave 4.2.x-generation Rust crates" or
   `@solana/kit` 8.0+, while the docs' own source links are pinned to agave v3.1.8 /
   solana-sdk `clock@v2.2.3`. Which crate versions the bot must pin to *send* v1 (and whether
   pinocchio's CPI path has anything version-specific — it should not, since the program never
   sees the envelope) is for the bot build stage, not the program.
4. **Bincode byte offsets of `SystemInstruction::CreateAccountWithSeed`** are stated from the
   enum order + standard bincode encoding; cross-check against a decoded target transaction in
   `facts/pump_wire_evidence.json` / `his_semantics.md` before hard-coding.
5. **Rent minimums** for the seeded token account: `token_layout.md` §4 notes live mainnet on
   2026-09-17 differs from the classic 6,960 lamports/byte figure; the program does not compute
   rent (the bot passes `lamports`), but the bot must fetch `getMinimumBalanceForRentExemption`
   rather than hard-code 2,157,600.

## Mapping onto the Phase-1 design (BUILD_LOG.md: `guard` without CPI, then a top-level pump `buy`; `sell_keep` with a CPI to `pump.sell`)

- `guard { deadline_slot, tracked_min }` as a **separate top-level instruction placed before the
  bot-built pump `buy_exact_sol_in`**: if it returns an error the whole transaction — the buy
  after it and the tip transfer wherever it sits — is discarded and only base + priority fee is
  charged (§7, pipeline stages 7-8). It needs only the Clock syscall (§6, 140 CU, no Clock
  account) and the tracked wallet's token account as a read-only account (§4/§4a; a closed
  account loads as empty data, treat as balance 0). No CPI, so §1/§2a do not apply to it.
  Budget for it: it is a non-builtin instruction, so it adds 200,000 CU to the *default* limit —
  set `SetComputeUnitLimit` explicitly (legacy/v0) or the config CU field (v1) so the priority
  fee and scheduler cost are not inflated by it (§5).
- `sell_keep { tokens_to_keep, min_sol_out }`: the CPI to `pump.sell` is authorised by §1 (the hot
  key signed the transaction; `invoke()` forwards it, no seeds); the pump.fun program account
  **must be in `sell_keep`'s own account list** (§2a, `MissingAccount` otherwise), and pump.fun's
  accounts are forwarded with privileges ≤ what the bot granted to `sell_keep` (§1 rule 3; a
  writable-in-callee account must be writable in our instruction). Cost: 1,000 CU invocation +
  1 CU per 250 B of account data serialised + pump.fun's own CU, all from the one shared meter
  (§3). Pump.fun's `sell` runs at stack height 2, so depth is not a concern (limit 5).
- The tip: a System `transfer` (builtin, 3,000 CU of default budget, 150 CU actual) as a
  top-level instruction; reverted with the rest on any failure (§7). Whether placed before or
  after the guard makes no difference to what is charged on failure.
- Multicast copies of one intent: identical messages de-duplicate via the status cache
  (`AlreadyProcessed`, pipeline stage 4); copies that differ (per-relay tip account) are
  distinct transactions, and the first to land makes the rest fail at the guard (balance
  snapshot / seeded account already in use, §9b item 3) — paying base + priority fee, not the tip.
