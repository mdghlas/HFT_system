//! Builders shared by the step-2 integration tests: transactions with a terminal's account
//! layout, the follow list, WS notification frames with pump events, and the verified JSON
//! fixtures (`tests/fixtures/*_verified.json`, copied verbatim from `research/docs/verified/`).
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine as _;
use hft_bot::detector::{Detector, FrameCtx, Outcome};
use hft_bot::envelope::TxView;
use hft_bot::list::ListSnapshot;
use hft_bot::types::StreamId;
use hft_bot::wire::{EVENT_CPI_TAG, TRADE_EVENT_DISC};
use solana_hash::Hash;
use solana_instruction::{AccountMeta, Instruction};
use solana_keypair::Keypair;
use solana_message::{v1, VersionedMessage};
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use solana_transaction::versioned::VersionedTransaction;

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

pub fn fixture(name: &str) -> serde_json::Value {
    let p = root().join("tests/fixtures").join(name);
    let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    serde_json::from_str(&text).expect("fixture json")
}

pub fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

pub fn kp(b: u8) -> Keypair {
    Keypair::new_from_array([b; 32])
}

/// A distinct dummy key per index.
pub fn dummy(i: usize) -> Pubkey {
    let mut a = [0xD0u8; 32];
    a[0] = (i & 0xff) as u8;
    a[1] = ((i >> 8) & 0xff) as u8;
    a[31] = 0x11;
    Pubkey::new_from_array(a)
}

/// An account list of `n` entries with the given keys at the given indices, dummies elsewhere.
pub fn accounts(n: usize, fixed: &[(usize, Pubkey)]) -> Vec<Pubkey> {
    let mut out: Vec<Pubkey> = (0..n).map(dummy).collect();
    for (i, k) in fixed {
        out[*i] = *k;
    }
    out
}

/// One instruction: `program`, its account list (all writable, `signers` also signing), data.
pub fn ix(program: Pubkey, accts: &[Pubkey], signers: &[Pubkey], data: Vec<u8>) -> Instruction {
    Instruction {
        program_id: program,
        accounts: accts.iter().map(|k| AccountMeta::new(*k, signers.contains(k))).collect(),
        data,
    }
}

/// A legacy transaction signed by `payer` (+ extra signers).
pub fn legacy(payer: &Keypair, extra: &[&Keypair], ixs: &[Instruction]) -> VersionedTransaction {
    let msg = solana_message::Message::new_with_blockhash(ixs, Some(&payer.pubkey()), &Hash::new_from_array([9; 32]));
    let mut signers: Vec<&Keypair> = vec![payer];
    signers.extend_from_slice(extra);
    VersionedTransaction::try_new(VersionedMessage::Legacy(msg), &signers).expect("sign")
}

/// A v1 transaction signed by `payer` (+ extra signers).
pub fn v1_tx(payer: &Keypair, extra: &[&Keypair], ixs: &[Instruction]) -> VersionedTransaction {
    let config = v1::TransactionConfig::empty().with_compute_unit_limit(200_000).with_priority_fee(5_000);
    let msg = v1::Message::try_compile_with_config(&payer.pubkey(), ixs, Hash::new_from_array([9; 32]), config).expect("v1");
    let mut signers: Vec<&Keypair> = vec![payer];
    signers.extend_from_slice(extra);
    VersionedTransaction::try_new(VersionedMessage::V1(msg), &signers).expect("sign v1")
}

pub fn wire(tx: &VersionedTransaction) -> Vec<u8> {
    wincode::serialize(tx).expect("wire")
}

pub fn view(tx: &VersionedTransaction) -> TxView {
    TxView::parse(&wire(tx)).expect("parse")
}

/// A follow list with the given (address, role, class) rows.
pub fn list(rows: &[(Pubkey, &str, &str)]) -> Arc<ListSnapshot> {
    let entries: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(i, (a, role, class))| format!(r#"{{"rank":{i},"address":"{a}","role":"{role}","group":"stable","class":"{class}","status":"active"}}"#))
        .collect();
    let text = format!(r#"{{"generated_at":"t","slot":1,"entries":[{}]}}"#, entries.join(","));
    ListSnapshot::parse(text, Path::new("test_list.json"), 0).expect("list")
}

pub fn ctx(slot: u64, txi: u32) -> FrameCtx {
    FrameCtx { first_seen: StreamId::Ws, recv_unix_ns: 1_789_581_135_000_000_000, recv_mono_ns: 1_000, slot, txi, preconf_status: None }
}

pub fn detect(tx: &VersionedTransaction, l: &Arc<ListSnapshot>) -> Outcome {
    let mut d = Detector::new();
    d.detect(&mut view(tx), l, &ctx(444_527_601, 612))
}

/// pump `TradeEvent` bytes (tag ‖ disc ‖ 250-byte body) for the cross-check.
#[allow(clippy::too_many_arguments)]
pub fn trade_event(mint: Pubkey, user: Pubkey, sol_amount: u64, fee: u64, creator_fee: u64, token_amount: u64, is_buy: bool) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&EVENT_CPI_TAG);
    b.extend_from_slice(&TRADE_EVENT_DISC);
    b.extend_from_slice(mint.as_ref());
    b.extend_from_slice(&sol_amount.to_le_bytes());
    b.extend_from_slice(&token_amount.to_le_bytes());
    b.push(u8::from(is_buy));
    b.extend_from_slice(user.as_ref());
    b.extend_from_slice(&0i64.to_le_bytes());
    for v in [30_000_000_000u64, 1_000_000_000_000_000, 1_000_000_000, 700_000_000_000_000] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(dummy(900).as_ref()); // fee_recipient
    b.extend_from_slice(&95u64.to_le_bytes());
    b.extend_from_slice(&fee.to_le_bytes());
    b.extend_from_slice(dummy(901).as_ref()); // creator
    b.extend_from_slice(&30u64.to_le_bytes());
    b.extend_from_slice(&creator_fee.to_le_bytes());
    b.push(0);
    for v in [0u64, 0, 0] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&0i64.to_le_bytes());
    assert_eq!(b.len(), 16 + 250);
    b
}

/// A WS `transactionNotification` frame around `tx` with the given inner instructions
/// (`(top-level index, program index, data)`), `err: null`.
pub fn ws_notification(tx: &VersionedTransaction, slot: u64, txi: u64, inner: &[(u32, u32, Vec<u8>)]) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(wire(tx));
    let sig = bs58::encode(tx.signatures[0].as_ref()).into_string();
    let groups: Vec<serde_json::Value> = inner
        .iter()
        .map(|(top, pidx, data)| {
            serde_json::json!({"index": top, "instructions": [{"programIdIndex": pidx, "accounts": [], "data": bs58::encode(data).into_string(), "stackHeight": 2}]})
        })
        .collect();
    serde_json::json!({
        "jsonrpc": "2.0",
        "method": "transactionNotification",
        "params": {"subscription": 24040, "result": {
            "signature": sig, "slot": slot, "transactionIndex": txi,
            "transaction": {"transaction": [b64, "base64"],
                "meta": {"err": null, "status": {"Ok": null}, "fee": 5000, "innerInstructions": groups,
                         "loadedAddresses": {"writable": [], "readonly": []}, "computeUnitsConsumed": 41000}}}}
    })
    .to_string()
}

/// A v0 transaction built by hand: `static_keys` (payer first, signed by `payer`), one lookup
/// table with `n_loaded` addresses (indices `static_keys.len()..`), compiled instructions
/// `(program index, account indices, data)`.
pub fn v0_with_table(payer: &Keypair, mut static_keys: Vec<Pubkey>, n_loaded: u8, ixs: &[(u8, Vec<u8>, Vec<u8>)]) -> VersionedTransaction {
    use solana_message::compiled_instruction::CompiledInstruction;
    use solana_message::v0;
    static_keys.insert(0, payer.pubkey());
    let msg = v0::Message {
        header: solana_message::MessageHeader { num_required_signatures: 1, num_readonly_signed_accounts: 0, num_readonly_unsigned_accounts: 0 },
        account_keys: static_keys,
        recent_blockhash: Hash::new_from_array([9; 32]),
        instructions: ixs.iter().map(|(p, a, d)| CompiledInstruction { program_id_index: *p, accounts: a.clone(), data: d.clone() }).collect(),
        address_table_lookups: vec![v0::MessageAddressTableLookup { account_key: dummy(4000), writable_indexes: vec![], readonly_indexes: (0..n_loaded).collect() }],
    };
    VersionedTransaction::try_new(VersionedMessage::V0(msg), &[payer]).expect("sign v0")
}
