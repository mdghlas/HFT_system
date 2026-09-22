//! Holder-reward coins: the fee identity and the creator derivation (DECISIONS 52;
//! `bot/facts/holder_rewards.md` §3, §4(2) item 5).
//!
//! The flag's only mechanical effect is WHO receives the 30 bps creator fee: the curve's creator
//! becomes `PDA(PUMP, ["holder-rewards", mint])`.  The fee itself is a REDIRECT, not an addition —
//! measured `creator_fee == holder_rewards` on 6,316 of 6,316 landed trades — so `wire::quote`
//! carries no holder term and must not grow one.  This file is the regression that says so, on a
//! real landed `TradeEvent` (`tests/fixtures/trade_event_holder_reward.json`, taken from the same
//! primary `~/target_wallet_live/target_bodies/bodies.jsonl` the §3 measurement used).

use base64::Engine;
use hft_bot::wire::events::{decode_trade, Trade};
use hft_bot::wire::quote::{ceil_bps, curve_net};
use solana_pubkey::Pubkey;

fn fixture() -> (serde_json::Value, Trade) {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/trade_event_holder_reward.json"))
        .expect("the holder-reward TradeEvent fixture");
    let json: serde_json::Value = serde_json::from_str(&text).expect("fixture json");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(json["event_base64"].as_str().expect("event_base64"))
        .expect("base64");
    let trade = decode_trade(&bytes).expect("the fixture decodes as a TradeEvent");
    (json, trade)
}

fn pk(v: &serde_json::Value) -> Pubkey {
    v.as_str().expect("pubkey string").parse().expect("base58 pubkey")
}

/// The identity `wire/quote.rs` depends on: the holder reward IS the creator fee, at the same bps,
/// charged once (`bot/facts/holder_rewards.md` §3).  If this ever fails, the flag has become an
/// additive fee and every `min_tokens_out` / `min_sol_out` in the engine is 30 bps wrong.
#[test]
fn holder_reward_fee_is_a_redirect() {
    let (json, t) = fixture();
    let want = &json["expect"];

    // the fixture is the row it claims to be
    assert_eq!(t.mint, pk(&json["mint"]));
    assert_eq!(t.sol_amount, want["sol_amount"].as_u64().unwrap());
    assert_eq!(t.token_amount, want["token_amount"].as_u64().unwrap());
    assert_eq!(t.is_buy, json["is_buy"].as_bool().unwrap());

    let holder_rewards = t.tail.holder_rewards.expect("the tail carries holder_rewards");
    let holder_bps = t.tail.holder_rewards_bps.expect("the tail carries holder_rewards_bps");
    assert!(holder_rewards > 0, "this fixture must be a holder-reward trade");

    // (1) REDIRECT, not additive: the same lamports and the same rate as the creator fee.
    assert_eq!(t.creator_fee, holder_rewards, "creator_fee == holder_rewards");
    assert_eq!(t.creator_fee_basis_points, holder_bps, "creator_fee_bps == holder_rewards_bps");
    assert_eq!(holder_bps, 30, "every SOL-quote holder-reward trade charges 30 bps (3,656/3,656)");

    // (2) the creator credited is the holder-rewards PDA, never the launcher.
    assert_eq!(t.creator, hft_bot::wire::holder_rewards(&t.mint));
    assert_eq!(t.creator, pk(&want["creator"]));

    // (3) the charge is exactly what `wire::quote` computes — protocol + creator, nothing else.
    let gross = t.sol_amount as u128;
    assert_eq!(ceil_bps(gross, t.fee_basis_points as u128), t.fee as u128);
    assert_eq!(ceil_bps(gross, t.creator_fee_basis_points as u128), t.creator_fee as u128);
    let net = curve_net(gross, t.fee_basis_points as u128, t.creator_fee_basis_points as u128);
    assert_eq!(net, gross - t.fee as u128 - t.creator_fee as u128);

    // (4) what a holder term would cost: a second deduction of the SAME lamports.  This is the
    // error `wire/quote.rs:32`'s comment exists to prevent.
    let double_charged = net - ceil_bps(gross, holder_bps as u128);
    assert_eq!(net - double_charged, holder_rewards as u128);
    assert!(double_charged < net, "a holder term would under-quote the payout by 30 bps");
}

/// The other half of the mechanism, on the same row: the launcher is NOT the curve's creator, so
/// the `creator` ARGUMENT of the launch can never be used to derive `creator_vault` on these coins
/// (DECISIONS 52(d): matching the PDA against the argument matches 0 of 53).
#[test]
fn creator_vault_of_a_holder_reward_coin_is_doubly_derived() {
    let (_, t) = fixture();
    let hr = hft_bot::wire::holder_rewards(&t.mint);
    assert_eq!(t.creator, hr);
    // what the buy/sell templates put at the creator-vault index
    let vault = hft_bot::wire::creator_vault(&hr);
    assert_ne!(vault, hft_bot::wire::creator_vault(&t.user), "never the trader's vault");
    assert_ne!(vault, hft_bot::wire::creator_vault(&t.mint), "never derived from the mint directly");
}
