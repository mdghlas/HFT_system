# D3 — router redeploy, Raydium LaunchLab, and quote-asset inventory

Target `2CQgjcdNEo7WtbQLpJTAVcC3Ga61pNvRDTgP5grzctFG`. Compiled 2026-09-11 from mainnet bytes.
Every claim below names the signature or account it was decoded from. Baseline for "changed"
is `docs/verified/target_system.json` (verified 2026-09-06) and `ANALYSIS_REPORT.md` §7.

## 1. The router was redeployed — twice — but the dispatch table did not grow

| program | ProgramData | last deploy slot | last deploy UTC | upgrade authority |
|---|---|---|---|---|
| `3hGfVcg87NiS7W1za5fFY35EgB1WfCLoikJki57UjxTA` | `7vCCtuX6XDXPFpn8CqYWZNDJJBPfdPq8TKEKHJ3DXaXZ` | 445597163 | 2026-09-09T11:15:26Z | `FiRQmgoTPT4Zct1WRNjKfBW2xW4DCzswT1XnLcsPXC2W` |
| `GsaJ3CwKWKHFkN8cSzrzEQ48B4CumHNhjTgGnKVju3eU` | `6DYCoSo7dsrbdGMBYoNxgAErzrzainzLzPmmAzpVJP4a` | 445597392 | 2026-09-09T11:16:38Z | `3v9wF6tfdJLnuu5mnQr4LPb3rvyv676f8z4q2ftS6BJ8` |

Decoded from the ProgramData accounts: `state u32 @0 = 3`, `slot u64 @4`, `Option<authority> @12`,
ELF from byte 45. Deploy signatures `5SUftYkV5iew43b2hA3durbF1xUfUGL2m5c7vji3RnbXicEBFcZCenjixEcvHuae6iHKnXeSEKe4ngCv5KJTZs23`
and `L2ELyErPr85KenCpVsXXAiMjd5ezfyAF2cuchWtFZN1DZpUHZwJxdx3SqtEJHAaLrbXPHoBfga2B6HyLZrJGJmh`.

Deploy history of the ProgramData accounts: both were last on the **2026-08-12** build (the one
disassembled for the 09-06 baseline: `57NUktDhNDyidH5AXz7ZPnV3rABqL47SUQQt5kNXURwXwvDeAZ4Sd4JKZMLm7T1Wnb5h76YtnzDdxh9w67qgCfxB` 13:58:25Z, `3we2rFohwCQuNj7gStdWy747kAVUoaMp1bPGhNff97pRjdX4bmNMCaoDabAuxAVc2QPF1SMp8N1LJJiukLbSbVHT` 13:57:42Z). `3hGfV` was
upgraded alone on **2026-09-07T04:02:36Z** (`64htn33KK56tuE2kueuki1LyRQrNnZiRm1ZBTDXtsoyBKup6dcbr8naqY5gMuKYaA7skpvKzGNxqDirrgQbfMXg1`),
then both were upgraded to the current build on 2026-09-09, 72 seconds apart —
**8 h 14 m before pump.fun redeployed the bonding curve (slot 445691021, 19:30:47Z)**.

Current binary (both program ids, byte-identical):

* ELF length 292,912 B (`e_shoff` 292,336 + 9 × 64), sha256 `e64ee45997be7c6313c0b921867ac21990094d283af788b03798935fda1aa4e3`
* `.text` 253,864 B @0x120 sha256 `26b6a138dc81997a4435b6356857745f…`, `.rodata` 4,471 B @0x3e0c8 `176ec02c96d22ba3…`,
  `.data.rel.ro` 12,432 B `e9673f10535aed2a…`, `.rel.dyn` 20,704 B `2936ababa473f889…`
* llvm-objdump listing 30,837 lines vs **30,644** recorded for the 09-06 build → the code grew by
  ~193 instructions; `<entrypoint>` moved from listing line 24,979 to 25,172 and the handler it
  calls (`call -0x5f1e` at instruction 25,915) moved from instruction **1402** to **1566**.
* `.rodata` strings are unchanged: `too fast`, `token not initialized`, `unknown action`, `** PANICKED **`.

**Dispatch table, re-derived from the current `.text`** (instructions 1576–1692, `w1 = *(u8*)(data+0)`
then a signed-comparison tree, falling through to `0x3e287 "unknown action"` + `Custom(0x3e7 = 999)`):
accepted opcodes are `01 07 08 09 0b 0c 0e 0f 10 11 12 13 14 1b 1c 1e 1f 20 22` — **the same 19 as the
09-06 baseline. No opcode was added.** The extra instructions are inside handlers; which handlers
changed cannot be established, because BPFLoaderUpgradeable keeps no history and the deploy buffers
were closed (**not established**).

### Opcodes that are new *in use*

Three opcodes that the 09-06 baseline lists as `used: false` now carry the whole custom-pair sell book.

| opcode | program | route (from the CPI it issues) | data | accounts | window |
|---|---|---|---|---|---|
| `0x0c` | GsaJ3 | Raydium **LaunchLab `sell_exact_in`** (`9527de9bd37c981a`) | `0c \| u64 tokens_to_keep` (9 B) | 18 | 341 ok / 631 fail |
| `0x12` | GsaJ3 | Raydium **CPMM `swap_base_input`** (`8fbe5adac41e33de`) | `12 \| u64 tokens_to_keep` (9 B) | 14 | 16 ok / 306 fail |
| `0x0b` | GsaJ3 | LaunchLab **guarded buy after a trigger wallet** — panics | `0b \| u64 deadline \| u64 quote_in \| u64 min_out \| u8 0 \| u64 max_lamports(W)` (34 B) | 19 | 0 ok / 111 fail |

Evidence:

* `0x0c` — `67BuTFXKJ7531sEoqY5DJRaZtLfurF6Qs98Un3sM9wr4bGkGHhVXJ3tqhDtMsgSsk4ymaH5JDVULwVsq7N5DretR`
  (slot 445985224). Top-level data `0c0000000000000000` → keep = 0. Inner CPI to
  `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`, data
  `9527de9bd37c981a` + `73672857f4170000` (amount_in = 26,074,819,707,539) + 16 zero bytes;
  log `Program log: Instruction: SellExactIn`. Base vault `AL9a4ARg…` +26,074,819,707,539 —
  i.e. the router read the balance and sold `balance − keep`, exactly as `0x07` does on pump.
* `0x12` — `5wVqVAawZ88Q436gL9mesDM2optnBpuDnyNxxC2v5h2jAZu6gLSswCNvNcQLWyJGZpCMsJCKEDAcxN8iis34oE7t`
  (slot 445986046). Data `1270850e73fe000000` → keep = 1,092,852,024,688. Inner CPI to
  `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C` data `8fbe5adac41e33de` + `3c8f2b59fb020000`
  (3,278,556,073,788 = the coin debited) + `0000000000000000` (min_out 0). Account **0 is the CPMM
  program itself**, 1 = payer — a different account convention from every other route.
* `0x0b` — `35RUDE1Nk6Fp8NsPojxfxdZLCGtA3oYLTMwp2fYQQZ7bzgVTLXx4cgRrGe5zxSLbJiuFKCqsjMA7WXJu6DVWmvXH`
  (slot 445985627), data
  `0b 6333951a00000000 a5707b0a00000000 3bfa52532c0b0000 00 79a844d289000000` =
  deadline 445,715,299 · quote_in 175,833,253 · min_out 12,269,247,689,275 · `0x00` · 592,180,619,897
  lamports. 19 accounts, LaunchLab at [14], quote mint at [10], and **[18] =
  `VJSDW6S74YXR4rRR9P4xwhMvLZJQMhrUb8XMFirUsy1`**, a System-owned wallet holding 535.48 SOL today —
  the same shape as `0x1c` (`… | u8 0 | u64 X | u8 1`, account 19 = whale). Every one of the 111
  copies dies on `Program log: src/lib.rs / ** PANICKED **` after 863 CU. It is a *written but broken*
  LaunchLab equivalent of `0x1c`, like `0x22` on PumpSwap.

## 2. Raydium LaunchLab

Program `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`. Anchor sighashes verified both against
`sha256("global:<name>")[..8]` and against the on-chain bytes:

| instruction | discriminator | args |
|---|---|---|
| `buy_exact_in` | `faea0d7bd59c13ec` | `u64 amount_in`, `u64 minimum_amount_out`, `u64 share_fee_rate` (32 B total) |
| `sell_exact_in` | `9527de9bd37c981a` | same three u64s |

**Account list (identical for buy and sell, 18 accounts as the target uses it)** —
from `2WoZdTwhysYt9NTfwfD9cMR1fJhL6Vv3rTJAwYU9PafbNWNfUfvvkarQHAD7tA4wRDbJrKGWHErqPjTG3eZshixo`
(buy) and `468vgBXj9zocoFjywQf1Xe1Z3wrfK6RSwn2hsT6UxRqPRgH5P4Lw6ftnDTL6iLmWoMNKoWWXy3WKGoAcWCm1n9rD` (sell):

`0` payer · `1` authority PDA `WLHv2UAZm6z4KyaaELi5pjdbJh6RESMva1Rnn8pJVVh` · `2` global_config
`B7ctMMdGvy46Am56myTtzfkNzt9kWZVTNGM2BWrJ9adg` · `3` platform_config · `4` pool_state ·
`5` user base ATA · `6` user quote ATA · `7` base vault · `8` quote vault · `9` base mint ·
`10` quote mint · `11`/`12` base/quote token programs (Token-2022 here) · `13` event authority
`2DPAtwB8L12vrMRExbLuyGnC7n2J5LNoZQSejeQGpwkr` · `14` program · `15` system program ·
`16` platform fee vault · `17` creator fee vault.

**`PoolState`** — account `N6NY6G59y8P3Ltv2ZHwwiLLoaWtPwAUwZSga2pMcczT`, owner LanMV9s, **429 bytes**,
discriminator `f7ede3f5d7c3de46` = `sha256("account:PoolState")[..8]`:

```
  0  u64  discriminator f7ede3f5d7c3de46
  8  u64  epoch
 16  u8   auth_bump      17 u8 status   18 u8 base_decimals  19 u8 quote_decimals  20 u8 migrate_type
 21  u64  supply                    29  u64 total_base_sell
 37  u64  virtual_base              45  u64 virtual_quote
 53  u64  real_base                 61  u64 real_quote
 69  u64  total_quote_fund_raising  77  u64 quote_protocol_fee
 85  u64  platform_fee              93  u64 migrate_fee
101  40B  vesting schedule (all zero on these pools)
141  pk   global_config   173 pk platform_config  205 pk base_mint  237 pk quote_mint
269  pk   base_vault      301 pk quote_vault      333 pk creator
365  ..   padding
```

Example (`BoppjtiNUm1f46SB6z9dpVdq4kjBzVKEtRsjS9fMtHsT`): base_decimals 6, quote_decimals 8,
supply 1e15, total_base_sell 793,100,000,000,000, virtual_base 1,073,025,605,907,025,
virtual_quote 393,240,329, quote_mint `XsoCS1TfEyfFhfvj8EtZ528L3CaKBDBRqRapnBbDF2W` (SPYx).

**`TradeEvent`** (`bddb7fd34ee661ee`, 147 B, emitted through the anchor self-CPI `e445a52e51cb9a1d`):
`pool_state pk @8`, then u64s at 40/48/56 = `total_base_sell, virtual_base, virtual_quote`,
64/72 = `real_base, real_quote` **before**, 80/88 = the same **after**, 96 `amount_in`, 104 `amount_out`,
112 `protocol_fee`, 120 `platform_fee`, 128 `creator_fee`, 136 `share_fee`, then
`u8 trade_direction, u8 pool_status, u8 exact_in`.

**Curve.** Reconstructed from the buy above: `x = virtual_base − real_base`,
`y = virtual_quote + real_quote`, and `x·y` is invariant to 1 part in 1e15 (rounded in the pool's
favour): before `850,793,130,690,327 × 495,957,157 = 421,956,942,292,304,026,320,339`, after
`686,398,757,304,572 × 614,740,248 = 421,956,942,292,304,402,813,856`. `real_base` is the amount
*sold out of* the curve (it grows on a buy, shrinks on a sell); `real_quote` is quote raised.
Fees taken from the same event: protocol 300,717 / 120,286,675 = **0.25 %** (matches
`GlobalConfig.trade_fee_rate = 2500` at offset 27 of `B7ctMMdG…`) and platform
1,202,867 / 120,286,675 = **1.00 %**, both paid by the buyer in the quote asset.

**How it differs from a pump.fun bonding curve.**

1. Two account layers instead of one: `GlobalConfig` (curve type, 0.25 % trade fee) + a per-launchpad
   `PlatformConfig` (944 B, disc `a04e8000f853e6a0`); both pools the target trades read
   `PlatformConfig` naming **"StonkFun" / https://www.stonkfun.xyz** — LaunchLab is the *engine*, the
   launchpad brand is third-party. pump has one `Global`.
2. Reserves are split into `virtual_*` (fixed at creation) and `real_*` (cumulative), and `real_base`
   counts tokens *sold*, not tokens *held*. pump stores `virtual_sol/token_reserves` and
   `real_sol/token_reserves` directly, so a copier's price function is not portable.
3. Both legs are Token-2022 here (coins have the transfer-fee extension —
   `HarvestWithheldTokensToMint` fires inside the sell), and the platform fee moves as a *separate*
   transfer out of the quote vault.
4. Fee split 0.25 % protocol + 1.00 % platform + creator, versus pump's 95 bps exotic tier.
5. Graduation goes to Raydium **CPMM** (`CPMMoo8L…`), which is why the router needed `0x12` at all.

**Is follow-the-wallet expressible on LaunchLab?** Half of it. The sell half is fully expressible and
is already in production: `0x0c` is a byte-for-byte analogue of `0x07` (`op | u64 keep`, read the
balance on chain, sell the rest), so multicast copies and duplicate-abort work unchanged. The buy half
is **not** currently guarded: every landed LaunchLab entry is a *top-level* `buy_exact_in` on the
durable-nonce lane with a seeded token account (`AdvanceNonce → SetComputeUnitLimit/Price →
CreateAccountWithSeed → InitializeAccount3 → LanMV9s.buy_exact_in → SystemTransfer tip`, e.g.
`2WoZdTwh…`, nonce `59YRdATerESghxAzt1sj13mwkknrkC9X6UQUfWCZqyoC`, seed `05341bb05214`, tip
110,000 lamports to `node1CVxtFas2Pw5Vcf86Pq89Hqx4jveo1ntY7ARFMK`), so the only protections are the
instruction's own `minimum_amount_out` and the nonce. The on-chain deadline / trigger-wallet guard the
bot enjoys on pump curves (`0x0e`, `0x1c`) exists on LaunchLab only as `0x0b`, which panics in 111 of
111 attempts. Round trips are still same-slot-class: `2WoZdTwh…` buys 120,286,675 SPYx-units of
`33YWY5A6cHd6tyS6NrjhAAZfVKYNtS9qgYXg4Gmxeptx` at slot 445985156 and `468vgB…` sells the whole
164,394,373,385,755 back at slot 445985162 — six slots.

## 3. Inventory and funding: a one-shot treasury operation, not a per-trade swap

The target **does** hold standing quote inventory. Live at slot 445996685 (2026-09-11):
SOL 90.709, WSOL 63.871, USDC 9,945.04, SPYx 644,515,813 raw (6.482 UI — xStocks carry a
scaled-UI-amount extension, so raw ≠ ui/1e8), NVDAx 1,161,724,603, QQQx 210,820,637,
TSLAx 283,658,019, MSTRx 766,513,978, HOODx 881,102,873, WBTC 2,811,241, DOGE 1,261,748,075,452,
Pren1F 3,004,366,276, PreweJ 1,616,054,554, HYPE 2,578,010, TTWO 2,656.

All of it came from **one wallet on one evening**. Treasury `9BhkaAybG824w5Hk2A1Np22ZwYN74f6kisJtLEK9C6Ns`
(ANALYSIS_REPORT §3.1) is normally a *profit sink*: the target pushes 10–14 SOL into it roughly hourly
(e.g. `5yscoVMZi51FCRUomGmmJU8iNKbCdLvUGHD2M3HTt4nc4auaDVY2V8Af6CyNh4vSKUiQjbX4rwJUtFcqUK7airyz` 09-08T21:47 +11.04, `4vo69Y3AMNvsAavdwbEm9dW2DnjEg5VaMAvEBzUq5D1rDUEuazd4Kfxhsx1XYwTkCLVYi9HRHi1JJgwj2mLuUrQR` 09-10T18:19 +10.267). On 2026-09-09 the flow reversed
for exactly one hour:

| UTC | what | amount | signature |
|---|---|---|---|
| 19:50:59 | target → treasury | 93.0000 SOL | `4bYm7Hxp6o549myesEnj9Jag4Scr5ca8gvqLpUg3LcbDSfrwkULhCFUzWEUtQUUqLCBgw7XgTf7E8xGLn2DGjvuA` |
| 19:51:27 | target → treasury | 0.7000 SOL | `5qSBJrz5RoBMcoNkD44Xxu7YkdBoCoHa1D3Ukf7jzt25JeHCGohFZKv2zTDs632MvtDvmuZjZqdPAzuSUFw5xvgd` |
| 19:54:29 | target → treasury | 56.9065 SOL | `32JZc8YjiB6r1nVTQrZpnu4WfFrpkUvf7wUfM4HqVxHoqnnJh5Xk7vxPWq99s9eh8SBgdqq2PohjTYxFECCagiE7` |
| 19:55:14 | OKX `proVF4pM` `aa2955b184501f35` | −10.0007 SOL → 1.329912 SPYx | `3KDtRVb4CycaDyzneseFdt81wVzye7yGFJYTcDU1uEMih99ByfAwMcXSLDf1WngmRutRMAR3kHtYa4sF9hSCD8kZ` |
| 20:00:03 | Jupiter `route_v2` `bb64facc31c4af14` | −20.0019 SOL → 2.667436 SPYx | `3Nv9ShpbjUtrCg3NwJrAifpcjUvYa4dtbqn9KcTgr17whWAVwdVRS69E94oDMtseT94cCycKmqk3BCvuqfNJdn7` |
| 20:06:28 | Jupiter `route_v2` | −15.0020 SOL → 1.573788 Pren1F | `EdZH8V8fra5tygyY5gaTSuHPmam4DNz1jir52BWzgGjB7EJeWbGgoSH1kABdJqiK6iYLRz5buV53c2jREG7iwmB` |
| 20:07:15 | Jupiter `route_v2` | −15.0020 SOL → 0.930820 PreweJ | `3LZGuwZYF2NW2wfS4R8bMJ73EQPuF2imTRV7t9kYnBA3UuX58yDc5ChJicscqeJjdPBXx8Q1M16ydWa7qyWsTYiL` |
| 20:38:16 | Jupiter `route_v2` | −10.0052 SOL → 4.573369 NVDAx | `5MMY63cLHfi4fNvXfkHTQ2VQhbLpXq4J2Dmm4Qizi5Q3UVShpzie6p9yDQunLz2J1xg7ZUrZD4SmTya6NtVrjp5j` |
| 20:47:21 | Jupiter `shared_accounts_route_v2` `d19853937cfed8e9` | −10.0190 SOL → 0.013086 WBTC | `FczW4fJaGXjSfQMjjwk7wzyAhYEsHEzQ8Fvo4WGpLzSCjgR3HGtcr4PbzS2t2DPxy6tmhM1ED6EqgPp6ZUPdqNk` |
| 20:47:54 | Jupiter `route_v2` | −10.0033 SOL → 1.422087 QQQx | `3ZNKJGU6d9tMFP2y3tEcHekwPfjXareguq756ksDegetMTU2B5Gsa9mTYynrA6S9J3JUcqpwwxNPsoQ69NMeUj4c` |
| 20:48:08 | Jupiter `route_v2` | −10.0026 SOL → 2.780500 TSLAx | `4BopjUaoNxq7uV57KqPN4utv8fcqohk9hkq4m8kGfXDFHtfGr1ZJrbpUtKg4oAkdGtXUECYNoWPqSaj9oCiACb3V` |
| 20:48:22 | Jupiter `shared_accounts_route_v2` | −10.0019 SOL → 11,677.209659 DOGE | `4dEQXv7N2RWJJSMaxuv3WvcVsMmJrviur7ZxgPHge5wGo9oxa4FNydKeL8AxyVJWWQQXyvmsudTpY5VzYs7vbBQJ` |
| 20:48:36 | RFQ filler `61DFfeTKM7trxYcPQCM78bJ794ddZprZpAwAnLiwTpYH` `a860b7a35c0a28a0`, signed by the *filler* `MfDuWe…` | −10.0 SOL → 8.848967 HOODx | `2yY9Mnjzj6T5DSWXkxPxP4B9fjukpXkNwv71DaVx3iux5Vc4xT3KxRZLGDJsyrgYNB3Z7qxufxzhDLw6fh3HwnTY` |
| 20:48:51 | same RFQ filler | −10.0019 SOL → 7.665140 MSTRx | `3XrJfDvx7QBjomxvkGfcqmcn79EXKAeC2oWdsKggh54xS4Y4zoHVFxW61JsdzoefYuqdbeVW72WETjWTSAHkVBWw` |

Then eleven `transferChecked` pushes to the target's ATAs, each preceded by a ~2 mSOL rent transfer
and an `AToken:create`: SPYx 2.982954 (20:08:04, `aZJdnaBr4LJ2PwdDvoE1DBDjntJS5Xt5Nvr5f1qvHZ4vGcwGqbvyNgzryxdVe3ZetbushWftf5r5qHpbhipJShx`), Pren1F 1.573788 (20:08:16,
`4kYhwSekRnb4WRTsMNfbwcEJu9RAPZ7itzKNHURSKVds2oLyQLStabzVBpT2zxM358HvPAzQ7TvTy31ean5hiCnV`), PreweJ 0.930820 (20:08:29, `3CTWPW4aQXQAC5PWN1ZkVeCVmkXgAEBQpDejbnARQLFjZ8VEMrZ9UuEruZ9FNErUctEZUG7uD3HwJGQAvRWPRfXW`), NVDAx 4.573369
(20:49:17, `jQuJdAp5ii887fY7z5EG2F3QpkiVJoq6R3H5uARBUi764aLLeESPZRV8qDUJfEFzCTRrMjZfEKq8FVUAH8NAn5s`), WBTC 0.013086 (20:49:27, `5TZALzTA1SDBGKKrqQX1oBhsxmuEBhq7J9MD8E8M1z36Z4FmS78JnGeFk283bWa98VoryrLmq9YH6fRLy5kGQ7bU`), QQQx 1.422087
(20:49:38, `5oiaSiKuvHBrjFgzDYTzzdmwN3DHYzJkUNjoVBn8tY56aosbQ3uf1TCGUpgXg5j73qwTtDchCkstZHtMBXaoQiMf`), MSTRx 7.665140 (20:49:49, `mSEAtaVH5M3zej6m97agCRmNXi6kuEPzFS7NNMDZFKCEtPQfKCYJrbUaYj3hYc4FZS9oLVbiJG9LeDt3n6pBU74`), DOGE
11,677.209659 (20:49:58, `5x1BwH7MdN9qDDHEWr2L8Z2yTC6YcjKpceKbRGjATbfLNM1X2k2EcXuGGuoRPNajYDiczjw6tXYtNC4nZsmsALuH`), TSLAx 2.780500 (20:50:10, `2kis1pVsksoy94NcYzxj2UdWMFCTuZ6pWchQUJxmN2SNShkDtjpwqcB29j23G1YWFaztRDjHtNM5q9HLRLf767Lu`),
HOODx 8.848967 (20:50:20, `512Ru6AkM4JLgE8G1LmjZvukEUFDUvpdPRKpDbqVLhMSoXeoXp2pzfJBT8kLwzdHWiRZbt7uVZh6XVRzFR1MY9bX`). A twelfth push sent 1.014394 SPYx to a *different*
wallet `6szYc…` (`2RiEqanCoaa2vQLx3piQEWLsBNJ8cZUy7p3mMt7H6cuCBSg5KiFELm5prMLHvNac9YvgPzhMZizhMzUCMMHrWpDa`, 20:08:53) — the treasury's 3.997348 SPYx splits exactly
2.982954 + 1.014394.

**Totals and cadence.** 150.6065 SOL staged in 3 min 30 s; **140.0405 SOL** converted in 11 swaps of
10–20 SOL over 53 min 37 s; all inventory delivered by 20:50:20 — 1 h 19 m after pump shipped the
feature. Between 2026-09-08T21:47 and the treasury's most recent transaction (2026-09-10T18:19:57Z)
there is **no second conversion**: zero SOL→quote swaps after 20:48:51 on 09-09. Residual SOL left the
treasury as 100 SOL to `6N56TUQaMAA7ABsZEuQ1Ep6RhFhJ1QRCKHmMTC5i8ZJe` (22:18:47,
`3vK3gvHBfKPaLQZWwfFGikLTP3sUqCcToHHZrv7pimopxnNFsytMzCvMKGCtU6kJPE93jaViD3cKicNgxrsLa7K`) and
30 SOL back to the target (2026-09-10T10:50:21Z,
`53MUTiBVacHT5CJD7mByFfHqwqrSRuUDFFeK6EAmWVe3dXWWviRyFr6J3TDJFBDpJ8wiRaMgYBvbvMuhchRX1DcG`).

So it is a **treasury operation**: one bulk purchase per asset, sized ~10 SOL (20 for the first
asset), executed on public aggregators by a *separate* wallet, then handed to the trading wallet,
which from then on recycles the same units and never touches SOL on these pairs. The inventory since
then has drifted only through P&L (SPYx 2.98 → 6.48, NVDAx 4.57 → 11.64, QQQx 1.42 → 2.11 UI).
