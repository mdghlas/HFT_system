# bot crate — dependencies and the build plan for the 3.7 GB laptop

Written 2026-09-19 (Phase 2, fact sheet `crate_deps`). Paths are relative to `/home/mdghlas/HFT_system/`.
Tags: **[measured]** = read from code, lock files or logs in this tree; **[doc]** = a document in this tree;
**[doc: crates.io]** / **[doc: docs.rs]** / **[doc: SIMD]** = fetched from the web on 2026-09-19; **[helius]** = Helius
docs fetched on 2026-09-19; **[design]** = a proposal made here; **[open]** = not established. No compile was run to write this.

## 1. The bar this sheet answers to

- The program's test harness (`program/svm-tests`) already proved, in LiteSVM with signature verification on
  (`program/svm-tests/tests/e2e.rs:93`), that one set of Agave split crates signs legacy, durable-nonce and **version-1**
  transactions that land against the real pump.fun / PumpSwap binaries [measured]. The bot must use **the same crates at the
  same versions** so a shadow transaction it builds is byte-for-byte what the harness proved.
- The bot must **not** depend on `litesvm` or `mollusk-svm` [design, task]: those two pull the Agave runtime
  (`solana-bpf-loader-program`, `solana-program-runtime`, `solana-sbpf`, `agave-feature-set`, the ark/blst ZK crates —
  `program/svm-tests/build_mollusk.log`), which is what exhausted the VM on 2026-09-17 (`program/BUILD_LOG.md:177-179`). The
  sync test stays in `program/svm-tests` and reads the bot's output files.
- Machine rules that bind every command below [doc `docs/archive/PHASE2_START_HERE.md:35-36`, `bot/PHASE2_PLAN.md:3-5`]: `--jobs 1` for
  the bot, one cargo at a time, debuginfo off, `program/svm-tests/memguard.sh 250` running (it is: pid 1775 [measured now]).

## 2. What Phase 1 resolved — exact versions from `program/svm-tests/Cargo.lock` [measured]

The harness manifest asks for majors only (`program/svm-tests/Cargo.toml:41-54`); the lock resolved them as follows.
Line numbers are the `name =` line of each `[[package]]` block.

| crate | version | lock line | what the bot uses it for |
|---|---|---|---|
| `solana-pubkey` | **4.2.1** | 3199 | `Pubkey`, `find_program_address` (`e2e.rs:527`), `create_with_seed` (`e2e.rs:525`) |
| `solana-address` | 2.6.1 | 2430 | the type behind `Pubkey`; `solana-pubkey 4.2.1` depends on nothing else (lock 3199-3206) |
| `solana-keypair` | **3.1.2** | 2924 | `Keypair::new_from_array` (`e2e.rs:160-171`), signing |
| `solana-signer` | **3.0.1** | 3399 | the `Signer` trait (`e2e.rs:24`) |
| `solana-instruction` | **3.4.1** | 2852 | `Instruction`, `AccountMeta` |
| `solana-message` | **4.4.1** | 3006 | `legacy::Message`, `v1::Message`, `v1::TransactionConfig`, `VersionedMessage` (`e2e.rs:20`) |
| `solana-transaction` | **4.1.6** | 3678 | `VersionedTransaction::try_new` (`e2e.rs:226,237`) |
| `solana-hash` | 4.5.0 | 2831 | `Hash::new_from_array` for the durable nonce (`e2e.rs:496`) |
| `solana-signature` | 3.4.1 | 3384 | pulled by keypair/transaction |
| `solana-system-interface` | **3.2.0** | 3593 | `create_nonce_account`, `advance_nonce_account`, `create_account_with_seed`, `transfer` (`e2e.rs:471,500,537,558`) |
| `solana-compute-budget-interface` | **3.0.0** | 2669 | `set_compute_unit_limit/price` (`e2e.rs:307-313`) |
| `solana-nonce` | 3.2.1 | 3040 | in the harness manifest; the harness never calls it — it slices the 80-byte account by hand (`e2e.rs:491-497`) |
| `solana-sdk-ids` | 3.1.0 | 3280 | program ids (`e2e.rs:23`) |
| `solana-transaction-error` / `solana-instruction-error` | 3.3.2 / 2.4.0 | 3718 / 2867 | the `(index, Custom code)` error map (`e2e.rs:241-260`) |
| `wincode` | 0.5.5 | 4169 | the wire serializer of every crate above (bincode-compatible bytes) |
| `ed25519-dalek` | 2.2.0 | 1009 | via `solana-keypair` and `solana-signature` — **not** a direct dependency |
| `curve25519-dalek` | 4.1.3 | 792 | via `solana-address` (its `curve25519` feature; lock 2430-2449) — not direct |
| `sha2` | 0.10.9 (and 0.9.9) | 2308 (2295) | 0.10.9 via `ed25519-dalek`; 0.9.9 only via the Agave/ZK crates the bot does not take |
| `bincode` / `borsh` | 1.3.3 / 1.8.1 | 455 / 557 | system-interface `bincode` feature; compute-budget `borsh` feature |
| `serde` / `serde_json` / `bs58` / `base64` | 1.0.229 / 1.0.151 / 0.5.1 / 0.22.1 | 2211 / 2260 / 581 / 443 | shared with the scorer |

Newer majors exist on crates.io and must **not** be taken [doc: crates.io]: `solana-message 5.0.0`, `solana-transaction 5.0.0`,
`solana-keypair 4.0.0`, `solana-signer 4.0.0`, `solana-instruction 4.0.0` (all 2026-09-10/11). Within 4.x, `solana-message 4.6.0`
and `solana-pubkey 4.3.0` also exist; the lock sits on 4.4.1 / 4.2.1 because `solana-transaction 4.1.6` requires
`solana-message >=4.2.4, <4.5.0` [doc: docs.rs]. Hence **`=` pins** in §6, not caret ranges.

## 3. How the harness builds the three envelopes [measured, `program/svm-tests/tests/e2e.rs`]

- **Legacy**: `LegacyMessage::new_with_blockhash(ixs, Some(&payer.pubkey()), &blockhash)` then
  `VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &[payer])` — `e2e.rs:220-227`.
- **Nonce lane** (the only buy lane, SPEC_CORE §7.1): a nonce account created with
  `solana_system_interface::instruction::create_nonce_account` (`:471-476`), the durable nonce read **by hand** from bytes
  `40..72` of the 80-byte account (`:491-497`), the transaction's blockhash set to that nonce and its first instruction
  `advance_nonce_account` (`:499-501`, `:530`). Order of the legacy BUY: nonce, cu-limit, cu-price, guard,
  `create_account_with_seed`, `InitializeAccount3`, `buy_exact_sol_in`, tip transfer (`:529-562`; 8 instructions, 1,097 bytes,
  `results/e2e.log`).
- **Version 1**: **built by the crate, not by hand.** `v1::TransactionConfig::empty().with_compute_unit_limit(..)
  .with_priority_fee(..).with_loaded_accounts_data_size_limit(64 MiB)` (`:1092-1095`), then
  `v1::Message::try_compile_with_config(&payer, ixs, blockhash, config)` and `VersionedMessage::V1(msg)` (`:229-238`). The two
  ComputeBudget instructions disappear (six instructions, `:1100`), the guard moves to index 1 (`:1128`), and a config
  without `loaded_accounts_data_size_limit` is rejected with `MaxLoadedAccountsDataSizeExceeded` (`:1131-1147`, `e2e.log`).
- What the harness did **not** exercise: the full v1 **transaction** bytes on the wire. LiteSVM takes the
  `VersionedTransaction` struct (`:1110`), so only the *message* serialization (what the signature covers) was proved by
  sigverify. `tx_bytes` (`:207-212`) assumes a signatures-first layout for every envelope; for v1 that is one byte high
  (see §4.1) — the recorded `bytes=1072` for the v1 BUY (`results/e2e.log`) is then 1,071 on the wire [open until the sync
  test serializes one].
- The scorer, by contrast, parses the envelope **by hand** and stops at v0: `scorer/src/decode.rs:1026-1066` reads the
  version byte (`byte & 0x7f`), and its own test asserts "version 1 is unsupported" (`decode.rs:2153-2155`); it subscribes
  with `maxSupportedTransactionVersion: 0` (`scorer/src/ws.rs:245,872`). The bot does not inherit that parser.

## 4. The three web checks

### 4.1 Does `solana-message 4.x` support the v1 envelope, or must the bot serialize by hand? — **the crate does it**

- `solana_message::v1` (4.4.1) exports `Message { header, config: TransactionConfig, lifetime_specifier, account_keys,
  instructions }`, `TransactionConfig`, `TransactionConfigMask`, `V1_PREFIX` (= 129 = `0x81`), `serialize`/`deserialize`
  functions, and `Message::try_compile` / `try_compile_with_config` / `serialize` / `size` / `validate`; the docs say "This
  message format does not support bincode binary serialization. Use the provided `serialize` and `deserialize` functions",
  both behind the crate feature **`wincode`** [doc: docs.rs solana-message 4.4.1 `v1`].
- `VersionedMessage::{Legacy, V0, V1}`; `serialize()` needs feature `wincode`, `hash()` needs `blake3` + `wincode`
  [doc: docs.rs]. `solana-message 4.4.1` features: default = `std` only; `wincode`, `blake3`, `serde`, `frozen-abi`,
  `dev-context-only-utils` [doc: crates.io].
- `solana-transaction 4.1.6`: `VersionedTransaction::try_new` is "Available on crate feature `wincode` only"; its `wincode`
  feature = `["dep:solana-signer", "dep:wincode", "solana-short-vec/wincode", "solana-message/wincode",
  "solana-signature/wincode"]` [doc: crates.io]. The harness got these features by unification from LiteSVM/Mollusk
  (its manifest names none, `Cargo.toml:46-47`); **the bot must name them explicitly** (§6).
- The wire layout of a v1 transaction is **message first, signatures last, no length prefix**: SIMD-0385 lists
  `VersionByte, LegacyHeader, TransactionConfigMask (u32), LifetimeSpecifier, NumInstructions, NumAddresses, Addresses,
  ConfigValues, InstructionHeaders, InstructionPayloads, Signatures`; max 4,096 bytes, 64 instructions, 64 accounts,
  12 signatures; ComputeBudget instructions "are ignored for configuration" [doc: SIMD-0385]. Helius says the same of its
  pre-confirmation frames: "v1 (SIMD-0385) uses message-first with signatures at end" [helius].
- `solana-transaction 4.1.6` implements exactly that: its `SchemaWrite for VersionedTransaction` writes the message then
  `write_slice_t(&src.signatures)` for `V1`, and its `SchemaRead` peeks the first byte, and when it equals `V1_PREFIX`
  reads the message then `header().num_required_signatures` signatures [doc: docs.rs source `versioned/mod.rs`]. So
  **`wincode::serialize(&tx)` / `wincode::deserialize::<VersionedTransaction>(&bytes)` handle legacy, v0 and v1** — the bot
  neither serializes nor parses v1 by hand. `wincode` is "bincode-compatible … for the covered shapes" [doc: docs.rs
  wincode 0.5.5]; the crate is already in the lock at 0.5.5 (`Cargo.lock:4169`).
- Caveat to verify at the first compile [open]: whether `try_compile_with_config` or `TransactionConfig` builders sit behind
  any feature besides `wincode` (docs.rs shows no gate on them).

### 4.2 LaserStream client crates — versions, tonic/prost, conflicts

Helius: LaserStream "is wire-compatible with the open Yellowstone gRPC protocol — so any Yellowstone client works out of
the box"; Frankfurt endpoint `https://laserstream-mainnet-fra.helius-rpc.com`; replay via `fromSlot`, "limited to the last
~216,000 slots (≈24 hours)"; processed / confirmed / finalized; zstd supported [helius]. Its own Rust SDK is
`helius-laserstream` [helius, GitHub `helius-labs/laserstream-sdk/rust`].

| crate (latest, crates.io 2026-09-19) | depends on | note |
|---|---|---|
| `yellowstone-grpc-client` **13.5.1** (2026-09-15) | `tonic ^0.14` (default features + `tls-native-roots`), `tonic-health ^0.14`, `hyper ^1.4.1`, `hyper-util`, `tower ^0.5`, `tokio ^1.47.1`, `yellowstone-grpc-proto ^12.7.0` (`tonic`, `tonic-compression`) | features: `account-data-as-bytes`, `test-tools` |
| `yellowstone-grpc-proto` **12.7.0** (2026-08-29) | `prost ^0.14`, `prost-types ^0.14`, `tonic ^0.14`, `tonic-prost ^0.14`, **`solana-pubkey ^4.0.0`** | default = `tonic`, `tonic-compression` (= `tonic/gzip` + `tonic/zstd`) |
| `helius-laserstream` **0.7.1** (2026-09-17) | `laserstream-core-proto 12.0.0` + `laserstream-core-client 12.0.0` (both **`tonic ^0.14`, `prost ^0.14`**) **and** its own `tonic ^0.12.1`, `prost ^0.12`, `reqwest 0.12`, `uuid`, `chrono`, `h2`, optional `solana-pubkey ^3.0` (on by default through feature `cuckoo`) | adds auto-reconnect and replay-from-last-slot |

All rows [doc: crates.io dependency listings]. Consequences:

- **No conflict with the bot's Solana crates**: `yellowstone-grpc-proto 12.7.0` wants `solana-pubkey ^4.0.0`, satisfied by the
  pinned 4.2.1; it wants no other Solana crate.
- **`tonic 0.14.2` pulls `tokio-rustls ^0.26.1` with default features off (`logging`, `tls12`)**, i.e. **no crypto provider**
  [doc: crates.io]; `tokio-rustls 0.26` default would be `aws_lc_rs` (a C/cmake build) [doc: crates.io]. The scorer's pattern
  supplies **ring**: `rustls = { version = "0.23", default-features = false, features = ["ring","std","tls12"] }` and a
  provider install in `main` (`scorer/Cargo.toml:16-17`). The bot keeps that line and adds `tonic/tls-ring` so the choice is
  explicit. No `aws-lc-rs`, no `native-tls`/`openssl-sys` anywhere in the tree (the scorer's lock has neither [measured]).
- `yellowstone-grpc-client` turns on tonic's default features (`router` → `axum 0.8`, `server` → `h2` + hyper server,
  `codegen`), plus `zstd` (C, via `cc`) and `gzip` (`flate2`) through the proto's `tonic-compression` [doc: crates.io]. That
  is the whole cost of the `laserstream` feature; it cannot be trimmed from a dependent.
- **Do not take `helius-laserstream`** [design]: 0.7.1 would put **two tonics (0.12 and 0.14) and two prosts** in one tree
  plus `reqwest`, `uuid`, `chrono` and a third `solana-pubkey` line (3.x), for a reconnect loop the bot needs anyway (keep the
  last processed slot; on reconnect resubscribe with `from_slot` = that slot, within the 24 h window). Use
  `GeyserGrpcClient::from_shared(endpoint)?.x_token(Some(key))?.tls_config(..)?.connect()` [doc: docs.rs
  yellowstone-grpc-client 13.5.1 `GeyserGrpcBuilder`]; the Helius key goes in `x_token` and is read from the environment,
  never from the manifest or a log (CLAUDE.md §7).

### 4.3 Does `solana-pubkey 4` have `find_program_address` without `solana-program`? — **yes, with feature `curve25519`**

- `solana-pubkey 4.2.1` features forward to `solana-address`: `curve25519 = ["solana-address/curve25519"]`,
  `sha2 = ["solana-address/sha2"]`, default `std` [doc: crates.io].
- On `solana-address 2.6.1`: `find_program_address`, `try_find_program_address`, `create_program_address` are "Available on
  (`target_os=solana` or BPF or crate feature `curve25519`) and (crate features `curve25519` or `syscalls`) only";
  `create_with_seed` needs `sha2`; `from_str` needs `decode` [doc: docs.rs]. Feature `curve25519` = `dep:curve25519-dalek` +
  `sha2` + `syscalls`; feature `std` (default) = `alloc` + `decode` [doc: crates.io]. So **one feature, `curve25519`, unlocks
  every derivation the templates need** (`e2e.rs:525,527`) and base58 parsing comes with the default.
- In the harness these features arrived through LiteSVM/Mollusk unification (`Cargo.toml:43` names none) — the same trap as
  §4.1; the bot names them.

## 5. The pre-confirmation stream is plain `tokio-tungstenite` [helius]

`preconfSubscribe` is JSON-RPC 2.0 over `wss://beta.helius-rpc.com/?api-key=…`; the subscribe request and its reply
(`{"result": <subscription id>}`) are JSON text; **notifications are binary WebSocket frames**: byte 0 version (u8, = 1),
bytes 1–8 slot (u64 LE), 9–16 tx_index (u64 LE, 0 for BAM), byte 17 status (0 failed / 1 success / 2 unknown), bytes 18+
the transaction in Solana wire format, "legacy/v0/v1"; no signature field; filters `accountInclude` / `accountExclude` /
`accountRequired` (max 500 each), `includeBam`, `failed`, `regionInclude`; 10 credits per message; Professional or higher;
"The stream is not continuous" [helius]. `tokio-tungstenite` delivers `Message::Binary` natively, so **no separate
"binary websocket client" crate exists or is needed**: the pre-confirmation source is the same crate as the Enhanced
WebSocket source, and `wincode::deserialize::<VersionedTransaction>(&frame[18..])` decodes all three envelopes (§4.1).
Hence `preconf` is a **runtime source selection, not a cargo feature** (§6) [design].

## 6. Proposed manifest [design; every version and feature justified above]

```toml
[package]
name = "hft-bot"
version = "0.1.0"
edition = "2024"            # the scorer's edition (scorer/Cargo.toml:4); toolchain rustc 1.95.0 [measured]
rust-version = "1.95"
publish = false

[features]
default = ["websocket"]
# Enhanced WebSocket (shadow source today) AND preconfSubscribe: both are tokio-tungstenite, always compiled.
# The flag exists only so `--no-default-features --features laserstream` can build a gRPC-only binary later.
websocket = []
laserstream = ["dep:yellowstone-grpc-client", "dep:yellowstone-grpc-proto", "dep:tonic"]
rpc = ["dep:reqwest"]       # backfill getSignaturesForAddress / getTransaction; Phase 3 relay sends
pin = ["dep:core_affinity"] # hot-thread pinning; VPS only

[dependencies]
# --- Solana wire crates: pinned to the exact versions program/svm-tests/Cargo.lock proved in LiteSVM (§2, §3)
solana-pubkey = { version = "=4.2.1", features = ["curve25519"] }   # find/create_program_address, create_with_seed (§4.3)
solana-address = "=2.6.1"                                            # pin only; features come through solana-pubkey
solana-keypair = "=3.1.2"
solana-signer = "=3.0.1"
solana-instruction = "=3.4.1"
solana-message = { version = "=4.4.1", features = ["wincode"] }      # v1::Message / TransactionConfig / serialize (§4.1)
solana-transaction = { version = "=4.1.6", features = ["wincode"] }  # VersionedTransaction::try_new + wire (§4.1)
solana-hash = "=4.5.0"
solana-signature = "=3.4.1"
solana-sdk-ids = "=3.1.0"
solana-system-interface = { version = "=3.2.0", features = ["bincode"] }        # nonce / seed / transfer builders
solana-compute-budget-interface = { version = "=3.0.0", features = ["borsh"] }  # legacy-lane cu limit / price
solana-transaction-error = "=3.3.2"                                  # the (index, Custom) error map, if decoded from bytes
solana-instruction-error = "=2.4.0"
wincode = "=0.5.5"                                                   # wincode::{serialize, deserialize} of transactions
# NOT direct: solana-nonce (slice bytes 40..72 by hand as e2e.rs:491-497 does), ed25519-dalek / curve25519-dalek / sha2
# (reached through solana-keypair / solana-address; a second path to the same primitive buys nothing — corrects
# docs/ARCHITECTURE.md:131-132, which listed ed25519-dalek and solana-sdk directly).

# --- async, streams, TLS: the scorer's proven set (scorer/Cargo.toml:14-18) at the versions its lock built on this box
tokio = { version = "1", features = ["full"] }                       # lock 1.53.1 (scorer/Cargo.lock:936)
tokio-tungstenite = { version = "0.24", features = ["rustls-tls-webpki-roots"] }   # 0.24.0 (scorer/Cargo.lock:974)
rustls = { version = "0.23", default-features = false, features = ["ring", "std", "tls12"] }  # ring provider, installed in main
futures-util = "0.3"

# --- data, config, logs: shared with the scorer (scorer/Cargo.toml:19-30)
serde = { version = "1", features = ["derive"] }
serde_json = { version = "1", features = ["float_roundtrip"] }       # FINAL_MATH_ENGINE.json floats read back bit for bit
bs58 = "0.5"
base64 = "0.22"                                                      # Enhanced WebSocket base64 transactions
flate2 = "1"                                                         # frame recorder / replay .gz; pure-Rust backend
anyhow = "1"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }
tracing-appender = "0.2"
clap = { version = "4", features = ["derive"] }

# --- optional
yellowstone-grpc-client = { version = "13.5", optional = true }
yellowstone-grpc-proto = { version = "12.7", optional = true }
tonic = { version = "0.14", optional = true, default-features = false, features = ["tls-ring", "tls-webpki-roots"] }
reqwest = { version = "0.12", optional = true, default-features = false, features = ["rustls-tls-webpki-roots", "json"] }
core_affinity = { version = "0.8", optional = true }                 # 0.8.3 on crates.io

# Debuginfo is the largest memory and disk cost of this tree (program/svm-tests/Cargo.toml:62-75, proved under --jobs 1).
[profile.dev]
debug = 0
incremental = false

[profile.test]
debug = 0
incremental = false

[profile.dev.package."*"]
opt-level = 1            # dependencies lightly optimised so a shadow replay of 24 h of frames is not glacial

[profile.release]         # the scorer's (scorer/Cargo.toml:32-34): 2m28s with --jobs 2 on this box (scorer/DEPLOY_V3.md:17)
debug = false
codegen-units = 4
lto = false               # fat/thin LTO is a link-time memory spike; enable "thin" on the VPS, never here

[dev-dependencies]        # none that compile an SVM. The sync test lives in program/svm-tests (§1).
```

Explicitly **excluded**, with the reason: `litesvm`, `mollusk-svm*` (§1); `solana-sdk`, `solana-program`, `solana-client`
(monoliths that drag the runtime and RPC trees; the split crates above cover everything the templates use); `helius-laserstream`
(§4.2); `native-tls`, `openssl`, `aws-lc-rs` (C builds; the scorer proved ring); `ratatui`/`crossterm` (the TUI is a separate
crate, `docs/ARCHITECTURE.md:119-127`). The `tokio-tungstenite 0.30` / `wincode 0.6` / `solana-* 5.x` lines on crates.io are
unmeasured here and are not taken.

Feature names to confirm at the first `cargo build` [open]: `reqwest 0.12`'s `rustls-tls-webpki-roots` (it selects ring
through reqwest's internal `__rustls-ring`), `tonic 0.14`'s `tls-webpki-roots` (listed on crates.io, so expected to
resolve). If `VersionedMessage::hash` is needed anywhere, add `blake3` to `solana-message` and `solana-transaction`.

## 7. Compile commands — `--jobs 1`, debuginfo off, `nice`, under the guard, one at a time

Same shape as the harness command (`program/svm-tests/tests/e2e.rs:12-13`) and the harness's fix list
(`program/BUILD_LOG.md:184-187`). Run from any directory; the bot's logs go to `bot/logs/` (create it first).

```bash
# 0. preconditions — the guard is up, nothing else compiles, pollers may stay (bot/BUILD_LOG.md: 1% of RAM)
pgrep -f memguard.sh >/dev/null || (nohup /home/mdghlas/HFT_system/program/svm-tests/memguard.sh 250 >/dev/null 2>&1 &)
pgrep -x rustc >/dev/null && { echo "a compile is already running — wait"; exit 1; }
mkdir -p /home/mdghlas/HFT_system/bot/logs
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0

# 1. download only (no rustc); the solana crates of §2 are already in ~/.cargo/registry from Phase 1 (911 crate files cached)
cd /home/mdghlas/HFT_system/bot && cargo fetch 2>&1 | tee logs/fetch.log

# 2. default features (websocket shadow) — the first real compile; GNU time records the largest single process
/usr/bin/time -v nice -n 10 cargo build --jobs 1 2>&1 | tee logs/build_default.log

# 3. tests, one thread
/usr/bin/time -v nice -n 10 cargo test --jobs 1 -- --test-threads=1 2>&1 | tee logs/test_default.log

# 4. the gRPC tree, only after 2 and 3 are green (adds tonic/hyper/axum/prost/zstd on top)
/usr/bin/time -v nice -n 10 cargo build --jobs 1 --features laserstream,rpc 2>&1 | tee logs/build_laserstream.log

# 5. lint last (clippy re-checks every crate with all features on)
nice -n 10 cargo clippy --jobs 1 --all-targets --all-features 2>&1 | tee logs/clippy.log
```

Rules [doc `docs/archive/PHASE2_START_HERE.md:35-36`, pinned memory]: never while the scorer or `program/svm-tests` compiles (they share
nothing but the registry cache; each has its own `target/`); never `--release` on the laptop except once, with the same
flags, to measure the binary; if `memguard.log` gains a line, the build was killed — lower nothing, just rerun (cargo resumes
per crate, as the 2026-09-17 resume did). `/usr/bin/time -v` prints "Maximum resident set size" of the largest child, which
is the per-crate peak this sheet cannot yet give (§8) — paste it into `bot/BUILD_LOG.md`.

## 8. Memory and wall time — what Phase 1 measured, what that implies

| step (2026-09-17, `--jobs 1`, debug 0, 8 GB swap) | wall | memory | source |
|---|---|---|---|
| svm-tests **Mollusk-only** deps: 128 crates in the log (the other ~250 of the lock's 382 packages were left compiled by the interrupted run) | **6m 35s** | **swap peak ~0.8 GB**, no guard trip | `program/BUILD_LOG.md:189`; `program/svm-tests/build_mollusk.log` (last line) |
| + LiteSVM (`--features e2e`): 9 crates (`solana-bpf-loader-program`, `mollusk-svm`, `litesvm`, …) | **3m 43s** | **swap peak ~1.1 GB**, no guard trip | `BUILD_LOG.md:224`; `build_litesvm.log` |
| test crate only, deps compiled | 4.25 s / 1.46 s | unchanged | `build_cases.log`; `results/e2e.log` |
| the crash before those rules: LiteSVM + Mollusk pulling the Agave runtime, "single rustc processes exceed 1–2 GB at codegen/link", 3.7 GB + 1 GB swap exhausted | — | VM frozen | `BUILD_LOG.md:177-179` |
| scorer release build, `--jobs 2`, 152 packages | 2m 28s | not recorded | `scorer/DEPLOY_V3.md:17`; `scorer/Cargo.lock` |

"Swap peak" was read from `free` during the build, not per process; **no per-crate RSS exists in this tree**, so *which* crate
was the hog is [open] — the log only names the family (Agave runtime + ZK crates, `BUILD_LOG.md:178`). Every one of those is
absent from §6's tree. What the bot's tree adds instead is measured elsewhere: the scorer's tokio/tungstenite/rustls/ring set
built on this box at `--jobs 2` without incident (`scorer/DEPLOY_V3.md:16-17`).

Expected per step [open — bounds from the rows above, not measurements]:

| §7 step | tree | expectation |
|---|---|---|
| 2. default | the §2 wire crates (all inside the 6m35s / 0.8 GB row) + the scorer's set (2m28s at `--jobs 2`) | wall roughly the sum at `--jobs 1`, order of 10 min cold; peak below the 0.8 GB swap row — no crate here is heavier than `curve25519-dalek`/`ed25519-dalek`, which that row contains |
| 3. tests | the crate itself | seconds, like `build_cases.log` |
| 4. laserstream + rpc | + `tonic 0.14`, `hyper 1`, `hyper-util`, `axum 0.8`, `tower`, `prost 0.14`, `tonic-prost`, `yellowstone-grpc-proto` (large generated protobuf module), `zstd-sys` (C), `reqwest` | the unknown of this plan; the generated proto crate and `axum` are the likely largest single rustc processes; several minutes; run it only with the guard up and record `/usr/bin/time -v` |
| release (VPS) | same, `codegen-units = 4`, no LTO | not on the laptop; the scorer's 2m28s is the only comparable |

## 9. What the sync test in `program/svm-tests` needs from the bot (so the bot stays free of LiteSVM) [design]

The bot writes, per shadow intent, the signed transaction bytes (`wincode::serialize(&tx)`), the envelope, the slot and the
expected fill; `program/svm-tests` (which already loads the real ELFs and `Fixture` dumps, `tests/e2e.rs:80-110,144-158`)
reads those files, `wincode::deserialize`s them and replays them. The byte-level checks that close §3's gap: first byte `0x81`
on v1, `deserialize(serialize(tx)) == tx`, length equal to `message.size() + 64 × signatures` on v1 and
`shortvec(n) + 64n + message` on legacy/v0, and the same `(index, Custom)` map the harness recorded.

## 10. Open items

1. Per-crate peak RSS of the default and laserstream builds — measured by §7's `/usr/bin/time -v`, then written here.
2. `reqwest`/`tonic` feature names as written in §6 (crates.io lists them; the compile confirms).
3. Whether `v1::Message::try_compile_with_config` needs any feature beyond `wincode` (docs.rs shows none).
4. The v1 transaction wire length: `e2e.log` recorded 1,072 through a signatures-first formula; SIMD-0385 and the
   `SchemaWrite` say 1,071 — the sync test settles it.
5. Whether the pre-confirmation frame's transaction bytes for v1 carry exactly the SIMD layout the crate reads (Helius says
   "Solana wire format"); a recorded frame decoded by `wincode::deserialize` settles it in shadow mode.
6. Whether `tonic`'s `tls-webpki-roots` suffices for `laserstream-mainnet-fra.helius-rpc.com` or `tls-native-roots`
   (OS store, `rustls-native-certs`) is required — try webpki first; both are rustls, neither is a C build.
