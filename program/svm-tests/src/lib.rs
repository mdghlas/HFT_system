//! Shared support for the SVM tests of `pump_copy_executor` — SPEC_CORE.md §9.
//!
//! Nothing here asserts anything; it loads the mainnet fixtures written by
//! `fixtures/dump_fixtures.py`, builds the exact account lists and instruction data the
//! spec's transaction contracts name, and re-implements the two venues' price formulas
//! so a test can compare pump's own numbers against them.

pub mod mollusk_env;

use std::{collections::BTreeMap, fs, path::PathBuf, sync::OnceLock};

use solana_account::Account;
use solana_instruction::{AccountMeta, Instruction};
use solana_pubkey::Pubkey;

// ------------------------------------------------------------------ program ids

pub const PUMP: Pubkey = pk("6EF8rrecthR5Dkzon8Nwu78hRvfCKubJ14M5uBEwF6P");
pub const PAMM: Pubkey = pk("pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA");
pub const PFEE: Pubkey = pk("pfeeUxB6jkeY1Hxd7CsFCAjcbHA9rWtchMGdZ6VojVZ");
pub const TOKEN: Pubkey = pk("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const TOKEN22: Pubkey = pk("TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb");
pub const ATA_PROGRAM: Pubkey = pk("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");
pub const WSOL: Pubkey = pk("So11111111111111111111111111111111111111112");
pub const SYSTEM: Pubkey = pk("11111111111111111111111111111111");

/// The id our ELF is loaded under.  The program never reads its own id, and the real
/// program keypair is a deploy decision the user makes — nothing here touches it.
pub const EXECUTOR: Pubkey = Pubkey::new_from_array([0xE1; 32]);

/// `const`-evaluable base58 → `Pubkey` (the `pubkey!` macro lives in a crate we do not
/// pull in).  Panics at compile time on a bad string.
const fn pk(s: &str) -> Pubkey {
    let bytes = s.as_bytes();
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < bytes.len() {
        // base58 digit
        let c = bytes[i];
        let mut v = 255u8;
        let alphabet = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
        let mut j = 0;
        while j < alphabet.len() {
            if alphabet[j] == c {
                v = j as u8;
            }
            j += 1;
        }
        assert!(v != 255, "invalid base58 character");
        let mut carry = v as u32;
        let mut k = 32;
        while k > 0 {
            k -= 1;
            let x = out[k] as u32 * 58 + carry;
            out[k] = (x & 0xff) as u8;
            carry = x >> 8;
        }
        assert!(carry == 0, "base58 string does not fit in 32 bytes");
        i += 1;
    }
    Pubkey::new_from_array(out)
}

// ------------------------------------------------------------------ opcodes / layout

pub const OP_GUARD: u8 = 0x01;
pub const OP_SELL_KEEP: u8 = 0x02;
pub const OP_SELL_KEEP_AMM: u8 = 0x03;

/// SPEC_CORE §2's error table.  The bot keys on (template, index, code).
pub mod code {
    pub const BAD_DATA_LENGTH: u32 = 201;
    pub const UNKNOWN_OPCODE: u32 = 202;
    pub const NOT_ENOUGH_ACCOUNTS: u32 = 203;
    pub const TOO_MANY_ACCOUNTS: u32 = 204;
    pub const DEADLINE_PASSED: u32 = 211;
    pub const TRACKED_NOT_HOLDING: u32 = 212;
    pub const BAD_TOKEN_ACCOUNT: u32 = 213;
    pub const TOKEN_ACCOUNT_ABSENT: u32 = 214;
    pub const TOKEN_ACCOUNT_FROZEN: u32 = 215;
    pub const DEADLINE_TOO_FAR: u32 = 216;
    pub const WRONG_PUMP_PROGRAM: u32 = 221;
    pub const MISSING_SIGNATURE: u32 = 222;
    pub const NOTHING_TO_SELL: u32 = 223;
    pub const WRONG_AMM_PROGRAM: u32 = 224;
    pub const BASE_MINT_IS_WSOL: u32 = 225;
    pub const QUOTE_MINT_NOT_WSOL: u32 = 226;
    // The callees' codes the tests observe at our index.
    pub const PUMP_TOO_LITTLE_SOL_RECEIVED: u32 = 6003;
    pub const PUMP_BONDING_CURVE_COMPLETE: u32 = 6005;
    pub const AMM_EXCEEDED_SLIPPAGE: u32 = 6004;
}

/// The three instructions all carry exactly 17 bytes: opcode ‖ u64 LE ‖ u64 LE.
pub fn ix_data(opcode: u8, a: u64, b: u64) -> Vec<u8> {
    let mut d = Vec::with_capacity(17);
    d.push(opcode);
    d.extend_from_slice(&a.to_le_bytes());
    d.extend_from_slice(&b.to_le_bytes());
    d
}

// ------------------------------------------------------------------ paths / ELFs

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("program dir")
        .to_path_buf()
}

pub fn fixtures_dir() -> PathBuf {
    root().join("fixtures")
}

pub fn elf(name: &str) -> Vec<u8> {
    let p = if name == "pump_copy_executor.so" {
        root().join("target/deploy/pump_copy_executor.so")
    } else {
        fixtures_dir().join("elf").join(name)
    };
    fs::read(&p).unwrap_or_else(|e| panic!("missing ELF {}: {e}", p.display()))
}

pub fn executor_elf() -> &'static [u8] {
    static E: OnceLock<Vec<u8>> = OnceLock::new();
    E.get_or_init(|| elf("pump_copy_executor.so"))
}

/// The same bytes, read from disk once per process.  Ninety Mollusk cases would otherwise
/// re-read and re-verify two 10 MB mainnet ELFs each — on a 3.7 GB box that is the whole
/// runtime of the suite.
pub fn elf_cached(name: &str) -> &'static [u8] {
    static CACHE: OnceLock<std::sync::Mutex<BTreeMap<String, &'static [u8]>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(BTreeMap::new()));
    let mut guard = cache.lock().expect("elf cache");
    *guard
        .entry(name.to_string())
        .or_insert_with(|| &*Box::leak(elf(name).into_boxed_slice()))
}

// ------------------------------------------------------------------ fixtures

/// One fixture file: a set of named, real mainnet accounts snapshotted at one slot.
pub struct Fixture {
    pub slot: u64,
    pub json: serde_json::Value,
    pub roles: BTreeMap<String, Pubkey>,
    pub accounts: BTreeMap<Pubkey, Account>,
}

impl Fixture {
    pub fn load(file: &str) -> Self {
        let path = fixtures_dir().join(file);
        let text =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let json: serde_json::Value = serde_json::from_str(&text).expect("fixture json");
        let slot = json["slot"].as_u64().expect("slot");
        let mut roles = BTreeMap::new();
        let mut accounts = BTreeMap::new();
        for (name, value) in json["roles"].as_object().expect("roles") {
            let key = parse_pubkey(value.as_str().expect("role pubkey"));
            roles.insert(name.clone(), key);
        }
        for (_name, rec) in json["accounts"].as_object().expect("accounts") {
            let key = parse_pubkey(rec["pubkey"].as_str().unwrap());
            accounts.insert(key, decode_account(rec));
        }
        Self {
            slot,
            json,
            roles,
            accounts,
        }
    }

    /// Pick the newest fixture file whose name starts with `prefix`.
    pub fn load_by_prefix(prefix: &str) -> Self {
        let mut hits: Vec<_> = fs::read_dir(fixtures_dir())
            .expect("fixtures dir")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with(prefix) && n.ends_with(".json"))
            .collect();
        hits.sort();
        let name = hits
            .first()
            .unwrap_or_else(|| panic!("no fixture starting with {prefix}"));
        Self::load(name)
    }

    pub fn key(&self, role: &str) -> Pubkey {
        *self
            .roles
            .get(role)
            .unwrap_or_else(|| panic!("no role {role} in fixture"))
    }

    pub fn account(&self, role: &str) -> Account {
        let key = self.key(role);
        self.accounts.get(&key).cloned().unwrap_or_default()
    }

    pub fn keyed(&self, role: &str) -> (Pubkey, Account) {
        (self.key(role), self.account(role))
    }

    pub fn str_field(&self, name: &str) -> String {
        self.json[name].as_str().unwrap_or_default().to_string()
    }

    pub fn u64_at(&self, path: &[&str]) -> u64 {
        let mut node = &self.json;
        for p in path {
            node = &node[*p];
        }
        node.as_u64().unwrap_or_else(|| panic!("no u64 at {path:?}"))
    }
}

pub fn parse_pubkey(s: &str) -> Pubkey {
    let bytes = bs58::decode(s).into_vec().expect("base58");
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Pubkey::new_from_array(out)
}

fn decode_account(rec: &serde_json::Value) -> Account {
    if rec["absent"].as_bool().unwrap_or(false) {
        return Account::default();
    }
    use base64::Engine;
    let data = rec["data_base64"].as_str().unwrap_or("");
    let data = if data.is_empty() {
        Vec::new()
    } else {
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .expect("base64")
    };
    Account {
        lamports: rec["lamports"].as_u64().unwrap_or(0),
        data,
        owner: parse_pubkey(rec["owner"].as_str().unwrap()),
        executable: rec["executable"].as_bool().unwrap_or(false),
        rent_epoch: rec["rent_epoch"].as_u64().unwrap_or(0),
    }
}

// ------------------------------------------------------------------ token accounts

pub const STATE_UNINITIALIZED: u8 = 0;
pub const STATE_INITIALIZED: u8 = 1;
pub const STATE_FROZEN: u8 = 2;

/// A token account exactly as `InitializeAccount3` leaves it: 165 bytes for legacy, 182
/// for Token-2022 (the target's one-size-fits-all space; `AccountType::Account` at 165
/// and a zero TLV tail).  `token_layout.md` §2–§4.
pub fn token_account_data(mint: &Pubkey, owner: &Pubkey, amount: u64, len: usize) -> Vec<u8> {
    let mut d = vec![0u8; len];
    d[0..32].copy_from_slice(mint.as_ref());
    d[32..64].copy_from_slice(owner.as_ref());
    d[64..72].copy_from_slice(&amount.to_le_bytes());
    d[108] = STATE_INITIALIZED;
    if len > 165 {
        d[165] = 2; // AccountType::Account
    }
    d
}

/// Space `InitializeAccount3` is given for a mint owned by `token_program`
/// (SPEC_CORE §7.1 ix4: 182 / TOKEN22, 165 / TOKEN).
pub fn seeded_space(token_program: &Pubkey) -> usize {
    if *token_program == TOKEN22 {
        182
    } else {
        165
    }
}

/// Live mainnet rent, 2026-09-17: 5,080 lamports per byte-year, threshold 1.0
/// (SPEC_CORE §10).  The program never computes rent; the tests only need a
/// rent-exempt balance.
pub fn rent_exempt(space: usize) -> u64 {
    (128 + space as u64) * 5_080
}

pub fn token_account(
    mint: &Pubkey,
    owner: &Pubkey,
    amount: u64,
    token_program: &Pubkey,
) -> Account {
    let space = seeded_space(token_program);
    Account {
        lamports: rent_exempt(space),
        data: token_account_data(mint, owner, amount, space),
        owner: *token_program,
        executable: false,
        rent_epoch: 0,
    }
}

// ------------------------------------------------------------------ venue math

/// The bonding curve's constant-product payout, gross of fees —
/// `research/docs/study_final/results/studylib.py` `sell_sol(vs, vt, t)`.
pub fn curve_sell_sol(vs: u128, vt: u128, t: u128) -> u128 {
    vs - (vs * vt) / (vt + t)
}

/// pump's OWN integer form of the same payout: `floor(vs · t / (vt + t))`.
///
/// It equals [`curve_sell_sol`] or that value minus 1 — the two differ whenever the
/// division is not exact, because studylib subtracts a floor while pump floors the
/// difference.  The Mollusk cases assert this one to the unit and record the studylib
/// delta as the tolerance (smoke run: formula 1,070,987,596 vs event 1,070,987,595).
pub fn curve_sell_gross(vs: u128, vt: u128, t: u128) -> u128 {
    (vs * t) / (vt + t)
}

/// pump charges its fees on the gross payout, each rounded UP
/// (`pump_wire.md` §5.1: gross 223,374,737 at 95 / 30 bps → 2,122,061 + 670,125).
pub fn ceil_bps(amount: u128, bps: u128) -> u128 {
    (amount * bps).div_ceil(10_000)
}

/// What pump actually pays out: gross minus each fee, each rounded up.
pub fn curve_net(gross: u128, fee_bps: u128, creator_bps: u128) -> u128 {
    gross - ceil_bps(gross, fee_bps) - ceil_bps(gross, creator_bps)
}

/// PumpSwap's quote-out before fees (SPEC_CORE §5 / SPEC.md §4.3).
pub fn amm_quote_out(
    quote_reserve: u128,
    virtual_quote_reserves: u128,
    base_reserve: u128,
    base_in: u128,
) -> u128 {
    ((quote_reserve + virtual_quote_reserves) * base_in) / (base_reserve + base_in)
}

// ------------------------------------------------------------------ TradeEvent

/// pump's `TradeEvent`, decoded from the self-CPI inner instruction
/// (`token_layout.md` §7).  Only the fields the tests assert on.
#[derive(Debug, Clone)]
pub struct TradeEvent {
    pub mint: Pubkey,
    pub sol_amount: u64,
    pub token_amount: u64,
    pub is_buy: bool,
    pub user: Pubkey,
    pub virtual_sol_reserves: u64,
    pub virtual_token_reserves: u64,
    pub real_sol_reserves: u64,
    pub real_token_reserves: u64,
    pub fee_basis_points: u64,
    pub fee: u64,
    /// the CURVE's creator, i.e. whoever the 30 bps creator fee is paid to — on a holder-reward
    /// coin `PDA(PUMP, ["holder-rewards", mint])`, never the launcher (T-B9h, `SPEC.md:1151`)
    pub creator: Pubkey,
    pub creator_fee_basis_points: u64,
    pub creator_fee: u64,
}

pub const EVENT_CPI_TAG: [u8; 8] = [0xe4, 0x45, 0xa5, 0x2e, 0x51, 0xcb, 0x9a, 0x1d];
pub const TRADE_EVENT_DISC: [u8; 8] = [0xbd, 0xdb, 0x7f, 0xd3, 0x4e, 0xe6, 0x61, 0xee];

impl TradeEvent {
    pub fn decode(data: &[u8]) -> Option<Self> {
        if data.len() < 16 + 233 || data[0..8] != EVENT_CPI_TAG || data[8..16] != TRADE_EVENT_DISC
        {
            return None;
        }
        let u = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
        let key = |o: usize| {
            let mut b = [0u8; 32];
            b.copy_from_slice(&data[o..o + 32]);
            Pubkey::new_from_array(b)
        };
        Some(Self {
            mint: key(16),
            sol_amount: u(48),
            token_amount: u(56),
            is_buy: data[64] == 1,
            user: key(65),
            virtual_sol_reserves: u(105),
            virtual_token_reserves: u(113),
            real_sol_reserves: u(121),
            real_token_reserves: u(129),
            fee_basis_points: u(169),
            fee: u(177),
            // `creator` pubkey at 185..217, between `fee` and `creator_fee_basis_points`
            // (`token_layout.md` §7 field order; pump IDL `TradeEvent`)
            creator: key(185),
            creator_fee_basis_points: u(217),
            creator_fee: u(225),
        })
    }

    /// What the user is actually paid: gross minus each fee, rounded up.
    pub fn net(&self) -> u64 {
        self.sol_amount - self.fee - self.creator_fee
    }
}

// ------------------------------------------------------------------ account lists

/// SPEC_CORE §4: the LIVE 16-account pump `sell` list, in pump's order, with pump's
/// flags.  `seeded` sits at 5 and `hot` (the signer) at 6.
#[allow(clippy::too_many_arguments)]
pub fn sell_keep_metas(
    global: Pubkey,
    fee_recipient: Pubkey,
    mint: Pubkey,
    bonding_curve: Pubkey,
    associated_bonding_curve: Pubkey,
    seeded: Pubkey,
    hot: Pubkey,
    creator_vault: Pubkey,
    token_program: Pubkey,
    event_authority: Pubkey,
    fee_config: Pubkey,
    bonding_curve_v2: Pubkey,
    buyback_fee_recipient: Pubkey,
) -> Vec<AccountMeta> {
    vec![
        AccountMeta::new_readonly(global, false),          // 0
        AccountMeta::new(fee_recipient, false),            // 1  (w)
        AccountMeta::new_readonly(mint, false),            // 2
        AccountMeta::new(bonding_curve, false),            // 3  (w)
        AccountMeta::new(associated_bonding_curve, false), // 4  (w)
        AccountMeta::new(seeded, false),                   // 5  (w) OURS
        AccountMeta::new(hot, true),                       // 6  (w, s) OURS
        AccountMeta::new_readonly(SYSTEM, false),          // 7
        AccountMeta::new(creator_vault, false),            // 8  (w)
        AccountMeta::new_readonly(token_program, false),   // 9
        AccountMeta::new_readonly(event_authority, false), // 10
        AccountMeta::new_readonly(PUMP, false),            // 11 CPI target
        AccountMeta::new_readonly(fee_config, false),      // 12
        AccountMeta::new_readonly(PFEE, false),            // 13
        AccountMeta::new_readonly(bonding_curve_v2, false), // 14 remaining 0
        AccountMeta::new(buyback_fee_recipient, false),    // 15 remaining 1 (w)
    ]
}

/// SPEC_CORE §5: the LIVE 24-account PumpSwap `sell` list for a non-cashback graduated
/// pool, verbatim, nothing of ours in front.
#[allow(clippy::too_many_arguments)]
pub struct AmmAccounts {
    pub pool: Pubkey,
    pub hot: Pubkey,
    pub global_config: Pubkey,
    pub base_mint: Pubkey,
    pub quote_mint: Pubkey,
    pub user_base: Pubkey,
    pub user_quote: Pubkey,
    pub pool_base: Pubkey,
    pub pool_quote: Pubkey,
    pub protocol_fee_recipient: Pubkey,
    pub protocol_fee_recipient_ta: Pubkey,
    pub base_token_program: Pubkey,
    pub quote_token_program: Pubkey,
    pub event_authority: Pubkey,
    pub coin_creator_vault_ata: Pubkey,
    pub coin_creator_vault_authority: Pubkey,
    pub fee_config: Pubkey,
    pub pool_v2: Pubkey,
    pub buyback_fee_recipient: Pubkey,
    pub buyback_fee_recipient_ta: Pubkey,
}

impl AmmAccounts {
    pub fn metas(&self) -> Vec<AccountMeta> {
        vec![
            AccountMeta::new(self.pool, false),                        // 0  (w)
            AccountMeta::new(self.hot, true),                          // 1  (w, s)
            AccountMeta::new_readonly(self.global_config, false),      // 2
            AccountMeta::new_readonly(self.base_mint, false),          // 3
            AccountMeta::new_readonly(self.quote_mint, false),         // 4
            AccountMeta::new(self.user_base, false),                   // 5  (w) OURS
            AccountMeta::new(self.user_quote, false),                  // 6  (w)
            AccountMeta::new(self.pool_base, false),                   // 7  (w)
            AccountMeta::new(self.pool_quote, false),                  // 8  (w)
            AccountMeta::new_readonly(self.protocol_fee_recipient, false), // 9
            AccountMeta::new(self.protocol_fee_recipient_ta, false),   // 10 (w)
            AccountMeta::new_readonly(self.base_token_program, false), // 11
            AccountMeta::new_readonly(self.quote_token_program, false), // 12
            AccountMeta::new_readonly(SYSTEM, false),                  // 13
            AccountMeta::new_readonly(ATA_PROGRAM, false),             // 14
            AccountMeta::new_readonly(self.event_authority, false),    // 15
            AccountMeta::new_readonly(PAMM, false),                    // 16 CPI target
            AccountMeta::new(self.coin_creator_vault_ata, false),      // 17 (w)
            AccountMeta::new_readonly(self.coin_creator_vault_authority, false), // 18
            AccountMeta::new_readonly(self.fee_config, false),         // 19
            AccountMeta::new_readonly(PFEE, false),                    // 20
            AccountMeta::new_readonly(self.pool_v2, false),            // 21 remaining
            AccountMeta::new_readonly(self.buyback_fee_recipient, false), // 22 remaining
            AccountMeta::new(self.buyback_fee_recipient_ta, false),    // 23 remaining (w)
        ]
    }
}

pub fn instruction(data: Vec<u8>, metas: Vec<AccountMeta>) -> Instruction {
    Instruction {
        program_id: EXECUTOR,
        accounts: metas,
        data,
    }
}

// ------------------------------------------------------------------ measurements

/// Appends one measured row to `svm-tests/results/cu.md`.  Written as it is produced so a
/// client crash never loses a measurement (the project's standing rule).
pub fn record(section: &str, row: &str) {
    use std::io::Write;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("results");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("cu.md");
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{section}\t{row}");
    }
    println!("MEASURED\t{section}\t{row}");
}
