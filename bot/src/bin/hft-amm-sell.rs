//! `hft-amm-sell` — the operator's hand for a position whose curve COMPLETED while we held it
//! (`Paused { AmmPersistent }`, runbook §10 "sell by hand"): sells the seeded account's whole
//! balance on PumpSwap through our program's `sell_keep_amm`, with the same template and pricing
//! the bot's tests prove (`templates::amm::build_amm_sell`, `templates::price_amm_sell`).
//!
//! ```text
//! hft-amm-sell <config.json> <position_id | mint> [--slippage-bps 300] [--priority-lamports 500000] [--yes]
//! ```
//! Reads the position from `<out_dir>/book.json` (mint, seeded account, token program) — or, given
//! a mint, derives the seeded account from the book's entry for it; reads the canonical pool, its
//! two reserve accounts, the AMM `GlobalConfig` and `FeeConfig`, the mint supply, the seeded
//! balance and a blockhash through the Helius RPC (≈ 8 credits); prints the quote.  With `--yes`
//! it builds ONE copy on the blockhash lane and sends it through the RPC's `sendTransaction` with
//! preflight ON (a wrong sale never leaves the simulator), then polls the status for 30 s.
//! Never touches the book: the bot's report takes the sale from the chain (runbook §7).
use std::path::Path;

use hft_bot::config::{load_api_key, Config};
use hft_bot::templates::amm::{build_amm_sell, AmmSellParams, PoolCtx, PoolPolicy};
use hft_bot::templates::{price_amm_sell, Budget, SellAllowance, Signing, Tip};
use hft_bot::types::Lifetime;
use hft_bot::wire::{self, layout::{FeeConfig, GlobalConfig}, quote, AMM_FEE_CONFIG, AMM_GLOBAL_CONFIG};
use solana_pubkey::Pubkey;
use solana_signer::Signer;

struct Rpc {
    url: String,
    http: reqwest::Client,
}

impl Rpc {
    async fn call(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        let body = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let r = self.http.post(&self.url).json(&body).send().await.map_err(|e| format!("{method}: {e}"))?;
        let v: serde_json::Value = r.json().await.map_err(|e| format!("{method}: {e}"))?;
        if let Some(err) = v.get("error") {
            return Err(format!("{method}: {err}"));
        }
        Ok(v.get("result").cloned().unwrap_or(serde_json::Value::Null))
    }

    async fn account(&self, pk: &Pubkey) -> Result<Option<Vec<u8>>, String> {
        use base64::Engine as _;
        let r = self.call("getAccountInfo", serde_json::json!([pk.to_string(), {"encoding": "base64", "commitment": "confirmed"}])).await?;
        let Some(v) = r.get("value").filter(|v| !v.is_null()) else { return Ok(None) };
        let d = v.get("data").and_then(|d| d.get(0)).and_then(|d| d.as_str()).unwrap_or("");
        base64::engine::general_purpose::STANDARD.decode(d).map(Some).map_err(|e| format!("{pk}: {e}"))
    }
}

fn u64_at(d: &[u8], o: usize) -> u64 {
    d.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).unwrap_or(0)
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("hft-amm-sell: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        return Err("usage: hft-amm-sell <config.json> <position_id | mint> [--slippage-bps 300] [--priority-lamports 500000] [--yes]".into());
    }
    let arg = |name: &str, default: u64| -> u64 {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
    };
    let slippage_bps = arg("--slippage-bps", 300) as u32;
    let priority = arg("--priority-lamports", 500_000);
    let yes = args.iter().any(|a| a == "--yes");
    let cfg = Config::load(Path::new(&args[1])).map_err(|e| e.to_string())?;
    let hot = cfg.hot_keypair().map_err(|e| e.to_string())?;
    let executor: Pubkey = cfg.keys.executor_program_id.parse().map_err(|_| "bad executor id".to_string())?;

    // the position: by id, or by mint
    let book: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(cfg.paths.out_dir.join("book.json")).map_err(|e| format!("book.json: {e}"))?).map_err(|e| e.to_string())?;
    let positions = book.get("positions").and_then(|p| p.as_array()).cloned().unwrap_or_default();
    let want = &args[2];
    let pos = positions
        .iter()
        .find(|p| p.get("id").and_then(|i| i.as_u64()).map(|i| i.to_string()) == Some(want.clone()) || p.get("mint").and_then(|m| m.as_str()) == Some(want.as_str()))
        .ok_or_else(|| format!("no position {want} in {}", cfg.paths.out_dir.join("book.json").display()))?;
    let mint: Pubkey = pos["mint"].as_str().unwrap_or("").parse().map_err(|_| "book: bad mint")?;
    let seeded: Pubkey = pos["seeded"].as_str().unwrap_or("").parse().map_err(|_| "book: bad seeded")?;
    let token_program: Pubkey = pos["token_program"].as_str().unwrap_or("").parse().map_err(|_| "book: bad token_program")?;
    println!("position {} mint {mint} seeded {seeded} token program {token_program} state {}", pos["id"], pos["state"]);

    let key = load_api_key()?;
    let rpc = Rpc { url: format!("https://mainnet.helius-rpc.com/?api-key={}", key.expose()), http: reqwest::Client::new() };

    // the seeded balance
    let seeded_data = rpc.account(&seeded).await?.ok_or("the seeded account does not exist (already sold / closed?)")?;
    let balance = u64_at(&seeded_data, 64);
    if balance == 0 {
        return Err("the seeded account holds 0 tokens: nothing to sell".into());
    }
    // the canonical pool and its reserves
    let pool_pk = wire::canonical_pool(&mint);
    let pool_data = rpc.account(&pool_pk).await?.ok_or_else(|| format!("no canonical pool {pool_pk}: the coin has not migrated (sell on the curve instead)"))?;
    let pool = wire::layout::Pool::decode(&pool_data).map_err(|e| format!("pool: {e:?}"))?;
    let base_acc = rpc.account(&pool.pool_base_token_account).await?.ok_or("pool base account missing")?;
    let quote_acc = rpc.account(&pool.pool_quote_token_account).await?.ok_or("pool quote account missing")?;
    let ctx = PoolCtx::decode(pool_pk, &pool_data, u64_at(&base_acc, 64), u64_at(&quote_acc, 64)).map_err(|e| format!("pool: {e:?}"))?;
    if !ctx.is_canonical_for(&mint) {
        return Err("the pool is not the canonical pool of the mint".into());
    }
    // the AMM config and the fee tier at the pool's market cap
    let config = GlobalConfig::decode(&rpc.account(&AMM_GLOBAL_CONFIG).await?.ok_or("AMM GlobalConfig missing")?).map_err(|e| format!("GlobalConfig: {e:?}"))?;
    let fee_config = FeeConfig::decode(&rpc.account(&AMM_FEE_CONFIG).await?.ok_or("AMM FeeConfig missing")?).map_err(|e| format!("FeeConfig: {e:?}"))?;
    let mint_data = rpc.account(&mint).await?.ok_or("mint missing")?;
    let supply = u64_at(&mint_data, 36);
    let vqr = if ctx.pool.virtual_quote_reserves < 0 { 0 } else { ctx.pool.virtual_quote_reserves as u128 };
    let market_cap = quote::amm_market_cap(ctx.quote_reserve as u128, vqr, supply as u128, ctx.base_reserve as u128);
    let tier = fee_config.tier_for(market_cap).unwrap_or(fee_config.flat_fees);
    let allowance = SellAllowance { sell_slippage_bps: Some(slippage_bps), widen_bps: 0, cap_bps: 9_999, n6003: 0 };
    let pricing = price_amm_sell(&ctx, balance, tier, allowance).map_err(|e| format!("price: {e:?}"))?;
    println!(
        "pool {pool_pk} (len {}, extend {}) base_reserve {} quote_reserve {} market cap {:.3} SOL tier lp {} protocol {} creator {} bps",
        ctx.data_len, ctx.needs_extend(), ctx.base_reserve, ctx.quote_reserve, market_cap as f64 / 1e9, tier.lp_bps, tier.protocol_bps, tier.creator_bps
    );
    println!(
        "selling {balance} tokens: quote_out {:.6} SOL, net {:.6} SOL, min_quote_out {:.6} SOL (allowance {} bps)",
        pricing.quote_out as f64 / 1e9, pricing.net as f64 / 1e9, pricing.min_quote_out as f64 / 1e9, pricing.allowance_bps
    );
    let protocol_fee_recipient = config.protocol_fee_recipients.iter().copied().find(|k| *k != Pubkey::default()).ok_or("no protocol fee recipient")?;
    let buyback_fee_recipient = config.buyback_fee_recipients.iter().copied().find(|k| *k != Pubkey::default()).ok_or("no buyback fee recipient")?;
    if !yes {
        println!("dry run: add --yes to send (one copy, RPC sendTransaction with preflight)");
        return Ok(());
    }
    // the blockhash, the build, the send
    let bh = rpc.call("getLatestBlockhash", serde_json::json!([{"commitment": "confirmed"}])).await?;
    let hash: [u8; 32] = bh["value"]["blockhash"].as_str().and_then(|h| bs58::decode(h).into_vec().ok()).and_then(|v| v.try_into().ok()).ok_or("no blockhash")?;
    let sig = Signing { hot: &hot, executor, intent_id: 0, provisional: false, shadow: false };
    let params = AmmSellParams {
        sig,
        lifetime: Lifetime::Blockhash(hash),
        mint,
        mint_owner: token_program,
        seeded,
        pool: &ctx,
        config: &config,
        protocol_fee_recipient,
        buyback_fee_recipient,
        keep: 0,
        min_quote_out: pricing.min_quote_out,
        budget: Budget { cu_limit: 169_000, priority_fee_lamports: priority },
        // no relay: a 0-lamport transfer to ourselves keeps the template's shape
        tip: Tip { account: hot.pubkey(), lamports: 0 },
        pool_policy: PoolPolicy::CanonicalOnly,
    };
    let built = build_amm_sell(&params).map_err(|e| format!("build: {e:?}"))?;
    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&built.wire);
    let sent = rpc.call("sendTransaction", serde_json::json!([b64, {"encoding": "base64", "skipPreflight": false, "preflightCommitment": "confirmed", "maxRetries": 3}])).await?;
    let signature = sent.as_str().unwrap_or("").to_string();
    println!("sent {signature}");
    for _ in 0..15 {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        let st = rpc.call("getSignatureStatuses", serde_json::json!([[signature]])).await?;
        let v = &st["value"][0];
        if !v.is_null() {
            println!("status: slot {} err {} confirmation {}", v["slot"], v["err"], v["confirmationStatus"]);
            if v["err"].is_null() {
                println!("sold. The bot's book still says paused; the report takes the sale from the chain (runbook §7).");
            }
            return Ok(());
        }
    }
    println!("no status after 30 s: check the signature on an explorer before sending again");
    Ok(())
}
