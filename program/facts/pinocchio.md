# pinocchio — exact API facts for the executor program (fact-finder PINOCCHIO)

Written 2026-09-17. Every claim cites the file it was copied from. Source of truth: the published
crate tarball `pinocchio-0.11.2.crate` (44,833 bytes) downloaded from
`https://static.crates.io/crates/pinocchio/pinocchio-0.11.2.crate` and unpacked under the session
scratchpad (`/tmp/claude-1000/-home-mdghlas-HFT-system/d7c30540-f3d9-4a8a-9a45-347dfe7d1615/scratchpad/pinocchio-0.11.2/`).
Dependency crates (`solana-account-view`, `solana-address`, `solana-instruction-view`,
`solana-program-error`) were unpacked the same way; paths are given per section.

STATUS: COMPLETE (2026-09-17). Sections 0–11 below; open questions at the end.

## 0. Version and naming (the prompt's names are stale)

- crates.io `max_version` = **0.11.2**, published 2026-06-09T15:08:09Z, `rust_version` 1.89.0
  [source: `https://crates.io/api/v1/crates/pinocchio` JSON, read 2026-09-17]. Previous: 0.11.1 (2026-04-10),
  0.11.0 (2026-04-08), 0.10.2 (2026-02-04, rust 1.84), 0.9.3 (2026-03-13, rust 1.79 — a back-port line).
- Git sha of the release: `7cb9aa6f07e671de65fd1bd49c61819240adb8ab`, `path_in_vcs = "sdk"`
  [`pinocchio-0.11.2/.cargo_vcs_info.json`].
- **Renames in 0.11.x**: `AccountInfo` → **`AccountView`**, `Pubkey` → **`Address`**. In 0.11 pinocchio itself
  contains only `entrypoint/` and `sysvars/`; account, address, error, instruction and CPI types are
  **re-exported from separate crates** [`pinocchio-0.11.2/src/lib.rs` lines 360–367]:

  ```rust
  pub use {
      solana_account_view::{self as account, AccountView},
      solana_address::{self as address, Address},
      solana_program_error::{self as error, ProgramResult},
  };
  #[cfg(feature = "cpi")]
  pub use {solana_instruction_view as instruction, solana_instruction_view::cpi};
  ```
  So the module paths are `pinocchio::account`, `pinocchio::address`, `pinocchio::error`,
  `pinocchio::instruction`, `pinocchio::cpi` (the last two only with feature `cpi`).
  There is **no** `pinocchio::account_info`, `pinocchio::pubkey`, `pinocchio::program_error` module in 0.11.2.

- Crate `Cargo.toml` (normalized) [`pinocchio-0.11.2/Cargo.toml`]:
  ```toml
  [package]  edition = "2021"  rust-version = "1.89.0"  name = "pinocchio"  version = "0.11.2"
  [features]
  account-resize = []
  alloc = ["solana-instruction-view?/slice-cpi"]
  copy = ["solana-account-view/copy", "solana-address/copy"]
  cpi = ["dep:solana-instruction-view"]
  default = ["alloc", "copy", "sha2"]
  sha2 = ["solana-address/sha2"]
  unsafe-account-resize = []
  [dependencies.solana-account-view]      version = "2.0"
  [dependencies.solana-address]           version = "2.0"  features = ["syscalls"]
  [dependencies.solana-instruction-view]  version = "2.1"  features = ["cpi"]  optional = true
  [dependencies.solana-program-error]     version = "3.0"
  [target.'cfg(any(target_os = "solana", target_arch = "bpf"))'.dependencies.solana-define-syscall] version = "5.0"
  ```
  Note: `slice_invoke` (the `slice-cpi` feature of solana-instruction-view) is pulled in by pinocchio's
  **`alloc`** feature, so with `default-features = false` there is no `slice_invoke` unless enabled directly.

- Other top-level items [`src/lib.rs` 378–385, 527–559]:
  ```rust
  pub const MAX_TX_ACCOUNTS: usize = u8::MAX as usize;   // 255
  pub const SUCCESS: u64 = 0;
  pub mod hint { pub const fn cold_path(); pub const fn likely(b: bool) -> bool; pub const fn unlikely(b: bool) -> bool; }
  ```
  `pinocchio::syscalls` = `solana_define_syscall::definitions` only when `target_os = "solana"` [`src/lib.rs` 348–349].

## 1. Crate-level docs: the sanctioned macro combinations (copied from `src/lib.rs` lines 4–339)

Handler signature for the standard entrypoint (**`&mut [AccountView]`**, not `&[AccountInfo]`):
```rust
use pinocchio::{AccountView, Address, entrypoint, ProgramResult};
entrypoint!(process_instruction);
pub fn process_instruction(
  program_id: &Address,
  accounts: &mut [AccountView],
  instruction_data: &[u8],
) -> ProgramResult { Ok(()) }
```
- `entrypoint!(f)` ≡ `program_entrypoint!(f); default_allocator!(); default_panic_handler!();`
- "When all dependencies are `no_std`, you should use `nostd_panic_handler!` instead of
  `default_panic_handler!` ... There's no need to do this when any dependency is `std` since rust compiler
  will emit a panic handler."
- The `no_allocator!` example in the docs:
  ```rust
  program_entrypoint!(process_instruction);
  default_panic_handler!();
  no_allocator!();
  ```
- `lazy_program_entrypoint!` example: `pub fn process_instruction(mut context: InstructionContext) -> ProgramResult`
  with `InstructionContext::{remaining, next_account, instruction_data, program_id}`; "does not set up a global
  allocator nor a panic handler".
- `no_allocator!` "emits an `allocate_unchecked` helper function" — `allocate_unchecked::<T>(offset)` returns
  `&mut T` in the 32 KB heap region; developer must keep offsets non-overlapping.
- `nostd_panic_handler!`: "logs the location (file, line and column) where the panic occurred and then calls the
  `abort()` syscall. The `default_panic_handler!` macro only works in an `std` context."
- Disabling alloc: `pinocchio = { version = "0.11", default-features = false }`; enabling CPI:
  `pinocchio = { version = "0.11", features = ["cpi"] }`.
- `account-resize` costs "2 CUs per account" at the entrypoint; we do not need it.
- Library + binary convention: gate the entrypoint module behind a `bpf-entrypoint` feature and build with
  `cargo build-sbf --features bpf-entrypoint`.
- Upstream BPF (`target_arch = bpf`, not our target) needs `solana-define-syscall = { version = "5.0",
  features = ["unstable-static-syscalls"] }` and `#![no_std]` + `nostd_panic_handler!`.

## 2. Entrypoint macros — exact expansions (`pinocchio-0.11.2/src/entrypoint/mod.rs`)

```rust
// lines 189–199 — NOTE: gated on #[cfg(feature = "alloc")] → does NOT exist with default-features = false
#[cfg(feature = "alloc")]
#[macro_export]
macro_rules! entrypoint {
    ( $process_instruction:expr ) => { $crate::entrypoint!($process_instruction, { $crate::MAX_TX_ACCOUNTS }); };
    ( $process_instruction:expr, $maximum:expr ) => {
        $crate::program_entrypoint!($process_instruction, $maximum);
        $crate::default_allocator!();
        $crate::default_panic_handler!();
    };
}
// lines 224–236
#[macro_export]
macro_rules! program_entrypoint {
    ( $process_instruction:expr ) => { $crate::program_entrypoint!($process_instruction, { $crate::MAX_TX_ACCOUNTS }); };
    ( $process_instruction:expr, $maximum:expr ) => {
        #[no_mangle]
        pub unsafe extern "C" fn entrypoint(input: *mut u8) -> u64 {
            $crate::entrypoint::process_entrypoint::<$maximum>(input, $process_instruction)
        }
    };
}
// lines 256–277
#[inline(always)]
pub unsafe fn process_entrypoint<const MAX_ACCOUNTS: usize>(
    input: *mut u8,
    process_instruction: fn(&Address, &mut [AccountView], &[u8]) -> ProgramResult,
) -> u64   // Ok(()) => SUCCESS (0); Err(e) => program_error_to_u64(e) i.e. `error.into()`
```
- The second macro argument is the **maximum number of accounts** the entrypoint will deserialize
  (`[MaybeUninit<AccountView>; MAX_ACCOUNTS]` on the stack). Docs (lines 122–126): "If the program receives
  more accounts than the specified maximum, these accounts will be ignored." Default is `MAX_TX_ACCOUNTS` = 255.
  For `sell_keep` (pump.fun `sell` takes 14 accounts, ours adds none) a bound like 24 is enough and shrinks the
  entrypoint stack frame.
- Docs lines 181–186: "The compiler may inline the instruction handler ... into the generated `entrypoint`,
  which can significantly increase the entrypoint stack frame. ... consider adding `#[inline(never)]` to the
  instruction handler ... to avoid BPF stack overflows."
- Docs lines 166–179 (verbatim intent): "When the program and all its dependencies are `no_std`, it is
  necessary to set a `#[panic_handler]` ... done by the `nostd_panic_handler` macro. In this case, it is not
  possible to use the `entrypoint` macro. Use the `program_entrypoint!` macro instead and set up the allocator
  and panic handler manually."
- `default_panic_handler!` (lines 553–570): emits `#[no_mangle] fn custom_panic(info: &PanicInfo)` only under
  `cfg(any(target_os = "solana", target_arch = "bpf"))`; it is a *hook* used by the std panic handler.
- `nostd_panic_handler!` (lines 578–612): emits `#[panic_handler] fn handler(info) -> !` under
  `cfg(target_os = "solana")`, calling `sol_panic_(file, len, line, column)` (or `sol_log_` + `abort()`); on
  non-solana targets it emits `mod __private_panic_handler { extern crate std as __std; }` so host unit tests link std.
- `default_allocator!` (lines 620–645, `#[cfg(feature = "alloc")]`): `#[global_allocator] static A: BumpAllocator =
  BumpAllocator::new_unchecked(HEAP_START_ADDRESS as usize, MAX_HEAP_LENGTH as usize)`.
- `no_allocator!` (lines 655–710): `#[global_allocator] static A: NoAllocator` (its `alloc()` **panics**:
  `"** NoAllocator::alloc() does not allocate memory **"`, line 724), plus the emitted helper
  `pub unsafe fn allocate_unchecked<T: Sized>(offset: usize) -> &'static mut T` with compile-time asserts
  `"allocation exceeds heap size"` and `"offset is not aligned"`. Also emits the `extern crate std` shim for
  non-solana targets.
- Constants (lines 81–91): `HEAP_START_ADDRESS: u64 = 0x300000000`; `HEAP_LENGTH: usize = 32*1024`
  (**deprecated since 0.10.0**); `MAX_HEAP_LENGTH: u32 = 256*1024`; `NON_DUP_MARKER: u8 = u8::MAX`.

### 2.1 The minimal correct combination for OUR program (no_std, no allocator, CPI, host-testable)

Derived strictly from the docs above:
```rust
#![no_std]
use pinocchio::{program_entrypoint, no_allocator, nostd_panic_handler, AccountView, Address, ProgramResult};
program_entrypoint!(process_instruction, 24);   // 24 = our max accounts; ignored extras
no_allocator!();
nostd_panic_handler!();
#[inline(never)]
pub fn process_instruction(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult { ... }
```
Cargo.toml dependency: `pinocchio = { version = "0.11.2", default-features = false, features = ["cpi"] }`.
Consequences of `default-features = false`: no `entrypoint!`, no `default_allocator!`, no `BumpAllocator`,
no `invoke_with_slice` / `invoke_signed_with_slice` (those need `alloc` → `slice-cpi`); `copy` off means
`AccountView`/`Address` are not `Copy` (they are still `Clone`); `sha2` off means no `Address::find_program_address`
hashing on host (we do not need PDA derivation: pump.fun accounts arrive pre-derived from the bot).
**If `copy`/`sha2` turn out to be needed, add them explicitly: `features = ["cpi", "copy"]`.**

## 3. AccountView — exact API (`solana-account-view-2.1.0/src/lib.rs`; cargo resolves 2.1.0 for `^2.0`)

`#![no_std]`; features: `copy = ["solana-address/copy"]`; deps `solana-address 2.7.0`, `solana-program-error 3.0.0`.
```rust
pub const MAX_PERMITTED_DATA_INCREASE: usize = 1_024 * 10;      // line 21
pub const NOT_BORROWED: u8 = u8::MAX;                             // line 26
#[repr(C)] pub struct RuntimeAccount { pub borrow_state: u8, pub is_signer: u8, pub is_writable: u8, pub executable: u8,
    pub padding: [u8; 4], pub address: Address, pub owner: Address, pub lamports: u64, pub data_len: u64 }   // lines 37–76
#[derive(Clone, PartialEq, Eq, Debug)] pub struct AccountView { raw: *mut RuntimeAccount }              // line 98
impl AccountView {
    pub unsafe fn new_unchecked(raw: *mut RuntimeAccount) -> Self;            // 114
    pub fn address(&self) -> &Address;                                        // 120   (this is the old `key()`)
    pub fn owner(&self) -> &Address;                                          // 137
    pub fn is_signer(&self) -> bool;                                          // 144
    pub fn is_writable(&self) -> bool;                                        // 151
    pub fn executable(&self) -> bool;                                         // 159
    pub fn data_len(&self) -> usize;                                          // 166
    pub fn lamports(&self) -> u64;                                            // 173
    pub fn set_lamports(&mut self, lamports: u64);                            // 180
    pub fn is_data_empty(&self) -> bool;                                      // 191
    pub fn owned_by(&self, program: &Address) -> bool;                        // 197   (recommended for owner checks)
    pub unsafe fn assign(&mut self, new_owner: &Address);                     // 210
    pub fn is_borrowed(&self) -> bool;  pub fn is_borrowed_mut(&self) -> bool; // 216, 222
    pub unsafe fn borrow_unchecked(&self) -> &[u8];                           // 233   (old borrow_data_unchecked)
    pub unsafe fn borrow_unchecked_mut(&mut self) -> &mut [u8];               // 245
    pub fn try_borrow(&self) -> Result<Ref<'_, [u8]>, ProgramError>;          // 251   (old try_borrow_data)
    pub fn try_borrow_mut(&mut self) -> Result<RefMut<'_, [u8]>, ProgramError>; // 274
    pub fn check_borrow(&self) -> Result<(), ProgramError>;                   // 300   Err(AccountBorrowFailed) if borrow_state < 2
    pub fn check_borrow_mut(&self) -> Result<(), ProgramError>;               // 314   Err(AccountBorrowFailed) if borrow_state != NOT_BORROWED
    pub fn close(&mut self) -> ProgramResult;  pub unsafe fn close_unchecked(&mut self); // 336, 371
    pub fn account_ptr(&self) -> *const RuntimeAccount;  pub fn account_mut_ptr(&mut self) -> *mut RuntimeAccount; // 382, 387
    pub const fn data_ptr(&self) -> *const u8;  pub fn data_mut_ptr(&mut self) -> *mut u8;  // 401, 416
}
impl AsRef<AccountView> for AccountView;                                      // 424
pub fn next_account_view<I>(iter: &mut I) -> Result<I::Item, ProgramError>  where I: Iterator, I::Item: Deref<Target = AccountView>
                                                                              // 649; Err(ProgramError::NotEnoughAccountKeys)
```
- There is **no `key()`** and **no `try_borrow_data()`** in this version; the names are `address()` and `try_borrow()`.
- `Ref<'a, [u8]>` derefs to `[u8]` and restores the borrow flag on drop (`impl Drop for Ref`, line 507). A `Ref`
  held across a CPI that writes the same account makes `invoke*` fail with `AccountBorrowFailed`
  (see §4: checked invoke calls `check_borrow_mut()` on every writable instruction account). **Drop every
  `Ref` before CPI.**
- The token balance for `sell_keep` is read from the SPL token account data: `amount` is `u64` LE at bytes
  64..72 of the token account (mint 0..32, owner 32..64, amount 64..72 — SPL Token layout; verified separately by
  the token-layout fact-finder, not here).

## 4. CPI — exact API (`solana-instruction-view-2.1.0`, re-exported as `pinocchio::instruction` and `pinocchio::cpi`)

Features: `cpi = ["dep:solana-define-syscall", "dep:solana-program-error"]`, `slice-cpi = ["cpi"]` (needs `alloc`).
Deps: `solana-account-view 2.0.0`, `solana-address 2.2.0`.

`src/lib.rs` (the `Instruction` struct is now **`InstructionView`**, `AccountMeta` is now **`InstructionAccount`**):
```rust
#[derive(Debug, Clone)]
pub struct InstructionView<'a, 'b, 'c, 'd> where 'a: 'b {
    pub program_id: &'c Address,
    pub data: &'d [u8],
    pub accounts: &'b [InstructionAccount<'a>],
}
#[repr(C)] #[derive(Debug, Clone)]
pub struct InstructionAccount<'a> { pub address: &'a Address, pub is_writable: bool, pub is_signer: bool }
impl<'a> InstructionAccount<'a> {
    pub const fn new(address: &'a Address, is_writable: bool, is_signer: bool) -> Self;
    pub const fn readonly(address: &'a Address) -> Self;          // (false, false)
    pub const fn writable(address: &'a Address) -> Self;          // (true,  false)
    pub const fn readonly_signer(address: &'a Address) -> Self;   // (false, true)
    pub const fn writable_signer(address: &'a Address) -> Self;   // (true,  true)
}
impl<'a> From<&'a AccountView> for InstructionAccount<'a>   // copies address(), is_writable(), is_signer()  ← THE forwarding helper
```

`src/cpi.rs`:
```rust
pub const MAX_STATIC_CPI_ACCOUNTS: usize = 64;   // line 29: cap for invoke / invoke_with_bounds const generic
pub const MAX_CPI_ACCOUNTS: usize = 128;         // line 34: "This value will increase to 255 when SIMD-0339 is activated."
#[repr(C)] #[derive(Clone, Copy, Debug)] pub struct CpiAccount<'account> { /* private: address, lamports, data_len, data, owner, rent_epoch, is_signer, is_writable, executable, _padding */ }
impl<'account> From<&'account AccountView> for CpiAccount<'account>;
impl<'account> CpiAccount<'account> { pub fn init_from_account_view(account_view: &'account AccountView, uninit: &mut MaybeUninit<Self>); }
#[repr(C)] pub struct Seed<'bytes>;   impl From<&[u8]> / From<&[u8; N]> for Seed;  impl Deref<Target=[u8]>
#[repr(C)] pub struct Signer<'bytes, 'seeds>;  impl From<&[Seed]> / From<&[Seed; N]> for Signer
#[macro_export] macro_rules! seeds { ( $($seed:expr),* ) => { [$( $crate::cpi::Seed::from($seed), )*] } }

// line 280 — fixed-size array of account views, no signers
#[inline(always)]
pub fn invoke<const ACCOUNTS: usize, A: AsRef<AccountView>>(instruction: &InstructionView, account_views: &[A; ACCOUNTS]) -> ProgramResult
// line 313 — SLICE of account views with a compile-time upper bound (stack array of MAX_ACCOUNTS CpiAccount)  ← for forwarding N accounts
#[inline(always)]
pub fn invoke_with_bounds<const MAX_ACCOUNTS: usize, A: AsRef<AccountView>>(instruction: &InstructionView, account_views: &[A]) -> ProgramResult
// line 336 — #[cfg(feature = "slice-cpi")]: heap-allocates Box<[CpiAccount]>; NOT available without alloc
pub fn invoke_with_slice<A: AsRef<AccountView>>(instruction: &InstructionView, account_views: &[A]) -> ProgramResult
// line 372
pub fn invoke_signed<const ACCOUNTS: usize, A: AsRef<AccountView>>(instruction: &InstructionView, account_views: &[A; ACCOUNTS], signers_seeds: &[Signer]) -> ProgramResult
// line 440
pub fn invoke_signed_with_bounds<const MAX_ACCOUNTS: usize, A: AsRef<AccountView>>(instruction: &InstructionView, account_views: &[A], signers_seeds: &[Signer]) -> ProgramResult
// line 502 — #[cfg(feature = "slice-cpi")]
pub fn invoke_signed_with_slice<A: AsRef<AccountView>>(instruction: &InstructionView, account_views: &[A], signers_seeds: &[Signer]) -> ProgramResult
// lines 612, 634 — no borrow validation, no return value
pub unsafe fn invoke_unchecked(instruction: &InstructionView, accounts: &[CpiAccount]);
pub unsafe fn invoke_signed_unchecked(instruction: &InstructionView, accounts: &[CpiAccount], signers_seeds: &[Signer]);
pub const MAX_RETURN_DATA: usize = 1024;  pub fn set_return_data(data: &[u8]);  pub fn get_return_data() -> Option<ReturnData>;
```
Semantics copied from the source:
- `invoke`/`invoke_signed`: `const { assert!(ACCOUNTS <= MAX_STATIC_CPI_ACCOUNTS) }` (lines 380–384).
- `invoke_with_bounds`/`invoke_signed_with_bounds`: same const assert on `MAX_ACCOUNTS`; **runtime**
  `if MAX_ACCOUNTS < instruction.accounts.len() { return Err(ProgramError::InvalidArgument) }` (lines 452–462);
  stack array `[MaybeUninit<CpiAccount>; MAX_ACCOUNTS]`; only `instruction.accounts.len()` entries are passed
  to the syscall.
- The checked path `inner_invoke_signed_with_slice` (lines 540–600): `if account_views.len() < instruction.accounts.len()
  → Err(NotEnoughAccountKeys)`; for each pair, `if account_view.address() != instruction_account.address → Err(InvalidArgument)`;
  `if instruction_account.is_writable { account_view.check_borrow_mut()? }` (→ `AccountBorrowFailed` if any `Ref`
  is alive); then `invoke_signed_unchecked`. "The accounts on the `account_views` slice must be in the same order as
  the `accounts` field of the `instruction`. When the instruction has duplicated accounts, it is necessary to pass a
  duplicated reference to the same account."
- `invoke_signed_unchecked` (lines 634–696) builds a private `#[repr(C)] CInstruction { program_id: *const Address,
  accounts: *const InstructionAccount, accounts_len: u64, data: *const u8, data_len: u64 }`, issues
  `compiler_fence(SeqCst)`, then calls `sol_invoke_signed_c(&ins, accounts, accounts.len(), signers, signers.len())`
  and **ignores the syscall's return value** (no `-> Result`). On non-solana targets it is `black_box(...)` — i.e. a
  no-op: **host unit tests cannot observe a CPI**; only an SVM harness (LiteSVM / Mollusk / solana-program-test) can.
- Consequence for `sell_keep`: a failing pump.fun `sell` (slippage, curve complete, ...) is not something our program
  can catch and handle; the runtime aborts the whole instruction with the callee's error. That is the desired
  behaviour (the transaction fails and the tip reverts) — but the failing error code seen by the bot will be
  **pump.fun's**, not ours.

### 4.1 Forwarding an arbitrary number of accounts to pump.fun without an allocator (pattern, from the API above)
```rust
use core::mem::MaybeUninit;
use pinocchio::{cpi::invoke_with_bounds, instruction::{InstructionAccount, InstructionView}};
const MAX_FWD: usize = 24;   // ≤ MAX_STATIC_CPI_ACCOUNTS (64); pump.fun sell has 14 accounts
let fwd: &[AccountView] = &accounts[1..];                 // accounts after our own leading ones
if fwd.len() > MAX_FWD { return Err(ProgramError::InvalidArgument); }
let mut metas = [const { MaybeUninit::<InstructionAccount>::uninit() }; MAX_FWD];
for (m, a) in metas.iter_mut().zip(fwd) { m.write(InstructionAccount::from(a)); }
let metas = unsafe { core::slice::from_raw_parts(metas.as_ptr() as *const InstructionAccount, fwd.len()) };
let ix = InstructionView { program_id: &PUMP_PROGRAM, accounts: metas, data: &sell_data };
invoke_with_bounds::<MAX_FWD, AccountView>(&ix, fwd)?;
```
`InstructionAccount::from(&AccountView)` preserves the *transaction's* writable/signer flags — which is what a
verbatim forward means. The user's signer flag propagates because the outer transaction signed it; the runtime's
"privilege escalation" check only rejects flags the caller did not itself have. (The pattern above is the
author's composition of verified pieces; the individual pieces are verified, the composition must be compiled and
SVM-tested by the build stage.)

## 5. Sysvars — Clock (`pinocchio-0.11.2/src/sysvars/mod.rs`, `src/sysvars/clock.rs`)

```rust
// sysvars/mod.rs lines 22–34
pub trait Sysvar: Sized {
    /// Load the sysvar directly from the runtime. ... does not require the sysvar account to be passed to the program.
    fn get() -> Result<Self, ProgramError> { Err(ProgramError::UnsupportedSysvar) }
}
pub fn get_sysvar(dst: &mut [u8], sysvar_id: &Address, offset: usize) -> Result<(), ProgramError>;   // line 145
pub unsafe fn get_sysvar_unchecked(dst: *mut u8, sysvar_id: &Address, offset: usize, length: usize) -> u64; // line 112

// sysvars/clock.rs
pub const CLOCK_ID: Address = Address::new_from_array([6,167,213,23,24,199,116,201,40,86,99,152,105,29,94,182,139,94,184,163,155,75,109,92,115,85,91,33,0,0,0,0]);
pub type Slot = u64;  pub type Epoch = u64;  pub type UnixTimestamp = i64;
#[repr(C)] #[derive(Clone, Debug)]   // Copy only with feature "copy"
pub struct Clock { pub slot: Slot, pub epoch_start_timestamp: UnixTimestamp, pub epoch: Epoch, pub leader_schedule_epoch: Epoch, pub unix_timestamp: UnixTimestamp }
pub const DEFAULT_MS_PER_SLOT: u64 = 1_000 * 64 / 160;   // = 400
impl Sysvar for Clock { impl_sysvar_get!(CLOCK_ID, 0); }   // → uses the generic `sol_get_sysvar(&CLOCK_ID, dst, 0, 40)` syscall
impl Clock {
    pub const LEN: usize = 40;
    pub fn from_account_view(account_view: &AccountView) -> Result<Ref<'_, Clock>, ProgramError>;   // Err(InvalidArgument) if address != CLOCK_ID
    pub unsafe fn from_account_view_unchecked(account_view: &AccountView) -> Result<&Self, ProgramError>;
    pub fn from_bytes(bytes: &[u8]) -> Result<&Self, ProgramError>;      // len ≥ 40 and 8-aligned
    pub unsafe fn from_bytes_unchecked(bytes: &[u8]) -> &Self;
}
```
Usage for the deadline guard, no account needed:
```rust
use pinocchio::sysvars::{clock::Clock, Sysvar};
let slot = Clock::get()?.slot;     // ProgramError::UnsupportedSysvar if the syscall fails
```
On the host (`not(target_os = "solana")`) `impl_sysvar_get!` zero-fills and returns `SUCCESS` → `Clock::get()` gives
`slot == 0` in plain `cargo test`; only an SVM harness returns a real slot [`sysvars/mod.rs` lines 80–85].
The `sol_get_sysvar` CU cost is set by the runtime, not by pinocchio — see open questions (Agave `sysvar_base_cost`).

## 6. Errors (`solana-program-error-3.0.1/src/lib.rs`, re-exported as `pinocchio::error`)

```rust
pub type ProgramResult = core::result::Result<(), ProgramError>;          // line 12
pub const BUILTIN_BIT_SHIFT: usize = 32;                                   // line 15; builtin codes are (n as u64) << 32
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProgramError { Custom(u32), InvalidArgument, InvalidInstructionData, InvalidAccountData, AccountDataTooSmall,
  InsufficientFunds, IncorrectProgramId, MissingRequiredSignature, AccountAlreadyInitialized, UninitializedAccount,
  NotEnoughAccountKeys, AccountBorrowFailed, MaxSeedLengthExceeded, InvalidSeeds, BorshIoError, AccountNotRentExempt,
  UnsupportedSysvar, IllegalOwner, MaxAccountsDataAllocationsExceeded, InvalidRealloc, MaxInstructionTraceLengthExceeded,
  BuiltinProgramsMustConsumeComputeUnits, InvalidAccountOwner, ArithmeticOverflow, Immutable, IncorrectAuthority }  // lines 57–86
impl From<ProgramError> for u64;   // line 231: Custom(n) → n as u64 (Custom(0) → CUSTOM_ZERO = 1<<32); builtins → (k<<32)
impl From<u64> for ProgramError;   // line 276
pub trait ToStr { fn to_str(&self) -> &'static str; }   impl ProgramError { pub fn to_str<E>(&self) -> &'static str where E: 'static + ToStr + TryFrom<u32> }
```
- The entrypoint returns `u64::from(err)` (`process_entrypoint`, `program_error_to_u64`). The runtime maps a
  non-zero return to `InstructionError::Custom(n as u32)` for our custom codes, so a `ProgramError::Custom(7)`
  shows up in the transaction meta as `{"InstructionError":[ix_index,{"Custom":7}]}`. (Mapping runtime-side is
  Agave's; the u64 wire value is verified here, the JSON rendering is standard Solana behaviour — documented, not
  re-verified in this pass.)
- Recommended for us: a `#[repr(u32)] enum ExecError { DeadlinePassed = 1, TrackedBelowMin = 2, ... }` with
  `impl From<ExecError> for ProgramError { fn from(e) -> Self { ProgramError::Custom(e as u32) } }`. Avoid code 0:
  it is legal but its wire value is `CUSTOM_ZERO` (`1 << 32`), a special case in `From<u64>`.

## 7. Address (`solana-address-2.7.0/src/lib.rs`, re-exported as `pinocchio::Address` / `pinocchio::address`)

```rust
pub struct Address(pub(crate) [u8; 32]);                 // line 108; Copy only with feature "copy"; PartialEq/Eq/Hash/Clone always
pub const ADDRESS_BYTES: usize = 32;  pub const MAX_SEED_LEN: usize = 32;  pub const MAX_SEEDS: usize = 16;
impl Address {
    pub const fn new_from_array(address_array: [u8; 32]) -> Self;   // line 230  (always available)
    #[cfg(feature = "decode")] pub const fn from_str_const(s: &str) -> Self;   // line 236 (five8_const at compile time)
    pub const fn to_bytes(&self) -> [u8; 32];  pub const fn as_array(&self) -> &[u8; 32];   // 303, 309
    #[cfg(any(feature = "curve25519", feature = "syscalls"))] pub fn is_on_curve(&self) -> bool;
}
impl From<[u8; 32]> for Address; impl TryFrom<&[u8]> for Address; impl AsRef<[u8]> for Address; impl AsMut<[u8]> for Address;
pub fn address_eq(a1: &Address, a2: &Address) -> bool;   // line 377: four unaligned u64 compares (cheaper than PartialEq)
#[cfg(feature = "decode")] #[macro_export] macro_rules! address { ($input:literal) => { $crate::Address::from_str_const($input) }; }  // line 413
#[cfg(feature = "decode")] #[macro_export] macro_rules! declare_id { ... pub const ID: Address; pub fn check_id(id:&Address)->bool; pub const fn id()->Address ... }  // line 443
```
**Pitfall**: `address!` and `declare_id!` (and `Address::from_str_const`, `Debug`/`Display`/`FromStr`) exist only
with solana-address feature **`decode`** (deps `five8`, `five8_const`, `error`). pinocchio 0.11.2 enables only
`syscalls` (+`copy`, `sha2` by default) on solana-address — **not `decode`**. Options for our program:
(a) add a direct dependency `solana-address = { version = "2.7", default-features = false, features = ["decode"] }`
    and use `solana_address::address!("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P")`; or
(b) embed the 32 bytes: `pub const PUMP_PROGRAM: Address = Address::new_from_array([..])`, with a host unit test
    that decodes the base58 string and asserts equality (bs58 dev-dependency), no extra on-chain dependency.
    Option (b) keeps the program's dependency tree minimal; the test pins the bytes.
Without `decode`, `Address` has a plain `derive(Debug)` (line 105) printing the byte array.
There is no `Pubkey` type and no `pubkey!` macro in this stack; the historic `pinocchio-pubkey` crate is NOT
part of 0.11 (checked below in §9).

## 8. Logging (`solana-program-log-1.2.0`; the 0.11 docs use it; `pinocchio-log 0.5.1` is the same crate's old name for the 0.9 line)

- pinocchio 0.11.2 has **no `msg!` macro and no `pinocchio::log` module** (see §0: only `entrypoint` and `sysvars`).
  The crate docs import `use solana_program_log::log;` [`pinocchio-0.11.2/src/lib.rs` line 41].
- `solana-program-log 1.2.0` (crates.io max, 2026-05-18): `#![no_std]`; features `default = ["macro"]`,
  `macro = ["dep:solana-program-log-macro"]` (v1.1.0), `std = []` [`solana-program-log-1.2.0/Cargo.toml`].
  ```rust
  pub fn log(message: &str);                                   // src/wrapper.rs: sol_log_(ptr, len); black_box on host
  pub fn log_64(a1: u64, a2: u64, a3: u64, a4: u64, a5: u64);  // sol_log_64_
  pub fn log_data(data: &[&[u8]]);                             // sol_log_data (base64)
  pub fn log_compute_units();                                  // sol_log_compute_units_
  pub struct Logger<const N: usize>; impl { fn append<T: Log>(&mut self, T); fn append_with_args(..); fn log(&self); fn clear(&mut self); }
  #[macro_export] macro_rules! log { ($len:literal, $message:literal $(, $args:expr)*) | ($message:literal $(, $args:expr)*) }  // src/lib.rs 135–142; default buffer 200
  ```
  README CU table (measured by the crate authors, `solana-program-log-1.2.0/README.md` lines 23–32):
  `"Hello world!"` 104 CU (`log!` and `msg!` equal); `"lamports={}"+u64` 286 vs 625; `[u8;32]` address 2783 vs 8397.
  Base cost = `syscall_base_cost` (100 CU) or message length, whichever is higher.
- Runtime costs behind that (Agave master `program-runtime/src/execution_budget.rs`, `impl Default for
  SVMTransactionExecutionCost`, lines 205–235): `syscall_base_cost: 100`, `log_64_units: 100`, `log_pubkey_units: 100`,
  `sysvar_base_cost: 100`, `invoke_units: DEFAULT_INVOCATION_COST = 946`, `cpi_bytes_per_unit: 250`,
  `mem_op_base_cost: 10`, `create_program_address_units: 1500`, `heap_cost: DEFAULT_HEAP_COST = 8`;
  `MAX_CALL_DEPTH = 64`, `MAX_INSTRUCTION_STACK_DEPTH = 5` (`9` with SIMD-0268), `DEFAULT_INSTRUCTION_COMPUTE_UNIT_LIMIT = 200_000`,
  `MAX_COMPUTE_UNIT_LIMIT = 1_400_000`. (These are master-branch defaults; the mainnet value for the CPI we care about is
  best measured in the SVM harness.)
- Recommendation for the hot path: **no logging at all** in the success path (every `sol_log_` is ≥100 CU and CU is
  latency-neutral but priority-fee relevant); at most one static `log("...")` on the failure branches, behind a cargo
  feature (`logging = []`, as p-token does).

## 9. The two API generations — 0.9.x (old names, what p-token ships) vs 0.11.x (new names)

`solana-program/token` `pinocchio/program/Cargo.toml` (the production p-token program, read 2026-09-17) pins
`pinocchio = "0.9.3"` (workspace), `pinocchio-log = { version = "0.5.1", default-features = false }`,
`pinocchio-pubkey = "0.3"`, `crate-type = ["cdylib"]`, `[features] logging = []`, `[package.metadata.solana] program-id = "..."`,
and its `entrypoint.rs` uses `no_allocator!(); nostd_panic_handler!();` with a hand-written `#[no_mangle] pub unsafe
extern "C" fn entrypoint(input: *mut u8) -> u64` that calls `pinocchio::entrypoint::deserialize`. No `[profile.release]`
overrides in that workspace's `Cargo.toml`. Their `rust-toolchain.toml` is `1.93.1` (host).

| item | pinocchio **0.9.3** (`rust-version 1.79`, single crate, `features: std = []`) | pinocchio **0.11.2** (`rust-version 1.89.0`, re-export crates) |
|---|---|---|
| account | `pinocchio::account_info::AccountInfo`; `key() -> &Pubkey`, `owner()`, `is_signer()`, `is_writable()`, `executable()`, `data_len()`, `lamports()`, `try_borrow_data() -> Result<Ref<[u8]>,_>`, `try_borrow_mut_data()`, `unsafe borrow_data_unchecked() -> &[u8]`, `is_owned_by(&Pubkey)`, `try_borrow_lamports()` [`pinocchio-0.9.3/src/account_info.rs` 143–464] | `pinocchio::AccountView`; `address()`, `owner()`, `is_signer()`, `is_writable()`, `executable()`, `data_len()`, `lamports()`, `try_borrow()`, `try_borrow_mut()`, `unsafe borrow_unchecked()`, `owned_by(&Address)`, `set_lamports()` (§3) |
| handler | `fn(&Pubkey, &[AccountInfo], &[u8]) -> ProgramResult` [`entrypoint/mod.rs` 182–186] | `fn(&Address, &mut [AccountView], &[u8]) -> ProgramResult` |
| key type | `pub type Pubkey = [u8; 32]` [`src/pubkey.rs` 24]; `pubkey_eq`, `find_program_address(seeds, program_id) -> (Pubkey, u8)` in-crate | `Address([u8;32])` newtype from `solana-address` |
| const keys | `pinocchio-pubkey 0.3.0`: `pubkey!("base58")` → `from_str(..)` (five8_const), `declare_id!("..")` → `ID`, `check_id`, `id()` [`pinocchio-pubkey-0.3.0/src/lib.rs` 159–193] | `solana_address::address!` / `declare_id!` — need feature `decode` (§7) |
| CPI | `pinocchio::cpi::{invoke::<N>(&Instruction, &[&AccountInfo; N]), invoke_with_bounds::<N>(&Instruction, &[&AccountInfo]), slice_invoke(&Instruction, &[&AccountInfo]), invoke_signed*, slice_invoke_signed, unsafe invoke_unchecked(&Instruction, &[Account])}`; `MAX_CPI_ACCOUNTS = 64`; `Instruction { program_id: &Pubkey, data: &[u8], accounts: &[AccountMeta] }`; `AccountMeta { pubkey, is_writable, is_signer }` + `new/readonly/writable/readonly_signer/writable_signer`; `From<&AccountInfo> for AccountMeta` [`src/cpi.rs` 15–236, `src/instruction.rs` 9–177]. `slice_invoke` is stack-based (`MAX_CPI_ACCOUNTS`), no heap. | `invoke::<N>(&InstructionView, &[A; N])`, `invoke_with_bounds::<N>(&InstructionView, &[A])` with `A: AsRef<AccountView>`; `MAX_STATIC_CPI_ACCOUNTS = 64`, `MAX_CPI_ACCOUNTS = 128`; `*_with_slice` heap-only (§4) |
| log | `pinocchio::msg!` (non-std: `sol_log($msg)` only, no formatting), `pinocchio::log::{sol_log, sol_log_64, sol_log_data, sol_log_compute_units}` [`src/log.rs` 50–161]; `pinocchio-log 0.5.1` for `log!` formatting | `solana-program-log 1.2.0` (§8) |
| macros | `entrypoint!`, `program_entrypoint!`, `lazy_program_entrypoint!`, `default_allocator!`, `default_panic_handler!`, `nostd_panic_handler!` (`#[cfg(not(feature="std"))]`), `no_allocator!` (two variants by `std` feature) — all always present (no `alloc` feature gate) [`entrypoint/mod.rs` 131–600] | same names; `entrypoint!`/`default_allocator!` gated on `alloc` (§2) |
| Clock | `Clock::get()` via `impl_sysvar_get!(CLOCK_ID, 0)`; `Clock::from_account_info(&AccountInfo)` [`src/sysvars/clock.rs` 77–89] | `Clock::get()`; `Clock::from_account_view(&AccountView)` (§5) |
| errors | `pinocchio::program_error::ProgramError` (same variants, in-crate) | `pinocchio::error::ProgramError` from `solana-program-error 3.0.1` |

**Decision input for the build stage (not decided here):** 0.11.2 is the current line and what the maintainers
document; 0.9.3 is what the deployed p-token program uses and compiles on the *default* platform-tools v1.51
(rustc 1.84.1) whereas 0.11.2 needs platform-tools **v1.52** (rustc 1.89.0), which is installed and linked
(`rustup toolchain list` → `1.89.0-sbpf-solana-v1.52`). Either works; pick one and write the choice into
`docs/DECISIONS.md`. This file's §2–§7 signatures are for **0.11.2**.

## 10. Toolchain and `cargo build-sbf` facts (this machine, 2026-09-17)

- Host: `rustc 1.95.0`, `cargo 1.95.0`; `solana-cli 3.0.15 (src:42c10bf3; feat:3604001754, client:Agave)`;
  `solana-cargo-build-sbf 3.0.15`, which reports `platform-tools v1.51` as its default; cached
  platform-tools: `~/.cache/solana/v1.51/platform-tools` (rustc **1.84.1-dev**) and `~/.cache/solana/v1.52/platform-tools`
  (rustc **1.89.0-dev**), both with `rust/lib/rustlib/{sbf-solana-solana, sbpf-solana-solana, sbpfv1-…, sbpfv2-…}`;
  rustup toolchains: `stable`, `1.89.0-sbpf-solana-v1.52`, `1.89.0-x86_64-unknown-linux-gnu`.
  [commands: `solana --version`, `cargo-build-sbf --version`, `~/.cache/solana/v1.5x/platform-tools/rust/bin/rustc --version`, `rustup toolchain list`]
- The pinocchio repo pins **`rust-toolchain.toml` → `channel = "1.89.0"`** and `[workspace.metadata.cli] solana = "3.1.8"`,
  `[workspace.metadata.toolchains] build = "1.89.0"`, `format/lint = "nightly-2026-01-22"`; workspace deps
  `pinocchio = { version = "0.11.0", path = "sdk", default-features = false }`, `pinocchio-token 0.7.0`, `solana-account-view "2.0"`,
  `solana-address "2.0"`, `solana-define-syscall "5.0"`, `solana-instruction-view "2.1"`, `solana-program-error "3.0"`
  [`https://raw.githubusercontent.com/anza-xyz/pinocchio/main/{rust-toolchain.toml,Cargo.toml}`].
- `cargo-build-sbf` source at the installed commit (`agave` `42c10bf3…`, `platform-tools-sdk/cargo-build-sbf/src/{main,toolchain}.rs`):
  - `DEFAULT_PLATFORM_TOOLS_VERSION = "v1.51"`, `DEFAULT_RUST_VERSION = "1.84.1"` [`toolchain.rs` 18–19].
  - Version selection order [`toolchain.rs` 483–512]: `--tools-version` flag → `[package.metadata.solana] tools-version`
    → `[workspace.metadata.solana] tools-version` → default. So put in the program's Cargo.toml:
    ```toml
    [package.metadata.solana]
    tools-version = "v1.52"
    ```
    `validate_platform_tools_version` accepts any requested version ≤ an installed one without a network call
    [`toolchain.rs` 92–107]; otherwise it queries GitHub releases and falls back to the built-in on failure.
  - It always runs `cargo +<toolchain> build --release --target <triple>` (`sbpf-solana-solana` for `--arch v0`, the
    default) [`main.rs` 218–246]; `--jobs N` is forwarded, so **`cargo build-sbf --jobs 2`** honours the machine rule.
  - RUSTFLAGS: `-Zremap-cwd-prefix=` unless `--disable-remap-cwd`/`--debug`; `-C opt-level=s` only with `--optimize-size`
    ("may reduce program size, potentially increasing CU consumption"); `-C embed-bitcode=yes -C lto=fat` only with
    `--lto` ("The default option is LTO disabled, as one may get mixed results with it"); `-g` with `--debug`. An ambient
    `RUSTFLAGS` env var is **removed** with a warning [`main.rs` 182–206, 555].
  - crate-type: exactly one `cdylib` target per package; if the target also lists `rlib` or `lib`, it warns
    "has two crate types defined: cdylib and {rlib|lib}. This setting precludes link-time optimizations (LTO). Use cdylib
    for programs to be deployed and rlib for packages to be imported by other programs as libraries." [`main.rs` 260–300].
    → For us: `crate-type = ["cdylib"]` for the deployable program; if host unit tests need the crate as a lib, add
    `"lib"` and accept the warning (LTO is off by default anyway), or keep tests inside the crate (`#[cfg(test)]`),
    which needs no `lib` target. The `.so` lands in `target/deploy/<name_with_underscores>.so`.
  - `[profile.release]` is not set by the tool. Cargo's built-in release profile applies [Cargo book,
    `https://doc.rust-lang.org/cargo/reference/profiles.html`, read 2026-09-17]: `opt-level = 3`, `debug = false`,
    `strip = "none"`, `debug-assertions = false`, **`overflow-checks = false`**, `lto = false` ("Performs 'thin local LTO'
    ... No LTO is performed if codegen units is 1 or opt-level is 0"), `panic = 'unwind'`, `incremental = false`,
    `codegen-units = 16` ("256 for incremental builds, and 16 for non-incremental builds"). So a program that wants
    checked arithmetic must set `overflow-checks = true` in its own `[profile.release]` or use `checked_*`/`saturating_*`
    explicitly; `sell_keep`'s `balance - keep` must be `checked_sub` regardless. `codegen-units = 1` and `lto = "fat"` are
    optional size/CU tweaks the build stage can A/B in the harness; cargo-build-sbf's own `--lto` is the same `lto=fat`.
- `#![no_std]` crate: the program crate must have `#![no_std]`, must not depend on any `std` crate, and must use
  `nostd_panic_handler!` (§2). `nostd_panic_handler!`/`no_allocator!` both emit `extern crate std` shims on non-solana
  targets, so plain `cargo test --jobs 2` on the host works without cfg gymnastics.

## 11. Runtime facts that bound the CPI (Solana docs, read 2026-09-17)

`https://solana.com/docs/core/cpi`: "Account privileges (signer, writable) extend from caller to callee. A callee cannot
escalate privileges beyond what the caller passed."; limits table: "Max instruction stack depth 5 (9 with SIMD-0268)",
"Max CPI account infos 128 (255 with SIMD-0339)". Our program → pump.fun is depth 2, inside the limit either way.
The pump.fun `sell` instruction takes **14 accounts** (`global, fee_recipient, mint, bonding_curve, associated_bonding_curve,
associated_user, user, system_program, creator_vault, token_program, event_authority, program, fee_config, fee_program`),
args `amount: u64, min_sol_output: u64`, discriminator `[51,230,133,164,1,127,131,173]`; `buy_exact_sol_in` takes 16 accounts
with args `spendable_sol_in, min_tokens_out, track_volume`, discriminator `[56,252,116,8,158,223,205,95]`
[`research/docs/idls/pumpfunbondingcurve_idl`, parsed 2026-09-17]. The `program` account (index 11) is pump.fun itself,
so the callee program account is necessarily among the accounts our instruction receives.

STATUS: COMPLETE for the questions asked. Open questions are listed at the end of the orchestrator's structured output
and repeated here:
1. 0.9.3 vs 0.11.2 — a decision, not a fact; both APIs are recorded above.
2. (closed) Cargo release-profile defaults verified from the Cargo book on 2026-09-17.
3. The exact mainnet-active `invoke_units`/`sysvar_base_cost` (master defaults copied; feature gates may differ) — measure in the SVM harness.
4. Whether the checked `invoke_with_bounds` is worth its CUs versus `invoke_signed_unchecked` after a manual `is_borrowed()` check
   (p-system's `Transfer::invoke_signed` uses the unchecked path with a manual check) — measure both in the harness.
5. Host-side `Clock::get()` returns slot 0 — the deadline guard's unit tests must run under LiteSVM/Mollusk, not plain `cargo test`.
