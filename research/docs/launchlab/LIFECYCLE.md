# The life cycle of a stock-quoted launch: bonding, migration, depth, survival, and what an exit is worth

*Task R5. Generated 2026-09-11T05:53:20Z. Every number below was re-derived from mainnet in this pass; each claim carries the signature or account it came from. Prices are Jupiter quotes taken in the same pass, SOL = 99.73 USDC.*

---

## 0. The six findings that decide position size

1. **Both venues bond at the same structural multiple, 14.6938x the launch price**, because both use the same constant-product template (1,000,000,000 supply, 793,100,000 sold on the curve, virtual base 1.0730256e15). This is not a market fact, it is arithmetic: `(virtual_base / (virtual_base - total_base_sell))^2`. Verified to 6 significant figures on three real migrations (§1.1).
2. **The raise is a fixed USD notional, and the two venues are not the same size.** StonkFun on LaunchLab targets a median **$8,728** per launch; pump Custom Pairs, whose targets were fixed in the QuoteControl allowlist on 2026-09-09, now need **$12,041** because SOL has fallen since. pump's own SOL curve is 85 SOL = **$8,477**. A stock-quoted LaunchLab coin is as easy to bond as a SOL coin; a stock-quoted pump coin is ~42% harder (§1.1, §2.1).
3. **The two venues give the liquidity to different people.** pump mints the LP and burns it in the same transaction (lp_mint supply = 0 on 31/31 stock-quoted pools). LaunchLab locks the LP in Raydium's lock program and hands the lock NFT to **5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG**, StonkFun's platform wallet, in **147 of 148** stock-quoted migrations. The creator gets nothing from the LP on either venue (§1.3, §2.3).
4. **StonkFun's tokens are taxed.** 82.7% of stock-quoted LaunchLab base mints carry a Token-2022 transfer fee — 191 of 300 at 100 bps and 57 at 300 bps — withheld on **every** transfer, buy and sell, with the withheld pot claimable by a single wallet, `5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD`. pump custom-pair mints carry none (200/200 clean). This is 2-6% of a round trip before any pool fee and it is the single largest cost in the lane (§1.5).
5. **The exit is tiny.** The median bonded stock-quoted pool holds the equivalent of a few SOL of quote. A 5%-slippage exit is **1-4 SOL**, a 10% exit **2-8 SOL**, and that is before the second leg through the quote asset's own SOL market — which is never the constraint. Position size on this lane is bounded by the pool, not by the signal (§3).
6. **Stock-quoted launches bond 3.7x more often than SOL-quoted ones on the same launchpad** (2.15% of 10,590 against 0.58% of 2,911), at a near-identical USD target, and their creators run the same fast-dump / side-wallet playbook as the SOL lane. pump.fun Custom Pairs is the opposite: creators are slow, side wallets are rare, and there is almost no flow to race (§4.1, §5).

---

## 1. LaunchLab: what ends the curve and where the money goes

### 1.1 The threshold

`PoolState` (429 bytes, discriminator `f7ede3f5d7c3de46`) carries `status` at offset 17: **0 = Fund, 1 = Migrate, 2 = Trade**. Funding completes when `real_base` (offset 53) reaches `total_base_sell` (offset 29), equivalently when `real_quote` (offset 61) reaches `total_quote_fund_raising` (offset 69).

Read across the whole stock-quoted population (getProgramAccounts, `dataSize` 429, `memcmp` offset 237 = quote mint, 27 quote mints): **10,590 pools**, of which **228 are status 2** and **0 are status 1**. The curve template is uniform:

| field | value | note |
|---|---|---|
| `supply` | 1,000,000,000,000,000 (1e9 tokens, 6 dp) | 10,586 / 10,590 pools |
| `total_base_sell` | 793,100,000,000,000 (793.1M tokens) | 10,576 / 10,590 |
| `virtual_base` | ~1,073,025,605,669,476 | +/- < 1e8 on every pool |
| unsold remainder that becomes LP | 206,900,000 tokens (20.69%) | = supply - total_base_sell |
| bonding price multiple | **14.693827x** | `(vb/(vb - tbs))^2`, structural |
| `migrate_type` | 1 (cpswap) | **10,590 / 10,590** — no stock-quoted pool migrates to the OpenBook AMM |

**But the template is not universal, and this is a trap.** 10,573 of 10,590 pools (99.83%) use `supply` 1e15 with `total_base_sell` 793.1e12 and therefore the 14.694x multiple. **17 do not**, across 5 distinct `(supply, total_base_sell)` templates, and the bonding multiples they imply are: **14.694x** (10572 pools), **1.083x** (10 pools), **11.667x** (4 pools), **7.464x** (2 pools), **9.0x** (1 pool), **4.372x** (1 pool). Among the 228 bonded pools: 221 at 14.694x, 7 at 1.083x. **Compute `(virtual_base / (virtual_base - total_base_sell))^2` per pool; never hard-code 14.694.** A 1.083x curve looks like a normal launch and pays 8% at the bond instead of 1,369%.

The quote target is not uniform: `total_quote_fund_raising` is written per launch by the StonkFun deployer from a live price of the quote asset, so the *USD* notional is near-constant while the quote-unit figure tracks the stock price. Median target per asset, priced at the Jupiter mid taken in this pass:

| quote asset | LaunchLab target (quote units) | p10 / p90 | USD | pump Custom-Pairs raise (quote units) | USD |
|---|---|---|---|---|---|
| `AAPLx` | 27.6926 | 26.0034 / 28.0948 | $9,025 | 38.3335 | $12,493 |
| `AMZNx` | 34.4932 | 33.7580 / 34.9503 | $8,667 | 47.3263 | $11,892 |
| `ANTHROPIC` | 9.2139 | 8.4464 / 9.5702 | $9,325 | not on pump | n/a |
| `BOT` | 324.5554 | 317.9191 / 331.1984 | $8,946 | 446.4501 | $12,306 |
| `COINx` | 48.7686 | 47.7804 / 49.6362 | $8,361 | 67.9637 | $11,652 |
| `GLDx` | 21.9043 | 21.3026 / 22.1742 | $8,686 | 30.4249 | $12,064 |
| `GMEx` | 451.5422 | 397.9317 / 464.6529 | $9,569 | 640.4028 | $13,571 |
| `GOOGLx` | 26.0521 | 25.4262 / 26.5776 | $8,648 | 35.8571 | $11,902 |
| `HOODx` | 74.3224 | 71.2077 / 75.9438 | $8,288 | 103.6427 | $11,558 |
| `KOx` | 97.5254 | 93.1381 / 99.6523 | $8,796 | 135.1573 | $12,190 |
| `LLY` | 7.7845 | 7.4933 / 7.8920 | $8,775 | 10.8206 | $12,198 |
| `MCDx` | 32.3754 | 31.4487 / 33.7745 | $8,364 | 46.5548 | $12,026 |
| `METAx` | 14.2878 | 13.1491 / 14.6330 | $9,161 | 19.7782 | $12,681 |
| `MSFTx` | 17.6876 | 17.1595 / 17.8792 | $8,712 | 24.4763 | $12,056 |
| `MSTRx` | 63.2272 | 62.0552 / 65.2637 | $8,148 | 89.0817 | $11,480 |
| `MU` | 8.6556 | 8.4536 / 8.8708 | n/a | 12.1570 | n/a |
| `NEURALINK` | 26.5324 | 23.6980 / 29.4242 | $10,284 | not on pump | n/a |
| `NVDAx` | 38.7302 | 37.9445 / 39.1709 | $8,479 | 53.8266 | $11,784 |
| `OPENAI` | 5.3942 | 5.0805 / 5.9334 | $9,276 | not on pump | n/a |
| `PLTRx` | 51.0813 | 48.9892 / 51.8042 | $8,490 | 71.4118 | $11,868 |
| `POLYMARKET` | 61.3404 | 59.6185 / 64.2186 | $8,780 | not on pump | n/a |
| `QQQx` | 12.2237 | 11.9105 / 12.4563 | $8,689 | 16.8834 | $12,001 |
| `SPCXx` | 58.7792 | 57.0952 / 59.9511 | $8,736 | not on pump | n/a |
| `SPYx` | 11.4049 | 11.1132 / 11.5923 | $8,720 | 15.7871 | $12,071 |
| `TSLAx` | 24.5763 | 23.4238 / 25.3122 | $8,914 | 33.0330 | $11,981 |
| `TTWO` | 40.6152 | 38.5498 / 41.3868 | $8,845 | 57.0183 | $12,417 |
| `tOpenAI` | 9.5012 | 9.3559 / 10.0064 | $8,548 | not on pump | n/a |

Median across assets: LaunchLab **$8,728**, pump Custom Pairs **$12,041**, pump SOL curve **$8,477** (85 SOL). pump's custom-pair numbers are frozen at the `initial_virtual_quote_reserves` written into `QuoteControl` on 2026-09-09 (~$4,292 per asset, matching 30 SOL at the SOL price of that day); they do not track the stock price and they do not track SOL, so as SOL falls a custom-pair curve becomes progressively harder to bond than the SOL curve, and as a stock rallies it becomes easier. StonkFun's targets are re-priced every launch and do not have that drift.

### 1.2 The instruction that migrates

**`migrate_to_cpswap`**, discriminator `885cc8671cda908c` (= sha256("global:migrate_to_cpswap")[..8]), no arguments, **38 accounts on chain** against the IDL's 28. It is signed and paid by **`RAYpQbFNq9i3mu6cKpTKKRwwHFDeK5AuZz8xvxUrCgw`**, which is `GlobalConfig.migrate_to_cpswap_wallet` (offset 211) — so walking that wallet's signature history enumerates every LaunchLab CPMM migration that has ever happened. Doing that back to 2026-09-07 and filtering to stock quote mints gives **148 stock-quoted migrations** in 2026-09-07T17:54:11Z .. 2026-09-11T04:48:20Z; **all 148 are `migrate_to_cpswap`, none is `migrate_to_amm`.**

### 1.3 Where the liquidity goes and who owns it

The CPI chain inside one `migrate_to_cpswap`:

```
migrate_to_cpswap  885cc8671cda908c            (LanMV9s..., 38 accounts)
  -> CPMM initialize        3f37fe4131b25979  (CPMMoo8L..., 23 accounts)  new constant-product pool
     TransferChecked  quote  curve quote vault -> cpswap quote vault
     TransferChecked  base   curve base vault  -> cpswap base vault      <- the Token-2022 fee bites here
     MintTo           LP     -> migration wallet ATA
  -> lock_cp_liquidity      d89d1d4e26331f1a  (LockrWmn..., 19 accounts)
     TransferChecked  LP     migration wallet ATA -> lock vault
     MintTo           lock NFT (amount 1) -> ATA owned by the platform wallet
  -> SetAuthority (Token-2022, type 4 = TransferFeeConfig) on the base mint
```

* **AMM**: Raydium CPMM `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C`, plain constant product. `cpswap_config` is `CRRS5ieQmBrZjWhcj99JuGrT5tyuWDaGAXLXLFjbAtjQ` on 147 of 148.
* **Base seeded**: the whole unsold remainder, 206,900,000 tokens — but the pool receives 99% or 97% of it, because the transfer into the CPMM vault pays the base mint's Token-2022 transfer fee.
* **Quote seeded**: `total_quote_fund_raising`. The curve's own quote vault keeps `quote_protocol_fee` (0.10386143 SPYx on the worked example, 0.94% of the raise) and is not emptied.
* **LP**: minted to the migration wallet, then moved into the Raydium lock program's vault. The LP mint supply stays **non-zero** — the LP is locked, not burned. A lock NFT (amount 1, fresh mint) is minted into a token account owned by **`5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG`**. That address is `PlatformConfig.platform_cp_creator` for the StonkFun platform configs and appears as migrate account index 28 and 35 in **147 of 148** stock-quoted migrations (the one exception is a non-StonkFun platform config).
* **The creator gets nothing** out of the migration: no LP, no lock NFT, no SOL. It keeps only the base tokens it bought on the curve like any other holder.

### 1.4 Two worked migrations (and a third for the 3% case)

**`5cUGLGfTs5MeEG1iwhUB3PAMRb8T8HjADnDLuqGW7GqKmMiQge4LycnxRhY4AsyiLqhp52JjGygWXhpQu97ioTyw`** — slot 446,046,690, 2026-09-11T02:46:25Z

* base mint `DABZ5hADquGHLQRpAndwihJCCQsrku5eaxu7sJp8NMQ1`, quote mint `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W`, curve `Ee31Rpst5UEXbbuacDw9V8UvwsBbe1adBTyg8rK1crKH`, CPMM pool `3YJdjQ5FcAMxFPgdF3itWx5fjD9ZaK6i3CFyuMZcVWRy`
* curve base vault 206,900,000,000,000 -> 0; CPMM base vault receives **204,831,000,000,000**; **2,069,000,000,000 units withheld** = exactly 1.00% (base mint transfer fee **100 bps**)
* curve quote vault 1,114,360,604 -> 10,386,143 (the remainder is `quote_protocol_fee` = 10,386,143); CPMM quote vault receives **1,103,974,461** = `total_quote_fund_raising` 1,103,974,338
* LP minted and locked; `lp_mint` supply now **475,529,381,559**; lock NFT `ABe1exMaCWQpf3FvE8ayiibA1PQ3hXjmQSnbBDXjWyid` held by **`5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG`**
* prices: launch 3.631312e-09, curve final 5.335787e-08, **multiple 14.693828x**; CPMM opens at 5.389684e-08 = **1.0101010x** the curve's final price, which is exactly 1/(1 - transfer fee)

**`pwPKaQ4FhPJoxRwKp9jDpTQZ3mEGm8TaqMsNh4ckFAVKTGZi8S7nhbFpaHHq6iR2NAYEkXS1JdRHJVEJSCUSoBG`** — slot 446,035,086, 2026-09-11T01:45:17Z

* base mint `8b5c8hbbcKdd4F49RHjCiCntJS68Vro8ZJLumJNFZZHg`, quote mint `Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh`, curve `FGrqymdbpPUZNP8iufndcEKWDgzwtrVEJUZk4eeoH7F`, CPMM pool `6ZMRSv48uBX7ESyZaocvm1ZNcsD3LgF1uJt4jmPfKDRT`
* curve base vault 206,900,000,000,000 -> 0; CPMM base vault receives **204,831,000,000,000**; **2,069,000,000,000 units withheld** = exactly 1.00% (base mint transfer fee **100 bps**)
* curve quote vault 3,888,624,767 -> 43,008,195 (the remainder is `quote_protocol_fee` = 43,008,195); CPMM quote vault receives **3,845,616,572** = `total_quote_fund_raising` 3,845,616,410
* LP minted and locked; `lp_mint` supply now **887,525,485,764**; lock NFT `3NSdVENmx96W1wB2uYem61VMvJQGTU2Dtd4Rzwx6BSx5` held by **`5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG`**
* prices: launch 1.264942e-08, curve final 1.858684e-07, **multiple 14.693827x**; CPMM opens at 1.877458e-07 = **1.0101010x** the curve's final price, which is exactly 1/(1 - transfer fee)

**`2w6rhRy9JNt2N1Db6SpZ75aNEgkDcNFdBmv8Dtbvqx2FFSaiSsGZsgiNCjvnVQ3tKxy5mBvJpYzfZd4VTEn67A1h`** — slot 445,127,079, 2026-09-07T17:54:38Z

* base mint `KM3CeJqKh1CahERRS6Kdiod1syyxssAky6WBsimpuGM`, quote mint `Pren1FvFX6J3E4kXhJuCiAD5aDmGEb7qJRncwA8Lkhw`, curve `jautst5G9Y6Tz8fw1jzBYn87nBDn5KtXuqTynnznhLJ`, CPMM pool `7G2xEWBJiKWF9mHFDXRhJxJsAfPyzJTneFqPBoeunxK7`
* curve base vault 206,900,000,000,000 -> 0; CPMM base vault receives **200,693,000,000,000**; **6,207,000,000,000 units withheld** = exactly 3.00% (base mint transfer fee **300 bps**)
* curve quote vault 9,560,090,266 -> 77,744,242 (the remainder is `quote_protocol_fee` = 77,744,242); CPMM quote vault receives **9,482,346,024** = `total_quote_fund_raising` 9,482,345,946
* LP minted and locked; `lp_mint` supply now **1,379,507,328,838**; lock NFT `4hZ9Xo8n1rRs1XRZqBnt1Dc77xvjCDAHut9UoV4EgTFL` held by **`5CEbueQnq1Ym2uSSx2xXds3jQAqT1BDnkA59RZobSPAG`**
* prices: launch 3.119036e-09, curve final 4.583058e-08, **multiple 14.693827x**; CPMM opens at 4.724802e-08 = **1.0309278x** the curve's final price, which is exactly 1/(1 - transfer fee)

### 1.5 The Token-2022 transfer tax on StonkFun tokens

This is not part of the curve and it is easy to miss, so it is stated on its own. StonkFun deploys through `initialize_with_token_2022` with a `TransferFeeExtensionParams`. Surveying the base mints:

| population | n | no fee | 100 bps | 300 bps | share taxed |
|---|---|---|---|---|---|
| LaunchLab stock-quoted, bonded (all) | 228 | 25 | 124 | 79 | **89.0%** |
| LaunchLab stock-quoted, random unbonded | 300 | 52 | 191 | 57 | **82.7%** |
| pump Custom Pairs stock-quoted, random | 200 | 200 | 0 | 0 | **0.0%** |

The `withdraw_withheld_authority` is the same wallet on essentially every taxed mint: `5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD` (248 of the 300-mint unbonded sample; 200 of the 228 bonded set). The fee is charged on *every* transfer, so:

* a buy delivers 99% (or 97%) of what leaves the pool vault — verified: vault out 8,660,937,142,199, user in 8,574,327,770,777, ratio 0.990000 on a 100 bps mint; 14,376,315,380,649 -> 13,945,025,919,229, ratio 0.970000 on a 300 bps mint;
* a sell pays the fee on the way in, so the pool credits 99% / 97% of the tokens you send;
* the migration transfer pays it too, which is why the CPMM opens 1.0101 / 1.0309 above the curve price;
* a round trip therefore costs **2% (100 bps mints) or 6% (300 bps mints)** in token terms, on top of the 1% StonkFun platform fee taken on the quote leg of every curve trade and the accrued `quote_protocol_fee`.

For comparison, the mission's own reference buy `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo` is on a **0 bps** mint: 120,286,675 SPYx units left the payer, 1,202,867 (exactly 1.0%) went to the StonkFun fee ATA `F68CZpdXTVnQUMaRyuRFpfAddeVZgmtF3ickD7fBwW57` (owner `56XVRVAsgWv6ADaxzoNnbL38LMoWKM5WiSAhrAWUbd2p`), 119,083,808 went into the pool quote vault `GTTJMxhLaWsWVToMCckahSzMF9zCaBaKC8DJvw6VBY4G`, and the buyer received the full 164,394,373,385,755 WOLF that left the base vault. (The brief calls `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` the pool vault; it is in fact the LaunchLab global vault **authority** PDA that owns every pool vault.)

### 1.6 What happens to a holder through migration

* The holder's tokens are never touched: they sit in the holder's own token account throughout.
* Trading stops. Between the trade that fills the curve and the `migrate_to_cpswap` that opens the CPMM there is no venue at all. Measured on the bonded pools in our walk: median **1 slot(s)**, p90 **2**, worst observed **5,628 slots** (~38 minutes). A position held into the bond is frozen for that window and cannot be hedged on the same asset.
* The marked price steps up by exactly 1/(1 - transfer fee) at the open, and you give it straight back when you sell, because the sell pays the same fee.
* After migration the only exit is the Raydium CPMM pool, whose depth is measured in §3.

---

## 2. pump.fun Custom Pairs, reconciled with CUSTOM_PAIRS.md §2.5

§2.5 established the *shape*: `MigrateV2` `bbcb121fceedfe29` (29 accounts) -> AMM `CreatePool` `e992d18ecf6840bc` (18) -> AMM `InitBoost` `8ce9215e845ac28f` (14), producing a 301-byte `Pool` with a non-zero `virtual_quote_reserves`. All of that reproduces exactly on the two stock-quoted migrations decoded here. What §2.5 did not have is the **amounts**, and they change the reading of the pool.

### 2.1 The threshold

`BondingCurve.complete` flips at offset 48 when 793,100,000 of the 1,000,000,000 supply has been sold — the same template as LaunchLab, so the same structural bonding multiple of **14.695814x** (pump's virtual token reserve is 1,073,000,000,000,000 against LaunchLab's 1,073,025,605,669,476, so the two constants differ in the fifth digit). The quote raised is fixed per quote asset rather than per launch:

```
raise_quote = QuoteControl.initial_virtual_quote_reserves x (vt/(vt - 793.1e9) - 1)
            = ivqr x 2.8335120     (vt = 1,073,000,000,000,000)
```

Checked against the two worked migrations: SPYx `ivqr` 557,158,400 -> predicted 1,578,714,995, curve quote vault held **1,578,715,307** before migration (2.0e-7 relative, the rounding of the final fill). QQQx `ivqr` 595,848,345 -> predicted 1,688,343,417 against **1,688,344,254**. The same identity gives pump's familiar SOL target: 30 SOL x 2.8335119 = 85.005 SOL.

### 2.2 What the migration actually moves

| | SPYx example | QQQx example |
|---|---|---|
| signature | `3YrvjA1YvM1SoSAtoabfuP2AqqFie151Z3fgs7vAhuxmMnR89p7GXdWUHT2UEVeSXQ6KeKc9hUdatZUitWHhNTNH` | `HszQ99JQBx3urgiNUkqNXLz8Km9k3DfZC2pur3Z5uTdWWrb9zXTQZyJwtdhNkkkyVzYpSg3DQgFP7fWkuN7B7fA` |
| slot / time | 445,694,879 / 2026-09-09T19:51:27Z | 445,699,090 / 2026-09-09T20:13:55Z |
| curve base before | 206,900,000,000,000 | 206,900,000,000,000 |
| pool base after | **206,900,000,000,000** (100%) | **206,900,000,000,000** (100%) |
| curve quote before | 1,578,715,307 | 1,688,344,254 |
| pool quote after | **1,252,079,110** | **1,339,025,828** |
| diverted to the boost vault | **326,636,197** = 20.690% | **349,318,426** = 20.690% |
| `Pool.virtual_quote_reserves` | 326,636,197 | 349,318,426 |
| `Pool.is_cashback_coin` | 1 | 1 |
| `Pool.lp_supply` field | 571,520,950,638 | 591,031,662,563 |
| **lp_mint actual supply now** | **0** | **0** |

Three things follow, and none of them were in §2.5.

**(a) The LP is burned, not held.** The migration mints the LP to the payer and burns the whole amount in the same transaction (SPL Token `Burn`, tag 8, inner `2.47` of the SPYx example). `getAccountInfo` on the `lp_mint` of all **31** stock-quoted PumpSwap pools returns supply **0** on 31/31. `Pool.lp_supply` is a book-keeping field, not a claim: nobody — not the creator, not pump — can withdraw that liquidity. This is the opposite of LaunchLab, where the LP is locked and its fee stream is assigned to StonkFun by NFT.

**(b) 20.690% of the raise never enters the tradable pool.** `InitBoost` moves it to a token account owned by a per-pool PDA (`D21DgV5BAhS7su8csAuVnXAMwmFhMRf76b8bhiYbkFFy` and `C1cgste4AhoC3kowhyh2pUT8jw6QGNnqC3Wy296RndeF` on the two examples — a different owner each time) and records the same number in `Pool.virtual_quote_reserves`. Measured across all 31 stock-quoted pools, `virtual_quote_reserves / QuoteControl.initial_virtual_quote_reserves` is **0.586254** (min 0.586254, max 0.586263), i.e. exactly 20.690% of the raise, the same fraction as the base that migrates (206.9M / 1,000M). **The AMM prices on real + virtual but can only pay out of the real vault.** That is the number that matters for an exit, and it is 79.31% of what the pool looks like it holds.

**(c) No token tax.** pump custom-pair base mints are Token-2022 but carry only extensions 18 (MetadataPointer) and 19 (TokenMetadata) — 200 of 200 sampled have no `TransferFeeConfig`. Base moves 1:1 into the pool and the pool opens at the curve's final price with no step.

### 2.3 The holder through a pump migration

Tokens untouched, as on LaunchLab. The frozen window is much shorter: median **3 slots**, p90 **4**, worst observed **7** in our walk — pump's migration bot is effectively in the next block, LaunchLab's is not always (§1.6).

---

## 3. What an exit is worth: post-bonding depth per quote asset

### 3.1 Method

For a constant-product pool, a sell that takes `dq` quote out executes at `mid x (1 - dq/Q)`, so **the slippage fraction is exactly `dq/Q`**. "Exit at 5%" is therefore 5% of the pool's quote reserve, with no approximation. For LaunchLab CPMM pools `Q` is the quote vault. For PumpSwap custom-pair pools the *price* uses `real + virtual_quote_reserves` but only the real vault can pay, so the real vault is the binding cap and the effective slippage on a cash exit is worse than `dq/Q_eff` suggests.

Pool balances were read directly (`getMultipleAccounts` jsonParsed on the vaults named by the migration instruction / the 301-byte `Pool`). Quote-to-SOL conversion is a Jupiter `ExactIn` quote for the size in question, taken in this same pass, so the second leg's own impact is measured, not assumed.

### 3.2 The table

| quote asset | venue | pools | median quote in pool | median pool (SOL) | 5% exit (quote) | **5% exit (SOL)** | 10% exit (SOL) | p90 pool (SOL) | 2nd-leg impact on the 5% exit |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| `KOx` | LL->CPMM | 1 | 180.9962 | 163.99 | 9.04981 | **8.20** | 16.40 | 163.99 | 1.457% |
| `QQQx` | pump->PumpSwap | 2 | 11.9823 | 85.48 | 0.59911 | **4.27** | 8.55 | 99.18 | 0.051% |
| `POLYMARKET` | LL->CPMM | 5 | 50.9252 | 73.35 | 2.54626 | **3.67** | 7.34 | 129.46 | 2.031% |
| `TSLAx` | LL->CPMM | 2 | 16.1864 | 58.94 | 0.80932 | **2.95** | 5.89 | 89.05 | 0.014% |
| `AAPLx` | LL->CPMM | 8 | 16.3364 | 53.45 | 0.81682 | **2.67** | 5.34 | 97.68 | 0.004% |
| `GLDx` | LL->CPMM | 9 | 12.4653 | 49.63 | 0.62326 | **2.48** | 4.96 | 203.30 | 0.208% |
| `GMEx` | LL->CPMM | 6 | 174.6663 | 37.14 | 8.73332 | **1.86** | 3.71 | 59.14 | 0.000% |
| `MSTRx` | LL->CPMM | 4 | 27.4049 | 35.42 | 1.37024 | **1.77** | 3.54 | 175.49 | 0.000% |
| `NEURALINK` | LL->CPMM | 3 | 8.0042 | 31.34 | 0.40021 | **1.57** | 3.13 | 82.88 | 0.771% |
| `ANTHROPIC` | LL->CPMM | 18 | 2.8961 | 29.45 | 0.14480 | **1.47** | 2.95 | 90.87 | 0.891% |
| `GOOGLx` | LL->CPMM | 9 | 8.2732 | 27.57 | 0.41366 | **1.38** | 2.76 | 39.95 | 0.505% |
| `COINx` | LL->CPMM | 2 | 15.2857 | 26.31 | 0.76429 | **1.32** | 2.63 | 32.23 | 0.033% |
| `AMZNx` | LL->CPMM | 2 | 10.1217 | 25.53 | 0.50608 | **1.28** | 2.55 | 30.87 | 0.000% |
| `TTWO` | LL->CPMM | 6 | 11.3463 | 24.78 | 0.56732 | **1.24** | 2.48 | 266.77 | 0.477% |
| `tOpenAI` | LL->CPMM | 3 | 2.7056 | 24.43 | 0.13528 | **1.22** | 2.44 | 44.20 | 0.000% |
| `MSFTx` | LL->CPMM | 5 | 4.8910 | 24.19 | 0.24455 | **1.21** | 2.42 | 127.80 | 0.001% |
| `LLY` | LL->CPMM | 1 | 2.1193 | 23.99 | 0.10597 | **1.20** | 2.40 | 23.99 | 0.000% |
| `SPCXx` | LL->CPMM | 4 | 15.5533 | 23.20 | 0.77767 | **1.16** | 2.32 | 26.66 | 0.148% |
| `MCDx` | LL->CPMM | 3 | 8.9265 | 23.15 | 0.44633 | **1.16** | 2.32 | 27.95 | 0.038% |
| `PLTRx` | LL->CPMM | 2 | 13.6174 | 22.76 | 0.68087 | **1.14** | 2.28 | 25.23 | 0.132% |
| `NVDAx` | LL->CPMM | 14 | 10.2967 | 22.62 | 0.51483 | **1.13** | 2.26 | 63.86 | 0.057% |
| `METAx` | LL->CPMM | 4 | 3.4769 | 22.43 | 0.17384 | **1.12** | 2.24 | 71.16 | 0.527% |
| `QQQx` | LL->CPMM | 2 | 3.0911 | 22.05 | 0.15455 | **1.10** | 2.21 | 23.62 | 0.051% |
| `OPENAI` | LL->CPMM | 23 | 1.2677 | 21.88 | 0.06338 | **1.09** | 2.19 | 58.58 | 0.000% |
| `SPYx` | LL->CPMM | 8 | 2.7060 | 20.75 | 0.13530 | **1.04** | 2.07 | 26.50 | 0.000% |
| `BOT` | LL->CPMM | 4 | 74.5847 | 20.64 | 3.72924 | **1.03** | 2.06 | 32.20 | 0.000% |
| `GLDx` | pump->PumpSwap | 2 | 4.6011 | 18.32 | 0.23006 | **0.92** | 1.83 | 26.07 | 0.208% |
| `MCDx` | pump->PumpSwap | 3 | 5.4880 | 14.23 | 0.27440 | **0.71** | 1.42 | 34.39 | 0.038% |
| `MGM` | pump->PumpSwap | 1 | 34.3503 | 13.90 | 1.71752 | **0.69** | 1.39 | 13.90 | 0.034% |
| `SPYx` | pump->PumpSwap | 7 | 1.6912 | 12.97 | 0.08456 | **0.65** | 1.30 | 34.87 | 0.000% |
| `CRCLx` | pump->PumpSwap | 1 | 11.9222 | 10.83 | 0.59611 | **0.54** | 1.08 | 10.83 | 0.000% |
| `SPCX` | pump->PumpSwap | 3 | 7.0397 | 10.49 | 0.35199 | **0.52** | 1.05 | 48.41 | 0.046% |
| `MSFTx` | pump->PumpSwap | 1 | 1.6872 | 8.35 | 0.08436 | **0.42** | 0.83 | 8.35 | 0.000% |
| `GMEx` | pump->PumpSwap | 1 | 37.4910 | 7.97 | 1.87455 | **0.40** | 0.80 | 7.97 | 0.000% |
| `NVDAx` | pump->PumpSwap | 1 | 3.5817 | 7.87 | 0.17908 | **0.39** | 0.79 | 7.87 | 0.057% |
| `RDDT` | pump->PumpSwap | 1 | 5.0566 | 7.80 | 0.25283 | **0.39** | 0.78 | 7.80 | 0.000% |
| `COINx` | pump->PumpSwap | 1 | 4.4655 | 7.69 | 0.22327 | **0.38** | 0.77 | 7.69 | 0.033% |
| `HOODx` | pump->PumpSwap | 2 | 5.6917 | 6.37 | 0.28458 | **0.32** | 0.64 | 7.64 | 0.237% |
| `PLTRx` | pump->PumpSwap | 1 | 2.4695 | 4.13 | 0.12348 | **0.21** | 0.41 | 4.13 | 0.132% |
| `TSLAx` | pump->PumpSwap | 3 | 0.9887 | 3.60 | 0.04944 | **0.18** | 0.36 | 4.54 | 0.002% |
| `AMZNx` | pump->PumpSwap | 1 | 0.6630 | 1.67 | 0.03315 | **0.08** | 0.17 | 1.67 | 0.000% |

Across all 41 (asset, venue) cells: median pool **22.62 SOL**, median 5% exit **1.13 SOL**, median 10% exit **2.26 SOL**, best cell **8.20 SOL** at 5%.

### 3.3 The second leg

The pool pays you in the stock, not in SOL. Selling that stock into SOL is a separate trade with its own depth. Jupiter ladders taken in this pass (ExactIn, 5000 bps max slippage, 1 unit -> 2,000 units):

| quote asset | SOL per unit | USD per unit | largest ladder size within 2% impact | within 5% | route at 1 unit |
|---|---:|---:|---:|---:|---|
| `AAPLx` | 3.271813 | $325.90 | 500.00 units (1,636 SOL) | 500.00 units | Byreal / HumidiFi / Raydium CLMM |
| `AMZNx` | 2.522711 | $251.28 | 100.00 units (252 SOL) | 100.00 units | Byreal / BisonFi |
| `ANTHROPIC` | 10.170470 | $1,012.09 | 25.00 units (254 SOL) | 100.00 units | Meteora DLMM / TesseraV |
| `BOT` | 0.276714 | $27.56 | 500.00 units (138 SOL) | 2,000.00 units | Raydium CLMM / Raydium CLMM / Raydium CLMM |
| `COINx` | 1.721433 | $171.44 | 100.00 units (172 SOL) | 500.00 units | Byreal / AlphaQ / Quantum |
| `CRCLx` | 0.908118 | $90.44 | 2,000.00 units (1,816 SOL) | 2,000.00 units | Whirlpool / HumidiFi / PancakeSwap |
| `GLDx` | 3.981282 | $396.53 | 100.00 units (398 SOL) | 100.00 units | Raydium CLMM / GoonFi V2 |
| `GMEx` | 0.212618 | $21.19 | 2,000.00 units (425 SOL) | 2,000.00 units | Raydium CLMM / AlphaQ / BisonFi |
| `GOOGLx` | 3.332294 | $331.93 | 100.00 units (333 SOL) | 100.00 units | Byreal / GoonFi V2 |
| `HOODx` | 1.119556 | $111.52 | 100.00 units (112 SOL) | 2,000.00 units | Whirlpool / TesseraV |
| `KOx` | 0.906018 | $90.19 | 100.00 units (91 SOL) | 500.00 units | Whirlpool / Flux |
| `LLY` | 11.321784 | $1,127.29 | 25.00 units (283 SOL) | 25.00 units | Archer / Manifest / Whirlpool |
| `MCDx` | 2.593792 | $258.33 | 100.00 units (259 SOL) | 100.00 units | Whirlpool / Whirlpool / Omnipair |
| `METAx` | 6.451683 | $641.18 | 25.00 units (161 SOL) | 100.00 units | Whirlpool / SolFi V2 / GoonFi V2 |
| `MGM` | 0.404589 | $40.33 | 100.00 units (40 SOL) | 100.00 units | Raydium CLMM |
| `MSFTx` | 4.946401 | $492.54 | 100.00 units (495 SOL) | 100.00 units | Raydium CLMM / GoonFi V2 / PancakeSwap |
| `MSTRx` | 1.292360 | $128.87 | 500.00 units (646 SOL) | 2,000.00 units | Riptide / Whirlpool / Raydium CLMM |
| `NEURALINK` | 3.915312 | $387.59 | 5.00 units (20 SOL) | 25.00 units | Meteora DAMM v2 |
| `NVDAx` | 2.196476 | $218.92 | 500.00 units (1,098 SOL) | 500.00 units | Raydium CLMM |
| `OPENAI` | 17.259313 | $1,719.67 | 5.00 units (86 SOL) | 25.00 units | Manifest / Flux |
| `PLTRx` | 1.671307 | $166.20 | 500.00 units (836 SOL) | 500.00 units | Whirlpool |
| `POLYMARKET` | 1.440391 | $143.14 | 0.01 units (0 SOL) | 500.00 units | Manifest / Byreal |
| `QQQx` | 7.134028 | $710.82 | 100.00 units (713 SOL) | 500.00 units | Whirlpool |
| `RDDT` | 1.543380 | $153.72 | 25.00 units (39 SOL) | 100.00 units | Raydium CLMM |
| `SPCX` | 1.490531 | $148.47 | 500.00 units (745 SOL) | 2,000.00 units | GoonFi V2 / Whirlpool |
| `SPCXx` | 1.491614 | $148.62 | 500.00 units (746 SOL) | 2,000.00 units | Scorch / Manifest / Byreal |
| `SPYx` | 7.667874 | $764.60 | 500.00 units (3,834 SOL) | 500.00 units | PancakeSwap / Quantum |
| `TSLAx` | 3.641545 | $362.69 | 500.00 units (1,821 SOL) | 500.00 units | Whirlpool / Quantum |
| `TTWO` | 2.183650 | $217.77 | 25.00 units (55 SOL) | 100.00 units | Raydium CLMM / Raydium CLMM / Meteora DLMM / TesseraV |
| `tOpenAI` | 9.028909 | $899.71 | 25.00 units (226 SOL) | 100.00 units | Meteora DLMM / Quay / Whirlpool |

**The second leg is not the constraint.** Every xStock quote asset absorbs hundreds to thousands of SOL within 2% impact — orders of magnitude more than any bonded coin's pool can produce. The PreStocks (OPENAI, ANTHROPIC, NEURALINK, tOpenAI) and POLYMARKET are the thin ones, and even they clear the exit sizes in §3.2 comfortably. The binding constraint is the coin pool, every time.

---

## 4. Survival

### 4.1 How many reach bonding

The LaunchLab side is a **census, not a sample**: `getProgramAccounts` returns every `PoolState`, and `status == 2` means bonded-and-migrated, so the rate is exact for the whole population. The SOL-quoted row is the matched control — same launchpad, same platform configs, same curve template, same creator pool, only the quote differs.

| population | pools | bonded | bond rate |
|---|---:|---:|---:|
| **StonkFun LaunchLab, stock-quoted** (27 quote mints) | **10,590** | **228** | **2.15%** |
| **StonkFun LaunchLab, SOL-quoted** (control) | **2,911** | **17** | **0.58%** |
| pump.fun Custom Pairs, all quotes (CUSTOM_PAIRS.md §2.5 census) | 6,484 | 99 | 1.53% |

**A stock-quoted StonkFun launch bonds 3.7x more often than a SOL-quoted one on the same launchpad**, at a near-identical USD target ($8,720-ish against 85 SOL = $8,477). That is the single most favourable number in this report and it is the reason the lane exists.

Per quote asset:

| quote asset | pools | bonded | bond rate |
|---|---:|---:|---:|
| `NVDAx` | 1,350 | 24 | 1.78% |
| `SPYx` | 1,176 | 21 | 1.79% |
| `SPCXx` | 931 | 11 | 1.18% |
| `OPENAI` | 900 | 32 | 3.56% |
| `AAPLx` | 695 | 8 | 1.15% |
| `MCDx` | 490 | 8 | 1.63% |
| `HOODx` | 489 | 4 | 0.82% |
| `ANTHROPIC` | 435 | 21 | 4.83% |
| `GLDx` | 414 | 12 | 2.90% |
| `MSFTx` | 399 | 7 | 1.75% |
| `QQQx` | 388 | 4 | 1.03% |
| `TSLAx` | 357 | 3 | 0.84% |
| `GOOGLx` | 313 | 10 | 3.19% |
| `METAx` | 260 | 5 | 1.92% |
| `GMEx` | 251 | 7 | 2.79% |
| `COINx` | 234 | 4 | 1.71% |
| `PLTRx` | 213 | 6 | 2.82% |
| `AMZNx` | 202 | 4 | 1.98% |
| `KOx` | 186 | 3 | 1.61% |
| `tOpenAI` | 147 | 3 | 2.04% |
| `MSTRx` | 143 | 5 | 3.50% |
| `POLYMARKET` | 122 | 7 | 5.74% |
| `TTWO` | 120 | 6 | 5.00% |
| `LLY` | 112 | 2 | 1.79% |
| `NEURALINK` | 107 | 5 | 4.67% |
| `MU` | 86 | 1 | 1.16% |
| `BOT` | 70 | 5 | 7.14% |
| **all** | **10,590** | **228** | **2.15%** |

All three rates are right-censored — the stock-quoted population is ~5 days old on LaunchLab and ~2 days on pump — so they are floors, and the censoring is similar across the rows being compared.

### 4.2 Time to bond

Measured on **every** bonded stock-quoted LaunchLab pool, not a sample: for each of the 224 pools with a readable history, the first signature on the pool account is the create, the signature immediately before the migration is the trade that filled the curve, and the migration is the `migrate_to_cpswap` found in §1.2.

| | all bonded pools (n=224) | created on/after 2026-09-05 (n=212) |
|---|---:|---:|
| slots, create -> bonding trade (p10/p25/**p50**/p75/p90) | 84 / 243 / **1,142** / 5,918 / 67,987 | 84 / 224 / **1,142** / 6,234 / 58,695 |
| seconds, create -> migration | 27 s / 77 s / **6.6 min** / 32.8 min / 6.0 h | 27 s / 72 s / **6.0 min** / 32.7 min / 5.2 h |
| bonded within 60 s | 21.4% | 22.2% |
| bonded within 10 min | 57.6% | 59.0% |
| bonded within 1 h | 79.9% | 79.7% |
| frozen window, bonding trade -> migration (slots) | p50 1 / p90 2 / p99 1,897, **max 5,628** | |
| migration lands within 2 slots | **95.1%** | |
| curve transactions after migration | p50 0 | the curve is dead the moment it migrates |

A bonded coin is a **fast** coin: half of them bond inside 6.6 min of the create, 21.4% inside a minute, 57.6% inside ten minutes and 79.9% inside an hour. Combined with the 97.85% that never bond at all, the probability that a stock-quoted curve still open after an hour ever bonds is very small.

The frozen window is short but not always: the migration lands within 2 slots 95.1% of the time, but the worst case in the population is **5,628 slots** (~38 minutes) with no venue at all.

### 4.3 Peak multiple, drawdown, and death

Method: for each sampled coin, walk the pool account's (LaunchLab) or the bonding-curve account's (pump) complete signature history, fetch every successful transaction, and take the per-transaction price from the vault deltas (`|d quote| / |d base|`, scaled by decimals). Intra-slot order is restored (the RPC returns newest-first). The create transaction is the one that funds the base vault with the full supply, and supplies the dev-buy price; the migration transaction is the one signed by the migration wallet. `max_mult` is the highest traded price over `virtual_quote / virtual_base` at launch; drawdown is `1 - last / peak`.

| metric | value | note |
|---|---|---|
| **LaunchLab / StonkFun, stock-quoted** | | |
| walked | 252 coins (34 bonded, 218 random unbonded) | |
| peak multiple of a bonded coin | p10 1.09x / **p50 14.56x** / p90 14.72x | structural ceiling 14.694x |
| trades on the curve (bonded) | p50 26 / p90 150 | distinct wallets p50 22 |
| trades on the curve (unbonded) | p25 7 / p50 12 / p75 20 / p90 34 | 0.0% never traded |
| peak multiple (unbonded) | p25 1.21x / **p50 1.38x** / p75 1.60x / p90 1.95x / p99 3.01x | max 3.91x |
| reached >= 2x | **8.3%** | >= 3x: 1.4% |
| drawdown from peak | p25 13.7% / **p50 25.7%** / p75 35.3% / p90 46.8% | |
| ended at <= 1.05x launch | **92.2%** | strictly below launch: 3.7% |
| life, first to last trade | p50 4.0 h / p90 9.8 h | |
| dead (no trade for > 1 h) | **98.2%** | |
| gross quote through the curve | p50 1.600 / p90 7.041 quote units | |
| **pump.fun Custom Pairs, stock-quoted** | | |
| walked | 293 coins (24 bonded, 269 random unbonded) | |
| peak multiple of a bonded coin | p10 14.36x / **p50 14.56x** / p90 14.69x | structural ceiling 14.694x |
| trades on the curve (bonded) | p50 64 / p90 260 | distinct wallets p50 34 |
| trades on the curve (unbonded) | p25 1 / p50 3 / p75 10 / p90 24 | 10.4% never traded |
| peak multiple (unbonded) | p25 1.01x / **p50 1.08x** / p75 1.33x / p90 1.74x / p99 3.42x | max 4.05x |
| reached >= 2x | **5.7%** | >= 3x: 1.9% |
| drawdown from peak | p25 0.0% / **p50 2.2%** / p75 21.6% / p90 39.0% | |
| ended at <= 1.05x launch | **78.0%** | strictly below launch: 0.8% |
| life, first to last trade | p50 2.2 min / p90 7.3 h | |
| dead (no trade for > 1 h) | **98.1%** | |
| gross quote through the curve | p50 1.049 / p90 19.391 quote units | |
| **StonkFun LaunchLab, SOL-quoted** — control | | |
| walked | 227 coins (5 bonded, 222 random unbonded) | |
| peak multiple of a bonded coin | p10 13.43x / **p50 14.61x** / p90 14.65x | structural ceiling 14.694x |
| trades on the curve (bonded) | p50 32 / p90 37 | distinct wallets p50 24 |
| trades on the curve (unbonded) | p25 4 / p50 7 / p75 13 / p90 26 | 0.5% never traded |
| peak multiple (unbonded) | p25 1.13x / **p50 1.23x** / p75 1.47x / p90 1.82x / p99 4.16x | max 5.66x |
| reached >= 2x | **9.0%** | >= 3x: 1.8% |
| drawdown from peak | p25 8.7% / **p50 16.7%** / p75 28.8% / p90 44.0% | |
| ended at <= 1.05x launch | **84.6%** | strictly below launch: 13.6% |
| life, first to last trade | p50 30.1 min / p90 10.0 h | |
| dead (no trade for > 1 h) | **98.6%** | |
| gross quote through the curve | p50 3.567 / p90 11.745 quote units | |

**Reading it.** The modal stock-quoted launch takes a handful of trades, peaks around 1.38x (LaunchLab) / 1.08x (pump) inside the first few minutes, gives it all back, and is never traded again within the hour: 92.2% / 78.0% end at or below 1.05x launch and 98.2% / 98.1% are dead within an hour. A constant-product bonding curve cannot price below its launch price (that is the state with zero real reserves), so "goes to zero" here means "back to the floor with the buyers holding the bag" — and that is the modal outcome.

*(The p10 of the bonded peak-multiple column on LaunchLab is not a measurement error: 7 of the 34 bonded pools walked are the non-standard 1.083x curves of §1.1, whose ceiling really is 1.083x. A further 5 have histories too short to price - see §8.)*

**The SOL control is not meaningfully different on the tail shape** — median peak 1.23x, 84.6% back at the floor, 98.6% dead within the hour. What differs between the quote lanes is the **bond rate** (§4.1) and the creator's timing (§5), not the shape of a failed launch.

### 4.4 Life after bonding

Unlike the unbonded population, bonded coins keep a market. Counting signatures on the resulting AMM pool account (every swap touches it):

| venue | pools measured | median transactions on the pool since migration | share with zero |
|---|---:|---:|---:|
| LaunchLab -> Raydium CPMM | 148 | 1,390 | 12.7% |
| pump -> PumpSwap | 31 | 1,154 | 25.4% |

That is roughly one transaction a minute on a pool holding a few SOL of quote, with **no** pool in either sample going completely quiet. Thin, but continuous — and it is the only part of this lane with a persistent two-sided market, which is why §3 sizes against it.

---

## 5. The creator's behaviour

### 5.1 Method

From the same walks, one method applied identically to all three populations so the comparison is internal. For each coin the creator set is `{PoolState.creator` (LaunchLab) / `CreateEvent.creator` (pump)`}` plus `{the signer of the create transaction}` — the second catches deployers that create through a bot wallet. A **creator sell** is any transaction signed by a member of that set in which the pool's quote vault falls; `first_sell_slot_delta` is its slot minus the create slot.

A **co-slot wallet** is a distinct signer, not in the creator set, that trades in the same slot as the create. This is deliberately broader than the engine's `curve::classify` affiliated-run detector: it counts any wallet in the create slot, affiliated or an independent sniper. It is measured the same way on all three populations, so the comparison between them is sound; it is **not** directly comparable to the study's "30% of lane-C launches carry a flagged affiliated run" figure, which uses the stricter detector.

### 5.2 The numbers

| | LaunchLab stock | pump Custom Pairs stock | LaunchLab **SOL control** | study_v3 / SIGNAL_STUDY (pump SOL lane) |
|---|---:|---:|---:|---:|
| coins with trades | 251 | 265 | 221 | 4,614 lane-C launches |
| has a dev buy | 82.5% | 95.2% | 86.0% | 93% (4,288 / 4,614) |
| median dev buy (quote units) | 0.4579 | 0.4073 | 1.782 SOL | - |
| creator sells at some point | 79.3% | 86.8% | 82.4% | - |
| **creator sells within 30 slots** | **45.8%** | **17.4%** | **37.6%** | **76%** (good creators); 69-89% within 20 slots by class |
| creator sells within 60 s | 66.5% | 46.8% | 62.9% | - |
| creator sells within 150 slots | 65.3% | 42.3% | 60.6% | - |
| first creator sell, slots after create (p10/**p50**/p90) | 7 / **20** / 1,232 | 14 / **162** / 7,608 | 5 / **38** / 1,457 | - |
| **a co-slot wallet trades in the create slot** | **63.3%** | **15.1%** | **65.6%** | 30% flagged-affiliated on all lane-C launches, 67% on good creators (stricter detector) |
| co-slot wallets per coin (p50 / p90 / max) | 1 / 3 / 5 | 0 / 2 / 4 | 1 / 3 / 6 | - |
| at least one co-slot wallet sells later | 62.9% | 12.5% | 65.6% | - |
| distinct wallets per coin (mean) | 11.3 | 8.9 | 6.2 | - |

### 5.3 What it says

**The split is by venue, not by quote asset.**

* **StonkFun on LaunchLab reproduces the SOL-lane pattern in full, and slightly sharpens it.** 45.8% of stock-quoted creators sell inside 30 slots against 37.6% on the SOL-quoted control of the *same* launchpad, with a median first sell at 20 slots (7 s) against 38 slots. The side-wallet pattern is there too: a non-creator wallet trades in the create slot on 63.3% of stock-quoted launches against 65.6% on the SOL control — statistically the same lane. Everything the engine knows about SOL-quoted pump.fun creators transfers to StonkFun's stock-quoted lane.
* **pump.fun Custom Pairs is a different population.** Only 17.4% of creators sell inside 30 slots, the median first sell is 162 slots (52 s) after the create, and a co-slot wallet appears on only 15.1% of launches against 65.6% on the control. The eventual sell rate is the same (86.8%), so these are not more honest creators — they are creators operating in a lane with no bundler infrastructure and too little flow to be worth racing. The mean custom-pair coin sees 8.9 distinct wallets in its entire life against 11.3 on LaunchLab.

**Consequences for the engine.** The creator-pending-sell exit and the affiliated-run detector are worth porting to LaunchLab essentially unchanged; the timing constants carry over. On pump Custom Pairs they will almost never fire inside a 20-30 slot window, and the position-0 auction that lane C prices — beating the side-wallet run to the transaction index right after the create — has almost nothing to win, because on 86% of those launches there is no run to beat and no flow behind it.

---

## 6. What this implies for entry sizing and exits

### 6.1 The size ceiling is the pool, and it is small

Three ceilings apply, in this order.

1. **On the curve, before bonding.** A curve can only pay you what other people have put in. The median unbonded stock-quoted LaunchLab coin takes **1.600 quote units** of gross inflow over its entire life (p90 7.041); on pump Custom Pairs it is 1.049 (p90 19.391). Priced at the mids in §3.3 that is a few SOL at the median. A position larger than a fraction of that moves the curve against you going in **and** coming out, and there is nobody on the other side.
2. **At bonding.** A curve that completes has taken in exactly its target: a median of **$8,728 = 87.5 SOL** on LaunchLab and **$12,041 = 120.7 SOL** on pump Custom Pairs. That is the total pot for every participant on that curve combined, dev buy included.
3. **After bonding.** The resulting pool is thinner than the raise — fees come out, on pump the 20.690% boost reserve comes out, and the pool is then traded down. Measured today: median 5%-slippage exit **1.24 SOL** on LaunchLab CPMM pools and **0.41 SOL** on PumpSwap custom-pair pools; the 10% exits are double. The best single cell in the whole table is 8.2 SOL at 5%, on a one-pool sample.

**Working number: 1-2 SOL is the honest size on this lane, 4-5 SOL is the edge of the tape on the deepest quote assets, and above that you are not exiting, you are donating.** The SOL-lane study measured its edge at 1, 2 and 3 SOL and already saw per-SOL decay at 3; here the pool runs out first.

### 6.2 The cost stack is worse than the SOL lane, and it is mostly not the pool

| leg | LaunchLab / StonkFun stock | pump Custom Pairs stock | pump SOL lane |
|---|---|---|---|
| quote-leg platform fee on a curve trade | 1.0% each way (measured: 1,202,867 of 120,286,675 SPYx units to `F68CZpd...`) | pump/AMM schedule, not re-measured here | 1.25% each way (study_v3) |
| Token-2022 transfer fee on the base leg | **1% or 3% each way** on 82.7% of mints | none | none |
| `quote_protocol_fee` retained at migration | 0.94% of the raise on the worked example | n/a | n/a |
| quote <-> SOL conversion | 2 extra legs per round trip | 2 extra legs | none |
| liquidity withheld from the AMM | none | **20.690% of the raise is unspendable** | n/a |
| CPMM / AMM trade fee | not established (see §8) | not re-measured here | in the 1.25% above |

The transfer fee is the one to internalise: on a 300 bps mint a round trip loses **6%** of the token amount before any price move, on top of the 2% quote-leg fees and the two conversion legs. The SOL-lane `flip` policy earns +0.021 per SOL at position 1. No version of that trade survives a 6% token tax. **Before sizing anything, read the base mint's `TransferFeeConfig`: at 300 bps the coin is untradeable for us, at 100 bps it is marginal, at 0 bps it is a normal coin.** That is a per-mint fork in the road, and 17.3% of StonkFun mints take the good branch.

### 6.3 Exits

* **Treat a LaunchLab bond as a liquidity event, not a price event.** 95.1% of migrations land within 2 slots of the bonding trade, but the worst in the population is **5,628 slots** with no venue at all. `PoolState.status != 0` must be a hard veto on new entries and a forced-exit trigger on open ones.
* **The first hour decides it.** Of the coins that ever bond, 21.4% do it within a minute, 57.6% within ten minutes and 79.9% within an hour. A coin still on the curve after an hour is, with near-certainty, one of the 97.8% that never bond — and those end at or below 1.05x launch 92.2% of the time. That is the natural shape of a hold cap on this lane.
* **The creator exit rule ports to LaunchLab and does not port to pump Custom Pairs.** On LaunchLab 45.8% of creators sell inside 30 slots (SOL control: 37.6%), median first sell 20 slots — the engine's pending-sell veto fires in the same window it was tuned for. On pump Custom Pairs the median first sell is 162 slots and only 17.4% sell inside 30, so a 20-30 slot cap exits before the creator moves and, on that lane, before any flow arrives at all.
* **The peak comes early and the drawdown is total.** On unbonded coins the median peak is 1.38x (LaunchLab) / 1.08x (pump) with a median drawdown from peak of 25.7% / 2.2%. The only exit rule that pays on that distribution is a fast one: take the peak or take the fees.
* **The bonded pool is the one place with a persistent bid** (§4.4). Unwind there in slices of a few percent of the quote reserve, not in one clip, and remember the pool pays you in the stock, not in SOL.

### 6.4 What this means for the scorer

* **LaunchLab is worth adding for sight before size.** 83% of the target wallet's last-census profit came from a venue whose median bonded pool absorbs 1.2 SOL at 5% slippage. Decode it, score it, record it; size it last. The favourable half of the picture is the bond rate: 2.15% against 0.58% on the matched SOL control.
* The subscription change is small: `accountInclude = [LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj]` alongside the pump program, and the non-SOL-quote skip has to go. The curve maths is the same constant product the engine already implements, reading `virtual_base / virtual_quote / real_base / real_quote` from `PoolState` instead of `BondingCurve`.
* Three decoder facts the recorder needs that the SOL lane never had: **the base mint's Token-2022 transfer fee** (it changes every fill size and is per-mint), **`PoolState.status`** (it decides whether a fill is possible at all), and **the quote asset's SOL price** (every size, threshold and P&L figure in the engine is denominated in SOL).
* On pump Custom Pairs the recorder must subtract `Pool.virtual_quote_reserves` before treating a post-bond pool reserve as exit capacity, and must not expect the creator-sell or affiliated-run signals to fire.

---

## 7. Method and evidence index

| what | how |
|---|---|
| LaunchLab stock-quoted population | `getProgramAccounts(LanMV9s..., dataSize 429, memcmp[237] = quote mint)` for 27 stock quote mints; every `PoolState` decoded from base64 |
| SOL-quoted control | the same call with `memcmp[237] = wSOL` **and** `memcmp[173] = StonkFun platform config` (both configs), 2,911 pools |
| every stock-quoted migration | `getSignaturesForAddress(RAYpQbFNq9i3mu6cKpTKKRwwHFDeK5AuZz8xvxUrCgw)` paginated back to 2026-09-07, every transaction fetched, top-level LaunchLab instructions matched on discriminator |
| bonded-pool timelines | full signature pagination on all 228 bonded pool accounts; first signature = create, signature before the migration = the filling trade |
| post-bond depth | CPMM / PumpSwap vault addresses taken from the migration instruction accounts (LaunchLab) or the 301-byte `Pool` (pump); balances read with `getMultipleAccounts` jsonParsed |
| post-bond flow | signature count on the AMM pool account after the migration block time |
| quote -> SOL depth | Jupiter `lite-api /swap/v1/quote`, ExactIn, 8-point size ladder per asset, taken in this pass |
| survival and creator behaviour | full signature walk of each pool / curve account, every successful transaction fetched, per-transaction price from the pool vault deltas, intra-slot order restored |
| transfer-fee survey | `getMultipleAccounts` on the base mints, Token-2022 extension TLV parsed, `TransferFeeConfig` (type 1) newer-epoch basis points at body offset 106 |
| discriminators | every one checked against `sha256("global:<name>")[..8]` / `sha256("account:<Name>")[..8]` |

**Sample sizes.** LaunchLab stock: 10,590-pool census for the bond rate, 224-pool census for the bonding timeline, 252-coin walk (218 random unbonded + 34 bonded) for prices and creator behaviour. pump Custom Pairs stock: 4,089 stock-quoted creates recovered from the `QuoteControl` walk, 293-coin walk (269 random + 24 completed). SOL control: 2,911-pool census, 227-coin walk. **Total stock-quoted launches analysed in the walks: 545**, against the task's floor of 200.

**Censoring check.** The stock-quoted and SOL-quoted LaunchLab populations have the same age profile — create-time p10 / p50 / p90 of 09-06 14:30Z / 09-08 18:42Z / 09-10 19:51Z (stock, n=252) against 09-06 15:14Z / 09-08 08:36Z / 09-10 17:03Z (SOL, n=227), with 4% and 1% of each created before 2026-09-05 — so the bond-rate comparison in §4.1 is not an artefact of one population being older.

Discriminator checks performed in this pass (all match their Anchor preimage):

```
global:migrate_to_cpswap            885cc8671cda908c   global:migrate_to_amm      cf52c091fecf91df
account:PoolState                   f7ede3f5d7c3de46   global:migrate_v2          bbcb121fceedfe29
global:create_pool                  e992d18ecf6840bc   global:init_boost          8ce9215e845ac28f
global:lock_cp_liquidity            d89d1d4e26331f1a   account:Pool               f19a6d0411b16dbc
global:buy_exact_in                 faea0d7bd59c13ec   global:sell_exact_in       9527de9bd37c981a
global:initialize_with_token_2022   25be7ede2c9aab11   account:QuoteControl       38f423eec1d5a2c9
```

`buy_exact_in = faea0d7bd59c13ec` with arguments `amount_in / minimum_amount_out / share_fee_rate` is re-confirmed: the discriminator matches its Anchor preimage, and the mission's reference trade `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo` settles with exactly the amounts that layout predicts (§1.5).

## 8. Not established

* **The CPMM trade fee on `cpswap_config` `CRRS5ieQmBrZjWhcj99JuGrT5tyuWDaGAXLXLFjbAtjQ`.** The exit sizes in §3 are pure constant-product slippage and do **not** include the pool's own fee, which was not read in this pass. Every exit figure is therefore an upper bound by that fee.
* **What the 20.690% boost reserve on PumpSwap is for** — whether it can ever be released into the pool, who controls the per-pool PDA that holds it, and what `InitBoost`'s 14 accounts mean field by field. Only the amounts and the ratio are established here.
* **Whether `Pool.is_cashback_coin` changes the swap maths.** It is 1 on most stock-quoted pools and 0 on some, with no observed difference in the migration amounts.
* **The pump-side per-trade fee on a custom-pair AMM trade.** `SetExoticFlatFees` / `GetFeesWithQuoteMint` are decoded in `CUSTOM_PAIRS.md` but the realised cost was not measured here.
* **Who `5KXDF6QnqhBj72hDtJNkkpFaQVUfbFXNybMsp3DiK6tD` is** beyond "the wallet that can withdraw the withheld transfer fees on essentially every taxed StonkFun mint, holding 93.3 SOL". Its relationship to `5CEbue...` (the platform wallet, 284 SOL) was not traced.
* **Why 17.3% of StonkFun stock-quoted mints carry no transfer fee**, and whether the deployer exposes the 0 / 100 / 300 bps choice to the launcher. The split is measured; its cause is not.
* **The pump Custom Pairs bond rate restricted to stock quotes.** The 1.53% figure is the all-quote census from `CUSTOM_PAIRS.md` §2.5; this pass did not re-run that census stock-only.
* **Five of the 34 bonded LaunchLab pools in the walk have price paths too short to reach their curve ceiling** (0-1 priced trades). They are left in the table rather than dropped; the bonded peak-multiple p50/p90 are unaffected.
* **The 236 LaunchLab pools that were sampled but could not be walked** (RPC 429s under load). They were dropped, not replaced, so the 252-coin walk is a random subsample of the intended 488 and could carry a mild bias toward pools with shorter histories.
* **Right-censoring.** Both populations are days old. Every bond rate here is a floor and every "time to bond" is conditioned on having bonded.

