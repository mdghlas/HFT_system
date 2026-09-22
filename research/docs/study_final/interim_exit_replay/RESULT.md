# Exit replay: the target's exit schedules with and without his skip rule, on follow-list trades

Generated 2026-09-14T12:21:47Z (v2 script, full pass over every rows file that can have a tail). **EXPLORATORY** (`PRE_REGISTRATION.md` §8.1 / §6.1, `TAILS_ANALYSIS_PLAN.md` §1a). Nothing here may change the live engine.

## Plain-language summary

**What is compared.** For every trade our follow list would have copied — a tracked wallet's buy (lane W) or a tracked creator's launch (lane C) — we pretend to buy 1, 2 or 3 SOL immediately behind it (fill position 1; position 2 as a sensitivity), through pump.fun's bonding curve with its 1.25% fee per side and the study's tips. We then sell that position two ways on the same recorded price path (the row's 21 slots plus its 70-slot tail: 91 slots, about 36 seconds):

1. **Base** — the target wallet's decoded exit schedules, as fixed slot clocks: a 35%/40% quick sale in the buy's own slot (or the next) and the rest ~10 slots later; a sell-everything-or-hold checkpoint at T+5 followed by a TWAP or a 30/30/rest; the 30/17/17/17/17/rest TWAP at T+10/19/28/39/49/58; the 40/20/20/rest, 20×5, 17×5+15, 35/60/rest, 40/30/rest, 60/rest and 35/30/30/rest ladders at their median offsets; plus our own plain holds (sell all at slot 1, 5, 6, 7) for reference. The target has no stop-loss, so the faithful base has none; a variant that bails out when the lead wallet or the creator sells ≥ 0.5 SOL is shown beside it and is **ours, not his**.
2. **Base + skip** — the same clock, but at each scheduled sale the sale is *postponed* when the market price is ≥ 1.10× what it was at the previous sale (first sale: the slot before) **or** net buying is positive. It is re-checked one tick later and the schedule resumes when the condition fails; later sales keep their spacing from the postponed one. The skip only ever delays a sale — it never sells early, and the T+5 dump-or-hold verdict is taken on time and never postponed (only the resulting sale can be). Two readings of "net buying is positive" are run: **since the previous sale** (the target's own form, cumulative) and **in the slot being decided** ("the buying has faded" read literally, the live engine's pre-registered form). Three deferral limits each: postpone as long as the condition holds, up to slot 90 (the user's "until the buying fades"); at most once; at most twice.

**What the number means.** Every figure is **SOL of profit per SOL entered** (so +0.02 on a 1 SOL entry is +0.02 SOL). The headline per cell is the **difference** (base + skip) − (base) on the same trades, its standard error clustered two-way on the tracked wallet and on the coin, how many trades the skip actually changed ("discordant"), and the spread of that difference across the changed trades. A difference within 2 SE of zero is a tie. A cell with fewer than 30 discordant trades is provisional and is not ranked.

**Read this first.** With the target's cumulative flow window the uncapped arm is not "until the buying fades" on most multi-chunk trades: once net buying since the last sale is positive it tends to stay positive, so the sale is pushed to the 90-slot end of the recording. On those trades the uncapped difference is *hold-to-slot-90 minus the ladder*. The share of trades censored that way (all-wallet flow, since-window, uncapped, 1 SOL, position 1): deployed·W: twap 1090/1306, 17x5_15 1044/1306, 20x5 919/1306, 40late 791/1306, hold5 258/1306; deployed·C: twap 283/364, 17x5_15 263/364, 20x5 228/364, 40late 207/364, hold5 67/364; split·W: twap 2348/3121, 17x5_15 2227/3121, 20x5 1907/3121, 40late 1592/3121, hold5 432/3121; split·C: twap 166/223, 17x5_15 156/223, 20x5 137/223, 40late 112/223, hold5 57/223. The slot-window arm is the one that expresses "postpone while this slot still shows net buying".

**Bottom line (computed from the tables below).** Of 648 family × arm cells on the faithful base at 1 SOL, position 1, all-wallet flow (639 of them with ≥ 30 discordant trades and therefore ranked), **5 are separated above zero** at 2 two-way clustered SEs and **122 below zero**; every other cell is a tie with zero. Under no effect at all, about 32 of 639 cells would separate by chance at this threshold (fewer, since the cells are strongly correlated), so a positive cell counts only if the same family and arm repeats across the three universes.

Separated above zero:

- deployed·W·since·cap1: `flip` +0.0035 ± 0.0026 (n 1306, disc 704, share+ 0.81) — same family and arm on the other universes: deployed_2h +0.0025 ± 0.0039; split +0.0030 ± 0.0031
- deployed·W·slot·cap1: `flip` +0.0035 ± 0.0026 (n 1306, disc 704, share+ 0.81) — same family and arm on the other universes: deployed_2h +0.0025 ± 0.0039; split +0.0030 ± 0.0031
- deployed·W·slot·cap2: `flip` +0.0037 ± 0.0035 (n 1306, disc 704, share+ 0.76) — same family and arm on the other universes: deployed_2h +0.0040 ± 0.0057; split +0.0033 ± 0.0037
- deployed·W·slot·cap2: `hold7` +0.0019 ± 0.0019 (n 1306, disc 308, share+ 0.68) — same family and arm on the other universes: deployed_2h +0.0033 ± 0.0032; split +0.0003 ± 0.0029
- deployed_2h·W·slot·cap2: `hold7` +0.0033 ± 0.0032 (n 626, disc 162, share+ 0.67) — same family and arm on the other universes: deployed +0.0019 ± 0.0019; split +0.0003 ± 0.0029

Separated below zero:

- deployed·W·since·uncapped: `flip` -0.0138 ± 0.0129 (n 1306, disc 704, share+ 0.22)
- deployed·W·since·cap1: `quick35_t0` -0.0067 ± 0.0055 (n 1306, disc 741, share+ 0.52)
- deployed·W·since·cap1: `quick40_t1` -0.0078 ± 0.0075 (n 1306, disc 986, share+ 0.47)
- deployed·W·since·cap2: `quick35_t0` -0.0081 ± 0.0066 (n 1306, disc 741, share+ 0.45)
- deployed·W·since·cap2: `quick40_t0` -0.0065 ± 0.0060 (n 1306, disc 744, share+ 0.45)
- deployed·W·since·cap2: `quick35_t1` -0.0114 ± 0.0111 (n 1306, disc 982, share+ 0.41)
- deployed·W·since·cap2: `quick40_t1` -0.0136 ± 0.0111 (n 1306, disc 986, share+ 0.40)
- deployed·W·since·cap2: `35_60` -0.0066 ± 0.0058 (n 1306, disc 981, share+ 0.47)
- deployed·W·since·cap2: `late60` -0.0070 ± 0.0064 (n 1306, disc 968, share+ 0.47)
- deployed·W·slot·cap2: `quick40_t1` -0.0109 ± 0.0107 (n 1306, disc 898, share+ 0.44)
- deployed·C·since·uncapped: `flip` -0.0360 ± 0.0219 (n 364, disc 220, share+ 0.20)
- deployed·C·since·uncapped: `hold5` -0.0603 ± 0.0290 (n 364, disc 204, share+ 0.23)
- deployed·C·since·uncapped: `hold6` -0.0577 ± 0.0271 (n 364, disc 199, share+ 0.23)
- deployed·C·since·uncapped: `hold7` -0.0575 ± 0.0301 (n 364, disc 194, share+ 0.23)
- deployed·C·since·uncapped: `quick35_t0` -0.0290 ± 0.0195 (n 364, disc 186, share+ 0.31)
- deployed·C·since·uncapped: `quick40_t0` -0.0243 ± 0.0175 (n 364, disc 181, share+ 0.31)
- deployed·C·since·uncapped: `quick35_t1` -0.0435 ± 0.0240 (n 364, disc 275, share+ 0.27)
- deployed·C·since·uncapped: `quick40_t1` -0.0378 ± 0.0229 (n 364, disc 272, share+ 0.29)
- deployed·C·since·uncapped: `dump_twap` -0.0255 ± 0.0188 (n 364, disc 209, share+ 0.30)
- deployed·C·since·uncapped: `dump_h30` -0.0221 ± 0.0168 (n 364, disc 193, share+ 0.32)
- deployed·C·since·uncapped: `40late` -0.0345 ± 0.0258 (n 364, disc 291, share+ 0.37)
- deployed·C·since·uncapped: `35_60` -0.0272 ± 0.0188 (n 364, disc 244, share+ 0.34)
- deployed·C·since·uncapped: `40_30` -0.0179 ± 0.0146 (n 364, disc 239, share+ 0.38)
- deployed·C·since·uncapped: `late60` -0.0316 ± 0.0260 (n 364, disc 241, share+ 0.34)
- deployed·C·since·cap1: `hold7` -0.0066 ± 0.0064 (n 364, disc 194, share+ 0.66)
- deployed·C·since·cap1: `quick35_t0` -0.0193 ± 0.0130 (n 364, disc 186, share+ 0.35)
- deployed·C·since·cap1: `quick40_t0` -0.0161 ± 0.0112 (n 364, disc 181, share+ 0.36)
- deployed·C·since·cap1: `quick35_t1` -0.0262 ± 0.0138 (n 364, disc 275, share+ 0.28)
- deployed·C·since·cap1: `quick40_t1` -0.0195 ± 0.0139 (n 364, disc 272, share+ 0.30)
- deployed·C·since·cap1: `dump_twap` -0.0109 ± 0.0076 (n 364, disc 209, share+ 0.52)
- deployed·C·since·cap1: `twap` -0.0144 ± 0.0101 (n 364, disc 319, share+ 0.42)
- deployed·C·since·cap1: `40late` -0.0169 ± 0.0083 (n 364, disc 291, share+ 0.38)
- deployed·C·since·cap1: `20x5` -0.0095 ± 0.0091 (n 364, disc 300, share+ 0.47)
- deployed·C·since·cap1: `35_60` -0.0159 ± 0.0101 (n 364, disc 244, share+ 0.38)
- deployed·C·since·cap1: `40_30` -0.0060 ± 0.0056 (n 364, disc 239, share+ 0.45)
- deployed·C·since·cap1: `late60` -0.0136 ± 0.0119 (n 364, disc 241, share+ 0.41)
- deployed·C·since·cap2: `hold6` -0.0082 ± 0.0069 (n 364, disc 199, share+ 0.59)
- deployed·C·since·cap2: `hold7` -0.0078 ± 0.0063 (n 364, disc 194, share+ 0.61)
- deployed·C·since·cap2: `quick35_t0` -0.0194 ± 0.0158 (n 364, disc 186, share+ 0.35)
- deployed·C·since·cap2: `quick40_t0` -0.0184 ± 0.0133 (n 364, disc 181, share+ 0.36)
- deployed·C·since·cap2: `quick35_t1` -0.0331 ± 0.0186 (n 364, disc 275, share+ 0.29)
- deployed·C·since·cap2: `quick40_t1` -0.0287 ± 0.0173 (n 364, disc 272, share+ 0.31)
- deployed·C·since·cap2: `dump_twap` -0.0121 ± 0.0091 (n 364, disc 209, share+ 0.49)
- deployed·C·since·cap2: `40late` -0.0257 ± 0.0149 (n 364, disc 291, share+ 0.34)
- deployed·C·since·cap2: `35_60` -0.0159 ± 0.0154 (n 364, disc 244, share+ 0.37)
- deployed·C·since·cap2: `40_30` -0.0087 ± 0.0075 (n 364, disc 239, share+ 0.43)
- deployed·C·since·cap2: `late60` -0.0189 ± 0.0147 (n 364, disc 241, share+ 0.34)
- deployed·C·slot·uncapped: `flip` -0.0285 ± 0.0216 (n 364, disc 220, share+ 0.50)
- deployed·C·slot·uncapped: `hold5` -0.0097 ± 0.0086 (n 364, disc 77, share+ 0.45)
- deployed·C·slot·uncapped: `hold6` -0.0097 ± 0.0047 (n 364, disc 87, share+ 0.45)
- deployed·C·slot·uncapped: `hold7` -0.0105 ± 0.0075 (n 364, disc 96, share+ 0.40)
- deployed·C·slot·uncapped: `quick35_t0` -0.0275 ± 0.0154 (n 364, disc 136, share+ 0.28)
- deployed·C·slot·uncapped: `quick40_t0` -0.0259 ± 0.0141 (n 364, disc 133, share+ 0.26)
- deployed·C·slot·uncapped: `quick35_t1` -0.0402 ± 0.0212 (n 364, disc 258, share+ 0.22)
- deployed·C·slot·uncapped: `quick40_t1` -0.0394 ± 0.0180 (n 364, disc 260, share+ 0.24)
- deployed·C·slot·uncapped: `dump_twap` -0.0096 ± 0.0082 (n 364, disc 118, share+ 0.42)
- deployed·C·slot·uncapped: `twap` -0.0142 ± 0.0126 (n 364, disc 208, share+ 0.37)
- deployed·C·slot·uncapped: `40late` -0.0172 ± 0.0135 (n 364, disc 198, share+ 0.29)
- deployed·C·slot·uncapped: `20x5` -0.0172 ± 0.0153 (n 364, disc 214, share+ 0.35)
- deployed·C·slot·uncapped: `35_60` -0.0271 ± 0.0150 (n 364, disc 178, share+ 0.29)
- deployed·C·slot·uncapped: `40_30` -0.0171 ± 0.0114 (n 364, disc 183, share+ 0.32)
- deployed·C·slot·uncapped: `35_30_30` -0.0148 ± 0.0123 (n 364, disc 192, share+ 0.36)
- deployed·C·slot·cap1: `quick35_t0` -0.0144 ± 0.0117 (n 364, disc 136, share+ 0.37)
- deployed·C·slot·cap1: `quick40_t0` -0.0110 ± 0.0102 (n 364, disc 133, share+ 0.37)
- deployed·C·slot·cap1: `quick35_t1` -0.0201 ± 0.0131 (n 364, disc 258, share+ 0.31)
- deployed·C·slot·cap1: `quick40_t1` -0.0166 ± 0.0128 (n 364, disc 260, share+ 0.30)
- deployed·C·slot·cap1: `dump_twap` -0.0054 ± 0.0053 (n 364, disc 118, share+ 0.47)
- deployed·C·slot·cap1: `twap` -0.0085 ± 0.0081 (n 364, disc 208, share+ 0.40)
- deployed·C·slot·cap1: `40late` -0.0079 ± 0.0063 (n 364, disc 198, share+ 0.39)
- deployed·C·slot·cap2: `quick35_t0` -0.0171 ± 0.0124 (n 364, disc 136, share+ 0.37)
- deployed·C·slot·cap2: `quick40_t0` -0.0134 ± 0.0130 (n 364, disc 133, share+ 0.35)
- deployed·C·slot·cap2: `quick35_t1` -0.0251 ± 0.0181 (n 364, disc 258, share+ 0.28)
- deployed·C·slot·cap2: `quick40_t1` -0.0227 ± 0.0173 (n 364, disc 260, share+ 0.28)
- deployed·C·slot·cap2: `35_60` -0.0120 ± 0.0120 (n 364, disc 178, share+ 0.38)
- deployed_2h·W·since·uncapped: `quick35_t0` -0.0142 ± 0.0123 (n 626, disc 351, share+ 0.32)
- deployed_2h·W·since·uncapped: `quick40_t0` -0.0135 ± 0.0115 (n 626, disc 350, share+ 0.33)
- deployed_2h·W·since·uncapped: `quick35_t1` -0.0220 ± 0.0219 (n 626, disc 457, share+ 0.33)
- deployed_2h·W·since·uncapped: `quick40_t1` -0.0264 ± 0.0206 (n 626, disc 455, share+ 0.33)
- deployed_2h·W·since·uncapped: `35_60` -0.0161 ± 0.0130 (n 626, disc 452, share+ 0.33)
- deployed_2h·W·since·uncapped: `40_30` -0.0154 ± 0.0133 (n 626, disc 442, share+ 0.36)
- deployed_2h·W·since·uncapped: `late60` -0.0222 ± 0.0206 (n 626, disc 443, share+ 0.34)
- deployed_2h·W·since·cap1: `dump_h30` -0.0066 ± 0.0060 (n 626, disc 377, share+ 0.66)
- deployed_2h·W·since·cap2: `quick40_t1` -0.0138 ± 0.0126 (n 626, disc 455, share+ 0.41)
- deployed_2h·W·since·cap2: `dump_twap` -0.0091 ± 0.0069 (n 626, disc 401, share+ 0.55)
- deployed_2h·W·since·cap2: `dump_h30` -0.0118 ± 0.0081 (n 626, disc 377, share+ 0.58)
- deployed_2h·W·since·cap2: `35_30_30` -0.0076 ± 0.0076 (n 626, disc 503, share+ 0.44)
- deployed_2h·W·slot·uncapped: `quick35_t1` -0.0199 ± 0.0166 (n 626, disc 414, share+ 0.37)
- deployed_2h·W·slot·uncapped: `quick40_t1` -0.0206 ± 0.0180 (n 626, disc 416, share+ 0.41)
- deployed_2h·W·slot·uncapped: `35_60` -0.0113 ± 0.0104 (n 626, disc 292, share+ 0.43)
- deployed_2h·W·slot·cap2: `20x5` -0.0070 ± 0.0065 (n 626, disc 393, share+ 0.42)
- deployed_2h·C·since·uncapped: `hold5` -0.0479 ± 0.0407 (n 186, disc 96, share+ 0.23)
- deployed_2h·C·since·uncapped: `hold6` -0.0473 ± 0.0386 (n 186, disc 94, share+ 0.24)
- deployed_2h·C·since·uncapped: `hold7` -0.0468 ± 0.0428 (n 186, disc 92, share+ 0.24)
- deployed_2h·C·since·cap1: `hold7` -0.0122 ± 0.0100 (n 186, disc 92, share+ 0.61)
- deployed_2h·C·since·cap1: `dump_h30` -0.0072 ± 0.0072 (n 186, disc 88, share+ 0.59)
- deployed_2h·C·since·cap1: `40late` -0.0216 ± 0.0147 (n 186, disc 141, share+ 0.41)
- deployed_2h·C·since·cap2: `hold6` -0.0136 ± 0.0093 (n 186, disc 94, share+ 0.57)
- deployed_2h·C·since·cap2: `hold7` -0.0169 ± 0.0101 (n 186, disc 92, share+ 0.54)
- deployed_2h·C·since·cap2: `dump_h30` -0.0119 ± 0.0085 (n 186, disc 88, share+ 0.61)
- deployed_2h·C·since·cap2: `40late` -0.0262 ± 0.0252 (n 186, disc 141, share+ 0.38)
- deployed_2h·C·slot·uncapped: `hold6` -0.0082 ± 0.0056 (n 186, disc 40, share+ 0.45)
- deployed_2h·C·slot·uncapped: `hold7` -0.0137 ± 0.0125 (n 186, disc 46, share+ 0.30)
- deployed_2h·C·slot·uncapped: `quick35_t0` -0.0312 ± 0.0261 (n 186, disc 57, share+ 0.23)
- deployed_2h·C·slot·uncapped: `40_30` -0.0144 ± 0.0143 (n 186, disc 85, share+ 0.34)
- split·W·since·cap1: `quick35_t1` -0.0085 ± 0.0070 (n 3121, disc 2042, share+ 0.42)
- split·W·since·cap1: `quick40_t1` -0.0085 ± 0.0070 (n 3121, disc 2027, share+ 0.44)
- split·W·since·cap2: `quick35_t1` -0.0104 ± 0.0100 (n 3121, disc 2042, share+ 0.39)
- split·W·slot·cap1: `quick35_t1` -0.0071 ± 0.0067 (n 3121, disc 1892, share+ 0.43)
- split·C·since·cap1: `hold5` -0.0085 ± 0.0054 (n 223, disc 128, share+ 0.72)
- split·C·since·cap1: `hold7` -0.0093 ± 0.0084 (n 223, disc 121, share+ 0.73)
- split·C·since·cap1: `quick40_t1` -0.0179 ± 0.0169 (n 223, disc 164, share+ 0.35)
- split·C·since·cap1: `40late` -0.0114 ± 0.0105 (n 223, disc 160, share+ 0.49)
- split·C·since·cap2: `hold5` -0.0090 ± 0.0080 (n 223, disc 128, share+ 0.69)
- split·C·since·cap2: `hold6` -0.0097 ± 0.0067 (n 223, disc 122, share+ 0.69)
- split·C·since·cap2: `hold7` -0.0112 ± 0.0083 (n 223, disc 121, share+ 0.67)
- split·C·since·cap2: `dump_h30` -0.0114 ± 0.0097 (n 223, disc 122, share+ 0.72)
- split·C·slot·uncapped: `quick35_t0` -0.0238 ± 0.0200 (n 223, disc 51, share+ 0.24)
- split·C·slot·uncapped: `quick35_t1` -0.0275 ± 0.0268 (n 223, disc 147, share+ 0.33)
- split·C·slot·uncapped: `quick40_t1` -0.0263 ± 0.0250 (n 223, disc 153, share+ 0.32)
- split·C·slot·uncapped: `dump_h30` -0.0081 ± 0.0073 (n 223, disc 34, share+ 0.44)
- split·C·slot·uncapped: `40_30` -0.0097 ± 0.0096 (n 223, disc 72, share+ 0.36)
- split·C·slot·cap2: `quick35_t0` -0.0182 ± 0.0174 (n 223, disc 51, share+ 0.29)

## Data actually used

- Rows files (22): `triggers_20260913T141420Z.jsonl.gz` … `triggers_20260914T120809Z.jsonl`; tails files (21): `tails_20260913T145944Z.jsonl.gz` … `tails_20260914T120810Z.jsonl`. The last rows and tails files were still being written by the scorer; they were read to their size at scan time (rows 9,926,292 B, tails 5,010,964 B) and a truncated final line is counted (`rows_bad_json_lines` 0, `tails_bad_json_lines` 0).
- Row lines read in the scan: 174,255; in scope (pump_curve, SOL, not holder-reward, sim present): 68,116; with a joinable tail: **64,958** (join rate 95.4%); in scope but no tail: 3,158 (of which inside the hibernation window 13; the rest are rows before the first tail, the last ~36 s of the live file, and broken/voided tails).
- Excluded: venue ≠ pump_curve 72,861; non-SOL quote 0; holder-reward 33,278; null sim 0.
- Tail lines: 167,961; pump-curve tails 96,700 (with a completion slot inside the window 1,056); bad header 0; bad vector length 0; duplicate keys 0; duplicate row keys 0.
- In-scope joinable slot range 446731572–446973992; median (the split boundary): **446819264**; trigger time span 1789311554–1789388076 (unix s).
- Universe rows replayed: **4,566** — by universe×lane: deployed_2h_C 186, deployed_2h_W 626, deployed_C 364, deployed_W 1306, split_C 223, split_W 3121; distinct mints: deployed_2h_C 186, deployed_2h_W 301, deployed_C 364, deployed_W 609, split_C 223, split_W 695; distinct wallets/creators: deployed_2h_C 44, deployed_2h_W 165, deployed_C 63, deployed_W 220, split_C 18, split_W 244.
- Universe rows whose tail never arrived in these files: 87 (of which in the hibernation window 1); tails with no pending universe row 164,399 (non-universe rows, expected).
- Joined universe rows with a completion slot inside 0..90: 22 (within 0..20: 10; by universe×lane: deployed_2h_W 7, deployed_W 11, split_W 12). Sales at or after it are priced on the frozen final reserves, as the reference does; the `postc` column counts trades with such a sale in either arm and `diff_strict` re-books them as stranded. Rows with a zero-reserve slot: 0. Fill impossible (no tokens): 0. Rows past their cluster's expected count: 8; mint partials folded at the end: 0.
- Deployed follow list: `generated_at` 2026-09-14T12:04:27Z at slot 446972030 (the snapshot embedded in scan.json); split universe: registry ∪ archive (3,094 entries, 2,175 archive lines), registered before the median, ≥ 5 distinct MINTS on triggers after it — unregistered second-half wallets 7945, creators 1313; registered after the median: wallets 59, creators 5; below the mint floor: wallets 833, creators 48; members: wallets 244, creators 18.
- **Three universes.** `deployed` = the live follow list on every joinable row (what the user asked for; **circular**: the list was selected on these very rows). `deployed_2h` = the same list on second-half rows only (the like-for-like row set for the split universe, so that universe selection is not confounded with time period). `split` = wallets/creators registered before the median slot, scored on second-half rows only, ≥ 5 second-half mints (out of sample for the registration, still in-sample for the row set).

## Biases carried by every figure

- **Tails cover ~21 h of the rows' ~5 days** (tails began 2026-09-13 14:59:44 UTC; this pass ends at the scan time) and a *later* slice, so regime drift between the row-only and tail eras is uncontrolled.
- **Broken tails (~1%) and gap-voided tails are absent**, not zero: a row without a tail is one whose later slots were not fully observed. The 2026-09-14 01:24–02:54 UTC hibernation voided a block of tails (slots 446850342–446867724).
- **The study is still running** (stop 2026-09-16 17:52 UTC): this is an interim look on partial data, and the live follow list keeps being rewritten by the scorer (the snapshot used is named above).
- **Completion.** A sale at or after a coin's `complete_slot` is priced on the tail's frozen final reserves — the reference simulators' convention (`curve.rs:1644-1663` refuses a sale only when the pool cannot hold the position; `tail.rs:326-330` holds vs/vt at the final state). Migration to PumpSwap is not modelled, so this values stranded tokens at the completion price. The opposite convention (tokens worthless at completion) is `diff_strict`; it biases *against* the arm that holds longer, i.e. against the skip, on exactly the strongest trades. Both are printed; `postc` says how many trades it touches.
- **Flow windows.** `since` nets the flow from the slot after the previous landed sale (first sale: from slot 1) through the slot decided — the target's form; once positive it can stay positive after buying has faded, so the uncapped `since` arm holds to slot 90 on the `cens` share of trades. `slot` nets only the slot being decided. The 90-slot clamp censors both (`cens`).
- **The all-wallet flow sits on the row's sol6 grid** (`buys_all_k`, `sells_all_k` are lamports rounded to 1e-6 SOL, `recorder.rs:1156`, the same grid the live engine reads, `exit_engine.rs` header); a net flow within ~1e-6 SOL of zero can round to the other sign of the exact lamport net. The `net_lam_k` arm is integer lamports and exact.
- **The price test is exact**: `10·vs_k·vt_ref ≥ 11·vs_ref·vt_k` on the stored integer reserves, the integer form of `price_end_k ≥ 1.10 × price_end_ref` (`price_end_k` is `vs/vt` by definition, `curve.rs:259-265`, `:1432`, `tail.rs:242`).
- The base schedules are the blueprint's **p50 offsets** (half slots rounded half up), not the target's adaptive checkpoints; the dump checkpoint's continuation (TWAP or hold-then-30/30/rest) is our pairing of two blueprint-documented schedules, since the blueprint does not say which follows a passed checkpoint.
- Quick-family chunks at T+0 are never skipped (there is no slot before the fill and slot 0's flow includes trades ahead of our fill), and the first chunk's price reference is held while it is deferred (`exit_engine.rs` module header and `:665-672`, the pinned interpretation).
- **Standard errors** are CR1, clustered two-way on the tracked wallet/creator and the coin (mint): `V = V_mint + V_wallet − V_pair`; when that is not positive the larger one-way variance is used, and with a single wallet in the cell the mint SE stands alone. The one-way mint and wallet SEs are printed beside it. Cells with few wallets (tier cuts) are where the wallet clustering widens the most.

## Headline: the difference the skip makes, per family (faithful base, position 1, tier = all, all-wallet flow)

Columns: base P&L/SOL, base+skip P&L/SOL, **diff** ± 2 two-way clustered SE, then the one-way ±2SE on mint / on wallet, n, clusters (mints / wallets), win rates, skip-fire rate (share of scheduled chunks postponed at least once), discordant trades, share of discordant trades with a positive diff, diff p10/p50/p90 and sd among discordant trades, censored trades, trades with a post-completion sale, and the diff under the strict completion convention. `prov` = fewer than 30 discordant trades (not ranked). `sep0` = the diff is separated from zero at 2 two-way SEs (+ / −).

### deployed · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0979 | +0.0841 | **-0.0138** | 0.0129 | 0.0108 | 0.0124 | 1306 | 609/220 | 0.78 | 0.64 | 0.54 | 704 | 0.22 | -0.2225 | -0.0475 | +0.1875 | 0.1824 | 186 | 2 | -0.0164 | sep0− |
| hold5 | +0.0993 | +0.0884 | **-0.0110** | 0.0150 | 0.0135 | 0.0142 | 1306 | 609/220 | 0.77 | 0.60 | 0.61 | 792 | 0.27 | -0.2375 | -0.0475 | +0.2325 | 0.2194 | 258 | 4 | -0.0141 |  |
| hold6 | +0.0987 | +0.0874 | **-0.0112** | 0.0148 | 0.0135 | 0.0139 | 1306 | 609/220 | 0.75 | 0.60 | 0.61 | 796 | 0.28 | -0.2375 | -0.0475 | +0.2325 | 0.2186 | 266 | 3 | -0.0128 |  |
| hold7 | +0.0972 | +0.0868 | **-0.0104** | 0.0143 | 0.0133 | 0.0137 | 1306 | 609/220 | 0.75 | 0.59 | 0.60 | 779 | 0.29 | -0.2425 | -0.0525 | +0.2375 | 0.2193 | 275 | 5 | -0.0150 |  |
| quick35_t0 | +0.0862 | +0.0775 | **-0.0087** | 0.0104 | 0.0101 | 0.0092 | 1306 | 609/220 | 0.74 | 0.61 | 0.28 | 741 | 0.32 | -0.2025 | -0.0375 | +0.1825 | 0.1549 | 322 | 7 | -0.0136 |  |
| quick40_t0 | +0.0856 | +0.0788 | **-0.0068** | 0.0096 | 0.0091 | 0.0087 | 1306 | 609/220 | 0.73 | 0.62 | 0.28 | 744 | 0.33 | -0.1825 | -0.0325 | +0.1675 | 0.1427 | 331 | 7 | -0.0104 |  |
| quick35_t1 | +0.0941 | +0.0807 | **-0.0134** | 0.0172 | 0.0155 | 0.0152 | 1306 | 609/220 | 0.75 | 0.56 | 0.50 | 982 | 0.32 | -0.2475 | -0.0475 | +0.2475 | 0.2324 | 449 | 10 | -0.0223 |  |
| quick40_t1 | +0.0945 | +0.0817 | **-0.0129** | 0.0170 | 0.0152 | 0.0153 | 1306 | 609/220 | 0.75 | 0.56 | 0.50 | 986 | 0.32 | -0.2525 | -0.0475 | +0.2475 | 0.2277 | 481 | 10 | -0.0205 |  |
| dump_twap | +0.0875 | +0.0854 | **-0.0021** | 0.0135 | 0.0134 | 0.0122 | 1306 | 609/220 | 0.72 | 0.56 | 0.48 | 902 | 0.34 | -0.2025 | -0.0325 | +0.2075 | 0.2095 | 558 | 8 | -0.0077 |  |
| dump_h30 | +0.0864 | +0.0850 | **-0.0014** | 0.0140 | 0.0140 | 0.0126 | 1306 | 609/220 | 0.71 | 0.56 | 0.51 | 852 | 0.34 | -0.2125 | -0.0375 | +0.2325 | 0.2209 | 445 | 8 | -0.0077 |  |
| twap | +0.0831 | +0.0831 | **+0.0000** | 0.0148 | 0.0145 | 0.0122 | 1306 | 609/220 | 0.65 | 0.55 | 0.41 | 1228 | 0.41 | -0.1825 | -0.0175 | +0.1725 | 0.2064 | 1090 | 11 | -0.0064 |  |
| 40late | +0.0888 | +0.0848 | **-0.0040** | 0.0176 | 0.0169 | 0.0143 | 1306 | 609/220 | 0.69 | 0.55 | 0.45 | 1167 | 0.36 | -0.2075 | -0.0275 | +0.2125 | 0.2315 | 791 | 11 | -0.0116 |  |
| 20x5 | +0.0830 | +0.0859 | **+0.0029** | 0.0170 | 0.0166 | 0.0139 | 1306 | 609/220 | 0.65 | 0.55 | 0.42 | 1189 | 0.41 | -0.2025 | -0.0175 | +0.1975 | 0.2309 | 919 | 11 | -0.0041 |  |
| 17x5_15 | +0.0821 | +0.0870 | **+0.0048** | 0.0142 | 0.0142 | 0.0117 | 1306 | 609/220 | 0.62 | 0.55 | 0.40 | 1202 | 0.43 | -0.1675 | -0.0075 | +0.1825 | 0.2028 | 1044 | 11 | -0.0003 |  |
| 35_60 | +0.0852 | +0.0769 | **-0.0083** | 0.0103 | 0.0097 | 0.0093 | 1306 | 609/220 | 0.73 | 0.60 | 0.32 | 981 | 0.33 | -0.1575 | -0.0125 | +0.1275 | 0.1507 | 534 | 10 | -0.0122 |  |
| 40_30 | +0.0824 | +0.0793 | **-0.0031** | 0.0107 | 0.0102 | 0.0089 | 1306 | 609/220 | 0.71 | 0.60 | 0.31 | 949 | 0.36 | -0.1375 | -0.0175 | +0.1325 | 0.1415 | 537 | 11 | -0.0076 |  |
| late60 | +0.0911 | +0.0821 | **-0.0090** | 0.0162 | 0.0153 | 0.0142 | 1306 | 609/220 | 0.71 | 0.55 | 0.50 | 968 | 0.33 | -0.2475 | -0.0325 | +0.2175 | 0.2244 | 479 | 10 | -0.0154 |  |
| 35_30_30 | +0.0793 | +0.0791 | **-0.0002** | 0.0111 | 0.0111 | 0.0088 | 1306 | 609/220 | 0.68 | 0.58 | 0.31 | 1069 | 0.40 | -0.1375 | -0.0075 | +0.1325 | 0.1514 | 770 | 11 | -0.0047 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 18 of 18 ranked families; means inside the set span -0.0138 … +0.0048.


### deployed · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0979 | +0.1014 | **+0.0035** | 0.0026 | 0.0025 | 0.0024 | 1306 | 609/220 | 0.78 | 0.78 | 0.54 | 704 | 0.81 | -0.0225 | +0.0025 | +0.0375 | 0.0410 | 0 | 1 | +0.0024 | sep0+ |
| hold5 | +0.0993 | +0.0992 | **-0.0001** | 0.0029 | 0.0026 | 0.0028 | 1306 | 609/220 | 0.77 | 0.76 | 0.61 | 792 | 0.79 | -0.0325 | +0.0025 | +0.0225 | 0.0438 | 0 | 2 | -0.0001 |  |
| hold6 | +0.0987 | +0.0976 | **-0.0011** | 0.0024 | 0.0024 | 0.0022 | 1306 | 609/220 | 0.75 | 0.75 | 0.61 | 796 | 0.79 | -0.0275 | +0.0025 | +0.0225 | 0.0405 | 0 | 2 | -0.0011 |  |
| hold7 | +0.0972 | +0.0965 | **-0.0008** | 0.0025 | 0.0025 | 0.0023 | 1306 | 609/220 | 0.75 | 0.74 | 0.60 | 779 | 0.79 | -0.0275 | +0.0025 | +0.0175 | 0.0419 | 0 | 2 | -0.0008 |  |
| quick35_t0 | +0.0862 | +0.0796 | **-0.0067** | 0.0055 | 0.0050 | 0.0050 | 1306 | 609/220 | 0.74 | 0.70 | 0.28 | 741 | 0.52 | -0.1225 | +0.0025 | +0.0775 | 0.0791 | 0 | 5 | -0.0096 | sep0− |
| quick40_t0 | +0.0856 | +0.0811 | **-0.0045** | 0.0048 | 0.0045 | 0.0046 | 1306 | 609/220 | 0.73 | 0.69 | 0.28 | 744 | 0.51 | -0.1125 | +0.0025 | +0.0725 | 0.0752 | 0 | 5 | -0.0063 |  |
| quick35_t1 | +0.0941 | +0.0882 | **-0.0059** | 0.0080 | 0.0069 | 0.0072 | 1306 | 609/220 | 0.75 | 0.69 | 0.49 | 982 | 0.47 | -0.1275 | -0.0025 | +0.1025 | 0.1058 | 0 | 5 | -0.0097 |  |
| quick40_t1 | +0.0945 | +0.0867 | **-0.0078** | 0.0075 | 0.0067 | 0.0070 | 1306 | 609/220 | 0.75 | 0.69 | 0.49 | 986 | 0.47 | -0.1325 | -0.0025 | +0.1025 | 0.1055 | 0 | 7 | -0.0121 | sep0− |
| dump_twap | +0.0875 | +0.0847 | **-0.0028** | 0.0037 | 0.0038 | 0.0033 | 1306 | 609/220 | 0.72 | 0.69 | 0.44 | 902 | 0.62 | -0.0625 | +0.0025 | +0.0425 | 0.0611 | 117 | 6 | -0.0041 |  |
| dump_h30 | +0.0864 | +0.0834 | **-0.0030** | 0.0043 | 0.0043 | 0.0042 | 1306 | 609/220 | 0.71 | 0.69 | 0.48 | 852 | 0.64 | -0.0775 | +0.0025 | +0.0475 | 0.0764 | 0 | 6 | -0.0049 |  |
| twap | +0.0831 | +0.0826 | **-0.0004** | 0.0061 | 0.0058 | 0.0051 | 1306 | 609/220 | 0.65 | 0.61 | 0.41 | 1228 | 0.44 | -0.0725 | -0.0025 | +0.0775 | 0.0829 | 312 | 11 | -0.0038 |  |
| 40late | +0.0888 | +0.0860 | **-0.0028** | 0.0057 | 0.0045 | 0.0052 | 1306 | 609/220 | 0.69 | 0.66 | 0.44 | 1167 | 0.46 | -0.0775 | -0.0025 | +0.0675 | 0.0683 | 0 | 9 | -0.0053 |  |
| 20x5 | +0.0830 | +0.0833 | **+0.0003** | 0.0063 | 0.0059 | 0.0052 | 1306 | 609/220 | 0.65 | 0.62 | 0.41 | 1189 | 0.45 | -0.0775 | -0.0025 | +0.0725 | 0.0835 | 0 | 10 | -0.0029 |  |
| 17x5_15 | +0.0821 | +0.0838 | **+0.0017** | 0.0063 | 0.0061 | 0.0051 | 1306 | 609/220 | 0.62 | 0.59 | 0.39 | 1202 | 0.45 | -0.0725 | -0.0025 | +0.0825 | 0.0845 | 290 | 11 | -0.0007 |  |
| 35_60 | +0.0852 | +0.0815 | **-0.0037** | 0.0048 | 0.0042 | 0.0044 | 1306 | 609/220 | 0.73 | 0.70 | 0.32 | 981 | 0.51 | -0.0725 | +0.0025 | +0.0525 | 0.0671 | 0 | 5 | -0.0054 |  |
| 40_30 | +0.0824 | +0.0793 | **-0.0031** | 0.0031 | 0.0030 | 0.0028 | 1306 | 609/220 | 0.71 | 0.67 | 0.32 | 949 | 0.47 | -0.0575 | -0.0025 | +0.0525 | 0.0465 | 0 | 7 | -0.0042 |  |
| late60 | +0.0911 | +0.0874 | **-0.0036** | 0.0048 | 0.0040 | 0.0046 | 1306 | 609/220 | 0.71 | 0.68 | 0.48 | 968 | 0.54 | -0.0825 | +0.0025 | +0.0575 | 0.0672 | 0 | 5 | -0.0054 |  |
| 35_30_30 | +0.0793 | +0.0786 | **-0.0007** | 0.0035 | 0.0035 | 0.0031 | 1306 | 609/220 | 0.68 | 0.65 | 0.33 | 1069 | 0.49 | -0.0625 | -0.0025 | +0.0475 | 0.0559 | 0 | 10 | -0.0021 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, twap, 20x5, 17x5_15, 35_30_30} — 6 of 18 ranked families; means inside the set span -0.0007 … +0.0035.


### deployed · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0979 | +0.1008 | **+0.0029** | 0.0039 | 0.0037 | 0.0037 | 1306 | 609/220 | 0.78 | 0.77 | 0.54 | 704 | 0.71 | -0.0525 | +0.0025 | +0.0575 | 0.0642 | 0 | 2 | +0.0003 |  |
| hold5 | +0.0993 | +0.0986 | **-0.0007** | 0.0042 | 0.0039 | 0.0040 | 1306 | 609/220 | 0.77 | 0.76 | 0.61 | 792 | 0.69 | -0.0525 | +0.0025 | +0.0525 | 0.0621 | 0 | 2 | -0.0007 |  |
| hold6 | +0.0987 | +0.0965 | **-0.0022** | 0.0038 | 0.0035 | 0.0035 | 1306 | 609/220 | 0.75 | 0.74 | 0.61 | 796 | 0.71 | -0.0475 | +0.0025 | +0.0425 | 0.0576 | 0 | 2 | -0.0022 |  |
| hold7 | +0.0972 | +0.0963 | **-0.0009** | 0.0035 | 0.0033 | 0.0032 | 1306 | 609/220 | 0.75 | 0.73 | 0.60 | 779 | 0.72 | -0.0575 | +0.0025 | +0.0425 | 0.0562 | 0 | 2 | -0.0009 |  |
| quick35_t0 | +0.0862 | +0.0782 | **-0.0081** | 0.0066 | 0.0062 | 0.0062 | 1306 | 609/220 | 0.74 | 0.67 | 0.28 | 741 | 0.45 | -0.1525 | -0.0075 | +0.1125 | 0.1029 | 0 | 5 | -0.0110 | sep0− |
| quick40_t0 | +0.0856 | +0.0791 | **-0.0065** | 0.0060 | 0.0055 | 0.0057 | 1306 | 609/220 | 0.73 | 0.67 | 0.28 | 744 | 0.45 | -0.1425 | -0.0075 | +0.1075 | 0.0938 | 0 | 5 | -0.0083 | sep0− |
| quick35_t1 | +0.0941 | +0.0826 | **-0.0114** | 0.0111 | 0.0094 | 0.0102 | 1306 | 609/220 | 0.75 | 0.63 | 0.49 | 982 | 0.41 | -0.1825 | -0.0175 | +0.1575 | 0.1463 | 0 | 8 | -0.0179 | sep0− |
| quick40_t1 | +0.0945 | +0.0809 | **-0.0136** | 0.0111 | 0.0094 | 0.0102 | 1306 | 609/220 | 0.75 | 0.63 | 0.49 | 986 | 0.40 | -0.1825 | -0.0175 | +0.1425 | 0.1469 | 0 | 8 | -0.0188 | sep0− |
| dump_twap | +0.0875 | +0.0822 | **-0.0053** | 0.0054 | 0.0055 | 0.0047 | 1306 | 609/220 | 0.72 | 0.69 | 0.42 | 902 | 0.55 | -0.1025 | +0.0025 | +0.0625 | 0.0878 | 307 | 6 | -0.0073 |  |
| dump_h30 | +0.0864 | +0.0818 | **-0.0046** | 0.0066 | 0.0066 | 0.0059 | 1306 | 609/220 | 0.71 | 0.68 | 0.49 | 852 | 0.58 | -0.1175 | +0.0025 | +0.0725 | 0.1058 | 25 | 6 | -0.0073 |  |
| twap | +0.0831 | +0.0826 | **-0.0005** | 0.0086 | 0.0084 | 0.0072 | 1306 | 609/220 | 0.65 | 0.59 | 0.38 | 1228 | 0.42 | -0.1175 | -0.0075 | +0.1025 | 0.1207 | 825 | 11 | -0.0055 |  |
| 40late | +0.0888 | +0.0852 | **-0.0036** | 0.0091 | 0.0076 | 0.0079 | 1306 | 609/220 | 0.69 | 0.63 | 0.44 | 1167 | 0.43 | -0.1075 | -0.0075 | +0.1025 | 0.1078 | 0 | 10 | -0.0074 |  |
| 20x5 | +0.0830 | +0.0835 | **+0.0005** | 0.0094 | 0.0092 | 0.0080 | 1306 | 609/220 | 0.65 | 0.59 | 0.40 | 1189 | 0.44 | -0.1125 | -0.0075 | +0.1025 | 0.1332 | 109 | 11 | -0.0042 |  |
| 17x5_15 | +0.0821 | +0.0853 | **+0.0032** | 0.0092 | 0.0093 | 0.0074 | 1306 | 609/220 | 0.62 | 0.59 | 0.37 | 1202 | 0.44 | -0.1125 | -0.0025 | +0.1175 | 0.1310 | 816 | 11 | -0.0006 |  |
| 35_60 | +0.0852 | +0.0786 | **-0.0066** | 0.0058 | 0.0052 | 0.0054 | 1306 | 609/220 | 0.73 | 0.67 | 0.33 | 981 | 0.47 | -0.1125 | -0.0025 | +0.0675 | 0.0843 | 0 | 8 | -0.0086 | sep0− |
| 40_30 | +0.0824 | +0.0797 | **-0.0027** | 0.0051 | 0.0048 | 0.0044 | 1306 | 609/220 | 0.71 | 0.66 | 0.32 | 949 | 0.46 | -0.0875 | -0.0025 | +0.0775 | 0.0742 | 0 | 8 | -0.0050 |  |
| late60 | +0.0911 | +0.0840 | **-0.0070** | 0.0064 | 0.0061 | 0.0061 | 1306 | 609/220 | 0.71 | 0.66 | 0.48 | 968 | 0.47 | -0.1225 | -0.0025 | +0.0975 | 0.1009 | 0 | 5 | -0.0088 | sep0− |
| 35_30_30 | +0.0793 | +0.0783 | **-0.0010** | 0.0062 | 0.0063 | 0.0051 | 1306 | 609/220 | 0.68 | 0.63 | 0.33 | 1069 | 0.46 | -0.0925 | -0.0025 | +0.0875 | 0.0922 | 61 | 11 | -0.0036 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 16 of 18 ranked families; means inside the set span -0.0081 … +0.0032.


### deployed · lane W · faithful (no protection) · flow all-wallet · window slot · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0979 | +0.0918 | **-0.0061** | 0.0078 | 0.0066 | 0.0077 | 1306 | 609/220 | 0.78 | 0.75 | 0.54 | 704 | 0.65 | -0.1075 | +0.0025 | +0.0375 | 0.1131 | 41 | 2 | -0.0087 |  |
| hold5 | +0.0993 | +0.1009 | **+0.0015** | 0.0057 | 0.0057 | 0.0049 | 1306 | 609/220 | 0.77 | 0.76 | 0.28 | 366 | 0.59 | -0.0875 | +0.0025 | +0.0475 | 0.0889 | 15 | 4 | -0.0018 |  |
| hold6 | +0.0987 | +0.1001 | **+0.0015** | 0.0049 | 0.0046 | 0.0048 | 1306 | 609/220 | 0.75 | 0.75 | 0.25 | 330 | 0.58 | -0.0775 | +0.0025 | +0.0375 | 0.0841 | 13 | 4 | -0.0015 |  |
| hold7 | +0.0972 | +0.0993 | **+0.0020** | 0.0053 | 0.0050 | 0.0048 | 1306 | 609/220 | 0.75 | 0.74 | 0.24 | 308 | 0.61 | -0.0575 | +0.0025 | +0.0375 | 0.0802 | 10 | 5 | -0.0025 |  |
| quick35_t0 | +0.0862 | +0.0797 | **-0.0066** | 0.0083 | 0.0071 | 0.0080 | 1306 | 609/220 | 0.74 | 0.68 | 0.17 | 449 | 0.37 | -0.2175 | -0.0275 | +0.1375 | 0.1195 | 120 | 7 | -0.0115 |  |
| quick40_t0 | +0.0856 | +0.0819 | **-0.0037** | 0.0093 | 0.0083 | 0.0087 | 1306 | 609/220 | 0.73 | 0.68 | 0.18 | 476 | 0.36 | -0.1925 | -0.0275 | +0.1575 | 0.1238 | 133 | 6 | -0.0064 |  |
| quick35_t1 | +0.0941 | +0.0817 | **-0.0124** | 0.0136 | 0.0119 | 0.0126 | 1306 | 609/220 | 0.75 | 0.65 | 0.42 | 892 | 0.37 | -0.2075 | -0.0175 | +0.1125 | 0.1849 | 173 | 8 | -0.0193 |  |
| quick40_t1 | +0.0945 | +0.0819 | **-0.0127** | 0.0164 | 0.0140 | 0.0150 | 1306 | 609/220 | 0.75 | 0.64 | 0.42 | 898 | 0.38 | -0.2175 | -0.0225 | +0.1275 | 0.2051 | 184 | 10 | -0.0201 |  |
| dump_twap | +0.0875 | +0.0864 | **-0.0011** | 0.0077 | 0.0072 | 0.0067 | 1306 | 609/220 | 0.72 | 0.70 | 0.24 | 553 | 0.49 | -0.1325 | -0.0025 | +0.0775 | 0.1114 | 221 | 8 | -0.0065 |  |
| dump_h30 | +0.0864 | +0.0821 | **-0.0043** | 0.0078 | 0.0072 | 0.0072 | 1306 | 609/220 | 0.71 | 0.69 | 0.26 | 470 | 0.49 | -0.1525 | -0.0025 | +0.0875 | 0.1159 | 98 | 8 | -0.0103 |  |
| twap | +0.0831 | +0.0833 | **+0.0002** | 0.0099 | 0.0099 | 0.0083 | 1306 | 609/220 | 0.65 | 0.61 | 0.22 | 925 | 0.42 | -0.1325 | -0.0025 | +0.1125 | 0.1398 | 532 | 11 | -0.0045 |  |
| 40late | +0.0888 | +0.0902 | **+0.0014** | 0.0108 | 0.0107 | 0.0091 | 1306 | 609/220 | 0.69 | 0.67 | 0.24 | 835 | 0.39 | -0.1275 | -0.0075 | +0.0975 | 0.1481 | 245 | 11 | -0.0045 |  |
| 20x5 | +0.0830 | +0.0844 | **+0.0014** | 0.0119 | 0.0120 | 0.0097 | 1306 | 609/220 | 0.65 | 0.60 | 0.23 | 872 | 0.42 | -0.1525 | -0.0075 | +0.1225 | 0.1652 | 315 | 11 | -0.0054 |  |
| 17x5_15 | +0.0821 | +0.0840 | **+0.0019** | 0.0095 | 0.0097 | 0.0079 | 1306 | 609/220 | 0.62 | 0.60 | 0.20 | 882 | 0.41 | -0.1225 | -0.0075 | +0.1275 | 0.1408 | 491 | 11 | -0.0029 |  |
| 35_60 | +0.0852 | +0.0817 | **-0.0035** | 0.0094 | 0.0085 | 0.0089 | 1306 | 609/220 | 0.73 | 0.68 | 0.20 | 663 | 0.40 | -0.1625 | -0.0075 | +0.0975 | 0.1283 | 198 | 9 | -0.0064 |  |
| 40_30 | +0.0824 | +0.0804 | **-0.0020** | 0.0095 | 0.0084 | 0.0083 | 1306 | 609/220 | 0.71 | 0.66 | 0.21 | 684 | 0.36 | -0.1375 | -0.0125 | +0.1175 | 0.1175 | 209 | 11 | -0.0061 |  |
| late60 | +0.0911 | +0.0928 | **+0.0018** | 0.0116 | 0.0104 | 0.0106 | 1306 | 609/220 | 0.71 | 0.68 | 0.24 | 519 | 0.42 | -0.1475 | -0.0075 | +0.0875 | 0.1436 | 71 | 9 | -0.0021 |  |
| 35_30_30 | +0.0793 | +0.0800 | **+0.0006** | 0.0096 | 0.0093 | 0.0081 | 1306 | 609/220 | 0.68 | 0.64 | 0.21 | 794 | 0.41 | -0.1225 | -0.0075 | +0.1325 | 0.1286 | 362 | 11 | -0.0033 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 18 of 18 ranked families; means inside the set span -0.0127 … +0.0020.


### deployed · lane W · faithful (no protection) · flow all-wallet · window slot · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0979 | +0.1014 | **+0.0035** | 0.0026 | 0.0025 | 0.0024 | 1306 | 609/220 | 0.78 | 0.78 | 0.54 | 704 | 0.81 | -0.0225 | +0.0025 | +0.0375 | 0.0410 | 0 | 1 | +0.0024 | sep0+ |
| hold5 | +0.0993 | +0.0997 | **+0.0004** | 0.0022 | 0.0022 | 0.0022 | 1306 | 609/220 | 0.77 | 0.76 | 0.28 | 366 | 0.71 | -0.0575 | +0.0025 | +0.0575 | 0.0393 | 0 | 2 | +0.0004 |  |
| hold6 | +0.0987 | +0.0990 | **+0.0003** | 0.0019 | 0.0019 | 0.0017 | 1306 | 609/220 | 0.75 | 0.75 | 0.25 | 330 | 0.70 | -0.0425 | +0.0025 | +0.0475 | 0.0309 | 0 | 2 | +0.0003 |  |
| hold7 | +0.0972 | +0.0986 | **+0.0013** | 0.0017 | 0.0016 | 0.0016 | 1306 | 609/220 | 0.75 | 0.75 | 0.24 | 308 | 0.71 | -0.0375 | +0.0025 | +0.0425 | 0.0260 | 0 | 2 | +0.0013 |  |
| quick35_t0 | +0.0862 | +0.0821 | **-0.0041** | 0.0051 | 0.0046 | 0.0045 | 1306 | 609/220 | 0.74 | 0.71 | 0.17 | 449 | 0.48 | -0.1325 | -0.0025 | +0.0825 | 0.0698 | 0 | 5 | -0.0071 |  |
| quick40_t0 | +0.0856 | +0.0833 | **-0.0023** | 0.0051 | 0.0044 | 0.0048 | 1306 | 609/220 | 0.73 | 0.70 | 0.18 | 476 | 0.48 | -0.1275 | -0.0025 | +0.1025 | 0.0711 | 0 | 5 | -0.0041 |  |
| quick35_t1 | +0.0941 | +0.0913 | **-0.0028** | 0.0074 | 0.0065 | 0.0067 | 1306 | 609/220 | 0.75 | 0.70 | 0.42 | 892 | 0.48 | -0.1275 | -0.0025 | +0.0975 | 0.1013 | 0 | 5 | -0.0066 |  |
| quick40_t1 | +0.0945 | +0.0890 | **-0.0055** | 0.0073 | 0.0064 | 0.0068 | 1306 | 609/220 | 0.75 | 0.70 | 0.42 | 898 | 0.48 | -0.1325 | -0.0025 | +0.1025 | 0.1024 | 0 | 7 | -0.0098 |  |
| dump_twap | +0.0875 | +0.0871 | **-0.0004** | 0.0031 | 0.0032 | 0.0029 | 1306 | 609/220 | 0.72 | 0.70 | 0.26 | 553 | 0.58 | -0.0725 | +0.0025 | +0.0575 | 0.0529 | 53 | 6 | -0.0015 |  |
| dump_h30 | +0.0864 | +0.0846 | **-0.0018** | 0.0031 | 0.0030 | 0.0032 | 1306 | 609/220 | 0.71 | 0.70 | 0.26 | 470 | 0.57 | -0.0975 | +0.0025 | +0.0675 | 0.0556 | 0 | 6 | -0.0037 |  |
| twap | +0.0831 | +0.0858 | **+0.0027** | 0.0045 | 0.0046 | 0.0039 | 1306 | 609/220 | 0.65 | 0.63 | 0.24 | 925 | 0.50 | -0.0625 | -0.0025 | +0.0675 | 0.0697 | 117 | 11 | -0.0001 |  |
| 40late | +0.0888 | +0.0888 | **+0.0000** | 0.0040 | 0.0037 | 0.0035 | 1306 | 609/220 | 0.69 | 0.69 | 0.26 | 835 | 0.49 | -0.0575 | -0.0025 | +0.0525 | 0.0544 | 0 | 9 | -0.0031 |  |
| 20x5 | +0.0830 | +0.0841 | **+0.0011** | 0.0045 | 0.0044 | 0.0042 | 1306 | 609/220 | 0.65 | 0.63 | 0.23 | 872 | 0.48 | -0.0675 | -0.0025 | +0.0675 | 0.0684 | 0 | 10 | -0.0021 |  |
| 17x5_15 | +0.0821 | +0.0847 | **+0.0026** | 0.0043 | 0.0045 | 0.0036 | 1306 | 609/220 | 0.62 | 0.61 | 0.22 | 882 | 0.47 | -0.0675 | -0.0025 | +0.0675 | 0.0676 | 82 | 11 | +0.0005 |  |
| 35_60 | +0.0852 | +0.0833 | **-0.0019** | 0.0051 | 0.0042 | 0.0048 | 1306 | 609/220 | 0.73 | 0.71 | 0.21 | 663 | 0.52 | -0.0925 | +0.0025 | +0.0625 | 0.0652 | 0 | 5 | -0.0036 |  |
| 40_30 | +0.0824 | +0.0806 | **-0.0018** | 0.0028 | 0.0028 | 0.0025 | 1306 | 609/220 | 0.71 | 0.69 | 0.21 | 684 | 0.48 | -0.0625 | -0.0025 | +0.0525 | 0.0426 | 0 | 7 | -0.0029 |  |
| late60 | +0.0911 | +0.0908 | **-0.0003** | 0.0040 | 0.0034 | 0.0039 | 1306 | 609/220 | 0.71 | 0.69 | 0.24 | 519 | 0.52 | -0.0775 | +0.0025 | +0.0625 | 0.0559 | 0 | 5 | -0.0020 |  |
| 35_30_30 | +0.0793 | +0.0785 | **-0.0008** | 0.0033 | 0.0031 | 0.0030 | 1306 | 609/220 | 0.68 | 0.67 | 0.22 | 794 | 0.49 | -0.0625 | -0.0025 | +0.0575 | 0.0472 | 0 | 9 | -0.0022 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t1, dump_twap, twap, 40late, 20x5, 17x5_15, 35_60, late60} — 12 of 18 ranked families; means inside the set span -0.0028 … +0.0035.


### deployed · lane W · faithful (no protection) · flow all-wallet · window slot · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0979 | +0.1016 | **+0.0037** | 0.0035 | 0.0035 | 0.0033 | 1306 | 609/220 | 0.78 | 0.77 | 0.54 | 704 | 0.76 | -0.0375 | +0.0025 | +0.0475 | 0.0590 | 0 | 2 | +0.0011 | sep0+ |
| hold5 | +0.0993 | +0.1003 | **+0.0010** | 0.0026 | 0.0027 | 0.0025 | 1306 | 609/220 | 0.77 | 0.77 | 0.28 | 366 | 0.65 | -0.0625 | +0.0025 | +0.0775 | 0.0458 | 0 | 2 | +0.0010 |  |
| hold6 | +0.0987 | +0.1000 | **+0.0014** | 0.0024 | 0.0024 | 0.0023 | 1306 | 609/220 | 0.75 | 0.76 | 0.25 | 330 | 0.66 | -0.0525 | +0.0025 | +0.0625 | 0.0393 | 0 | 2 | +0.0014 |  |
| hold7 | +0.0972 | +0.0992 | **+0.0019** | 0.0019 | 0.0018 | 0.0019 | 1306 | 609/220 | 0.75 | 0.75 | 0.24 | 308 | 0.68 | -0.0425 | +0.0025 | +0.0725 | 0.0324 | 0 | 2 | +0.0019 | sep0+ |
| quick35_t0 | +0.0862 | +0.0809 | **-0.0053** | 0.0060 | 0.0055 | 0.0054 | 1306 | 609/220 | 0.74 | 0.70 | 0.17 | 449 | 0.44 | -0.1625 | -0.0125 | +0.1125 | 0.0861 | 0 | 5 | -0.0083 |  |
| quick40_t0 | +0.0856 | +0.0827 | **-0.0029** | 0.0060 | 0.0054 | 0.0056 | 1306 | 609/220 | 0.73 | 0.69 | 0.18 | 476 | 0.46 | -0.1575 | -0.0075 | +0.1175 | 0.0845 | 0 | 5 | -0.0047 |  |
| quick35_t1 | +0.0941 | +0.0853 | **-0.0088** | 0.0099 | 0.0088 | 0.0087 | 1306 | 609/220 | 0.75 | 0.67 | 0.42 | 892 | 0.43 | -0.1575 | -0.0075 | +0.1275 | 0.1298 | 0 | 8 | -0.0153 |  |
| quick40_t1 | +0.0945 | +0.0836 | **-0.0109** | 0.0107 | 0.0092 | 0.0097 | 1306 | 609/220 | 0.75 | 0.67 | 0.42 | 898 | 0.44 | -0.1675 | -0.0075 | +0.1275 | 0.1407 | 0 | 9 | -0.0169 | sep0− |
| dump_twap | +0.0875 | +0.0866 | **-0.0009** | 0.0042 | 0.0043 | 0.0037 | 1306 | 609/220 | 0.72 | 0.70 | 0.25 | 553 | 0.52 | -0.0975 | +0.0025 | +0.0775 | 0.0685 | 128 | 6 | -0.0027 |  |
| dump_h30 | +0.0864 | +0.0836 | **-0.0028** | 0.0049 | 0.0046 | 0.0049 | 1306 | 609/220 | 0.71 | 0.70 | 0.26 | 470 | 0.54 | -0.1225 | +0.0025 | +0.0975 | 0.0807 | 3 | 6 | -0.0051 |  |
| twap | +0.0831 | +0.0858 | **+0.0027** | 0.0065 | 0.0066 | 0.0054 | 1306 | 609/220 | 0.65 | 0.62 | 0.22 | 925 | 0.46 | -0.0925 | -0.0025 | +0.0875 | 0.0930 | 287 | 11 | -0.0013 |  |
| 40late | +0.0888 | +0.0880 | **-0.0008** | 0.0055 | 0.0052 | 0.0049 | 1306 | 609/220 | 0.69 | 0.68 | 0.25 | 835 | 0.47 | -0.0775 | -0.0025 | +0.0725 | 0.0777 | 0 | 10 | -0.0050 |  |
| 20x5 | +0.0830 | +0.0843 | **+0.0013** | 0.0067 | 0.0069 | 0.0058 | 1306 | 609/220 | 0.65 | 0.62 | 0.24 | 872 | 0.45 | -0.0975 | -0.0025 | +0.0925 | 0.1014 | 22 | 11 | -0.0031 |  |
| 17x5_15 | +0.0821 | +0.0845 | **+0.0024** | 0.0071 | 0.0071 | 0.0057 | 1306 | 609/220 | 0.62 | 0.61 | 0.21 | 882 | 0.44 | -0.0925 | -0.0025 | +0.0975 | 0.0981 | 295 | 11 | -0.0009 |  |
| 35_60 | +0.0852 | +0.0822 | **-0.0030** | 0.0058 | 0.0049 | 0.0055 | 1306 | 609/220 | 0.73 | 0.70 | 0.21 | 663 | 0.49 | -0.1175 | -0.0025 | +0.0775 | 0.0778 | 0 | 9 | -0.0051 |  |
| 40_30 | +0.0824 | +0.0806 | **-0.0018** | 0.0046 | 0.0043 | 0.0040 | 1306 | 609/220 | 0.71 | 0.68 | 0.21 | 684 | 0.46 | -0.0875 | -0.0025 | +0.0825 | 0.0660 | 0 | 8 | -0.0041 |  |
| late60 | +0.0911 | +0.0910 | **-0.0001** | 0.0053 | 0.0048 | 0.0050 | 1306 | 609/220 | 0.71 | 0.69 | 0.24 | 519 | 0.50 | -0.1075 | -0.0025 | +0.0975 | 0.0766 | 0 | 5 | -0.0019 |  |
| 35_30_30 | +0.0793 | +0.0795 | **+0.0002** | 0.0053 | 0.0052 | 0.0044 | 1306 | 609/220 | 0.68 | 0.66 | 0.22 | 794 | 0.47 | -0.0925 | -0.0025 | +0.0925 | 0.0774 | 8 | 10 | -0.0023 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick40_t0, dump_twap, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 14 of 18 ranked families; means inside the set span -0.0030 … +0.0037.


### deployed · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0914 | +0.0554 | **-0.0360** | 0.0219 | 0.0190 | 0.0219 | 364 | 364/63 | 0.81 | 0.56 | 0.60 | 220 | 0.20 | -0.3025 | -0.0625 | +0.0675 | 0.1814 | 59 | 0 | -0.0360 | sep0− |
| hold5 | +0.0992 | +0.0389 | **-0.0603** | 0.0290 | 0.0215 | 0.0290 | 364 | 364/63 | 0.69 | 0.47 | 0.56 | 204 | 0.23 | -0.3575 | -0.0775 | +0.0825 | 0.2046 | 67 | 0 | -0.0603 | sep0− |
| hold6 | +0.0938 | +0.0360 | **-0.0577** | 0.0271 | 0.0210 | 0.0271 | 364 | 364/63 | 0.65 | 0.46 | 0.55 | 199 | 0.23 | -0.4125 | -0.0825 | +0.0625 | 0.2003 | 67 | 0 | -0.0577 | sep0− |
| hold7 | +0.0887 | +0.0312 | **-0.0575** | 0.0301 | 0.0205 | 0.0301 | 364 | 364/63 | 0.63 | 0.45 | 0.53 | 194 | 0.23 | -0.3875 | -0.0975 | +0.0825 | 0.1954 | 68 | 0 | -0.0575 | sep0− |
| quick35_t0 | +0.0670 | +0.0381 | **-0.0290** | 0.0195 | 0.0165 | 0.0195 | 364 | 364/63 | 0.65 | 0.49 | 0.26 | 186 | 0.31 | -0.2725 | -0.0575 | +0.1375 | 0.1576 | 82 | 0 | -0.0290 | sep0− |
| quick40_t0 | +0.0599 | +0.0356 | **-0.0243** | 0.0175 | 0.0153 | 0.0175 | 364 | 364/63 | 0.64 | 0.50 | 0.25 | 181 | 0.31 | -0.2725 | -0.0575 | +0.1225 | 0.1455 | 84 | 0 | -0.0243 | sep0− |
| quick35_t1 | +0.0827 | +0.0392 | **-0.0435** | 0.0240 | 0.0237 | 0.0240 | 364 | 364/63 | 0.66 | 0.50 | 0.52 | 275 | 0.27 | -0.3075 | -0.0675 | +0.1475 | 0.2262 | 131 | 0 | -0.0435 | sep0− |
| quick40_t1 | +0.0777 | +0.0399 | **-0.0378** | 0.0229 | 0.0243 | 0.0229 | 364 | 364/63 | 0.67 | 0.50 | 0.51 | 272 | 0.29 | -0.3025 | -0.0575 | +0.1225 | 0.2310 | 136 | 0 | -0.0378 | sep0− |
| dump_twap | +0.0641 | +0.0387 | **-0.0255** | 0.0188 | 0.0171 | 0.0188 | 364 | 364/63 | 0.64 | 0.45 | 0.44 | 209 | 0.30 | -0.2325 | -0.0625 | +0.0925 | 0.1633 | 127 | 0 | -0.0255 | sep0− |
| dump_h30 | +0.0600 | +0.0379 | **-0.0221** | 0.0168 | 0.0173 | 0.0168 | 364 | 364/63 | 0.62 | 0.44 | 0.43 | 193 | 0.32 | -0.2225 | -0.0575 | +0.0975 | 0.1649 | 102 | 0 | -0.0221 | sep0− |
| twap | +0.0563 | +0.0370 | **-0.0192** | 0.0230 | 0.0216 | 0.0230 | 364 | 364/63 | 0.53 | 0.46 | 0.35 | 319 | 0.48 | -0.2475 | -0.0025 | +0.1375 | 0.2058 | 283 | 0 | -0.0192 |  |
| 40late | +0.0687 | +0.0341 | **-0.0345** | 0.0258 | 0.0206 | 0.0258 | 364 | 364/63 | 0.60 | 0.45 | 0.39 | 291 | 0.37 | -0.2875 | -0.0225 | +0.1525 | 0.1959 | 207 | 0 | -0.0345 | sep0− |
| 20x5 | +0.0538 | +0.0383 | **-0.0155** | 0.0240 | 0.0229 | 0.0240 | 364 | 364/63 | 0.52 | 0.46 | 0.34 | 300 | 0.48 | -0.2825 | -0.0025 | +0.1575 | 0.2185 | 228 | 0 | -0.0155 |  |
| 17x5_15 | +0.0495 | +0.0383 | **-0.0112** | 0.0202 | 0.0206 | 0.0202 | 364 | 364/63 | 0.51 | 0.47 | 0.31 | 309 | 0.52 | -0.2125 | +0.0025 | +0.1375 | 0.1964 | 263 | 0 | -0.0112 |  |
| 35_60 | +0.0593 | +0.0320 | **-0.0272** | 0.0188 | 0.0156 | 0.0188 | 364 | 364/63 | 0.63 | 0.48 | 0.29 | 244 | 0.34 | -0.2425 | -0.0125 | +0.0725 | 0.1490 | 146 | 0 | -0.0272 | sep0− |
| 40_30 | +0.0538 | +0.0359 | **-0.0179** | 0.0146 | 0.0137 | 0.0146 | 364 | 364/63 | 0.61 | 0.48 | 0.27 | 239 | 0.38 | -0.1975 | -0.0175 | +0.1075 | 0.1308 | 144 | 0 | -0.0179 | sep0− |
| late60 | +0.0655 | +0.0338 | **-0.0316** | 0.0260 | 0.0237 | 0.0260 | 364 | 364/63 | 0.57 | 0.43 | 0.42 | 241 | 0.34 | -0.3025 | -0.0475 | +0.1475 | 0.2257 | 127 | 0 | -0.0316 | sep0− |
| 35_30_30 | +0.0503 | +0.0362 | **-0.0141** | 0.0144 | 0.0141 | 0.0144 | 364 | 364/63 | 0.57 | 0.48 | 0.26 | 268 | 0.46 | -0.1875 | -0.0025 | +0.0825 | 0.1339 | 211 | 0 | -0.0141 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, quick35_t0, quick40_t0, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 14 of 18 ranked families; means inside the set span -0.0378 … -0.0112.


### deployed · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0914 | +0.0955 | **+0.0041** | 0.0121 | 0.0088 | 0.0121 | 364 | 364/63 | 0.81 | 0.79 | 0.60 | 220 | 0.70 | -0.0425 | +0.0025 | +0.0375 | 0.0834 | 0 | 0 | +0.0041 |  |
| hold5 | +0.0992 | +0.0934 | **-0.0058** | 0.0061 | 0.0063 | 0.0061 | 364 | 364/63 | 0.69 | 0.65 | 0.56 | 204 | 0.69 | -0.0925 | +0.0025 | +0.0525 | 0.0596 | 0 | 0 | -0.0058 |  |
| hold6 | +0.0938 | +0.0922 | **-0.0015** | 0.0060 | 0.0059 | 0.0060 | 364 | 364/63 | 0.65 | 0.64 | 0.55 | 199 | 0.74 | -0.0575 | +0.0025 | +0.0625 | 0.0560 | 0 | 0 | -0.0015 |  |
| hold7 | +0.0887 | +0.0820 | **-0.0066** | 0.0064 | 0.0059 | 0.0064 | 364 | 364/63 | 0.63 | 0.61 | 0.53 | 194 | 0.66 | -0.0825 | +0.0025 | +0.0325 | 0.0563 | 0 | 0 | -0.0066 | sep0− |
| quick35_t0 | +0.0670 | +0.0477 | **-0.0193** | 0.0130 | 0.0098 | 0.0130 | 364 | 364/63 | 0.65 | 0.56 | 0.26 | 186 | 0.35 | -0.1825 | -0.0225 | +0.0725 | 0.0938 | 0 | 0 | -0.0193 | sep0− |
| quick40_t0 | +0.0599 | +0.0438 | **-0.0161** | 0.0112 | 0.0095 | 0.0112 | 364 | 364/63 | 0.64 | 0.55 | 0.25 | 181 | 0.36 | -0.1525 | -0.0175 | +0.0725 | 0.0907 | 0 | 0 | -0.0161 | sep0− |
| quick35_t1 | +0.0827 | +0.0565 | **-0.0262** | 0.0138 | 0.0119 | 0.0138 | 364 | 364/63 | 0.66 | 0.58 | 0.47 | 275 | 0.28 | -0.1425 | -0.0375 | +0.0775 | 0.1130 | 0 | 0 | -0.0262 | sep0− |
| quick40_t1 | +0.0777 | +0.0583 | **-0.0195** | 0.0139 | 0.0123 | 0.0139 | 364 | 364/63 | 0.67 | 0.59 | 0.47 | 272 | 0.30 | -0.1575 | -0.0225 | +0.0825 | 0.1170 | 0 | 0 | -0.0195 | sep0− |
| dump_twap | +0.0641 | +0.0533 | **-0.0109** | 0.0076 | 0.0075 | 0.0076 | 364 | 364/63 | 0.64 | 0.57 | 0.43 | 209 | 0.52 | -0.1275 | +0.0025 | +0.0525 | 0.0715 | 37 | 0 | -0.0109 | sep0− |
| dump_h30 | +0.0600 | +0.0557 | **-0.0044** | 0.0082 | 0.0081 | 0.0082 | 364 | 364/63 | 0.62 | 0.56 | 0.43 | 193 | 0.63 | -0.1075 | +0.0025 | +0.0575 | 0.0771 | 0 | 0 | -0.0044 |  |
| twap | +0.0563 | +0.0419 | **-0.0144** | 0.0101 | 0.0089 | 0.0101 | 364 | 364/63 | 0.53 | 0.49 | 0.36 | 319 | 0.42 | -0.1175 | -0.0025 | +0.0425 | 0.0846 | 73 | 0 | -0.0144 | sep0− |
| 40late | +0.0687 | +0.0518 | **-0.0169** | 0.0083 | 0.0076 | 0.0083 | 364 | 364/63 | 0.60 | 0.53 | 0.37 | 291 | 0.38 | -0.1125 | -0.0075 | +0.0575 | 0.0725 | 0 | 0 | -0.0169 | sep0− |
| 20x5 | +0.0538 | +0.0444 | **-0.0095** | 0.0091 | 0.0078 | 0.0091 | 364 | 364/63 | 0.52 | 0.49 | 0.35 | 300 | 0.47 | -0.1125 | -0.0025 | +0.0525 | 0.0745 | 0 | 0 | -0.0095 | sep0− |
| 17x5_15 | +0.0495 | +0.0437 | **-0.0057** | 0.0088 | 0.0084 | 0.0088 | 364 | 364/63 | 0.51 | 0.48 | 0.32 | 309 | 0.52 | -0.0825 | +0.0025 | +0.0575 | 0.0797 | 51 | 0 | -0.0057 |  |
| 35_60 | +0.0593 | +0.0433 | **-0.0159** | 0.0101 | 0.0087 | 0.0101 | 364 | 364/63 | 0.63 | 0.55 | 0.29 | 244 | 0.38 | -0.1225 | -0.0075 | +0.0425 | 0.0829 | 0 | 0 | -0.0159 | sep0− |
| 40_30 | +0.0538 | +0.0478 | **-0.0060** | 0.0056 | 0.0059 | 0.0056 | 364 | 364/63 | 0.61 | 0.57 | 0.27 | 239 | 0.45 | -0.0775 | -0.0025 | +0.0475 | 0.0559 | 0 | 0 | -0.0060 | sep0− |
| late60 | +0.0655 | +0.0519 | **-0.0136** | 0.0119 | 0.0095 | 0.0119 | 364 | 364/63 | 0.57 | 0.53 | 0.42 | 241 | 0.41 | -0.1325 | -0.0075 | +0.0775 | 0.0901 | 0 | 0 | -0.0136 | sep0− |
| 35_30_30 | +0.0503 | +0.0456 | **-0.0047** | 0.0066 | 0.0057 | 0.0066 | 364 | 364/63 | 0.57 | 0.53 | 0.29 | 268 | 0.54 | -0.0625 | +0.0025 | +0.0425 | 0.0540 | 0 | 0 | -0.0047 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, dump_h30, 20x5, 17x5_15, 40_30, 35_30_30} — 9 of 18 ranked families; means inside the set span -0.0095 … +0.0041.


### deployed · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0914 | +0.0987 | **+0.0073** | 0.0121 | 0.0098 | 0.0121 | 364 | 364/63 | 0.81 | 0.79 | 0.60 | 220 | 0.62 | -0.0525 | +0.0025 | +0.0825 | 0.0938 | 0 | 0 | +0.0073 |  |
| hold5 | +0.0992 | +0.0914 | **-0.0078** | 0.0080 | 0.0084 | 0.0080 | 364 | 364/63 | 0.69 | 0.64 | 0.56 | 204 | 0.62 | -0.1025 | +0.0025 | +0.0875 | 0.0799 | 0 | 0 | -0.0078 |  |
| hold6 | +0.0938 | +0.0856 | **-0.0082** | 0.0069 | 0.0078 | 0.0069 | 364 | 364/63 | 0.65 | 0.62 | 0.55 | 199 | 0.59 | -0.1125 | +0.0025 | +0.0625 | 0.0745 | 0 | 0 | -0.0082 | sep0− |
| hold7 | +0.0887 | +0.0809 | **-0.0078** | 0.0063 | 0.0073 | 0.0063 | 364 | 364/63 | 0.63 | 0.60 | 0.53 | 194 | 0.61 | -0.1125 | +0.0025 | +0.0675 | 0.0695 | 0 | 0 | -0.0078 | sep0− |
| quick35_t0 | +0.0670 | +0.0476 | **-0.0194** | 0.0158 | 0.0133 | 0.0158 | 364 | 364/63 | 0.65 | 0.53 | 0.26 | 186 | 0.35 | -0.2225 | -0.0325 | +0.1025 | 0.1268 | 0 | 0 | -0.0194 | sep0− |
| quick40_t0 | +0.0599 | +0.0415 | **-0.0184** | 0.0133 | 0.0122 | 0.0133 | 364 | 364/63 | 0.64 | 0.53 | 0.25 | 181 | 0.36 | -0.1975 | -0.0275 | +0.1175 | 0.1163 | 0 | 0 | -0.0184 | sep0− |
| quick35_t1 | +0.0827 | +0.0495 | **-0.0331** | 0.0186 | 0.0158 | 0.0186 | 364 | 364/63 | 0.66 | 0.54 | 0.50 | 275 | 0.29 | -0.2275 | -0.0475 | +0.1225 | 0.1507 | 0 | 0 | -0.0331 | sep0− |
| quick40_t1 | +0.0777 | +0.0490 | **-0.0287** | 0.0173 | 0.0165 | 0.0173 | 364 | 364/63 | 0.67 | 0.55 | 0.48 | 272 | 0.31 | -0.2175 | -0.0425 | +0.1375 | 0.1572 | 0 | 0 | -0.0287 | sep0− |
| dump_twap | +0.0641 | +0.0521 | **-0.0121** | 0.0091 | 0.0103 | 0.0091 | 364 | 364/63 | 0.64 | 0.55 | 0.40 | 209 | 0.49 | -0.1575 | -0.0025 | +0.0725 | 0.0977 | 81 | 0 | -0.0121 | sep0− |
| dump_h30 | +0.0600 | +0.0504 | **-0.0096** | 0.0100 | 0.0105 | 0.0100 | 364 | 364/63 | 0.62 | 0.54 | 0.44 | 193 | 0.60 | -0.1525 | +0.0025 | +0.0675 | 0.1003 | 3 | 0 | -0.0096 |  |
| twap | +0.0563 | +0.0429 | **-0.0134** | 0.0148 | 0.0130 | 0.0148 | 364 | 364/63 | 0.53 | 0.48 | 0.34 | 319 | 0.44 | -0.1475 | -0.0025 | +0.0725 | 0.1235 | 201 | 0 | -0.0134 |  |
| 40late | +0.0687 | +0.0430 | **-0.0257** | 0.0149 | 0.0111 | 0.0149 | 364 | 364/63 | 0.60 | 0.49 | 0.38 | 291 | 0.34 | -0.1575 | -0.0175 | +0.0675 | 0.1060 | 0 | 0 | -0.0257 | sep0− |
| 20x5 | +0.0538 | +0.0416 | **-0.0122** | 0.0146 | 0.0125 | 0.0146 | 364 | 364/63 | 0.52 | 0.48 | 0.34 | 300 | 0.49 | -0.1725 | -0.0025 | +0.1025 | 0.1191 | 21 | 0 | -0.0122 |  |
| 17x5_15 | +0.0495 | +0.0388 | **-0.0107** | 0.0128 | 0.0125 | 0.0128 | 364 | 364/63 | 0.51 | 0.48 | 0.31 | 309 | 0.50 | -0.1375 | -0.0025 | +0.0725 | 0.1193 | 191 | 0 | -0.0107 |  |
| 35_60 | +0.0593 | +0.0434 | **-0.0159** | 0.0154 | 0.0116 | 0.0154 | 364 | 364/63 | 0.63 | 0.52 | 0.28 | 244 | 0.37 | -0.1575 | -0.0075 | +0.0775 | 0.1107 | 0 | 0 | -0.0159 | sep0− |
| 40_30 | +0.0538 | +0.0451 | **-0.0087** | 0.0075 | 0.0087 | 0.0075 | 364 | 364/63 | 0.61 | 0.55 | 0.27 | 239 | 0.43 | -0.1125 | -0.0075 | +0.0725 | 0.0830 | 0 | 0 | -0.0087 | sep0− |
| late60 | +0.0655 | +0.0466 | **-0.0189** | 0.0147 | 0.0124 | 0.0147 | 364 | 364/63 | 0.57 | 0.51 | 0.42 | 241 | 0.34 | -0.1575 | -0.0225 | +0.0825 | 0.1185 | 0 | 0 | -0.0189 | sep0− |
| 35_30_30 | +0.0503 | +0.0424 | **-0.0079** | 0.0094 | 0.0083 | 0.0094 | 364 | 364/63 | 0.57 | 0.51 | 0.29 | 268 | 0.52 | -0.1125 | +0.0025 | +0.0675 | 0.0786 | 17 | 0 | -0.0079 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, 35_30_30} — 2 of 18 ranked families; means inside the set span -0.0079 … +0.0073.


### deployed · lane C · faithful (no protection) · flow all-wallet · window slot · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0914 | +0.0629 | **-0.0285** | 0.0216 | 0.0132 | 0.0216 | 364 | 364/63 | 0.81 | 0.74 | 0.60 | 220 | 0.50 | -0.2375 | +0.0025 | +0.0125 | 0.1259 | 12 | 0 | -0.0285 | sep0− |
| hold5 | +0.0992 | +0.0896 | **-0.0097** | 0.0086 | 0.0089 | 0.0086 | 364 | 364/63 | 0.69 | 0.68 | 0.21 | 77 | 0.45 | -0.2125 | -0.0075 | +0.0125 | 0.0850 | 2 | 0 | -0.0097 | sep0− |
| hold6 | +0.0938 | +0.0841 | **-0.0097** | 0.0047 | 0.0043 | 0.0047 | 364 | 364/63 | 0.65 | 0.64 | 0.24 | 87 | 0.45 | -0.1525 | -0.0125 | +0.0375 | 0.0407 | 0 | 0 | -0.0097 | sep0− |
| hold7 | +0.0887 | +0.0781 | **-0.0105** | 0.0075 | 0.0054 | 0.0075 | 364 | 364/63 | 0.63 | 0.62 | 0.26 | 96 | 0.40 | -0.1175 | -0.0175 | +0.0275 | 0.0517 | 1 | 0 | -0.0105 | sep0− |
| quick35_t0 | +0.0670 | +0.0395 | **-0.0275** | 0.0154 | 0.0140 | 0.0154 | 364 | 364/63 | 0.65 | 0.55 | 0.19 | 136 | 0.28 | -0.2775 | -0.0775 | +0.1175 | 0.1336 | 33 | 0 | -0.0275 | sep0− |
| quick40_t0 | +0.0599 | +0.0339 | **-0.0259** | 0.0141 | 0.0121 | 0.0141 | 364 | 364/63 | 0.64 | 0.56 | 0.18 | 133 | 0.26 | -0.2725 | -0.0625 | +0.0775 | 0.1153 | 32 | 0 | -0.0259 | sep0− |
| quick35_t1 | +0.0827 | +0.0425 | **-0.0402** | 0.0212 | 0.0211 | 0.0212 | 364 | 364/63 | 0.66 | 0.52 | 0.43 | 258 | 0.22 | -0.2925 | -0.0575 | +0.0875 | 0.2009 | 56 | 0 | -0.0402 | sep0− |
| quick40_t1 | +0.0777 | +0.0383 | **-0.0394** | 0.0180 | 0.0198 | 0.0180 | 364 | 364/63 | 0.67 | 0.53 | 0.44 | 260 | 0.24 | -0.2575 | -0.0575 | +0.0875 | 0.1888 | 55 | 0 | -0.0394 | sep0− |
| dump_twap | +0.0641 | +0.0546 | **-0.0096** | 0.0082 | 0.0082 | 0.0082 | 364 | 364/63 | 0.64 | 0.61 | 0.20 | 118 | 0.42 | -0.1525 | -0.0125 | +0.0825 | 0.0780 | 42 | 0 | -0.0096 | sep0− |
| dump_h30 | +0.0600 | +0.0503 | **-0.0097** | 0.0105 | 0.0088 | 0.0105 | 364 | 364/63 | 0.62 | 0.60 | 0.20 | 98 | 0.40 | -0.2025 | -0.0175 | +0.0325 | 0.0838 | 21 | 0 | -0.0097 |  |
| twap | +0.0563 | +0.0421 | **-0.0142** | 0.0126 | 0.0128 | 0.0126 | 364 | 364/63 | 0.53 | 0.49 | 0.17 | 208 | 0.37 | -0.2125 | -0.0175 | +0.1075 | 0.1224 | 113 | 0 | -0.0142 | sep0− |
| 40late | +0.0687 | +0.0515 | **-0.0172** | 0.0135 | 0.0154 | 0.0135 | 364 | 364/63 | 0.60 | 0.51 | 0.21 | 198 | 0.29 | -0.2375 | -0.0325 | +0.0925 | 0.1467 | 57 | 0 | -0.0172 | sep0− |
| 20x5 | +0.0538 | +0.0366 | **-0.0172** | 0.0153 | 0.0165 | 0.0153 | 364 | 364/63 | 0.52 | 0.47 | 0.19 | 214 | 0.35 | -0.2075 | -0.0225 | +0.1075 | 0.1570 | 73 | 0 | -0.0172 | sep0− |
| 17x5_15 | +0.0495 | +0.0381 | **-0.0113** | 0.0128 | 0.0139 | 0.0128 | 364 | 364/63 | 0.51 | 0.47 | 0.16 | 197 | 0.42 | -0.1825 | -0.0075 | +0.1525 | 0.1320 | 107 | 0 | -0.0113 |  |
| 35_60 | +0.0593 | +0.0321 | **-0.0271** | 0.0150 | 0.0127 | 0.0150 | 364 | 364/63 | 0.63 | 0.54 | 0.19 | 178 | 0.29 | -0.2375 | -0.0225 | +0.0625 | 0.1213 | 54 | 0 | -0.0271 | sep0− |
| 40_30 | +0.0538 | +0.0367 | **-0.0171** | 0.0114 | 0.0120 | 0.0114 | 364 | 364/63 | 0.61 | 0.50 | 0.20 | 183 | 0.32 | -0.2075 | -0.0275 | +0.0775 | 0.1143 | 62 | 0 | -0.0171 | sep0− |
| late60 | +0.0655 | +0.0614 | **-0.0041** | 0.0133 | 0.0117 | 0.0133 | 364 | 364/63 | 0.57 | 0.54 | 0.22 | 135 | 0.35 | -0.1525 | -0.0225 | +0.0975 | 0.1113 | 21 | 0 | -0.0041 |  |
| 35_30_30 | +0.0503 | +0.0356 | **-0.0148** | 0.0123 | 0.0131 | 0.0123 | 364 | 364/63 | 0.57 | 0.49 | 0.17 | 192 | 0.36 | -0.2025 | -0.0175 | +0.0875 | 0.1245 | 87 | 0 | -0.0148 | sep0− |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 40_30, late60, 35_30_30} — 13 of 18 ranked families; means inside the set span -0.0285 … -0.0041.


### deployed · lane C · faithful (no protection) · flow all-wallet · window slot · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0914 | +0.0955 | **+0.0041** | 0.0121 | 0.0088 | 0.0121 | 364 | 364/63 | 0.81 | 0.79 | 0.60 | 220 | 0.70 | -0.0425 | +0.0025 | +0.0375 | 0.0834 | 0 | 0 | +0.0041 |  |
| hold5 | +0.0992 | +0.0969 | **-0.0024** | 0.0052 | 0.0046 | 0.0052 | 364 | 364/63 | 0.69 | 0.69 | 0.21 | 77 | 0.68 | -0.0975 | +0.0025 | +0.0825 | 0.0434 | 0 | 0 | -0.0024 |  |
| hold6 | +0.0938 | +0.0953 | **+0.0016** | 0.0037 | 0.0039 | 0.0037 | 364 | 364/63 | 0.65 | 0.65 | 0.24 | 87 | 0.80 | -0.0475 | +0.0025 | +0.0625 | 0.0367 | 0 | 0 | +0.0016 |  |
| hold7 | +0.0887 | +0.0870 | **-0.0017** | 0.0059 | 0.0055 | 0.0059 | 364 | 364/63 | 0.63 | 0.63 | 0.26 | 96 | 0.60 | -0.0975 | +0.0025 | +0.0675 | 0.0528 | 0 | 0 | -0.0017 |  |
| quick35_t0 | +0.0670 | +0.0526 | **-0.0144** | 0.0117 | 0.0091 | 0.0117 | 364 | 364/63 | 0.65 | 0.60 | 0.19 | 136 | 0.37 | -0.2175 | -0.0325 | +0.1075 | 0.0868 | 0 | 0 | -0.0144 | sep0− |
| quick40_t0 | +0.0599 | +0.0488 | **-0.0110** | 0.0102 | 0.0095 | 0.0102 | 364 | 364/63 | 0.64 | 0.59 | 0.18 | 133 | 0.37 | -0.1675 | -0.0225 | +0.0875 | 0.0907 | 0 | 0 | -0.0110 | sep0− |
| quick35_t1 | +0.0827 | +0.0626 | **-0.0201** | 0.0131 | 0.0119 | 0.0131 | 364 | 364/63 | 0.66 | 0.59 | 0.42 | 258 | 0.31 | -0.1425 | -0.0275 | +0.0875 | 0.1130 | 0 | 0 | -0.0201 | sep0− |
| quick40_t1 | +0.0777 | +0.0611 | **-0.0166** | 0.0128 | 0.0125 | 0.0128 | 364 | 364/63 | 0.67 | 0.60 | 0.44 | 260 | 0.30 | -0.1575 | -0.0225 | +0.0925 | 0.1188 | 0 | 0 | -0.0166 | sep0− |
| dump_twap | +0.0641 | +0.0587 | **-0.0054** | 0.0053 | 0.0051 | 0.0053 | 364 | 364/63 | 0.64 | 0.63 | 0.22 | 118 | 0.47 | -0.1075 | -0.0025 | +0.0575 | 0.0484 | 11 | 0 | -0.0054 | sep0− |
| dump_h30 | +0.0600 | +0.0585 | **-0.0015** | 0.0055 | 0.0056 | 0.0055 | 364 | 364/63 | 0.62 | 0.61 | 0.21 | 98 | 0.55 | -0.0775 | +0.0025 | +0.0825 | 0.0529 | 0 | 0 | -0.0015 |  |
| twap | +0.0563 | +0.0478 | **-0.0085** | 0.0081 | 0.0066 | 0.0081 | 364 | 364/63 | 0.53 | 0.51 | 0.19 | 208 | 0.40 | -0.1075 | -0.0075 | +0.0525 | 0.0630 | 24 | 0 | -0.0085 | sep0− |
| 40late | +0.0687 | +0.0608 | **-0.0079** | 0.0063 | 0.0065 | 0.0063 | 364 | 364/63 | 0.60 | 0.54 | 0.23 | 198 | 0.39 | -0.1075 | -0.0125 | +0.0675 | 0.0619 | 0 | 0 | -0.0079 | sep0− |
| 20x5 | +0.0538 | +0.0491 | **-0.0047** | 0.0077 | 0.0081 | 0.0077 | 364 | 364/63 | 0.52 | 0.51 | 0.22 | 214 | 0.44 | -0.0975 | -0.0025 | +0.0775 | 0.0772 | 0 | 0 | -0.0047 |  |
| 17x5_15 | +0.0495 | +0.0476 | **-0.0019** | 0.0062 | 0.0070 | 0.0062 | 364 | 364/63 | 0.51 | 0.49 | 0.18 | 197 | 0.48 | -0.0825 | -0.0025 | +0.0675 | 0.0668 | 21 | 0 | -0.0019 |  |
| 35_60 | +0.0593 | +0.0510 | **-0.0083** | 0.0091 | 0.0090 | 0.0091 | 364 | 364/63 | 0.63 | 0.59 | 0.20 | 178 | 0.40 | -0.1375 | -0.0025 | +0.0775 | 0.0857 | 0 | 0 | -0.0083 |  |
| 40_30 | +0.0538 | +0.0489 | **-0.0049** | 0.0062 | 0.0061 | 0.0062 | 364 | 364/63 | 0.61 | 0.58 | 0.22 | 183 | 0.41 | -0.1025 | -0.0025 | +0.0725 | 0.0581 | 0 | 0 | -0.0049 |  |
| late60 | +0.0655 | +0.0688 | **+0.0033** | 0.0084 | 0.0072 | 0.0084 | 364 | 364/63 | 0.57 | 0.57 | 0.22 | 135 | 0.49 | -0.0775 | -0.0025 | +0.1225 | 0.0689 | 0 | 0 | +0.0033 |  |
| 35_30_30 | +0.0503 | +0.0457 | **-0.0046** | 0.0054 | 0.0060 | 0.0054 | 364 | 364/63 | 0.57 | 0.55 | 0.19 | 192 | 0.43 | -0.0775 | -0.0025 | +0.0525 | 0.0569 | 0 | 0 | -0.0046 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick40_t0, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 15 of 18 ranked families; means inside the set span -0.0110 … +0.0041.


### deployed · lane C · faithful (no protection) · flow all-wallet · window slot · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0914 | +0.0947 | **+0.0033** | 0.0119 | 0.0093 | 0.0119 | 364 | 364/63 | 0.81 | 0.79 | 0.60 | 220 | 0.65 | -0.0525 | +0.0025 | +0.0475 | 0.0887 | 0 | 0 | +0.0033 |  |
| hold5 | +0.0992 | +0.0980 | **-0.0012** | 0.0064 | 0.0062 | 0.0064 | 364 | 364/63 | 0.69 | 0.69 | 0.21 | 77 | 0.60 | -0.1075 | +0.0025 | +0.1225 | 0.0592 | 0 | 0 | -0.0012 |  |
| hold6 | +0.0938 | +0.0928 | **-0.0010** | 0.0040 | 0.0044 | 0.0040 | 364 | 364/63 | 0.65 | 0.64 | 0.24 | 87 | 0.66 | -0.0875 | +0.0025 | +0.0775 | 0.0421 | 0 | 0 | -0.0010 |  |
| hold7 | +0.0887 | +0.0867 | **-0.0020** | 0.0078 | 0.0065 | 0.0078 | 364 | 364/63 | 0.63 | 0.63 | 0.26 | 96 | 0.50 | -0.1075 | -0.0025 | +0.0925 | 0.0621 | 0 | 0 | -0.0020 |  |
| quick35_t0 | +0.0670 | +0.0499 | **-0.0171** | 0.0124 | 0.0114 | 0.0124 | 364 | 364/63 | 0.65 | 0.59 | 0.19 | 136 | 0.37 | -0.2425 | -0.0475 | +0.1475 | 0.1085 | 0 | 0 | -0.0171 | sep0− |
| quick40_t0 | +0.0599 | +0.0465 | **-0.0134** | 0.0130 | 0.0122 | 0.0130 | 364 | 364/63 | 0.64 | 0.59 | 0.18 | 133 | 0.35 | -0.2225 | -0.0425 | +0.1475 | 0.1167 | 0 | 0 | -0.0134 | sep0− |
| quick35_t1 | +0.0827 | +0.0576 | **-0.0251** | 0.0181 | 0.0153 | 0.0181 | 364 | 364/63 | 0.66 | 0.56 | 0.43 | 258 | 0.28 | -0.2025 | -0.0375 | +0.1225 | 0.1454 | 0 | 0 | -0.0251 | sep0− |
| quick40_t1 | +0.0777 | +0.0551 | **-0.0227** | 0.0173 | 0.0168 | 0.0173 | 364 | 364/63 | 0.67 | 0.57 | 0.44 | 260 | 0.28 | -0.2175 | -0.0425 | +0.1325 | 0.1602 | 0 | 0 | -0.0227 | sep0− |
| dump_twap | +0.0641 | +0.0591 | **-0.0050** | 0.0068 | 0.0073 | 0.0068 | 364 | 364/63 | 0.64 | 0.62 | 0.22 | 118 | 0.46 | -0.1375 | -0.0025 | +0.1075 | 0.0698 | 32 | 0 | -0.0050 |  |
| dump_h30 | +0.0600 | +0.0553 | **-0.0047** | 0.0094 | 0.0082 | 0.0094 | 364 | 364/63 | 0.62 | 0.60 | 0.21 | 98 | 0.48 | -0.1575 | -0.0025 | +0.0925 | 0.0784 | 2 | 0 | -0.0047 |  |
| twap | +0.0563 | +0.0473 | **-0.0089** | 0.0095 | 0.0089 | 0.0095 | 364 | 364/63 | 0.53 | 0.51 | 0.19 | 208 | 0.37 | -0.1225 | -0.0075 | +0.0925 | 0.0852 | 73 | 0 | -0.0089 |  |
| 40late | +0.0687 | +0.0618 | **-0.0069** | 0.0099 | 0.0101 | 0.0099 | 364 | 364/63 | 0.60 | 0.54 | 0.22 | 198 | 0.35 | -0.1275 | -0.0175 | +0.0925 | 0.0961 | 0 | 0 | -0.0069 |  |
| 20x5 | +0.0538 | +0.0466 | **-0.0073** | 0.0094 | 0.0099 | 0.0094 | 364 | 364/63 | 0.52 | 0.50 | 0.21 | 214 | 0.43 | -0.1225 | -0.0025 | +0.0825 | 0.0944 | 6 | 0 | -0.0073 |  |
| 17x5_15 | +0.0495 | +0.0422 | **-0.0073** | 0.0092 | 0.0096 | 0.0092 | 364 | 364/63 | 0.51 | 0.48 | 0.17 | 197 | 0.46 | -0.1375 | -0.0025 | +0.1025 | 0.0912 | 69 | 0 | -0.0073 |  |
| 35_60 | +0.0593 | +0.0472 | **-0.0120** | 0.0120 | 0.0106 | 0.0120 | 364 | 364/63 | 0.63 | 0.58 | 0.20 | 178 | 0.38 | -0.1925 | -0.0025 | +0.0925 | 0.1010 | 0 | 0 | -0.0120 | sep0− |
| 40_30 | +0.0538 | +0.0471 | **-0.0067** | 0.0071 | 0.0081 | 0.0071 | 364 | 364/63 | 0.61 | 0.56 | 0.21 | 183 | 0.39 | -0.1025 | -0.0125 | +0.0925 | 0.0775 | 0 | 0 | -0.0067 |  |
| late60 | +0.0655 | +0.0674 | **+0.0020** | 0.0105 | 0.0087 | 0.0105 | 364 | 364/63 | 0.57 | 0.56 | 0.22 | 135 | 0.45 | -0.1125 | -0.0075 | +0.1225 | 0.0830 | 0 | 0 | +0.0020 |  |
| 35_30_30 | +0.0503 | +0.0435 | **-0.0069** | 0.0078 | 0.0081 | 0.0078 | 364 | 364/63 | 0.57 | 0.53 | 0.19 | 192 | 0.42 | -0.1175 | -0.0025 | +0.0775 | 0.0775 | 5 | 0 | -0.0069 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick40_t0, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 15 of 18 ranked families; means inside the set span -0.0134 … +0.0033.


### deployed_2h · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0933 | +0.0785 | **-0.0148** | 0.0180 | 0.0150 | 0.0176 | 626 | 301/165 | 0.76 | 0.63 | 0.51 | 322 | 0.24 | -0.2225 | -0.0475 | +0.1825 | 0.1810 | 98 | 2 | -0.0203 |  |
| hold5 | +0.0899 | +0.0759 | **-0.0140** | 0.0190 | 0.0166 | 0.0187 | 626 | 301/165 | 0.74 | 0.61 | 0.57 | 357 | 0.28 | -0.2125 | -0.0475 | +0.2025 | 0.2025 | 126 | 3 | -0.0173 |  |
| hold6 | +0.0905 | +0.0737 | **-0.0168** | 0.0194 | 0.0169 | 0.0184 | 626 | 301/165 | 0.73 | 0.60 | 0.58 | 362 | 0.30 | -0.2225 | -0.0475 | +0.1975 | 0.1982 | 132 | 2 | -0.0168 |  |
| hold7 | +0.0910 | +0.0769 | **-0.0141** | 0.0185 | 0.0167 | 0.0182 | 626 | 301/165 | 0.72 | 0.59 | 0.58 | 364 | 0.30 | -0.2325 | -0.0475 | +0.2125 | 0.2036 | 140 | 4 | -0.0203 |  |
| quick35_t0 | +0.0820 | +0.0678 | **-0.0142** | 0.0123 | 0.0115 | 0.0115 | 626 | 301/165 | 0.72 | 0.61 | 0.28 | 351 | 0.32 | -0.2025 | -0.0375 | +0.1475 | 0.1345 | 157 | 6 | -0.0223 | sep0− |
| quick40_t0 | +0.0829 | +0.0694 | **-0.0135** | 0.0115 | 0.0106 | 0.0107 | 626 | 301/165 | 0.73 | 0.63 | 0.28 | 350 | 0.33 | -0.1825 | -0.0275 | +0.1175 | 0.1225 | 162 | 6 | -0.0190 | sep0− |
| quick35_t1 | +0.0897 | +0.0677 | **-0.0220** | 0.0219 | 0.0192 | 0.0195 | 626 | 301/165 | 0.74 | 0.57 | 0.48 | 457 | 0.33 | -0.2475 | -0.0475 | +0.1825 | 0.2026 | 214 | 6 | -0.0330 | sep0− |
| quick40_t1 | +0.0917 | +0.0653 | **-0.0264** | 0.0206 | 0.0180 | 0.0186 | 626 | 301/165 | 0.74 | 0.57 | 0.47 | 455 | 0.33 | -0.2575 | -0.0475 | +0.1625 | 0.1958 | 221 | 6 | -0.0353 | sep0− |
| dump_twap | +0.0808 | +0.0693 | **-0.0115** | 0.0166 | 0.0152 | 0.0158 | 626 | 301/165 | 0.70 | 0.57 | 0.45 | 401 | 0.33 | -0.1875 | -0.0275 | +0.1525 | 0.1770 | 259 | 6 | -0.0189 |  |
| dump_h30 | +0.0795 | +0.0653 | **-0.0141** | 0.0171 | 0.0159 | 0.0161 | 626 | 301/165 | 0.69 | 0.57 | 0.47 | 377 | 0.33 | -0.2275 | -0.0275 | +0.1825 | 0.1833 | 201 | 6 | -0.0223 |  |
| twap | +0.0747 | +0.0646 | **-0.0101** | 0.0184 | 0.0170 | 0.0157 | 626 | 301/165 | 0.63 | 0.56 | 0.39 | 577 | 0.42 | -0.1625 | -0.0125 | +0.1375 | 0.1737 | 516 | 7 | -0.0163 |  |
| 40late | +0.0845 | +0.0669 | **-0.0177** | 0.0208 | 0.0187 | 0.0180 | 626 | 301/165 | 0.69 | 0.57 | 0.43 | 546 | 0.36 | -0.2075 | -0.0225 | +0.1525 | 0.1935 | 358 | 7 | -0.0253 |  |
| 20x5 | +0.0761 | +0.0627 | **-0.0134** | 0.0210 | 0.0194 | 0.0172 | 626 | 301/165 | 0.65 | 0.56 | 0.40 | 558 | 0.39 | -0.2075 | -0.0175 | +0.1725 | 0.1906 | 430 | 7 | -0.0191 |  |
| 17x5_15 | +0.0699 | +0.0633 | **-0.0066** | 0.0185 | 0.0168 | 0.0155 | 626 | 301/165 | 0.61 | 0.57 | 0.39 | 572 | 0.43 | -0.1675 | -0.0075 | +0.1475 | 0.1678 | 494 | 7 | -0.0101 |  |
| 35_60 | +0.0826 | +0.0665 | **-0.0161** | 0.0130 | 0.0116 | 0.0122 | 626 | 301/165 | 0.72 | 0.61 | 0.31 | 452 | 0.33 | -0.1725 | -0.0125 | +0.1075 | 0.1322 | 254 | 6 | -0.0218 | sep0− |
| 40_30 | +0.0797 | +0.0643 | **-0.0154** | 0.0133 | 0.0116 | 0.0115 | 626 | 301/165 | 0.71 | 0.61 | 0.30 | 442 | 0.36 | -0.1475 | -0.0175 | +0.0925 | 0.1168 | 251 | 7 | -0.0188 | sep0− |
| late60 | +0.0892 | +0.0670 | **-0.0222** | 0.0206 | 0.0178 | 0.0185 | 626 | 301/165 | 0.71 | 0.56 | 0.48 | 443 | 0.34 | -0.2575 | -0.0325 | +0.1775 | 0.1914 | 230 | 6 | -0.0289 | sep0− |
| 35_30_30 | +0.0746 | +0.0626 | **-0.0121** | 0.0134 | 0.0129 | 0.0107 | 626 | 301/165 | 0.68 | 0.58 | 0.31 | 503 | 0.38 | -0.1375 | -0.0075 | +0.1025 | 0.1250 | 357 | 7 | -0.0149 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 18 of 18 ranked families; means inside the set span -0.0264 … -0.0066.


### deployed_2h · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0933 | +0.0958 | **+0.0025** | 0.0039 | 0.0037 | 0.0037 | 626 | 301/165 | 0.76 | 0.76 | 0.51 | 322 | 0.81 | -0.0275 | +0.0025 | +0.0375 | 0.0435 | 0 | 1 | +0.0001 |  |
| hold5 | +0.0899 | +0.0907 | **+0.0008** | 0.0035 | 0.0031 | 0.0037 | 626 | 301/165 | 0.74 | 0.73 | 0.57 | 357 | 0.83 | -0.0275 | +0.0025 | +0.0325 | 0.0411 | 0 | 2 | +0.0008 |  |
| hold6 | +0.0905 | +0.0889 | **-0.0016** | 0.0034 | 0.0035 | 0.0033 | 626 | 301/165 | 0.73 | 0.72 | 0.58 | 362 | 0.81 | -0.0275 | +0.0025 | +0.0275 | 0.0418 | 0 | 2 | -0.0016 |  |
| hold7 | +0.0910 | +0.0913 | **+0.0003** | 0.0038 | 0.0039 | 0.0035 | 626 | 301/165 | 0.72 | 0.71 | 0.58 | 364 | 0.79 | -0.0225 | +0.0025 | +0.0075 | 0.0451 | 0 | 2 | +0.0003 |  |
| quick35_t0 | +0.0820 | +0.0811 | **-0.0009** | 0.0066 | 0.0066 | 0.0060 | 626 | 301/165 | 0.72 | 0.71 | 0.28 | 351 | 0.53 | -0.1075 | +0.0025 | +0.0675 | 0.0754 | 0 | 5 | -0.0071 |  |
| quick40_t0 | +0.0829 | +0.0825 | **-0.0004** | 0.0056 | 0.0061 | 0.0053 | 626 | 301/165 | 0.73 | 0.71 | 0.28 | 350 | 0.51 | -0.0975 | +0.0025 | +0.0625 | 0.0737 | 0 | 5 | -0.0042 |  |
| quick35_t1 | +0.0897 | +0.0849 | **-0.0048** | 0.0101 | 0.0097 | 0.0088 | 626 | 301/165 | 0.74 | 0.68 | 0.47 | 457 | 0.47 | -0.1325 | -0.0025 | +0.0975 | 0.1017 | 0 | 5 | -0.0129 |  |
| quick40_t1 | +0.0917 | +0.0851 | **-0.0066** | 0.0089 | 0.0087 | 0.0084 | 626 | 301/165 | 0.74 | 0.68 | 0.46 | 455 | 0.48 | -0.1325 | -0.0025 | +0.1025 | 0.0994 | 0 | 5 | -0.0125 |  |
| dump_twap | +0.0808 | +0.0765 | **-0.0043** | 0.0048 | 0.0043 | 0.0047 | 626 | 301/165 | 0.70 | 0.68 | 0.42 | 401 | 0.63 | -0.0625 | +0.0025 | +0.0325 | 0.0512 | 47 | 5 | -0.0065 |  |
| dump_h30 | +0.0795 | +0.0729 | **-0.0066** | 0.0060 | 0.0052 | 0.0056 | 626 | 301/165 | 0.69 | 0.68 | 0.44 | 377 | 0.66 | -0.0825 | +0.0025 | +0.0375 | 0.0603 | 0 | 5 | -0.0097 | sep0− |
| twap | +0.0747 | +0.0707 | **-0.0040** | 0.0077 | 0.0068 | 0.0067 | 626 | 301/165 | 0.63 | 0.61 | 0.40 | 577 | 0.43 | -0.0725 | -0.0025 | +0.0625 | 0.0699 | 140 | 7 | -0.0083 |  |
| 40late | +0.0845 | +0.0830 | **-0.0016** | 0.0063 | 0.0054 | 0.0061 | 626 | 301/165 | 0.69 | 0.65 | 0.42 | 546 | 0.48 | -0.0625 | -0.0025 | +0.0625 | 0.0637 | 0 | 7 | -0.0047 |  |
| 20x5 | +0.0761 | +0.0706 | **-0.0054** | 0.0077 | 0.0071 | 0.0065 | 626 | 301/165 | 0.65 | 0.61 | 0.40 | 558 | 0.44 | -0.0725 | -0.0025 | +0.0625 | 0.0724 | 0 | 7 | -0.0093 |  |
| 17x5_15 | +0.0699 | +0.0650 | **-0.0050** | 0.0087 | 0.0075 | 0.0074 | 626 | 301/165 | 0.61 | 0.59 | 0.39 | 572 | 0.44 | -0.0775 | -0.0025 | +0.0625 | 0.0737 | 143 | 7 | -0.0069 |  |
| 35_60 | +0.0826 | +0.0815 | **-0.0011** | 0.0057 | 0.0056 | 0.0053 | 626 | 301/165 | 0.72 | 0.70 | 0.31 | 452 | 0.52 | -0.0675 | +0.0025 | +0.0475 | 0.0651 | 0 | 5 | -0.0048 |  |
| 40_30 | +0.0797 | +0.0758 | **-0.0039** | 0.0042 | 0.0039 | 0.0038 | 626 | 301/165 | 0.71 | 0.68 | 0.31 | 442 | 0.48 | -0.0625 | -0.0025 | +0.0475 | 0.0436 | 0 | 5 | -0.0046 |  |
| late60 | +0.0892 | +0.0875 | **-0.0016** | 0.0055 | 0.0055 | 0.0054 | 626 | 301/165 | 0.71 | 0.68 | 0.46 | 443 | 0.51 | -0.0825 | +0.0025 | +0.0475 | 0.0668 | 0 | 5 | -0.0054 |  |
| 35_30_30 | +0.0746 | +0.0708 | **-0.0038** | 0.0047 | 0.0045 | 0.0040 | 626 | 301/165 | 0.68 | 0.65 | 0.32 | 503 | 0.49 | -0.0575 | -0.0025 | +0.0425 | 0.0481 | 0 | 7 | -0.0050 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, twap, 40late, 20x5, 17x5_15, 35_60, late60} — 14 of 18 ranked families; means inside the set span -0.0066 … +0.0025.


### deployed_2h · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0933 | +0.0962 | **+0.0029** | 0.0063 | 0.0058 | 0.0062 | 626 | 301/165 | 0.76 | 0.75 | 0.51 | 322 | 0.70 | -0.0525 | +0.0025 | +0.0625 | 0.0712 | 0 | 2 | -0.0026 |  |
| hold5 | +0.0899 | +0.0900 | **+0.0000** | 0.0050 | 0.0046 | 0.0051 | 626 | 301/165 | 0.74 | 0.73 | 0.57 | 357 | 0.73 | -0.0525 | +0.0025 | +0.0525 | 0.0587 | 0 | 2 | +0.0000 |  |
| hold6 | +0.0905 | +0.0885 | **-0.0020** | 0.0056 | 0.0051 | 0.0054 | 626 | 301/165 | 0.73 | 0.71 | 0.58 | 362 | 0.74 | -0.0475 | +0.0025 | +0.0425 | 0.0597 | 0 | 2 | -0.0020 |  |
| hold7 | +0.0910 | +0.0921 | **+0.0012** | 0.0053 | 0.0050 | 0.0050 | 626 | 301/165 | 0.72 | 0.70 | 0.58 | 364 | 0.74 | -0.0475 | +0.0025 | +0.0425 | 0.0597 | 0 | 2 | +0.0012 |  |
| quick35_t0 | +0.0820 | +0.0776 | **-0.0044** | 0.0088 | 0.0089 | 0.0081 | 626 | 301/165 | 0.72 | 0.67 | 0.28 | 351 | 0.46 | -0.1425 | -0.0075 | +0.1175 | 0.1024 | 0 | 5 | -0.0105 |  |
| quick40_t0 | +0.0829 | +0.0774 | **-0.0055** | 0.0072 | 0.0075 | 0.0068 | 626 | 301/165 | 0.73 | 0.67 | 0.28 | 350 | 0.46 | -0.1375 | -0.0025 | +0.1025 | 0.0895 | 0 | 5 | -0.0092 |  |
| quick35_t1 | +0.0897 | +0.0788 | **-0.0109** | 0.0140 | 0.0124 | 0.0127 | 626 | 301/165 | 0.74 | 0.63 | 0.46 | 457 | 0.40 | -0.1825 | -0.0125 | +0.1475 | 0.1342 | 0 | 6 | -0.0209 |  |
| quick40_t1 | +0.0917 | +0.0780 | **-0.0138** | 0.0126 | 0.0115 | 0.0119 | 626 | 301/165 | 0.74 | 0.64 | 0.46 | 455 | 0.41 | -0.1925 | -0.0125 | +0.1325 | 0.1336 | 0 | 6 | -0.0215 | sep0− |
| dump_twap | +0.0808 | +0.0717 | **-0.0091** | 0.0069 | 0.0060 | 0.0067 | 626 | 301/165 | 0.70 | 0.67 | 0.41 | 401 | 0.55 | -0.0975 | +0.0025 | +0.0525 | 0.0719 | 141 | 5 | -0.0123 | sep0− |
| dump_h30 | +0.0795 | +0.0677 | **-0.0118** | 0.0081 | 0.0072 | 0.0077 | 626 | 301/165 | 0.69 | 0.66 | 0.46 | 377 | 0.58 | -0.1275 | +0.0025 | +0.0525 | 0.0833 | 17 | 5 | -0.0158 | sep0− |
| twap | +0.0747 | +0.0682 | **-0.0065** | 0.0109 | 0.0098 | 0.0093 | 626 | 301/165 | 0.63 | 0.59 | 0.37 | 577 | 0.42 | -0.1125 | -0.0025 | +0.0925 | 0.0987 | 403 | 7 | -0.0118 |  |
| 40late | +0.0845 | +0.0791 | **-0.0055** | 0.0098 | 0.0084 | 0.0091 | 626 | 301/165 | 0.69 | 0.62 | 0.42 | 546 | 0.44 | -0.0925 | -0.0075 | +0.0825 | 0.0928 | 0 | 7 | -0.0107 |  |
| 20x5 | +0.0761 | +0.0664 | **-0.0097** | 0.0125 | 0.0113 | 0.0104 | 626 | 301/165 | 0.65 | 0.59 | 0.39 | 558 | 0.42 | -0.1175 | -0.0075 | +0.0875 | 0.1107 | 45 | 7 | -0.0141 |  |
| 17x5_15 | +0.0699 | +0.0648 | **-0.0051** | 0.0125 | 0.0112 | 0.0103 | 626 | 301/165 | 0.61 | 0.58 | 0.36 | 572 | 0.42 | -0.1125 | -0.0075 | +0.1025 | 0.1074 | 385 | 7 | -0.0075 |  |
| 35_60 | +0.0826 | +0.0792 | **-0.0034** | 0.0072 | 0.0071 | 0.0068 | 626 | 301/165 | 0.72 | 0.67 | 0.32 | 452 | 0.47 | -0.1025 | -0.0025 | +0.0675 | 0.0829 | 0 | 6 | -0.0072 |  |
| 40_30 | +0.0797 | +0.0743 | **-0.0054** | 0.0066 | 0.0062 | 0.0060 | 626 | 301/165 | 0.71 | 0.67 | 0.32 | 442 | 0.49 | -0.0875 | -0.0025 | +0.0725 | 0.0698 | 0 | 6 | -0.0071 |  |
| late60 | +0.0892 | +0.0859 | **-0.0033** | 0.0083 | 0.0081 | 0.0079 | 626 | 301/165 | 0.71 | 0.67 | 0.45 | 443 | 0.46 | -0.1025 | -0.0025 | +0.0925 | 0.0957 | 0 | 5 | -0.0070 |  |
| 35_30_30 | +0.0746 | +0.0670 | **-0.0076** | 0.0076 | 0.0077 | 0.0061 | 626 | 301/165 | 0.68 | 0.63 | 0.33 | 503 | 0.44 | -0.0925 | -0.0025 | +0.0675 | 0.0786 | 36 | 7 | -0.0096 | sep0− |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60} — 14 of 18 ranked families; means inside the set span -0.0109 … +0.0029.


### deployed_2h · lane W · faithful (no protection) · flow all-wallet · window slot · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0933 | +0.0848 | **-0.0084** | 0.0100 | 0.0076 | 0.0101 | 626 | 301/165 | 0.76 | 0.74 | 0.51 | 322 | 0.66 | -0.1275 | +0.0025 | +0.0425 | 0.0955 | 21 | 2 | -0.0139 |  |
| hold5 | +0.0899 | +0.0962 | **+0.0063** | 0.0116 | 0.0113 | 0.0099 | 626 | 301/165 | 0.74 | 0.74 | 0.28 | 174 | 0.59 | -0.0875 | +0.0025 | +0.0575 | 0.1199 | 9 | 4 | -0.0007 |  |
| hold6 | +0.0905 | +0.0954 | **+0.0049** | 0.0090 | 0.0084 | 0.0088 | 626 | 301/165 | 0.73 | 0.73 | 0.24 | 151 | 0.62 | -0.0875 | +0.0025 | +0.0475 | 0.1021 | 11 | 4 | -0.0013 |  |
| hold7 | +0.0910 | +0.0964 | **+0.0055** | 0.0093 | 0.0090 | 0.0080 | 626 | 301/165 | 0.72 | 0.72 | 0.26 | 162 | 0.60 | -0.0525 | +0.0025 | +0.0425 | 0.0962 | 8 | 5 | -0.0040 |  |
| quick35_t0 | +0.0820 | +0.0743 | **-0.0077** | 0.0102 | 0.0088 | 0.0099 | 626 | 301/165 | 0.72 | 0.69 | 0.17 | 209 | 0.38 | -0.2075 | -0.0225 | +0.1225 | 0.1042 | 60 | 6 | -0.0158 |  |
| quick40_t0 | +0.0829 | +0.0737 | **-0.0092** | 0.0102 | 0.0091 | 0.0096 | 626 | 301/165 | 0.73 | 0.69 | 0.17 | 217 | 0.35 | -0.1975 | -0.0275 | +0.1275 | 0.1055 | 59 | 6 | -0.0147 |  |
| quick35_t1 | +0.0897 | +0.0698 | **-0.0199** | 0.0166 | 0.0144 | 0.0154 | 626 | 301/165 | 0.74 | 0.64 | 0.40 | 414 | 0.37 | -0.2125 | -0.0175 | +0.0925 | 0.1600 | 78 | 6 | -0.0310 | sep0− |
| quick40_t1 | +0.0917 | +0.0712 | **-0.0206** | 0.0180 | 0.0162 | 0.0161 | 626 | 301/165 | 0.74 | 0.65 | 0.40 | 416 | 0.41 | -0.2275 | -0.0125 | +0.1025 | 0.1720 | 84 | 7 | -0.0310 | sep0− |
| dump_twap | +0.0808 | +0.0781 | **-0.0027** | 0.0118 | 0.0109 | 0.0103 | 626 | 301/165 | 0.70 | 0.69 | 0.23 | 249 | 0.45 | -0.1175 | -0.0025 | +0.0475 | 0.1147 | 90 | 7 | -0.0129 |  |
| dump_h30 | +0.0795 | +0.0747 | **-0.0048** | 0.0127 | 0.0117 | 0.0109 | 626 | 301/165 | 0.69 | 0.68 | 0.24 | 209 | 0.48 | -0.1625 | -0.0025 | +0.1025 | 0.1206 | 44 | 7 | -0.0167 |  |
| twap | +0.0747 | +0.0683 | **-0.0063** | 0.0121 | 0.0114 | 0.0102 | 626 | 301/165 | 0.63 | 0.61 | 0.21 | 422 | 0.41 | -0.1175 | -0.0025 | +0.0825 | 0.1151 | 233 | 7 | -0.0117 |  |
| 40late | +0.0845 | +0.0771 | **-0.0074** | 0.0129 | 0.0128 | 0.0103 | 626 | 301/165 | 0.69 | 0.66 | 0.24 | 382 | 0.37 | -0.1325 | -0.0075 | +0.0725 | 0.1278 | 112 | 7 | -0.0140 |  |
| 20x5 | +0.0761 | +0.0650 | **-0.0111** | 0.0126 | 0.0119 | 0.0106 | 626 | 301/165 | 0.65 | 0.61 | 0.20 | 393 | 0.40 | -0.1575 | -0.0075 | +0.0925 | 0.1213 | 131 | 7 | -0.0162 |  |
| 17x5_15 | +0.0699 | +0.0650 | **-0.0049** | 0.0130 | 0.0120 | 0.0110 | 626 | 301/165 | 0.61 | 0.61 | 0.19 | 393 | 0.39 | -0.1375 | -0.0075 | +0.1025 | 0.1199 | 219 | 7 | -0.0083 |  |
| 35_60 | +0.0826 | +0.0713 | **-0.0113** | 0.0104 | 0.0091 | 0.0102 | 626 | 301/165 | 0.72 | 0.68 | 0.19 | 292 | 0.43 | -0.1725 | -0.0075 | +0.0925 | 0.1096 | 91 | 7 | -0.0171 | sep0− |
| 40_30 | +0.0797 | +0.0677 | **-0.0120** | 0.0126 | 0.0095 | 0.0116 | 626 | 301/165 | 0.71 | 0.66 | 0.19 | 301 | 0.38 | -0.1475 | -0.0125 | +0.0725 | 0.1010 | 88 | 7 | -0.0144 |  |
| late60 | +0.0892 | +0.0818 | **-0.0073** | 0.0111 | 0.0098 | 0.0098 | 626 | 301/165 | 0.71 | 0.69 | 0.23 | 239 | 0.41 | -0.1775 | -0.0075 | +0.0675 | 0.1007 | 30 | 7 | -0.0133 |  |
| 35_30_30 | +0.0746 | +0.0655 | **-0.0091** | 0.0108 | 0.0099 | 0.0095 | 626 | 301/165 | 0.68 | 0.65 | 0.19 | 354 | 0.38 | -0.1375 | -0.0075 | +0.0925 | 0.1033 | 166 | 7 | -0.0120 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, dump_twap, dump_h30, twap, 40late, 17x5_15, late60, 35_30_30} — 12 of 18 ranked families; means inside the set span -0.0091 … +0.0063.


### deployed_2h · lane W · faithful (no protection) · flow all-wallet · window slot · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0933 | +0.0958 | **+0.0025** | 0.0039 | 0.0037 | 0.0037 | 626 | 301/165 | 0.76 | 0.76 | 0.51 | 322 | 0.81 | -0.0275 | +0.0025 | +0.0375 | 0.0435 | 0 | 1 | +0.0001 |  |
| hold5 | +0.0899 | +0.0904 | **+0.0005** | 0.0032 | 0.0031 | 0.0034 | 626 | 301/165 | 0.74 | 0.73 | 0.28 | 174 | 0.70 | -0.0675 | +0.0025 | +0.0675 | 0.0408 | 0 | 2 | +0.0005 |  |
| hold6 | +0.0905 | +0.0914 | **+0.0009** | 0.0027 | 0.0027 | 0.0024 | 626 | 301/165 | 0.73 | 0.73 | 0.24 | 151 | 0.74 | -0.0425 | +0.0025 | +0.0525 | 0.0298 | 0 | 2 | +0.0009 |  |
| hold7 | +0.0910 | +0.0927 | **+0.0017** | 0.0028 | 0.0028 | 0.0025 | 626 | 301/165 | 0.72 | 0.72 | 0.26 | 162 | 0.70 | -0.0375 | +0.0025 | +0.0475 | 0.0305 | 0 | 2 | +0.0017 |  |
| quick35_t0 | +0.0820 | +0.0827 | **+0.0007** | 0.0061 | 0.0062 | 0.0054 | 626 | 301/165 | 0.72 | 0.71 | 0.17 | 209 | 0.50 | -0.1125 | -0.0025 | +0.1075 | 0.0667 | 0 | 5 | -0.0055 |  |
| quick40_t0 | +0.0829 | +0.0827 | **-0.0002** | 0.0056 | 0.0059 | 0.0053 | 626 | 301/165 | 0.73 | 0.70 | 0.17 | 217 | 0.46 | -0.1175 | -0.0075 | +0.1275 | 0.0702 | 0 | 5 | -0.0039 |  |
| quick35_t1 | +0.0897 | +0.0877 | **-0.0020** | 0.0091 | 0.0089 | 0.0081 | 626 | 301/165 | 0.74 | 0.69 | 0.39 | 414 | 0.48 | -0.1175 | -0.0025 | +0.0925 | 0.0980 | 0 | 5 | -0.0101 |  |
| quick40_t1 | +0.0917 | +0.0875 | **-0.0042** | 0.0086 | 0.0084 | 0.0080 | 626 | 301/165 | 0.74 | 0.69 | 0.39 | 416 | 0.50 | -0.1325 | -0.0025 | +0.1075 | 0.0975 | 0 | 5 | -0.0101 |  |
| dump_twap | +0.0808 | +0.0771 | **-0.0037** | 0.0044 | 0.0039 | 0.0044 | 626 | 301/165 | 0.70 | 0.68 | 0.25 | 249 | 0.53 | -0.0725 | +0.0025 | +0.0425 | 0.0461 | 24 | 5 | -0.0054 |  |
| dump_h30 | +0.0795 | +0.0757 | **-0.0038** | 0.0043 | 0.0042 | 0.0043 | 626 | 301/165 | 0.69 | 0.68 | 0.24 | 209 | 0.56 | -0.1125 | +0.0025 | +0.0575 | 0.0513 | 0 | 5 | -0.0069 |  |
| twap | +0.0747 | +0.0733 | **-0.0014** | 0.0055 | 0.0057 | 0.0048 | 626 | 301/165 | 0.63 | 0.62 | 0.23 | 422 | 0.47 | -0.0625 | -0.0025 | +0.0525 | 0.0613 | 57 | 7 | -0.0052 |  |
| 40late | +0.0845 | +0.0842 | **-0.0004** | 0.0054 | 0.0054 | 0.0044 | 626 | 301/165 | 0.69 | 0.68 | 0.25 | 382 | 0.49 | -0.0625 | -0.0025 | +0.0625 | 0.0536 | 0 | 7 | -0.0048 |  |
| 20x5 | +0.0761 | +0.0725 | **-0.0035** | 0.0046 | 0.0049 | 0.0040 | 626 | 301/165 | 0.65 | 0.62 | 0.21 | 393 | 0.44 | -0.0675 | -0.0025 | +0.0625 | 0.0545 | 0 | 7 | -0.0069 |  |
| 17x5_15 | +0.0699 | +0.0695 | **-0.0005** | 0.0058 | 0.0055 | 0.0049 | 626 | 301/165 | 0.61 | 0.62 | 0.21 | 393 | 0.46 | -0.0675 | -0.0025 | +0.0625 | 0.0568 | 34 | 7 | -0.0024 |  |
| 35_60 | +0.0826 | +0.0823 | **-0.0003** | 0.0057 | 0.0055 | 0.0053 | 626 | 301/165 | 0.72 | 0.71 | 0.19 | 292 | 0.54 | -0.0925 | +0.0025 | +0.0625 | 0.0621 | 0 | 5 | -0.0040 |  |
| 40_30 | +0.0797 | +0.0764 | **-0.0033** | 0.0041 | 0.0039 | 0.0035 | 626 | 301/165 | 0.71 | 0.69 | 0.19 | 301 | 0.47 | -0.0775 | -0.0025 | +0.0525 | 0.0408 | 0 | 5 | -0.0041 |  |
| late60 | +0.0892 | +0.0876 | **-0.0016** | 0.0052 | 0.0048 | 0.0050 | 626 | 301/165 | 0.71 | 0.69 | 0.23 | 239 | 0.49 | -0.0925 | -0.0025 | +0.0525 | 0.0568 | 0 | 5 | -0.0053 |  |
| 35_30_30 | +0.0746 | +0.0717 | **-0.0029** | 0.0046 | 0.0042 | 0.0040 | 626 | 301/165 | 0.68 | 0.67 | 0.20 | 354 | 0.50 | -0.0675 | -0.0025 | +0.0525 | 0.0435 | 0 | 7 | -0.0041 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, twap, 40late, 20x5, 17x5_15, 35_60, late60, 35_30_30} — 15 of 18 ranked families; means inside the set span -0.0042 … +0.0025.


### deployed_2h · lane W · faithful (no protection) · flow all-wallet · window slot · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0933 | +0.0973 | **+0.0040** | 0.0057 | 0.0054 | 0.0055 | 626 | 301/165 | 0.76 | 0.76 | 0.51 | 322 | 0.77 | -0.0475 | +0.0025 | +0.0525 | 0.0648 | 0 | 2 | -0.0015 |  |
| hold5 | +0.0899 | +0.0915 | **+0.0015** | 0.0043 | 0.0040 | 0.0043 | 626 | 301/165 | 0.74 | 0.74 | 0.28 | 174 | 0.64 | -0.0725 | +0.0025 | +0.0975 | 0.0497 | 0 | 2 | +0.0015 |  |
| hold6 | +0.0905 | +0.0923 | **+0.0018** | 0.0037 | 0.0034 | 0.0035 | 626 | 301/165 | 0.73 | 0.73 | 0.24 | 151 | 0.70 | -0.0475 | +0.0025 | +0.0575 | 0.0412 | 0 | 2 | +0.0018 |  |
| hold7 | +0.0910 | +0.0943 | **+0.0033** | 0.0032 | 0.0032 | 0.0032 | 626 | 301/165 | 0.72 | 0.72 | 0.26 | 162 | 0.67 | -0.0425 | +0.0025 | +0.0725 | 0.0395 | 0 | 2 | +0.0033 | sep0+ |
| quick35_t0 | +0.0820 | +0.0813 | **-0.0007** | 0.0077 | 0.0080 | 0.0067 | 626 | 301/165 | 0.72 | 0.70 | 0.17 | 209 | 0.46 | -0.1475 | -0.0075 | +0.1375 | 0.0870 | 0 | 5 | -0.0068 |  |
| quick40_t0 | +0.0829 | +0.0797 | **-0.0031** | 0.0068 | 0.0070 | 0.0062 | 626 | 301/165 | 0.73 | 0.70 | 0.17 | 217 | 0.46 | -0.1575 | -0.0075 | +0.1175 | 0.0803 | 0 | 5 | -0.0069 |  |
| quick35_t1 | +0.0897 | +0.0823 | **-0.0074** | 0.0127 | 0.0121 | 0.0107 | 626 | 301/165 | 0.74 | 0.66 | 0.40 | 414 | 0.43 | -0.1525 | -0.0075 | +0.1325 | 0.1222 | 0 | 6 | -0.0174 |  |
| quick40_t1 | +0.0917 | +0.0808 | **-0.0109** | 0.0121 | 0.0113 | 0.0109 | 626 | 301/165 | 0.74 | 0.68 | 0.39 | 416 | 0.46 | -0.1725 | -0.0075 | +0.1225 | 0.1252 | 0 | 7 | -0.0202 |  |
| dump_twap | +0.0808 | +0.0768 | **-0.0040** | 0.0056 | 0.0048 | 0.0054 | 626 | 301/165 | 0.70 | 0.69 | 0.23 | 249 | 0.48 | -0.0925 | -0.0025 | +0.0425 | 0.0577 | 50 | 5 | -0.0067 |  |
| dump_h30 | +0.0795 | +0.0743 | **-0.0052** | 0.0067 | 0.0061 | 0.0064 | 626 | 301/165 | 0.69 | 0.69 | 0.24 | 209 | 0.52 | -0.1375 | +0.0025 | +0.0975 | 0.0696 | 1 | 5 | -0.0092 |  |
| twap | +0.0747 | +0.0720 | **-0.0027** | 0.0066 | 0.0067 | 0.0058 | 626 | 301/165 | 0.63 | 0.62 | 0.21 | 422 | 0.45 | -0.0925 | -0.0025 | +0.0725 | 0.0722 | 123 | 7 | -0.0075 |  |
| 40late | +0.0845 | +0.0814 | **-0.0031** | 0.0066 | 0.0069 | 0.0054 | 626 | 301/165 | 0.69 | 0.67 | 0.24 | 382 | 0.46 | -0.0775 | -0.0025 | +0.0725 | 0.0702 | 0 | 7 | -0.0091 |  |
| 20x5 | +0.0761 | +0.0691 | **-0.0070** | 0.0065 | 0.0069 | 0.0061 | 626 | 301/165 | 0.65 | 0.61 | 0.21 | 393 | 0.42 | -0.1025 | -0.0075 | +0.0725 | 0.0810 | 10 | 7 | -0.0109 | sep0− |
| 17x5_15 | +0.0699 | +0.0674 | **-0.0026** | 0.0097 | 0.0086 | 0.0079 | 626 | 301/165 | 0.61 | 0.61 | 0.20 | 393 | 0.42 | -0.0925 | -0.0025 | +0.0825 | 0.0822 | 132 | 7 | -0.0050 |  |
| 35_60 | +0.0826 | +0.0810 | **-0.0015** | 0.0068 | 0.0063 | 0.0068 | 626 | 301/165 | 0.72 | 0.70 | 0.19 | 292 | 0.53 | -0.1175 | +0.0025 | +0.0775 | 0.0769 | 0 | 7 | -0.0055 |  |
| 40_30 | +0.0797 | +0.0755 | **-0.0042** | 0.0061 | 0.0058 | 0.0054 | 626 | 301/165 | 0.71 | 0.69 | 0.20 | 301 | 0.48 | -0.1025 | -0.0025 | +0.0775 | 0.0628 | 0 | 6 | -0.0058 |  |
| late60 | +0.0892 | +0.0874 | **-0.0017** | 0.0067 | 0.0065 | 0.0062 | 626 | 301/165 | 0.71 | 0.69 | 0.23 | 239 | 0.45 | -0.1175 | -0.0025 | +0.0925 | 0.0741 | 0 | 5 | -0.0055 |  |
| 35_30_30 | +0.0746 | +0.0704 | **-0.0042** | 0.0061 | 0.0062 | 0.0051 | 626 | 301/165 | 0.68 | 0.67 | 0.20 | 354 | 0.44 | -0.0975 | -0.0025 | +0.0775 | 0.0648 | 4 | 7 | -0.0062 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, twap, 40late, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 14 of 18 ranked families; means inside the set span -0.0074 … +0.0040.


### deployed_2h · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0739 | +0.0545 | **-0.0194** | 0.0340 | 0.0293 | 0.0340 | 186 | 186/44 | 0.76 | 0.54 | 0.56 | 104 | 0.18 | -0.2225 | -0.0575 | +0.0375 | 0.1995 | 27 | 0 | -0.0194 |  |
| hold5 | +0.0784 | +0.0305 | **-0.0479** | 0.0407 | 0.0325 | 0.0407 | 186 | 186/44 | 0.62 | 0.41 | 0.52 | 96 | 0.23 | -0.3575 | -0.0775 | +0.0525 | 0.2207 | 30 | 0 | -0.0479 | sep0− |
| hold6 | +0.0762 | +0.0289 | **-0.0473** | 0.0386 | 0.0319 | 0.0386 | 186 | 186/44 | 0.59 | 0.40 | 0.51 | 94 | 0.24 | -0.3525 | -0.0825 | +0.0375 | 0.2170 | 30 | 0 | -0.0473 | sep0− |
| hold7 | +0.0702 | +0.0234 | **-0.0468** | 0.0428 | 0.0312 | 0.0428 | 186 | 186/44 | 0.58 | 0.39 | 0.49 | 92 | 0.24 | -0.3075 | -0.0825 | +0.0475 | 0.2124 | 30 | 0 | -0.0468 | sep0− |
| quick35_t0 | +0.0524 | +0.0245 | **-0.0279** | 0.0351 | 0.0225 | 0.0351 | 186 | 186/44 | 0.57 | 0.42 | 0.23 | 85 | 0.31 | -0.2675 | -0.0525 | +0.1375 | 0.1531 | 34 | 0 | -0.0279 |  |
| quick40_t0 | +0.0456 | +0.0244 | **-0.0212** | 0.0308 | 0.0205 | 0.0308 | 186 | 186/44 | 0.59 | 0.46 | 0.22 | 82 | 0.34 | -0.2525 | -0.0475 | +0.1275 | 0.1396 | 36 | 0 | -0.0212 |  |
| quick35_t1 | +0.0634 | +0.0289 | **-0.0345** | 0.0457 | 0.0340 | 0.0457 | 186 | 186/44 | 0.58 | 0.44 | 0.49 | 137 | 0.26 | -0.2725 | -0.0675 | +0.1475 | 0.2310 | 59 | 0 | -0.0345 |  |
| quick40_t1 | +0.0582 | +0.0285 | **-0.0297** | 0.0413 | 0.0335 | 0.0413 | 186 | 186/44 | 0.59 | 0.46 | 0.49 | 135 | 0.29 | -0.2775 | -0.0575 | +0.1525 | 0.2277 | 64 | 0 | -0.0297 |  |
| dump_twap | +0.0392 | +0.0244 | **-0.0149** | 0.0277 | 0.0222 | 0.0277 | 186 | 186/44 | 0.56 | 0.38 | 0.40 | 97 | 0.31 | -0.2075 | -0.0575 | +0.1075 | 0.1510 | 56 | 0 | -0.0149 |  |
| dump_h30 | +0.0341 | +0.0222 | **-0.0118** | 0.0198 | 0.0193 | 0.0198 | 186 | 186/44 | 0.54 | 0.38 | 0.39 | 88 | 0.33 | -0.1975 | -0.0575 | +0.0975 | 0.1313 | 43 | 0 | -0.0118 |  |
| twap | +0.0374 | +0.0308 | **-0.0067** | 0.0362 | 0.0287 | 0.0362 | 186 | 186/44 | 0.48 | 0.42 | 0.33 | 160 | 0.51 | -0.2325 | +0.0025 | +0.1725 | 0.1950 | 140 | 0 | -0.0067 |  |
| 40late | +0.0510 | +0.0240 | **-0.0270** | 0.0389 | 0.0278 | 0.0389 | 186 | 186/44 | 0.56 | 0.40 | 0.36 | 141 | 0.40 | -0.2675 | -0.0175 | +0.1775 | 0.1890 | 99 | 0 | -0.0270 |  |
| 20x5 | +0.0349 | +0.0294 | **-0.0055** | 0.0323 | 0.0290 | 0.0323 | 186 | 186/44 | 0.47 | 0.43 | 0.33 | 152 | 0.47 | -0.2525 | -0.0025 | +0.2375 | 0.1975 | 111 | 0 | -0.0055 |  |
| 17x5_15 | +0.0301 | +0.0330 | **+0.0028** | 0.0262 | 0.0268 | 0.0262 | 186 | 186/44 | 0.46 | 0.43 | 0.30 | 155 | 0.55 | -0.1825 | +0.0025 | +0.1775 | 0.1825 | 129 | 0 | +0.0028 |  |
| 35_60 | +0.0444 | +0.0230 | **-0.0214** | 0.0310 | 0.0215 | 0.0310 | 186 | 186/44 | 0.56 | 0.41 | 0.27 | 120 | 0.35 | -0.2225 | -0.0075 | +0.0575 | 0.1459 | 67 | 0 | -0.0214 |  |
| 40_30 | +0.0412 | +0.0255 | **-0.0157** | 0.0182 | 0.0159 | 0.0182 | 186 | 186/44 | 0.54 | 0.44 | 0.25 | 117 | 0.41 | -0.1525 | -0.0175 | +0.1225 | 0.1079 | 70 | 0 | -0.0157 |  |
| late60 | +0.0481 | +0.0175 | **-0.0306** | 0.0416 | 0.0301 | 0.0416 | 186 | 186/44 | 0.51 | 0.39 | 0.37 | 114 | 0.35 | -0.2825 | -0.0375 | +0.1825 | 0.2045 | 59 | 0 | -0.0306 |  |
| 35_30_30 | +0.0366 | +0.0302 | **-0.0064** | 0.0156 | 0.0167 | 0.0156 | 186 | 186/44 | 0.51 | 0.42 | 0.25 | 134 | 0.46 | -0.1425 | -0.0025 | +0.0725 | 0.1133 | 105 | 0 | -0.0064 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 16 of 18 ranked families; means inside the set span -0.0468 … +0.0028.


### deployed_2h · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0739 | +0.0822 | **+0.0083** | 0.0219 | 0.0148 | 0.0219 | 186 | 186/44 | 0.76 | 0.76 | 0.56 | 104 | 0.75 | -0.0375 | +0.0025 | +0.0225 | 0.1004 | 0 | 0 | +0.0083 |  |
| hold5 | +0.0784 | +0.0735 | **-0.0049** | 0.0078 | 0.0072 | 0.0078 | 186 | 186/44 | 0.62 | 0.58 | 0.52 | 96 | 0.66 | -0.0825 | +0.0025 | +0.0525 | 0.0490 | 0 | 0 | -0.0049 |  |
| hold6 | +0.0762 | +0.0748 | **-0.0014** | 0.0095 | 0.0078 | 0.0095 | 186 | 186/44 | 0.59 | 0.59 | 0.51 | 94 | 0.74 | -0.0475 | +0.0025 | +0.0575 | 0.0528 | 0 | 0 | -0.0014 |  |
| hold7 | +0.0702 | +0.0581 | **-0.0122** | 0.0100 | 0.0091 | 0.0100 | 186 | 186/44 | 0.58 | 0.54 | 0.49 | 92 | 0.61 | -0.0975 | +0.0025 | +0.0075 | 0.0616 | 0 | 0 | -0.0122 | sep0− |
| quick35_t0 | +0.0524 | +0.0343 | **-0.0181** | 0.0250 | 0.0149 | 0.0250 | 186 | 186/44 | 0.57 | 0.49 | 0.23 | 85 | 0.40 | -0.1825 | -0.0125 | +0.0725 | 0.1015 | 0 | 0 | -0.0181 |  |
| quick40_t0 | +0.0456 | +0.0300 | **-0.0156** | 0.0216 | 0.0144 | 0.0216 | 186 | 186/44 | 0.59 | 0.51 | 0.22 | 82 | 0.41 | -0.1675 | -0.0075 | +0.0575 | 0.0981 | 0 | 0 | -0.0156 |  |
| quick35_t1 | +0.0634 | +0.0396 | **-0.0238** | 0.0250 | 0.0180 | 0.0250 | 186 | 186/44 | 0.58 | 0.48 | 0.45 | 137 | 0.28 | -0.1475 | -0.0425 | +0.0725 | 0.1225 | 0 | 0 | -0.0238 |  |
| quick40_t1 | +0.0582 | +0.0391 | **-0.0191** | 0.0228 | 0.0189 | 0.0228 | 186 | 186/44 | 0.59 | 0.51 | 0.45 | 135 | 0.30 | -0.1575 | -0.0275 | +0.0475 | 0.1284 | 0 | 0 | -0.0191 |  |
| dump_twap | +0.0392 | +0.0300 | **-0.0092** | 0.0137 | 0.0097 | 0.0137 | 186 | 186/44 | 0.56 | 0.48 | 0.38 | 97 | 0.52 | -0.1175 | +0.0025 | +0.0525 | 0.0663 | 13 | 0 | -0.0092 |  |
| dump_h30 | +0.0341 | +0.0269 | **-0.0072** | 0.0072 | 0.0054 | 0.0072 | 186 | 186/44 | 0.54 | 0.47 | 0.37 | 88 | 0.59 | -0.1075 | +0.0025 | +0.0425 | 0.0369 | 0 | 0 | -0.0072 | sep0− |
| twap | +0.0374 | +0.0252 | **-0.0122** | 0.0184 | 0.0118 | 0.0184 | 186 | 186/44 | 0.48 | 0.45 | 0.33 | 160 | 0.48 | -0.1175 | -0.0025 | +0.0425 | 0.0803 | 28 | 0 | -0.0122 |  |
| 40late | +0.0510 | +0.0294 | **-0.0216** | 0.0147 | 0.0110 | 0.0147 | 186 | 186/44 | 0.56 | 0.47 | 0.35 | 141 | 0.41 | -0.1225 | -0.0075 | +0.0625 | 0.0746 | 0 | 0 | -0.0216 | sep0− |
| 20x5 | +0.0349 | +0.0267 | **-0.0082** | 0.0136 | 0.0108 | 0.0136 | 186 | 186/44 | 0.47 | 0.45 | 0.32 | 152 | 0.47 | -0.1125 | -0.0025 | +0.0475 | 0.0732 | 0 | 0 | -0.0082 |  |
| 17x5_15 | +0.0301 | +0.0289 | **-0.0013** | 0.0102 | 0.0092 | 0.0102 | 186 | 186/44 | 0.46 | 0.44 | 0.30 | 155 | 0.54 | -0.0725 | +0.0025 | +0.0475 | 0.0626 | 22 | 0 | -0.0013 |  |
| 35_60 | +0.0444 | +0.0305 | **-0.0139** | 0.0196 | 0.0133 | 0.0196 | 186 | 186/44 | 0.56 | 0.48 | 0.26 | 120 | 0.42 | -0.1275 | -0.0025 | +0.0425 | 0.0905 | 0 | 0 | -0.0139 |  |
| 40_30 | +0.0412 | +0.0325 | **-0.0087** | 0.0110 | 0.0087 | 0.0110 | 186 | 186/44 | 0.54 | 0.50 | 0.25 | 117 | 0.48 | -0.0875 | -0.0025 | +0.0475 | 0.0593 | 0 | 0 | -0.0087 |  |
| late60 | +0.0481 | +0.0371 | **-0.0110** | 0.0208 | 0.0149 | 0.0208 | 186 | 186/44 | 0.51 | 0.47 | 0.38 | 114 | 0.46 | -0.1325 | -0.0075 | +0.0575 | 0.1011 | 0 | 0 | -0.0110 |  |
| 35_30_30 | +0.0366 | +0.0341 | **-0.0025** | 0.0075 | 0.0068 | 0.0075 | 186 | 186/44 | 0.51 | 0.47 | 0.26 | 134 | 0.56 | -0.0575 | +0.0025 | +0.0425 | 0.0462 | 0 | 0 | -0.0025 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 17 of 18 ranked families; means inside the set span -0.0238 … +0.0083.


### deployed_2h · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0739 | +0.0870 | **+0.0131** | 0.0202 | 0.0157 | 0.0202 | 186 | 186/44 | 0.76 | 0.75 | 0.56 | 104 | 0.68 | -0.0525 | +0.0025 | +0.0725 | 0.1066 | 0 | 0 | +0.0131 |  |
| hold5 | +0.0784 | +0.0711 | **-0.0073** | 0.0119 | 0.0101 | 0.0119 | 186 | 186/44 | 0.62 | 0.58 | 0.52 | 96 | 0.61 | -0.0875 | +0.0025 | +0.0725 | 0.0689 | 0 | 0 | -0.0073 |  |
| hold6 | +0.0762 | +0.0626 | **-0.0136** | 0.0093 | 0.0117 | 0.0093 | 186 | 186/44 | 0.59 | 0.55 | 0.51 | 94 | 0.57 | -0.1425 | +0.0025 | +0.0575 | 0.0795 | 0 | 0 | -0.0136 | sep0− |
| hold7 | +0.0702 | +0.0534 | **-0.0169** | 0.0101 | 0.0117 | 0.0101 | 186 | 186/44 | 0.58 | 0.52 | 0.49 | 92 | 0.54 | -0.1375 | +0.0025 | +0.0475 | 0.0793 | 0 | 0 | -0.0169 | sep0− |
| quick35_t0 | +0.0524 | +0.0308 | **-0.0216** | 0.0298 | 0.0203 | 0.0298 | 186 | 186/44 | 0.57 | 0.46 | 0.23 | 85 | 0.35 | -0.2325 | -0.0275 | +0.0675 | 0.1379 | 0 | 0 | -0.0216 |  |
| quick40_t0 | +0.0456 | +0.0282 | **-0.0174** | 0.0249 | 0.0191 | 0.0249 | 186 | 186/44 | 0.59 | 0.48 | 0.22 | 82 | 0.40 | -0.2175 | -0.0225 | +0.0675 | 0.1298 | 0 | 0 | -0.0174 |  |
| quick35_t1 | +0.0634 | +0.0353 | **-0.0281** | 0.0333 | 0.0235 | 0.0333 | 186 | 186/44 | 0.58 | 0.47 | 0.47 | 137 | 0.29 | -0.2175 | -0.0375 | +0.1225 | 0.1596 | 0 | 0 | -0.0281 |  |
| quick40_t1 | +0.0582 | +0.0317 | **-0.0265** | 0.0305 | 0.0254 | 0.0305 | 186 | 186/44 | 0.59 | 0.49 | 0.46 | 135 | 0.30 | -0.2275 | -0.0375 | +0.1175 | 0.1724 | 0 | 0 | -0.0265 |  |
| dump_twap | +0.0392 | +0.0298 | **-0.0094** | 0.0148 | 0.0140 | 0.0148 | 186 | 186/44 | 0.56 | 0.47 | 0.37 | 97 | 0.53 | -0.1625 | +0.0025 | +0.0875 | 0.0951 | 34 | 0 | -0.0094 |  |
| dump_h30 | +0.0341 | +0.0222 | **-0.0119** | 0.0085 | 0.0089 | 0.0085 | 186 | 186/44 | 0.54 | 0.47 | 0.38 | 88 | 0.61 | -0.1525 | +0.0025 | +0.0625 | 0.0606 | 1 | 0 | -0.0119 | sep0− |
| twap | +0.0374 | +0.0289 | **-0.0086** | 0.0260 | 0.0175 | 0.0260 | 186 | 186/44 | 0.48 | 0.45 | 0.32 | 160 | 0.47 | -0.1375 | -0.0025 | +0.0825 | 0.1192 | 95 | 0 | -0.0086 |  |
| 40late | +0.0510 | +0.0248 | **-0.0262** | 0.0252 | 0.0168 | 0.0252 | 186 | 186/44 | 0.56 | 0.44 | 0.34 | 141 | 0.38 | -0.1725 | -0.0175 | +0.0825 | 0.1142 | 0 | 0 | -0.0262 | sep0− |
| 20x5 | +0.0349 | +0.0255 | **-0.0095** | 0.0196 | 0.0161 | 0.0196 | 186 | 186/44 | 0.47 | 0.44 | 0.32 | 152 | 0.47 | -0.1425 | -0.0025 | +0.1075 | 0.1096 | 11 | 0 | -0.0095 |  |
| 17x5_15 | +0.0301 | +0.0256 | **-0.0046** | 0.0168 | 0.0165 | 0.0168 | 186 | 186/44 | 0.46 | 0.45 | 0.29 | 155 | 0.52 | -0.1325 | +0.0025 | +0.0825 | 0.1122 | 90 | 0 | -0.0046 |  |
| 35_60 | +0.0444 | +0.0279 | **-0.0165** | 0.0248 | 0.0168 | 0.0248 | 186 | 186/44 | 0.56 | 0.46 | 0.27 | 120 | 0.40 | -0.1425 | -0.0075 | +0.0375 | 0.1143 | 0 | 0 | -0.0165 |  |
| 40_30 | +0.0412 | +0.0321 | **-0.0091** | 0.0143 | 0.0123 | 0.0143 | 186 | 186/44 | 0.54 | 0.48 | 0.26 | 117 | 0.45 | -0.1125 | -0.0025 | +0.0725 | 0.0839 | 0 | 0 | -0.0091 |  |
| late60 | +0.0481 | +0.0290 | **-0.0191** | 0.0260 | 0.0201 | 0.0260 | 186 | 186/44 | 0.51 | 0.46 | 0.37 | 114 | 0.39 | -0.1875 | -0.0125 | +0.0825 | 0.1368 | 0 | 0 | -0.0191 |  |
| 35_30_30 | +0.0366 | +0.0304 | **-0.0062** | 0.0096 | 0.0094 | 0.0096 | 186 | 186/44 | 0.51 | 0.46 | 0.27 | 134 | 0.54 | -0.1075 | +0.0025 | +0.0625 | 0.0640 | 6 | 0 | -0.0062 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, quick35_t0, quick40_t0, dump_twap, twap, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 12 of 18 ranked families; means inside the set span -0.0216 … +0.0131.


### deployed_2h · lane C · faithful (no protection) · flow all-wallet · window slot · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0739 | +0.0557 | **-0.0182** | 0.0236 | 0.0196 | 0.0236 | 186 | 186/44 | 0.76 | 0.73 | 0.56 | 104 | 0.57 | -0.1925 | +0.0025 | +0.0075 | 0.1330 | 5 | 0 | -0.0182 |  |
| hold5 | +0.0784 | +0.0781 | **-0.0002** | 0.0130 | 0.0133 | 0.0130 | 186 | 186/44 | 0.62 | 0.62 | 0.15 | 27 | 0.44 | -0.1325 | -0.0075 | +0.0325 | 0.0905 | 1 | 0 | -0.0002 | prov |
| hold6 | +0.0762 | +0.0680 | **-0.0082** | 0.0056 | 0.0049 | 0.0056 | 186 | 186/44 | 0.59 | 0.59 | 0.22 | 40 | 0.45 | -0.1525 | -0.0125 | +0.0175 | 0.0335 | 0 | 0 | -0.0082 | sep0− |
| hold7 | +0.0702 | +0.0565 | **-0.0137** | 0.0125 | 0.0095 | 0.0125 | 186 | 186/44 | 0.58 | 0.56 | 0.25 | 46 | 0.30 | -0.1325 | -0.0175 | +0.0075 | 0.0644 | 0 | 0 | -0.0137 | sep0− |
| quick35_t0 | +0.0524 | +0.0212 | **-0.0312** | 0.0261 | 0.0176 | 0.0261 | 186 | 186/44 | 0.57 | 0.47 | 0.15 | 57 | 0.23 | -0.3075 | -0.0725 | +0.1175 | 0.1194 | 10 | 0 | -0.0312 | sep0− |
| quick40_t0 | +0.0456 | +0.0261 | **-0.0195** | 0.0234 | 0.0182 | 0.0234 | 186 | 186/44 | 0.59 | 0.52 | 0.15 | 55 | 0.25 | -0.3325 | -0.0625 | +0.1225 | 0.1237 | 12 | 0 | -0.0195 |  |
| quick35_t1 | +0.0634 | +0.0275 | **-0.0359** | 0.0377 | 0.0290 | 0.0377 | 186 | 186/44 | 0.58 | 0.45 | 0.41 | 123 | 0.24 | -0.3025 | -0.0525 | +0.1125 | 0.1971 | 21 | 0 | -0.0359 |  |
| quick40_t1 | +0.0582 | +0.0270 | **-0.0312** | 0.0346 | 0.0301 | 0.0346 | 186 | 186/44 | 0.59 | 0.46 | 0.42 | 126 | 0.26 | -0.2475 | -0.0575 | +0.1075 | 0.2045 | 23 | 0 | -0.0312 |  |
| dump_twap | +0.0392 | +0.0321 | **-0.0072** | 0.0115 | 0.0099 | 0.0115 | 186 | 186/44 | 0.56 | 0.54 | 0.18 | 49 | 0.43 | -0.2125 | -0.0125 | +0.0875 | 0.0671 | 17 | 0 | -0.0072 |  |
| dump_h30 | +0.0341 | +0.0297 | **-0.0043** | 0.0113 | 0.0100 | 0.0113 | 186 | 186/44 | 0.54 | 0.52 | 0.14 | 33 | 0.33 | -0.1525 | -0.0175 | +0.0125 | 0.0678 | 6 | 0 | -0.0043 |  |
| twap | +0.0374 | +0.0253 | **-0.0121** | 0.0173 | 0.0160 | 0.0173 | 186 | 186/44 | 0.48 | 0.45 | 0.16 | 101 | 0.44 | -0.2275 | -0.0125 | +0.1075 | 0.1086 | 58 | 0 | -0.0121 |  |
| 40late | +0.0510 | +0.0399 | **-0.0111** | 0.0228 | 0.0194 | 0.0228 | 186 | 186/44 | 0.56 | 0.46 | 0.20 | 94 | 0.28 | -0.2375 | -0.0275 | +0.1525 | 0.1320 | 30 | 0 | -0.0111 |  |
| 20x5 | +0.0349 | +0.0239 | **-0.0110** | 0.0208 | 0.0202 | 0.0208 | 186 | 186/44 | 0.47 | 0.43 | 0.18 | 105 | 0.36 | -0.1875 | -0.0125 | +0.1325 | 0.1374 | 39 | 0 | -0.0110 |  |
| 17x5_15 | +0.0301 | +0.0262 | **-0.0039** | 0.0189 | 0.0192 | 0.0189 | 186 | 186/44 | 0.46 | 0.44 | 0.16 | 94 | 0.45 | -0.1775 | -0.0075 | +0.1625 | 0.1305 | 55 | 0 | -0.0039 |  |
| 35_60 | +0.0444 | +0.0251 | **-0.0194** | 0.0249 | 0.0190 | 0.0249 | 186 | 186/44 | 0.56 | 0.48 | 0.16 | 78 | 0.31 | -0.2275 | -0.0125 | +0.0925 | 0.1292 | 22 | 0 | -0.0194 |  |
| 40_30 | +0.0412 | +0.0268 | **-0.0144** | 0.0143 | 0.0144 | 0.0143 | 186 | 186/44 | 0.54 | 0.42 | 0.18 | 85 | 0.34 | -0.1675 | -0.0375 | +0.0725 | 0.0980 | 29 | 0 | -0.0144 | sep0− |
| late60 | +0.0481 | +0.0438 | **-0.0043** | 0.0163 | 0.0163 | 0.0163 | 186 | 186/44 | 0.51 | 0.47 | 0.20 | 65 | 0.35 | -0.1425 | -0.0325 | +0.0975 | 0.1105 | 12 | 0 | -0.0043 |  |
| 35_30_30 | +0.0366 | +0.0287 | **-0.0078** | 0.0135 | 0.0148 | 0.0135 | 186 | 186/44 | 0.51 | 0.42 | 0.17 | 96 | 0.39 | -0.1475 | -0.0075 | +0.0875 | 0.1007 | 40 | 0 | -0.0078 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 17 of 17 ranked families; means inside the set span -0.0359 … -0.0039.


### deployed_2h · lane C · faithful (no protection) · flow all-wallet · window slot · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0739 | +0.0822 | **+0.0083** | 0.0219 | 0.0148 | 0.0219 | 186 | 186/44 | 0.76 | 0.76 | 0.56 | 104 | 0.75 | -0.0375 | +0.0025 | +0.0225 | 0.1004 | 0 | 0 | +0.0083 |  |
| hold5 | +0.0784 | +0.0777 | **-0.0007** | 0.0064 | 0.0060 | 0.0064 | 186 | 186/44 | 0.62 | 0.62 | 0.15 | 27 | 0.63 | -0.1325 | +0.0025 | +0.1475 | 0.0411 | 0 | 0 | -0.0007 | prov |
| hold6 | +0.0762 | +0.0793 | **+0.0032** | 0.0056 | 0.0053 | 0.0056 | 186 | 186/44 | 0.59 | 0.59 | 0.22 | 40 | 0.85 | -0.0275 | +0.0025 | +0.0575 | 0.0361 | 0 | 0 | +0.0032 |  |
| hold7 | +0.0702 | +0.0666 | **-0.0036** | 0.0100 | 0.0092 | 0.0100 | 186 | 186/44 | 0.58 | 0.58 | 0.25 | 46 | 0.54 | -0.0975 | +0.0025 | +0.0575 | 0.0626 | 0 | 0 | -0.0036 |  |
| quick35_t0 | +0.0524 | +0.0335 | **-0.0189** | 0.0199 | 0.0124 | 0.0199 | 186 | 186/44 | 0.57 | 0.51 | 0.15 | 57 | 0.33 | -0.2275 | -0.0625 | +0.1075 | 0.0841 | 0 | 0 | -0.0189 |  |
| quick40_t0 | +0.0456 | +0.0346 | **-0.0110** | 0.0196 | 0.0138 | 0.0196 | 186 | 186/44 | 0.59 | 0.54 | 0.15 | 55 | 0.36 | -0.1725 | -0.0425 | +0.1075 | 0.0938 | 0 | 0 | -0.0110 |  |
| quick35_t1 | +0.0634 | +0.0444 | **-0.0190** | 0.0240 | 0.0180 | 0.0240 | 186 | 186/44 | 0.58 | 0.50 | 0.40 | 123 | 0.28 | -0.1475 | -0.0425 | +0.0825 | 0.1221 | 0 | 0 | -0.0190 |  |
| quick40_t1 | +0.0582 | +0.0395 | **-0.0187** | 0.0217 | 0.0191 | 0.0217 | 186 | 186/44 | 0.59 | 0.53 | 0.43 | 126 | 0.30 | -0.1625 | -0.0325 | +0.0525 | 0.1301 | 0 | 0 | -0.0187 |  |
| dump_twap | +0.0392 | +0.0327 | **-0.0066** | 0.0085 | 0.0067 | 0.0085 | 186 | 186/44 | 0.56 | 0.54 | 0.19 | 49 | 0.41 | -0.1475 | -0.0125 | +0.0775 | 0.0456 | 4 | 0 | -0.0066 |  |
| dump_h30 | +0.0341 | +0.0323 | **-0.0018** | 0.0057 | 0.0044 | 0.0057 | 186 | 186/44 | 0.54 | 0.53 | 0.14 | 33 | 0.45 | -0.0775 | -0.0025 | +0.0625 | 0.0299 | 0 | 0 | -0.0018 |  |
| twap | +0.0374 | +0.0275 | **-0.0099** | 0.0127 | 0.0086 | 0.0127 | 186 | 186/44 | 0.48 | 0.46 | 0.19 | 101 | 0.44 | -0.1125 | -0.0075 | +0.0525 | 0.0585 | 12 | 0 | -0.0099 |  |
| 40late | +0.0510 | +0.0436 | **-0.0074** | 0.0111 | 0.0098 | 0.0111 | 186 | 186/44 | 0.56 | 0.48 | 0.22 | 94 | 0.40 | -0.1175 | -0.0125 | +0.0625 | 0.0668 | 0 | 0 | -0.0074 |  |
| 20x5 | +0.0349 | +0.0332 | **-0.0018** | 0.0091 | 0.0086 | 0.0091 | 186 | 186/44 | 0.47 | 0.46 | 0.20 | 105 | 0.47 | -0.0875 | -0.0025 | +0.0775 | 0.0585 | 0 | 0 | -0.0018 |  |
| 17x5_15 | +0.0301 | +0.0300 | **-0.0001** | 0.0099 | 0.0085 | 0.0099 | 186 | 186/44 | 0.46 | 0.46 | 0.17 | 94 | 0.48 | -0.0775 | -0.0075 | +0.0975 | 0.0580 | 10 | 0 | -0.0001 |  |
| 35_60 | +0.0444 | +0.0349 | **-0.0095** | 0.0172 | 0.0127 | 0.0172 | 186 | 186/44 | 0.56 | 0.51 | 0.18 | 78 | 0.36 | -0.1575 | -0.0075 | +0.0925 | 0.0862 | 0 | 0 | -0.0095 |  |
| 40_30 | +0.0412 | +0.0356 | **-0.0056** | 0.0115 | 0.0093 | 0.0115 | 186 | 186/44 | 0.54 | 0.51 | 0.19 | 85 | 0.45 | -0.1025 | -0.0025 | +0.0675 | 0.0630 | 0 | 0 | -0.0056 |  |
| late60 | +0.0481 | +0.0496 | **+0.0015** | 0.0118 | 0.0103 | 0.0118 | 186 | 186/44 | 0.51 | 0.50 | 0.20 | 65 | 0.46 | -0.0875 | -0.0075 | +0.1175 | 0.0700 | 0 | 0 | +0.0015 |  |
| 35_30_30 | +0.0366 | +0.0349 | **-0.0017** | 0.0081 | 0.0072 | 0.0081 | 186 | 186/44 | 0.51 | 0.48 | 0.17 | 96 | 0.50 | -0.0625 | -0.0025 | +0.0675 | 0.0492 | 0 | 0 | -0.0017 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 17 of 17 ranked families; means inside the set span -0.0190 … +0.0083.


### deployed_2h · lane C · faithful (no protection) · flow all-wallet · window slot · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0739 | +0.0825 | **+0.0086** | 0.0212 | 0.0148 | 0.0212 | 186 | 186/44 | 0.76 | 0.76 | 0.56 | 104 | 0.72 | -0.0475 | +0.0025 | +0.0375 | 0.1005 | 0 | 0 | +0.0086 |  |
| hold5 | +0.0784 | +0.0811 | **+0.0027** | 0.0096 | 0.0092 | 0.0096 | 186 | 186/44 | 0.62 | 0.62 | 0.15 | 27 | 0.59 | -0.1325 | +0.0025 | +0.2425 | 0.0624 | 0 | 0 | +0.0027 | prov |
| hold6 | +0.0762 | +0.0764 | **+0.0003** | 0.0052 | 0.0055 | 0.0052 | 186 | 186/44 | 0.59 | 0.60 | 0.22 | 40 | 0.68 | -0.0875 | +0.0025 | +0.0525 | 0.0372 | 0 | 0 | +0.0003 |  |
| hold7 | +0.0702 | +0.0645 | **-0.0058** | 0.0119 | 0.0107 | 0.0119 | 186 | 186/44 | 0.58 | 0.57 | 0.25 | 46 | 0.39 | -0.1225 | -0.0125 | +0.0475 | 0.0725 | 0 | 0 | -0.0058 |  |
| quick35_t0 | +0.0524 | +0.0305 | **-0.0219** | 0.0225 | 0.0167 | 0.0225 | 186 | 186/44 | 0.57 | 0.51 | 0.15 | 57 | 0.32 | -0.2775 | -0.0625 | +0.0725 | 0.1136 | 0 | 0 | -0.0219 |  |
| quick40_t0 | +0.0456 | +0.0340 | **-0.0116** | 0.0229 | 0.0185 | 0.0229 | 186 | 186/44 | 0.59 | 0.54 | 0.15 | 55 | 0.35 | -0.3325 | -0.0475 | +0.1325 | 0.1261 | 0 | 0 | -0.0116 |  |
| quick35_t1 | +0.0634 | +0.0404 | **-0.0230** | 0.0315 | 0.0223 | 0.0315 | 186 | 186/44 | 0.58 | 0.48 | 0.41 | 123 | 0.30 | -0.2025 | -0.0375 | +0.1275 | 0.1518 | 0 | 0 | -0.0230 |  |
| quick40_t1 | +0.0582 | +0.0367 | **-0.0215** | 0.0308 | 0.0256 | 0.0308 | 186 | 186/44 | 0.59 | 0.49 | 0.42 | 126 | 0.28 | -0.2275 | -0.0475 | +0.1425 | 0.1742 | 0 | 0 | -0.0215 |  |
| dump_twap | +0.0392 | +0.0368 | **-0.0024** | 0.0122 | 0.0104 | 0.0122 | 186 | 186/44 | 0.56 | 0.54 | 0.20 | 49 | 0.45 | -0.1725 | -0.0075 | +0.1275 | 0.0705 | 13 | 0 | -0.0024 |  |
| dump_h30 | +0.0341 | +0.0323 | **-0.0018** | 0.0091 | 0.0082 | 0.0091 | 186 | 186/44 | 0.54 | 0.53 | 0.14 | 33 | 0.39 | -0.0875 | -0.0125 | +0.1075 | 0.0555 | 0 | 0 | -0.0018 |  |
| twap | +0.0374 | +0.0303 | **-0.0071** | 0.0143 | 0.0103 | 0.0143 | 186 | 186/44 | 0.48 | 0.46 | 0.18 | 101 | 0.43 | -0.1075 | -0.0075 | +0.0925 | 0.0703 | 34 | 0 | -0.0071 |  |
| 40late | +0.0510 | +0.0458 | **-0.0052** | 0.0191 | 0.0144 | 0.0191 | 186 | 186/44 | 0.56 | 0.47 | 0.21 | 94 | 0.32 | -0.1275 | -0.0175 | +0.1025 | 0.0978 | 0 | 0 | -0.0052 |  |
| 20x5 | +0.0349 | +0.0313 | **-0.0036** | 0.0122 | 0.0109 | 0.0122 | 186 | 186/44 | 0.47 | 0.45 | 0.19 | 105 | 0.43 | -0.0975 | -0.0025 | +0.0925 | 0.0743 | 2 | 0 | -0.0036 |  |
| 17x5_15 | +0.0301 | +0.0273 | **-0.0029** | 0.0137 | 0.0130 | 0.0137 | 186 | 186/44 | 0.46 | 0.45 | 0.17 | 94 | 0.51 | -0.1375 | +0.0025 | +0.1275 | 0.0887 | 37 | 0 | -0.0029 |  |
| 35_60 | +0.0444 | +0.0339 | **-0.0106** | 0.0214 | 0.0158 | 0.0214 | 186 | 186/44 | 0.56 | 0.51 | 0.17 | 78 | 0.35 | -0.1875 | -0.0075 | +0.0875 | 0.1076 | 0 | 0 | -0.0106 |  |
| 40_30 | +0.0412 | +0.0351 | **-0.0061** | 0.0133 | 0.0125 | 0.0133 | 186 | 186/44 | 0.54 | 0.48 | 0.18 | 85 | 0.41 | -0.1025 | -0.0175 | +0.1075 | 0.0848 | 0 | 0 | -0.0061 |  |
| late60 | +0.0481 | +0.0487 | **+0.0006** | 0.0150 | 0.0131 | 0.0150 | 186 | 186/44 | 0.51 | 0.49 | 0.20 | 65 | 0.43 | -0.1125 | -0.0125 | +0.1075 | 0.0892 | 0 | 0 | +0.0006 |  |
| 35_30_30 | +0.0366 | +0.0306 | **-0.0060** | 0.0096 | 0.0098 | 0.0096 | 186 | 186/44 | 0.51 | 0.46 | 0.18 | 96 | 0.45 | -0.1125 | -0.0025 | +0.0875 | 0.0664 | 2 | 0 | -0.0060 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 17 of 17 ranked families; means inside the set span -0.0230 … +0.0086.


### split · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0272 | +0.0174 | **-0.0098** | 0.0139 | 0.0133 | 0.0083 | 3121 | 703/244 | 0.55 | 0.40 | 0.44 | 1374 | 0.19 | -0.2125 | -0.0525 | +0.1975 | 0.2014 | 300 | 8 | -0.0156 |  |
| hold5 | +0.0207 | +0.0059 | **-0.0148** | 0.0173 | 0.0162 | 0.0102 | 3121 | 703/244 | 0.52 | 0.35 | 0.48 | 1511 | 0.23 | -0.2925 | -0.0625 | +0.2625 | 0.2242 | 432 | 12 | -0.0217 |  |
| hold6 | +0.0159 | +0.0038 | **-0.0122** | 0.0175 | 0.0164 | 0.0103 | 3121 | 703/244 | 0.51 | 0.35 | 0.47 | 1476 | 0.26 | -0.2925 | -0.0575 | +0.2775 | 0.2246 | 463 | 12 | -0.0190 |  |
| hold7 | +0.0146 | +0.0033 | **-0.0114** | 0.0172 | 0.0162 | 0.0101 | 3121 | 703/244 | 0.50 | 0.34 | 0.47 | 1481 | 0.26 | -0.2775 | -0.0625 | +0.2775 | 0.2231 | 479 | 12 | -0.0182 |  |
| quick35_t0 | +0.0104 | +0.0007 | **-0.0097** | 0.0116 | 0.0110 | 0.0066 | 3121 | 703/244 | 0.48 | 0.37 | 0.22 | 1399 | 0.33 | -0.2325 | -0.0425 | +0.2025 | 0.1498 | 572 | 12 | -0.0130 |  |
| quick40_t0 | +0.0104 | +0.0026 | **-0.0078** | 0.0106 | 0.0102 | 0.0060 | 3121 | 703/244 | 0.48 | 0.38 | 0.22 | 1378 | 0.34 | -0.2225 | -0.0325 | +0.2025 | 0.1377 | 604 | 12 | -0.0109 |  |
| quick35_t1 | +0.0135 | -0.0006 | **-0.0141** | 0.0190 | 0.0184 | 0.0096 | 3121 | 703/244 | 0.50 | 0.36 | 0.41 | 2042 | 0.30 | -0.2525 | -0.0575 | +0.2525 | 0.2313 | 846 | 12 | -0.0195 |  |
| quick40_t1 | +0.0139 | -0.0007 | **-0.0146** | 0.0184 | 0.0180 | 0.0092 | 3121 | 703/244 | 0.50 | 0.36 | 0.41 | 2027 | 0.30 | -0.2425 | -0.0575 | +0.2325 | 0.2263 | 888 | 12 | -0.0200 |  |
| dump_twap | +0.0116 | +0.0039 | **-0.0077** | 0.0162 | 0.0157 | 0.0086 | 3121 | 703/244 | 0.48 | 0.33 | 0.42 | 1558 | 0.27 | -0.2075 | -0.0475 | +0.2425 | 0.2101 | 747 | 12 | -0.0125 |  |
| dump_h30 | +0.0103 | +0.0028 | **-0.0075** | 0.0163 | 0.0159 | 0.0086 | 3121 | 703/244 | 0.47 | 0.33 | 0.42 | 1493 | 0.27 | -0.2175 | -0.0475 | +0.2525 | 0.2139 | 616 | 12 | -0.0126 |  |
| twap | -0.0039 | -0.0089 | **-0.0049** | 0.0191 | 0.0188 | 0.0086 | 3121 | 703/244 | 0.44 | 0.38 | 0.34 | 2739 | 0.39 | -0.1725 | -0.0125 | +0.1825 | 0.2119 | 2348 | 12 | -0.0094 |  |
| 40late | +0.0035 | -0.0051 | **-0.0085** | 0.0206 | 0.0200 | 0.0099 | 3121 | 703/244 | 0.47 | 0.36 | 0.37 | 2514 | 0.35 | -0.2125 | -0.0275 | +0.2075 | 0.2326 | 1592 | 12 | -0.0144 |  |
| 20x5 | -0.0040 | -0.0095 | **-0.0055** | 0.0209 | 0.0208 | 0.0089 | 3121 | 703/244 | 0.44 | 0.38 | 0.33 | 2577 | 0.38 | -0.2025 | -0.0175 | +0.2175 | 0.2312 | 1907 | 12 | -0.0102 |  |
| 17x5_15 | -0.0066 | -0.0081 | **-0.0015** | 0.0186 | 0.0185 | 0.0078 | 3121 | 703/244 | 0.43 | 0.39 | 0.32 | 2681 | 0.41 | -0.1675 | -0.0075 | +0.1875 | 0.2035 | 2227 | 12 | -0.0047 |  |
| 35_60 | +0.0085 | -0.0002 | **-0.0087** | 0.0117 | 0.0111 | 0.0066 | 3121 | 703/244 | 0.48 | 0.37 | 0.26 | 1979 | 0.33 | -0.1775 | -0.0075 | +0.1575 | 0.1479 | 1031 | 12 | -0.0121 |  |
| 40_30 | +0.0078 | -0.0021 | **-0.0099** | 0.0108 | 0.0103 | 0.0059 | 3121 | 703/244 | 0.47 | 0.38 | 0.25 | 1932 | 0.35 | -0.1675 | -0.0225 | +0.1425 | 0.1308 | 1059 | 12 | -0.0130 |  |
| late60 | +0.0046 | -0.0101 | **-0.0147** | 0.0175 | 0.0167 | 0.0096 | 3121 | 703/244 | 0.48 | 0.34 | 0.39 | 1934 | 0.34 | -0.2575 | -0.0325 | +0.2375 | 0.2165 | 914 | 12 | -0.0198 |  |
| 35_30_30 | +0.0030 | -0.0020 | **-0.0050** | 0.0131 | 0.0130 | 0.0057 | 3121 | 703/244 | 0.45 | 0.38 | 0.26 | 2287 | 0.39 | -0.1425 | -0.0075 | +0.1475 | 0.1489 | 1584 | 12 | -0.0083 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 18 of 18 ranked families; means inside the set span -0.0148 … -0.0015.


### split · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0272 | +0.0303 | **+0.0030** | 0.0031 | 0.0027 | 0.0025 | 3121 | 703/244 | 0.55 | 0.55 | 0.44 | 1374 | 0.80 | -0.0275 | +0.0025 | +0.0325 | 0.0552 | 0 | 2 | +0.0025 |  |
| hold5 | +0.0207 | +0.0186 | **-0.0021** | 0.0028 | 0.0027 | 0.0018 | 3121 | 703/244 | 0.52 | 0.50 | 0.48 | 1511 | 0.72 | -0.0625 | +0.0025 | +0.0275 | 0.0449 | 0 | 4 | -0.0021 |  |
| hold6 | +0.0159 | +0.0143 | **-0.0017** | 0.0024 | 0.0023 | 0.0018 | 3121 | 703/244 | 0.51 | 0.50 | 0.47 | 1476 | 0.72 | -0.0475 | +0.0025 | +0.0325 | 0.0463 | 0 | 4 | -0.0017 |  |
| hold7 | +0.0146 | +0.0131 | **-0.0015** | 0.0023 | 0.0023 | 0.0015 | 3121 | 703/244 | 0.50 | 0.49 | 0.47 | 1481 | 0.75 | -0.0375 | +0.0025 | +0.0275 | 0.0417 | 0 | 4 | -0.0015 |  |
| quick35_t0 | +0.0104 | +0.0082 | **-0.0022** | 0.0054 | 0.0054 | 0.0029 | 3121 | 703/244 | 0.48 | 0.45 | 0.22 | 1399 | 0.53 | -0.1175 | +0.0025 | +0.0825 | 0.0805 | 0 | 6 | -0.0022 |  |
| quick40_t0 | +0.0104 | +0.0086 | **-0.0018** | 0.0049 | 0.0049 | 0.0028 | 3121 | 703/244 | 0.48 | 0.44 | 0.22 | 1378 | 0.53 | -0.1075 | +0.0025 | +0.0875 | 0.0760 | 0 | 6 | -0.0018 |  |
| quick35_t1 | +0.0135 | +0.0050 | **-0.0085** | 0.0070 | 0.0070 | 0.0036 | 3121 | 703/244 | 0.50 | 0.45 | 0.42 | 2042 | 0.42 | -0.1425 | -0.0075 | +0.1175 | 0.1002 | 0 | 6 | -0.0097 | sep0− |
| quick40_t1 | +0.0139 | +0.0054 | **-0.0085** | 0.0070 | 0.0069 | 0.0037 | 3121 | 703/244 | 0.50 | 0.45 | 0.41 | 2027 | 0.44 | -0.1425 | -0.0075 | +0.1075 | 0.0995 | 0 | 6 | -0.0098 | sep0− |
| dump_twap | +0.0116 | +0.0106 | **-0.0010** | 0.0046 | 0.0043 | 0.0028 | 3121 | 703/244 | 0.48 | 0.46 | 0.41 | 1558 | 0.63 | -0.0725 | +0.0025 | +0.0475 | 0.0674 | 128 | 10 | -0.0028 |  |
| dump_h30 | +0.0103 | +0.0081 | **-0.0022** | 0.0040 | 0.0037 | 0.0027 | 3121 | 703/244 | 0.47 | 0.45 | 0.41 | 1493 | 0.64 | -0.0775 | +0.0025 | +0.0425 | 0.0629 | 0 | 10 | -0.0043 |  |
| twap | -0.0039 | -0.0052 | **-0.0013** | 0.0077 | 0.0076 | 0.0034 | 3121 | 703/244 | 0.44 | 0.42 | 0.36 | 2739 | 0.43 | -0.0725 | -0.0025 | +0.0725 | 0.0866 | 605 | 12 | -0.0035 |  |
| 40late | +0.0035 | +0.0019 | **-0.0016** | 0.0058 | 0.0058 | 0.0029 | 3121 | 703/244 | 0.47 | 0.44 | 0.38 | 2514 | 0.46 | -0.0775 | -0.0025 | +0.0675 | 0.0726 | 0 | 12 | -0.0035 |  |
| 20x5 | -0.0040 | -0.0055 | **-0.0015** | 0.0065 | 0.0065 | 0.0031 | 3121 | 703/244 | 0.44 | 0.42 | 0.36 | 2577 | 0.45 | -0.0775 | -0.0025 | +0.0675 | 0.0822 | 0 | 12 | -0.0044 |  |
| 17x5_15 | -0.0066 | -0.0075 | **-0.0009** | 0.0075 | 0.0074 | 0.0034 | 3121 | 703/244 | 0.43 | 0.42 | 0.35 | 2681 | 0.44 | -0.0725 | -0.0025 | +0.0675 | 0.0851 | 550 | 12 | -0.0025 |  |
| 35_60 | +0.0085 | +0.0071 | **-0.0014** | 0.0045 | 0.0045 | 0.0025 | 3121 | 703/244 | 0.48 | 0.44 | 0.27 | 1979 | 0.50 | -0.0725 | +0.0025 | +0.0525 | 0.0679 | 0 | 8 | -0.0014 |  |
| 40_30 | +0.0078 | +0.0058 | **-0.0020** | 0.0036 | 0.0034 | 0.0023 | 3121 | 703/244 | 0.47 | 0.44 | 0.27 | 1932 | 0.48 | -0.0675 | -0.0025 | +0.0575 | 0.0492 | 0 | 8 | -0.0023 |  |
| late60 | +0.0046 | +0.0016 | **-0.0030** | 0.0043 | 0.0042 | 0.0026 | 3121 | 703/244 | 0.48 | 0.45 | 0.39 | 1934 | 0.51 | -0.0825 | +0.0025 | +0.0625 | 0.0660 | 0 | 6 | -0.0030 |  |
| 35_30_30 | +0.0030 | +0.0024 | **-0.0006** | 0.0042 | 0.0042 | 0.0021 | 3121 | 703/244 | 0.45 | 0.43 | 0.29 | 2287 | 0.50 | -0.0525 | +0.0025 | +0.0475 | 0.0556 | 0 | 12 | -0.0016 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, quick35_t0, quick40_t0, dump_twap, twap, 40late, 20x5, 17x5_15, 35_60, 35_30_30} — 10 of 18 ranked families; means inside the set span -0.0022 … +0.0030.


### split · lane W · faithful (no protection) · flow all-wallet · window since-last-chunk · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0272 | +0.0299 | **+0.0027** | 0.0040 | 0.0036 | 0.0029 | 3121 | 703/244 | 0.55 | 0.53 | 0.44 | 1374 | 0.66 | -0.0675 | +0.0025 | +0.0625 | 0.0669 | 0 | 4 | +0.0010 |  |
| hold5 | +0.0207 | +0.0172 | **-0.0035** | 0.0040 | 0.0039 | 0.0025 | 3121 | 703/244 | 0.52 | 0.49 | 0.48 | 1511 | 0.60 | -0.0775 | +0.0025 | +0.0525 | 0.0648 | 0 | 4 | -0.0035 |  |
| hold6 | +0.0159 | +0.0124 | **-0.0035** | 0.0038 | 0.0037 | 0.0025 | 3121 | 703/244 | 0.51 | 0.49 | 0.47 | 1476 | 0.64 | -0.0775 | +0.0025 | +0.0425 | 0.0655 | 0 | 4 | -0.0035 |  |
| hold7 | +0.0146 | +0.0118 | **-0.0028** | 0.0032 | 0.0032 | 0.0021 | 3121 | 703/244 | 0.50 | 0.49 | 0.47 | 1481 | 0.65 | -0.0725 | +0.0025 | +0.0525 | 0.0600 | 0 | 6 | -0.0045 |  |
| quick35_t0 | +0.0104 | +0.0084 | **-0.0020** | 0.0064 | 0.0066 | 0.0035 | 3121 | 703/244 | 0.48 | 0.43 | 0.22 | 1399 | 0.46 | -0.1475 | -0.0075 | +0.1375 | 0.0990 | 0 | 6 | -0.0020 |  |
| quick40_t0 | +0.0104 | +0.0070 | **-0.0034** | 0.0064 | 0.0064 | 0.0036 | 3121 | 703/244 | 0.48 | 0.43 | 0.22 | 1378 | 0.45 | -0.1375 | -0.0025 | +0.1275 | 0.0940 | 0 | 8 | -0.0040 |  |
| quick35_t1 | +0.0135 | +0.0032 | **-0.0104** | 0.0100 | 0.0097 | 0.0055 | 3121 | 703/244 | 0.50 | 0.42 | 0.41 | 2042 | 0.39 | -0.1875 | -0.0225 | +0.1475 | 0.1356 | 0 | 6 | -0.0115 | sep0− |
| quick40_t1 | +0.0139 | +0.0052 | **-0.0088** | 0.0109 | 0.0107 | 0.0058 | 3121 | 703/244 | 0.50 | 0.42 | 0.41 | 2027 | 0.40 | -0.1925 | -0.0225 | +0.1625 | 0.1447 | 0 | 10 | -0.0122 |  |
| dump_twap | +0.0116 | +0.0072 | **-0.0044** | 0.0068 | 0.0064 | 0.0041 | 3121 | 703/244 | 0.48 | 0.44 | 0.40 | 1558 | 0.55 | -0.1075 | +0.0025 | +0.0675 | 0.0983 | 381 | 10 | -0.0069 |  |
| dump_h30 | +0.0103 | +0.0071 | **-0.0032** | 0.0067 | 0.0065 | 0.0041 | 3121 | 703/244 | 0.47 | 0.44 | 0.42 | 1493 | 0.57 | -0.1175 | +0.0025 | +0.0625 | 0.1025 | 34 | 10 | -0.0060 |  |
| twap | -0.0039 | -0.0070 | **-0.0030** | 0.0114 | 0.0113 | 0.0050 | 3121 | 703/244 | 0.44 | 0.41 | 0.34 | 2739 | 0.41 | -0.1125 | -0.0075 | +0.1025 | 0.1268 | 1712 | 12 | -0.0059 |  |
| 40late | +0.0035 | -0.0015 | **-0.0050** | 0.0090 | 0.0088 | 0.0044 | 3121 | 703/244 | 0.47 | 0.42 | 0.38 | 2514 | 0.42 | -0.1125 | -0.0075 | +0.0925 | 0.1089 | 0 | 12 | -0.0080 |  |
| 20x5 | -0.0040 | -0.0076 | **-0.0036** | 0.0114 | 0.0113 | 0.0050 | 3121 | 703/244 | 0.44 | 0.41 | 0.36 | 2577 | 0.42 | -0.1125 | -0.0075 | +0.1025 | 0.1317 | 255 | 12 | -0.0073 |  |
| 17x5_15 | -0.0066 | -0.0082 | **-0.0016** | 0.0113 | 0.0112 | 0.0048 | 3121 | 703/244 | 0.43 | 0.40 | 0.32 | 2681 | 0.41 | -0.1025 | -0.0075 | +0.1075 | 0.1249 | 1706 | 12 | -0.0041 |  |
| 35_60 | +0.0085 | +0.0048 | **-0.0037** | 0.0053 | 0.0053 | 0.0031 | 3121 | 703/244 | 0.48 | 0.43 | 0.28 | 1979 | 0.46 | -0.1025 | -0.0025 | +0.0775 | 0.0820 | 0 | 12 | -0.0040 |  |
| 40_30 | +0.0078 | +0.0050 | **-0.0028** | 0.0054 | 0.0051 | 0.0033 | 3121 | 703/244 | 0.47 | 0.43 | 0.27 | 1932 | 0.46 | -0.0925 | -0.0025 | +0.0775 | 0.0750 | 0 | 12 | -0.0044 |  |
| late60 | +0.0046 | +0.0020 | **-0.0026** | 0.0065 | 0.0065 | 0.0039 | 3121 | 703/244 | 0.48 | 0.43 | 0.39 | 1934 | 0.46 | -0.1175 | -0.0025 | +0.1075 | 0.1007 | 0 | 8 | -0.0030 |  |
| 35_30_30 | +0.0030 | +0.0008 | **-0.0022** | 0.0072 | 0.0071 | 0.0034 | 3121 | 703/244 | 0.45 | 0.41 | 0.29 | 2287 | 0.47 | -0.0875 | -0.0025 | +0.0775 | 0.0896 | 136 | 12 | -0.0043 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, quick35_t0, quick40_t0, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 14 of 18 ranked families; means inside the set span -0.0088 … +0.0027.


### split · lane W · faithful (no protection) · flow all-wallet · window slot · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0272 | +0.0250 | **-0.0023** | 0.0067 | 0.0063 | 0.0047 | 3121 | 703/244 | 0.55 | 0.52 | 0.44 | 1374 | 0.65 | -0.0975 | +0.0025 | +0.0275 | 0.1151 | 57 | 8 | -0.0081 |  |
| hold5 | +0.0207 | +0.0203 | **-0.0004** | 0.0048 | 0.0047 | 0.0039 | 3121 | 703/244 | 0.52 | 0.51 | 0.25 | 795 | 0.53 | -0.0975 | +0.0025 | +0.0375 | 0.1050 | 28 | 8 | -0.0045 |  |
| hold6 | +0.0159 | +0.0146 | **-0.0014** | 0.0044 | 0.0043 | 0.0030 | 3121 | 703/244 | 0.51 | 0.50 | 0.23 | 713 | 0.52 | -0.0975 | +0.0025 | +0.0375 | 0.0810 | 33 | 6 | -0.0031 |  |
| hold7 | +0.0146 | +0.0134 | **-0.0013** | 0.0046 | 0.0047 | 0.0029 | 3121 | 703/244 | 0.50 | 0.49 | 0.24 | 749 | 0.52 | -0.0925 | +0.0025 | +0.0325 | 0.0855 | 27 | 6 | -0.0030 |  |
| quick35_t0 | +0.0104 | +0.0031 | **-0.0072** | 0.0091 | 0.0086 | 0.0056 | 3121 | 703/244 | 0.48 | 0.43 | 0.16 | 980 | 0.37 | -0.2275 | -0.0275 | +0.1725 | 0.1257 | 246 | 10 | -0.0099 |  |
| quick40_t0 | +0.0104 | +0.0051 | **-0.0053** | 0.0096 | 0.0092 | 0.0055 | 3121 | 703/244 | 0.48 | 0.43 | 0.16 | 1000 | 0.38 | -0.2075 | -0.0225 | +0.1625 | 0.1280 | 260 | 12 | -0.0084 |  |
| quick35_t1 | +0.0135 | +0.0003 | **-0.0132** | 0.0150 | 0.0144 | 0.0082 | 3121 | 703/244 | 0.50 | 0.41 | 0.35 | 1892 | 0.34 | -0.2225 | -0.0325 | +0.1525 | 0.1919 | 348 | 12 | -0.0186 |  |
| quick40_t1 | +0.0139 | +0.0030 | **-0.0109** | 0.0151 | 0.0145 | 0.0082 | 3121 | 703/244 | 0.50 | 0.42 | 0.36 | 1893 | 0.37 | -0.2175 | -0.0275 | +0.1675 | 0.1922 | 383 | 12 | -0.0164 |  |
| dump_twap | +0.0116 | +0.0081 | **-0.0035** | 0.0068 | 0.0067 | 0.0038 | 3121 | 703/244 | 0.48 | 0.46 | 0.23 | 1007 | 0.47 | -0.1175 | -0.0025 | +0.0525 | 0.1017 | 272 | 10 | -0.0060 |  |
| dump_h30 | +0.0103 | +0.0094 | **-0.0009** | 0.0086 | 0.0085 | 0.0046 | 3121 | 703/244 | 0.47 | 0.46 | 0.24 | 886 | 0.50 | -0.1375 | +0.0025 | +0.0625 | 0.1246 | 137 | 10 | -0.0035 |  |
| twap | -0.0039 | -0.0056 | **-0.0016** | 0.0152 | 0.0151 | 0.0060 | 3121 | 703/244 | 0.44 | 0.42 | 0.20 | 2080 | 0.38 | -0.1425 | -0.0075 | +0.1175 | 0.1560 | 1195 | 12 | -0.0045 |  |
| 40late | +0.0035 | +0.0020 | **-0.0015** | 0.0134 | 0.0134 | 0.0057 | 3121 | 703/244 | 0.47 | 0.43 | 0.23 | 1841 | 0.36 | -0.1475 | -0.0125 | +0.1375 | 0.1522 | 640 | 12 | -0.0053 |  |
| 20x5 | -0.0040 | -0.0058 | **-0.0018** | 0.0168 | 0.0167 | 0.0070 | 3121 | 703/244 | 0.44 | 0.42 | 0.20 | 1916 | 0.39 | -0.1525 | -0.0075 | +0.1425 | 0.1757 | 751 | 12 | -0.0052 |  |
| 17x5_15 | -0.0066 | -0.0069 | **-0.0003** | 0.0155 | 0.0155 | 0.0062 | 3121 | 703/244 | 0.43 | 0.41 | 0.19 | 1998 | 0.40 | -0.1325 | -0.0075 | +0.1225 | 0.1635 | 1141 | 12 | -0.0032 |  |
| 35_60 | +0.0085 | +0.0022 | **-0.0063** | 0.0084 | 0.0078 | 0.0053 | 3121 | 703/244 | 0.48 | 0.43 | 0.18 | 1426 | 0.41 | -0.1725 | -0.0025 | +0.1075 | 0.1154 | 453 | 12 | -0.0096 |  |
| 40_30 | +0.0078 | +0.0035 | **-0.0043** | 0.0113 | 0.0106 | 0.0061 | 3121 | 703/244 | 0.47 | 0.42 | 0.19 | 1474 | 0.38 | -0.1375 | -0.0125 | +0.1475 | 0.1254 | 446 | 12 | -0.0074 |  |
| late60 | +0.0046 | +0.0007 | **-0.0039** | 0.0077 | 0.0075 | 0.0041 | 3121 | 703/244 | 0.48 | 0.45 | 0.23 | 1230 | 0.41 | -0.1375 | -0.0075 | +0.0775 | 0.1006 | 187 | 8 | -0.0050 |  |
| 35_30_30 | +0.0030 | +0.0035 | **+0.0004** | 0.0125 | 0.0124 | 0.0054 | 3121 | 703/244 | 0.45 | 0.42 | 0.19 | 1728 | 0.41 | -0.1375 | -0.0075 | +0.1625 | 0.1373 | 785 | 12 | -0.0029 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 18 of 18 ranked families; means inside the set span -0.0132 … +0.0004.


### split · lane W · faithful (no protection) · flow all-wallet · window slot · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0272 | +0.0303 | **+0.0030** | 0.0031 | 0.0027 | 0.0025 | 3121 | 703/244 | 0.55 | 0.55 | 0.44 | 1374 | 0.80 | -0.0275 | +0.0025 | +0.0325 | 0.0552 | 0 | 2 | +0.0025 |  |
| hold5 | +0.0207 | +0.0215 | **+0.0008** | 0.0021 | 0.0021 | 0.0013 | 3121 | 703/244 | 0.52 | 0.52 | 0.25 | 795 | 0.71 | -0.0625 | +0.0025 | +0.0725 | 0.0362 | 0 | 4 | +0.0008 |  |
| hold6 | +0.0159 | +0.0162 | **+0.0002** | 0.0019 | 0.0018 | 0.0014 | 3121 | 703/244 | 0.51 | 0.50 | 0.23 | 713 | 0.69 | -0.0475 | +0.0025 | +0.0425 | 0.0338 | 0 | 4 | +0.0002 |  |
| hold7 | +0.0146 | +0.0147 | **+0.0001** | 0.0020 | 0.0020 | 0.0012 | 3121 | 703/244 | 0.50 | 0.51 | 0.24 | 749 | 0.70 | -0.0475 | +0.0025 | +0.0525 | 0.0345 | 0 | 4 | +0.0001 |  |
| quick35_t0 | +0.0104 | +0.0088 | **-0.0016** | 0.0053 | 0.0053 | 0.0028 | 3121 | 703/244 | 0.48 | 0.46 | 0.16 | 980 | 0.49 | -0.1325 | -0.0025 | +0.1075 | 0.0768 | 0 | 6 | -0.0016 |  |
| quick40_t0 | +0.0104 | +0.0101 | **-0.0003** | 0.0049 | 0.0048 | 0.0028 | 3121 | 703/244 | 0.48 | 0.46 | 0.16 | 1000 | 0.49 | -0.1175 | -0.0025 | +0.1125 | 0.0727 | 0 | 6 | -0.0003 |  |
| quick35_t1 | +0.0135 | +0.0064 | **-0.0071** | 0.0067 | 0.0068 | 0.0034 | 3121 | 703/244 | 0.50 | 0.46 | 0.36 | 1892 | 0.43 | -0.1425 | -0.0075 | +0.1075 | 0.0974 | 0 | 6 | -0.0083 | sep0− |
| quick40_t1 | +0.0139 | +0.0069 | **-0.0070** | 0.0070 | 0.0068 | 0.0040 | 3121 | 703/244 | 0.50 | 0.46 | 0.36 | 1893 | 0.44 | -0.1475 | -0.0075 | +0.1075 | 0.0984 | 0 | 6 | -0.0083 |  |
| dump_twap | +0.0116 | +0.0110 | **-0.0006** | 0.0032 | 0.0031 | 0.0019 | 3121 | 703/244 | 0.48 | 0.47 | 0.26 | 1007 | 0.59 | -0.0725 | +0.0025 | +0.0625 | 0.0488 | 71 | 10 | -0.0024 |  |
| dump_h30 | +0.0103 | +0.0111 | **+0.0008** | 0.0030 | 0.0030 | 0.0018 | 3121 | 703/244 | 0.47 | 0.47 | 0.24 | 886 | 0.62 | -0.0725 | +0.0025 | +0.0675 | 0.0505 | 0 | 8 | -0.0003 |  |
| twap | -0.0039 | -0.0047 | **-0.0007** | 0.0065 | 0.0065 | 0.0028 | 3121 | 703/244 | 0.44 | 0.44 | 0.23 | 2080 | 0.45 | -0.0675 | -0.0025 | +0.0625 | 0.0737 | 237 | 12 | -0.0027 |  |
| 40late | +0.0035 | +0.0029 | **-0.0006** | 0.0048 | 0.0048 | 0.0023 | 3121 | 703/244 | 0.47 | 0.45 | 0.25 | 1841 | 0.47 | -0.0775 | -0.0025 | +0.0625 | 0.0611 | 0 | 12 | -0.0025 |  |
| 20x5 | -0.0040 | -0.0037 | **+0.0004** | 0.0054 | 0.0055 | 0.0022 | 3121 | 703/244 | 0.44 | 0.43 | 0.22 | 1916 | 0.46 | -0.0675 | -0.0025 | +0.0625 | 0.0670 | 0 | 12 | -0.0012 |  |
| 17x5_15 | -0.0066 | -0.0062 | **+0.0004** | 0.0065 | 0.0065 | 0.0027 | 3121 | 703/244 | 0.43 | 0.43 | 0.21 | 1998 | 0.45 | -0.0675 | -0.0025 | +0.0625 | 0.0732 | 200 | 12 | -0.0012 |  |
| 35_60 | +0.0085 | +0.0087 | **+0.0002** | 0.0043 | 0.0043 | 0.0024 | 3121 | 703/244 | 0.48 | 0.46 | 0.19 | 1426 | 0.51 | -0.0775 | +0.0025 | +0.0725 | 0.0650 | 0 | 8 | +0.0002 |  |
| 40_30 | +0.0078 | +0.0060 | **-0.0018** | 0.0038 | 0.0035 | 0.0023 | 3121 | 703/244 | 0.47 | 0.45 | 0.19 | 1474 | 0.48 | -0.0725 | -0.0025 | +0.0625 | 0.0474 | 0 | 6 | -0.0018 |  |
| late60 | +0.0046 | +0.0045 | **-0.0001** | 0.0028 | 0.0027 | 0.0018 | 3121 | 703/244 | 0.48 | 0.47 | 0.24 | 1230 | 0.50 | -0.0725 | +0.0025 | +0.0775 | 0.0487 | 0 | 6 | -0.0001 |  |
| 35_30_30 | +0.0030 | +0.0035 | **+0.0005** | 0.0043 | 0.0043 | 0.0020 | 3121 | 703/244 | 0.45 | 0.44 | 0.21 | 1728 | 0.51 | -0.0525 | +0.0025 | +0.0625 | 0.0535 | 0 | 12 | -0.0005 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, late60, 35_30_30} — 15 of 18 ranked families; means inside the set span -0.0016 … +0.0030.


### split · lane W · faithful (no protection) · flow all-wallet · window slot · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0272 | +0.0305 | **+0.0033** | 0.0037 | 0.0033 | 0.0028 | 3121 | 703/244 | 0.55 | 0.54 | 0.44 | 1374 | 0.75 | -0.0475 | +0.0025 | +0.0475 | 0.0615 | 0 | 4 | +0.0016 |  |
| hold5 | +0.0207 | +0.0221 | **+0.0014** | 0.0030 | 0.0029 | 0.0019 | 3121 | 703/244 | 0.52 | 0.52 | 0.25 | 795 | 0.62 | -0.0725 | +0.0025 | +0.0875 | 0.0489 | 0 | 4 | +0.0014 |  |
| hold6 | +0.0159 | +0.0167 | **+0.0007** | 0.0026 | 0.0024 | 0.0019 | 3121 | 703/244 | 0.51 | 0.50 | 0.23 | 713 | 0.64 | -0.0725 | +0.0025 | +0.0625 | 0.0467 | 0 | 4 | +0.0007 |  |
| hold7 | +0.0146 | +0.0150 | **+0.0003** | 0.0029 | 0.0028 | 0.0017 | 3121 | 703/244 | 0.50 | 0.50 | 0.24 | 749 | 0.60 | -0.0675 | +0.0025 | +0.0675 | 0.0474 | 0 | 6 | -0.0014 |  |
| quick35_t0 | +0.0104 | +0.0078 | **-0.0026** | 0.0057 | 0.0057 | 0.0031 | 3121 | 703/244 | 0.48 | 0.45 | 0.16 | 980 | 0.47 | -0.1625 | -0.0075 | +0.1425 | 0.0863 | 0 | 6 | -0.0026 |  |
| quick40_t0 | +0.0104 | +0.0096 | **-0.0007** | 0.0058 | 0.0056 | 0.0033 | 3121 | 703/244 | 0.48 | 0.46 | 0.16 | 1000 | 0.45 | -0.1375 | -0.0075 | +0.1475 | 0.0804 | 0 | 8 | -0.0014 |  |
| quick35_t1 | +0.0135 | +0.0047 | **-0.0089** | 0.0090 | 0.0090 | 0.0048 | 3121 | 703/244 | 0.50 | 0.44 | 0.36 | 1892 | 0.40 | -0.1675 | -0.0125 | +0.1375 | 0.1275 | 0 | 6 | -0.0100 |  |
| quick40_t1 | +0.0139 | +0.0082 | **-0.0058** | 0.0103 | 0.0100 | 0.0055 | 3121 | 703/244 | 0.50 | 0.45 | 0.36 | 1893 | 0.43 | -0.1775 | -0.0125 | +0.1525 | 0.1352 | 0 | 10 | -0.0092 |  |
| dump_twap | +0.0116 | +0.0097 | **-0.0019** | 0.0043 | 0.0042 | 0.0025 | 3121 | 703/244 | 0.48 | 0.47 | 0.24 | 1007 | 0.53 | -0.1025 | +0.0025 | +0.0775 | 0.0658 | 158 | 10 | -0.0037 |  |
| dump_h30 | +0.0103 | +0.0118 | **+0.0015** | 0.0054 | 0.0055 | 0.0028 | 3121 | 703/244 | 0.47 | 0.47 | 0.24 | 886 | 0.56 | -0.0875 | +0.0025 | +0.0825 | 0.0820 | 2 | 10 | -0.0006 |  |
| twap | -0.0039 | -0.0061 | **-0.0022** | 0.0086 | 0.0086 | 0.0035 | 3121 | 703/244 | 0.44 | 0.43 | 0.21 | 2080 | 0.42 | -0.1025 | -0.0025 | +0.0875 | 0.0951 | 698 | 12 | -0.0043 |  |
| 40late | +0.0035 | +0.0037 | **+0.0003** | 0.0071 | 0.0071 | 0.0031 | 3121 | 703/244 | 0.47 | 0.45 | 0.24 | 1841 | 0.42 | -0.0925 | -0.0075 | +0.0775 | 0.0856 | 0 | 12 | -0.0025 |  |
| 20x5 | -0.0040 | -0.0045 | **-0.0004** | 0.0097 | 0.0098 | 0.0040 | 3121 | 703/244 | 0.44 | 0.43 | 0.22 | 1916 | 0.44 | -0.0975 | -0.0025 | +0.0775 | 0.1116 | 66 | 12 | -0.0028 |  |
| 17x5_15 | -0.0066 | -0.0068 | **-0.0002** | 0.0099 | 0.0098 | 0.0042 | 3121 | 703/244 | 0.43 | 0.42 | 0.20 | 1998 | 0.43 | -0.0875 | -0.0025 | +0.0875 | 0.1071 | 677 | 12 | -0.0024 |  |
| 35_60 | +0.0085 | +0.0073 | **-0.0012** | 0.0047 | 0.0045 | 0.0030 | 3121 | 703/244 | 0.48 | 0.45 | 0.19 | 1426 | 0.49 | -0.0975 | -0.0025 | +0.0925 | 0.0715 | 0 | 12 | -0.0014 |  |
| 40_30 | +0.0078 | +0.0065 | **-0.0013** | 0.0054 | 0.0052 | 0.0031 | 3121 | 703/244 | 0.47 | 0.45 | 0.19 | 1474 | 0.45 | -0.1025 | -0.0025 | +0.0925 | 0.0694 | 0 | 12 | -0.0029 |  |
| late60 | +0.0046 | +0.0046 | **+0.0000** | 0.0037 | 0.0037 | 0.0022 | 3121 | 703/244 | 0.48 | 0.47 | 0.23 | 1230 | 0.46 | -0.0925 | -0.0025 | +0.0975 | 0.0635 | 0 | 8 | -0.0004 |  |
| 35_30_30 | +0.0030 | +0.0042 | **+0.0012** | 0.0063 | 0.0064 | 0.0028 | 3121 | 703/244 | 0.45 | 0.44 | 0.21 | 1728 | 0.47 | -0.0825 | -0.0025 | +0.0925 | 0.0802 | 38 | 12 | -0.0008 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 17 of 18 ranked families; means inside the set span -0.0058 … +0.0033.


### split · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0291 | +0.0186 | **-0.0105** | 0.0253 | 0.0226 | 0.0253 | 223 | 223/18 | 0.57 | 0.43 | 0.59 | 131 | 0.33 | -0.1625 | -0.0375 | +0.0625 | 0.1687 | 53 | 0 | -0.0105 |  |
| hold5 | +0.0330 | +0.0025 | **-0.0304** | 0.0353 | 0.0234 | 0.0353 | 223 | 223/18 | 0.50 | 0.35 | 0.57 | 128 | 0.37 | -0.2875 | -0.0475 | +0.0725 | 0.1741 | 57 | 0 | -0.0304 |  |
| hold6 | +0.0234 | -0.0004 | **-0.0238** | 0.0323 | 0.0227 | 0.0323 | 223 | 223/18 | 0.45 | 0.33 | 0.55 | 122 | 0.40 | -0.2175 | -0.0325 | +0.0725 | 0.1693 | 57 | 0 | -0.0238 |  |
| hold7 | +0.0217 | -0.0025 | **-0.0242** | 0.0366 | 0.0228 | 0.0366 | 223 | 223/18 | 0.44 | 0.32 | 0.54 | 121 | 0.40 | -0.2275 | -0.0325 | +0.0825 | 0.1702 | 57 | 0 | -0.0242 |  |
| quick35_t0 | +0.0089 | -0.0051 | **-0.0140** | 0.0292 | 0.0166 | 0.0292 | 223 | 223/18 | 0.39 | 0.32 | 0.26 | 117 | 0.47 | -0.1825 | -0.0025 | +0.0825 | 0.1234 | 63 | 0 | -0.0140 |  |
| quick40_t0 | +0.0044 | -0.0056 | **-0.0100** | 0.0254 | 0.0151 | 0.0254 | 223 | 223/18 | 0.40 | 0.33 | 0.26 | 116 | 0.48 | -0.1525 | -0.0025 | +0.0725 | 0.1123 | 65 | 0 | -0.0100 |  |
| quick35_t1 | +0.0173 | -0.0008 | **-0.0181** | 0.0360 | 0.0234 | 0.0360 | 223 | 223/18 | 0.43 | 0.35 | 0.49 | 165 | 0.38 | -0.1875 | -0.0225 | +0.1025 | 0.1745 | 87 | 0 | -0.0181 |  |
| quick40_t1 | +0.0140 | -0.0052 | **-0.0192** | 0.0331 | 0.0234 | 0.0331 | 223 | 223/18 | 0.43 | 0.35 | 0.49 | 164 | 0.39 | -0.2125 | -0.0225 | +0.0975 | 0.1747 | 90 | 0 | -0.0192 |  |
| dump_twap | +0.0104 | -0.0026 | **-0.0130** | 0.0244 | 0.0156 | 0.0244 | 223 | 223/18 | 0.47 | 0.34 | 0.47 | 127 | 0.43 | -0.1775 | -0.0125 | +0.0825 | 0.1160 | 73 | 0 | -0.0130 |  |
| dump_h30 | +0.0081 | -0.0021 | **-0.0103** | 0.0188 | 0.0139 | 0.0188 | 223 | 223/18 | 0.45 | 0.35 | 0.48 | 122 | 0.45 | -0.1725 | -0.0125 | +0.0825 | 0.1037 | 66 | 0 | -0.0103 |  |
| twap | -0.0122 | -0.0185 | **-0.0063** | 0.0296 | 0.0195 | 0.0296 | 223 | 223/18 | 0.38 | 0.35 | 0.31 | 186 | 0.55 | -0.1725 | +0.0025 | +0.0925 | 0.1452 | 166 | 0 | -0.0063 |  |
| 40late | +0.0016 | -0.0146 | **-0.0162** | 0.0351 | 0.0197 | 0.0351 | 223 | 223/18 | 0.42 | 0.31 | 0.33 | 160 | 0.48 | -0.2375 | -0.0025 | +0.1275 | 0.1470 | 112 | 0 | -0.0162 |  |
| 20x5 | -0.0163 | -0.0205 | **-0.0042** | 0.0275 | 0.0205 | 0.0275 | 223 | 223/18 | 0.36 | 0.35 | 0.31 | 175 | 0.57 | -0.1975 | +0.0025 | +0.1175 | 0.1527 | 137 | 0 | -0.0042 |  |
| 17x5_15 | -0.0213 | -0.0225 | **-0.0012** | 0.0196 | 0.0182 | 0.0196 | 223 | 223/18 | 0.36 | 0.36 | 0.29 | 183 | 0.60 | -0.1325 | +0.0025 | +0.0875 | 0.1358 | 156 | 0 | -0.0012 |  |
| 35_60 | +0.0027 | -0.0068 | **-0.0095** | 0.0252 | 0.0156 | 0.0252 | 223 | 223/18 | 0.38 | 0.30 | 0.27 | 143 | 0.45 | -0.1475 | -0.0025 | +0.0625 | 0.1160 | 89 | 0 | -0.0095 |  |
| 40_30 | -0.0059 | -0.0118 | **-0.0058** | 0.0159 | 0.0110 | 0.0159 | 223 | 223/18 | 0.36 | 0.31 | 0.25 | 138 | 0.53 | -0.1275 | +0.0025 | +0.0775 | 0.0822 | 91 | 0 | -0.0058 |  |
| late60 | -0.0006 | -0.0153 | **-0.0147** | 0.0347 | 0.0208 | 0.0347 | 223 | 223/18 | 0.38 | 0.31 | 0.40 | 137 | 0.45 | -0.2125 | -0.0075 | +0.1125 | 0.1552 | 81 | 0 | -0.0147 |  |
| 35_30_30 | -0.0092 | -0.0138 | **-0.0045** | 0.0147 | 0.0120 | 0.0147 | 223 | 223/18 | 0.34 | 0.32 | 0.25 | 157 | 0.56 | -0.1225 | +0.0025 | +0.0725 | 0.0891 | 123 | 0 | -0.0045 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 18 of 18 ranked families; means inside the set span -0.0304 … -0.0012.


### split · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0291 | +0.0382 | **+0.0090** | 0.0185 | 0.0126 | 0.0185 | 223 | 223/18 | 0.57 | 0.57 | 0.59 | 131 | 0.87 | -0.0225 | +0.0025 | +0.0075 | 0.0939 | 0 | 0 | +0.0090 |  |
| hold5 | +0.0330 | +0.0245 | **-0.0085** | 0.0054 | 0.0042 | 0.0054 | 223 | 223/18 | 0.50 | 0.47 | 0.57 | 128 | 0.72 | -0.0725 | +0.0025 | +0.0025 | 0.0314 | 0 | 0 | -0.0085 | sep0− |
| hold6 | +0.0234 | +0.0229 | **-0.0005** | 0.0062 | 0.0043 | 0.0062 | 223 | 223/18 | 0.45 | 0.44 | 0.55 | 122 | 0.84 | -0.0125 | +0.0025 | +0.0125 | 0.0324 | 0 | 0 | -0.0005 |  |
| hold7 | +0.0217 | +0.0124 | **-0.0093** | 0.0084 | 0.0070 | 0.0084 | 223 | 223/18 | 0.44 | 0.41 | 0.54 | 121 | 0.73 | -0.0875 | +0.0025 | +0.0025 | 0.0521 | 0 | 0 | -0.0093 | sep0− |
| quick35_t0 | +0.0089 | -0.0030 | **-0.0118** | 0.0206 | 0.0110 | 0.0206 | 223 | 223/18 | 0.39 | 0.33 | 0.26 | 117 | 0.52 | -0.1325 | +0.0025 | +0.0225 | 0.0820 | 0 | 0 | -0.0118 |  |
| quick40_t0 | +0.0044 | -0.0059 | **-0.0102** | 0.0177 | 0.0106 | 0.0177 | 223 | 223/18 | 0.40 | 0.32 | 0.26 | 116 | 0.53 | -0.1025 | +0.0025 | +0.0225 | 0.0792 | 0 | 0 | -0.0102 |  |
| quick35_t1 | +0.0173 | +0.0011 | **-0.0162** | 0.0208 | 0.0138 | 0.0208 | 223 | 223/18 | 0.43 | 0.34 | 0.43 | 165 | 0.36 | -0.1225 | -0.0125 | +0.0125 | 0.1030 | 0 | 0 | -0.0162 |  |
| quick40_t1 | +0.0140 | -0.0039 | **-0.0179** | 0.0169 | 0.0127 | 0.0169 | 223 | 223/18 | 0.43 | 0.36 | 0.43 | 164 | 0.35 | -0.1125 | -0.0075 | +0.0175 | 0.0948 | 0 | 0 | -0.0179 | sep0− |
| dump_twap | +0.0104 | +0.0013 | **-0.0091** | 0.0115 | 0.0071 | 0.0115 | 223 | 223/18 | 0.47 | 0.39 | 0.45 | 127 | 0.68 | -0.0875 | +0.0025 | +0.0075 | 0.0532 | 10 | 0 | -0.0091 |  |
| dump_h30 | +0.0081 | -0.0000 | **-0.0082** | 0.0087 | 0.0047 | 0.0087 | 223 | 223/18 | 0.45 | 0.40 | 0.45 | 122 | 0.75 | -0.0725 | +0.0025 | +0.0125 | 0.0350 | 0 | 0 | -0.0082 |  |
| twap | -0.0122 | -0.0216 | **-0.0094** | 0.0157 | 0.0086 | 0.0157 | 223 | 223/18 | 0.38 | 0.35 | 0.30 | 186 | 0.54 | -0.0825 | +0.0025 | +0.0225 | 0.0638 | 23 | 0 | -0.0094 |  |
| 40late | +0.0016 | -0.0098 | **-0.0114** | 0.0105 | 0.0070 | 0.0105 | 223 | 223/18 | 0.42 | 0.36 | 0.29 | 160 | 0.49 | -0.0975 | -0.0025 | +0.0175 | 0.0522 | 0 | 0 | -0.0114 | sep0− |
| 20x5 | -0.0163 | -0.0210 | **-0.0048** | 0.0128 | 0.0083 | 0.0128 | 223 | 223/18 | 0.36 | 0.35 | 0.29 | 175 | 0.57 | -0.0775 | +0.0025 | +0.0375 | 0.0620 | 0 | 0 | -0.0048 |  |
| 17x5_15 | -0.0213 | -0.0236 | **-0.0023** | 0.0092 | 0.0059 | 0.0092 | 223 | 223/18 | 0.36 | 0.35 | 0.28 | 183 | 0.64 | -0.0675 | +0.0025 | +0.0275 | 0.0442 | 19 | 0 | -0.0023 |  |
| 35_60 | +0.0027 | -0.0046 | **-0.0074** | 0.0156 | 0.0095 | 0.0156 | 223 | 223/18 | 0.38 | 0.31 | 0.25 | 143 | 0.51 | -0.0875 | +0.0025 | +0.0175 | 0.0710 | 0 | 0 | -0.0074 |  |
| 40_30 | -0.0059 | -0.0103 | **-0.0044** | 0.0088 | 0.0060 | 0.0088 | 223 | 223/18 | 0.36 | 0.31 | 0.24 | 138 | 0.59 | -0.0525 | +0.0025 | +0.0175 | 0.0444 | 0 | 0 | -0.0044 |  |
| late60 | -0.0006 | -0.0079 | **-0.0073** | 0.0167 | 0.0107 | 0.0167 | 223 | 223/18 | 0.38 | 0.36 | 0.36 | 137 | 0.50 | -0.0725 | -0.0025 | +0.0225 | 0.0800 | 0 | 0 | -0.0073 |  |
| 35_30_30 | -0.0092 | -0.0109 | **-0.0017** | 0.0081 | 0.0047 | 0.0081 | 223 | 223/18 | 0.34 | 0.33 | 0.26 | 157 | 0.66 | -0.0475 | +0.0025 | +0.0325 | 0.0349 | 0 | 0 | -0.0017 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 17 of 18 ranked families; means inside the set span -0.0162 … +0.0090.


### split · lane C · faithful (no protection) · flow all-wallet · window since-last-chunk · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0291 | +0.0418 | **+0.0127** | 0.0173 | 0.0138 | 0.0173 | 223 | 223/18 | 0.57 | 0.57 | 0.59 | 131 | 0.78 | -0.0375 | +0.0025 | +0.0525 | 0.1026 | 0 | 0 | +0.0127 |  |
| hold5 | +0.0330 | +0.0239 | **-0.0090** | 0.0080 | 0.0058 | 0.0080 | 223 | 223/18 | 0.50 | 0.46 | 0.57 | 128 | 0.69 | -0.0725 | +0.0025 | +0.0125 | 0.0430 | 0 | 0 | -0.0090 | sep0− |
| hold6 | +0.0234 | +0.0137 | **-0.0097** | 0.0067 | 0.0080 | 0.0067 | 223 | 223/18 | 0.45 | 0.41 | 0.55 | 122 | 0.69 | -0.0975 | +0.0025 | +0.0125 | 0.0598 | 0 | 0 | -0.0097 | sep0− |
| hold7 | +0.0217 | +0.0105 | **-0.0112** | 0.0083 | 0.0081 | 0.0083 | 223 | 223/18 | 0.44 | 0.40 | 0.54 | 121 | 0.67 | -0.1025 | +0.0025 | +0.0125 | 0.0602 | 0 | 0 | -0.0112 | sep0− |
| quick35_t0 | +0.0089 | -0.0040 | **-0.0128** | 0.0242 | 0.0151 | 0.0242 | 223 | 223/18 | 0.39 | 0.29 | 0.26 | 117 | 0.46 | -0.1725 | -0.0025 | +0.0175 | 0.1121 | 0 | 0 | -0.0128 |  |
| quick40_t0 | +0.0044 | -0.0055 | **-0.0098** | 0.0198 | 0.0138 | 0.0198 | 223 | 223/18 | 0.40 | 0.31 | 0.26 | 116 | 0.50 | -0.1175 | -0.0025 | +0.0275 | 0.1026 | 0 | 0 | -0.0098 |  |
| quick35_t1 | +0.0173 | -0.0076 | **-0.0249** | 0.0266 | 0.0161 | 0.0266 | 223 | 223/18 | 0.43 | 0.33 | 0.45 | 165 | 0.34 | -0.1475 | -0.0175 | +0.0175 | 0.1196 | 0 | 0 | -0.0249 |  |
| quick40_t1 | +0.0140 | -0.0071 | **-0.0211** | 0.0224 | 0.0166 | 0.0224 | 223 | 223/18 | 0.43 | 0.36 | 0.45 | 164 | 0.36 | -0.1475 | -0.0125 | +0.0275 | 0.1235 | 0 | 0 | -0.0211 |  |
| dump_twap | +0.0104 | -0.0010 | **-0.0114** | 0.0129 | 0.0096 | 0.0129 | 223 | 223/18 | 0.47 | 0.37 | 0.43 | 127 | 0.68 | -0.1325 | +0.0025 | +0.0225 | 0.0717 | 24 | 0 | -0.0114 |  |
| dump_h30 | +0.0081 | -0.0033 | **-0.0114** | 0.0097 | 0.0071 | 0.0097 | 223 | 223/18 | 0.45 | 0.38 | 0.49 | 122 | 0.72 | -0.1275 | +0.0025 | +0.0175 | 0.0526 | 2 | 0 | -0.0114 | sep0− |
| twap | -0.0122 | -0.0214 | **-0.0092** | 0.0232 | 0.0125 | 0.0232 | 223 | 223/18 | 0.38 | 0.34 | 0.30 | 186 | 0.53 | -0.1275 | +0.0025 | +0.0475 | 0.0929 | 113 | 0 | -0.0092 |  |
| 40late | +0.0016 | -0.0143 | **-0.0159** | 0.0208 | 0.0118 | 0.0208 | 223 | 223/18 | 0.42 | 0.35 | 0.30 | 160 | 0.44 | -0.1275 | -0.0025 | +0.0375 | 0.0879 | 0 | 0 | -0.0159 |  |
| 20x5 | -0.0163 | -0.0225 | **-0.0063** | 0.0196 | 0.0127 | 0.0196 | 223 | 223/18 | 0.36 | 0.34 | 0.29 | 175 | 0.58 | -0.1225 | +0.0025 | +0.0725 | 0.0945 | 7 | 0 | -0.0063 |  |
| 17x5_15 | -0.0213 | -0.0264 | **-0.0051** | 0.0141 | 0.0109 | 0.0141 | 223 | 223/18 | 0.36 | 0.36 | 0.27 | 183 | 0.59 | -0.1025 | +0.0025 | +0.0425 | 0.0814 | 105 | 0 | -0.0051 |  |
| 35_60 | +0.0027 | -0.0080 | **-0.0107** | 0.0206 | 0.0130 | 0.0206 | 223 | 223/18 | 0.38 | 0.28 | 0.27 | 143 | 0.47 | -0.1175 | -0.0025 | +0.0125 | 0.0969 | 0 | 0 | -0.0107 |  |
| 40_30 | -0.0059 | -0.0098 | **-0.0039** | 0.0128 | 0.0086 | 0.0128 | 223 | 223/18 | 0.36 | 0.32 | 0.26 | 138 | 0.56 | -0.0775 | +0.0025 | +0.0475 | 0.0641 | 0 | 0 | -0.0039 |  |
| late60 | -0.0006 | -0.0149 | **-0.0143** | 0.0200 | 0.0136 | 0.0200 | 223 | 223/18 | 0.38 | 0.33 | 0.36 | 137 | 0.48 | -0.1175 | -0.0025 | +0.0175 | 0.1012 | 0 | 0 | -0.0143 |  |
| 35_30_30 | -0.0092 | -0.0141 | **-0.0049** | 0.0125 | 0.0073 | 0.0125 | 223 | 223/18 | 0.34 | 0.32 | 0.27 | 157 | 0.64 | -0.0975 | +0.0025 | +0.0475 | 0.0546 | 7 | 0 | -0.0049 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, quick35_t0, quick40_t0, twap, 20x5, 17x5_15, 35_60, 40_30, 35_30_30} — 9 of 18 ranked families; means inside the set span -0.0128 … +0.0127.


### split · lane C · faithful (no protection) · flow all-wallet · window slot · uncapped · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0291 | +0.0200 | **-0.0091** | 0.0197 | 0.0152 | 0.0197 | 223 | 223/18 | 0.57 | 0.55 | 0.59 | 131 | 0.74 | -0.1025 | +0.0025 | +0.0075 | 0.1135 | 5 | 0 | -0.0091 |  |
| hold5 | +0.0330 | +0.0274 | **-0.0056** | 0.0066 | 0.0052 | 0.0066 | 223 | 223/18 | 0.50 | 0.50 | 0.11 | 25 | 0.56 | -0.0975 | +0.0025 | +0.0025 | 0.0391 | 0 | 0 | -0.0056 | prov |
| hold6 | +0.0234 | +0.0211 | **-0.0023** | 0.0024 | 0.0023 | 0.0024 | 223 | 223/18 | 0.45 | 0.45 | 0.11 | 25 | 0.56 | -0.0875 | +0.0025 | +0.0425 | 0.0173 | 0 | 0 | -0.0023 | prov |
| hold7 | +0.0217 | +0.0135 | **-0.0082** | 0.0098 | 0.0067 | 0.0098 | 223 | 223/18 | 0.44 | 0.43 | 0.16 | 36 | 0.31 | -0.1225 | -0.0175 | +0.0075 | 0.0497 | 0 | 0 | -0.0082 |  |
| quick35_t0 | +0.0089 | -0.0149 | **-0.0238** | 0.0200 | 0.0107 | 0.0200 | 223 | 223/18 | 0.39 | 0.30 | 0.11 | 51 | 0.24 | -0.2775 | -0.0725 | +0.0275 | 0.0796 | 7 | 0 | -0.0238 | sep0− |
| quick40_t0 | +0.0044 | -0.0081 | **-0.0125** | 0.0178 | 0.0127 | 0.0178 | 223 | 223/18 | 0.40 | 0.33 | 0.12 | 52 | 0.27 | -0.2375 | -0.0575 | +0.0675 | 0.0948 | 12 | 0 | -0.0125 |  |
| quick35_t1 | +0.0173 | -0.0102 | **-0.0275** | 0.0268 | 0.0180 | 0.0268 | 223 | 223/18 | 0.43 | 0.31 | 0.38 | 147 | 0.33 | -0.1875 | -0.0175 | +0.0225 | 0.1343 | 16 | 0 | -0.0275 | sep0− |
| quick40_t1 | +0.0140 | -0.0123 | **-0.0263** | 0.0250 | 0.0202 | 0.0250 | 223 | 223/18 | 0.43 | 0.31 | 0.39 | 153 | 0.32 | -0.1875 | -0.0225 | +0.0275 | 0.1504 | 18 | 0 | -0.0263 | sep0− |
| dump_twap | +0.0104 | +0.0038 | **-0.0066** | 0.0077 | 0.0062 | 0.0077 | 223 | 223/18 | 0.47 | 0.44 | 0.14 | 41 | 0.54 | -0.1725 | +0.0025 | +0.0325 | 0.0461 | 10 | 0 | -0.0066 |  |
| dump_h30 | +0.0081 | +0.0001 | **-0.0081** | 0.0073 | 0.0049 | 0.0073 | 223 | 223/18 | 0.45 | 0.43 | 0.14 | 34 | 0.44 | -0.1625 | -0.0175 | +0.0025 | 0.0367 | 3 | 0 | -0.0081 | sep0− |
| twap | -0.0122 | -0.0229 | **-0.0107** | 0.0115 | 0.0101 | 0.0115 | 223 | 223/18 | 0.38 | 0.36 | 0.11 | 98 | 0.46 | -0.1575 | -0.0025 | +0.0825 | 0.0752 | 44 | 0 | -0.0107 |  |
| 40late | +0.0016 | -0.0112 | **-0.0128** | 0.0177 | 0.0123 | 0.0177 | 223 | 223/18 | 0.42 | 0.35 | 0.12 | 73 | 0.25 | -0.2375 | -0.0325 | +0.0325 | 0.0913 | 18 | 0 | -0.0128 |  |
| 20x5 | -0.0163 | -0.0306 | **-0.0143** | 0.0149 | 0.0123 | 0.0149 | 223 | 223/18 | 0.36 | 0.32 | 0.11 | 86 | 0.42 | -0.1875 | -0.0075 | +0.0625 | 0.0915 | 29 | 0 | -0.0143 |  |
| 17x5_15 | -0.0213 | -0.0292 | **-0.0079** | 0.0126 | 0.0117 | 0.0126 | 223 | 223/18 | 0.36 | 0.35 | 0.10 | 85 | 0.46 | -0.1525 | -0.0075 | +0.0775 | 0.0869 | 47 | 0 | -0.0079 |  |
| 35_60 | +0.0027 | -0.0087 | **-0.0114** | 0.0189 | 0.0131 | 0.0189 | 223 | 223/18 | 0.38 | 0.30 | 0.12 | 69 | 0.32 | -0.1925 | -0.0125 | +0.0775 | 0.0980 | 17 | 0 | -0.0114 |  |
| 40_30 | -0.0059 | -0.0156 | **-0.0097** | 0.0096 | 0.0083 | 0.0096 | 223 | 223/18 | 0.36 | 0.28 | 0.12 | 72 | 0.36 | -0.1375 | -0.0275 | +0.0625 | 0.0616 | 22 | 0 | -0.0097 | sep0− |
| late60 | -0.0006 | -0.0042 | **-0.0036** | 0.0114 | 0.0113 | 0.0114 | 223 | 223/18 | 0.38 | 0.34 | 0.13 | 53 | 0.36 | -0.1325 | -0.0275 | +0.0375 | 0.0839 | 7 | 0 | -0.0036 |  |
| 35_30_30 | -0.0092 | -0.0173 | **-0.0081** | 0.0096 | 0.0093 | 0.0096 | 223 | 223/18 | 0.34 | 0.28 | 0.12 | 89 | 0.42 | -0.1325 | -0.0025 | +0.0675 | 0.0696 | 33 | 0 | -0.0081 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 16 of 16 ranked families; means inside the set span -0.0275 … -0.0036.


### split · lane C · faithful (no protection) · flow all-wallet · window slot · cap1 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0291 | +0.0382 | **+0.0090** | 0.0185 | 0.0126 | 0.0185 | 223 | 223/18 | 0.57 | 0.57 | 0.59 | 131 | 0.87 | -0.0225 | +0.0025 | +0.0075 | 0.0939 | 0 | 0 | +0.0090 |  |
| hold5 | +0.0330 | +0.0315 | **-0.0015** | 0.0026 | 0.0022 | 0.0026 | 223 | 223/18 | 0.50 | 0.50 | 0.11 | 25 | 0.68 | -0.0975 | +0.0025 | +0.0375 | 0.0164 | 0 | 0 | -0.0015 | prov |
| hold6 | +0.0234 | +0.0250 | **+0.0015** | 0.0019 | 0.0011 | 0.0019 | 223 | 223/18 | 0.45 | 0.46 | 0.11 | 25 | 0.96 | +0.0025 | +0.0025 | +0.0525 | 0.0083 | 0 | 0 | +0.0015 | prov |
| hold7 | +0.0217 | +0.0176 | **-0.0041** | 0.0077 | 0.0068 | 0.0077 | 223 | 223/18 | 0.44 | 0.44 | 0.16 | 36 | 0.56 | -0.1125 | +0.0025 | +0.0475 | 0.0508 | 0 | 0 | -0.0041 |  |
| quick35_t0 | +0.0089 | -0.0058 | **-0.0147** | 0.0164 | 0.0086 | 0.0164 | 223 | 223/18 | 0.39 | 0.34 | 0.11 | 51 | 0.37 | -0.2225 | -0.0325 | +0.0575 | 0.0639 | 0 | 0 | -0.0147 |  |
| quick40_t0 | +0.0044 | -0.0050 | **-0.0093** | 0.0160 | 0.0104 | 0.0160 | 223 | 223/18 | 0.40 | 0.36 | 0.12 | 52 | 0.35 | -0.1525 | -0.0225 | +0.0725 | 0.0778 | 0 | 0 | -0.0093 |  |
| quick35_t1 | +0.0173 | +0.0045 | **-0.0128** | 0.0200 | 0.0139 | 0.0200 | 223 | 223/18 | 0.43 | 0.35 | 0.37 | 147 | 0.35 | -0.1275 | -0.0125 | +0.0225 | 0.1036 | 0 | 0 | -0.0128 |  |
| quick40_t1 | +0.0140 | -0.0020 | **-0.0160** | 0.0166 | 0.0129 | 0.0166 | 223 | 223/18 | 0.43 | 0.39 | 0.38 | 153 | 0.36 | -0.1175 | -0.0125 | +0.0375 | 0.0957 | 0 | 0 | -0.0160 |  |
| dump_twap | +0.0104 | +0.0052 | **-0.0053** | 0.0071 | 0.0048 | 0.0071 | 223 | 223/18 | 0.47 | 0.44 | 0.16 | 41 | 0.54 | -0.1175 | +0.0025 | +0.0375 | 0.0358 | 4 | 0 | -0.0053 |  |
| dump_h30 | +0.0081 | +0.0043 | **-0.0038** | 0.0053 | 0.0038 | 0.0053 | 223 | 223/18 | 0.45 | 0.43 | 0.14 | 34 | 0.56 | -0.1275 | +0.0025 | +0.0375 | 0.0281 | 0 | 0 | -0.0038 |  |
| twap | -0.0122 | -0.0204 | **-0.0082** | 0.0111 | 0.0063 | 0.0111 | 223 | 223/18 | 0.38 | 0.35 | 0.12 | 98 | 0.48 | -0.1075 | -0.0025 | +0.0375 | 0.0473 | 6 | 0 | -0.0082 |  |
| 40late | +0.0016 | -0.0058 | **-0.0074** | 0.0101 | 0.0070 | 0.0101 | 223 | 223/18 | 0.42 | 0.37 | 0.14 | 73 | 0.37 | -0.1175 | -0.0175 | +0.0325 | 0.0524 | 0 | 0 | -0.0074 |  |
| 20x5 | -0.0163 | -0.0215 | **-0.0052** | 0.0095 | 0.0065 | 0.0095 | 223 | 223/18 | 0.36 | 0.33 | 0.12 | 86 | 0.49 | -0.1075 | -0.0025 | +0.0425 | 0.0486 | 0 | 0 | -0.0052 |  |
| 17x5_15 | -0.0213 | -0.0221 | **-0.0008** | 0.0081 | 0.0060 | 0.0081 | 223 | 223/18 | 0.36 | 0.36 | 0.11 | 85 | 0.52 | -0.0725 | +0.0025 | +0.0375 | 0.0448 | 4 | 0 | -0.0008 |  |
| 35_60 | +0.0027 | -0.0041 | **-0.0068** | 0.0137 | 0.0093 | 0.0137 | 223 | 223/18 | 0.38 | 0.34 | 0.13 | 69 | 0.35 | -0.1375 | -0.0075 | +0.0475 | 0.0694 | 0 | 0 | -0.0068 |  |
| 40_30 | -0.0059 | -0.0108 | **-0.0048** | 0.0089 | 0.0060 | 0.0089 | 223 | 223/18 | 0.36 | 0.33 | 0.13 | 72 | 0.46 | -0.0875 | -0.0025 | +0.0275 | 0.0446 | 0 | 0 | -0.0048 |  |
| late60 | -0.0006 | -0.0013 | **-0.0006** | 0.0085 | 0.0069 | 0.0085 | 223 | 223/18 | 0.38 | 0.37 | 0.14 | 53 | 0.42 | -0.0775 | -0.0125 | +0.0575 | 0.0517 | 0 | 0 | -0.0006 |  |
| 35_30_30 | -0.0092 | -0.0118 | **-0.0026** | 0.0073 | 0.0047 | 0.0073 | 223 | 223/18 | 0.34 | 0.33 | 0.13 | 89 | 0.56 | -0.0825 | +0.0025 | +0.0425 | 0.0351 | 0 | 0 | -0.0026 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold7, quick35_t0, quick40_t0, quick35_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 15 of 16 ranked families; means inside the set span -0.0147 … +0.0090.


### split · lane C · faithful (no protection) · flow all-wallet · window slot · cap2 · 1 SOL

| family | base | +skip | diff | ±2SE 2w | ±2SE mint | ±2SE wallet | n | mints/wallets | win b | win s | skip rate | disc | share+ | d p10 | d p50 | d p90 | d sd | cens | postc | diff strict | flag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| flip | +0.0291 | +0.0404 | **+0.0113** | 0.0181 | 0.0131 | 0.0181 | 223 | 223/18 | 0.57 | 0.58 | 0.59 | 131 | 0.85 | -0.0225 | +0.0025 | +0.0125 | 0.0979 | 0 | 0 | +0.0113 |  |
| hold5 | +0.0330 | +0.0313 | **-0.0016** | 0.0031 | 0.0027 | 0.0031 | 223 | 223/18 | 0.50 | 0.50 | 0.11 | 25 | 0.64 | -0.0975 | +0.0025 | +0.0525 | 0.0202 | 0 | 0 | -0.0016 | prov |
| hold6 | +0.0234 | +0.0233 | **-0.0002** | 0.0013 | 0.0020 | 0.0013 | 223 | 223/18 | 0.45 | 0.46 | 0.11 | 25 | 0.72 | -0.0825 | +0.0025 | +0.0525 | 0.0153 | 0 | 0 | -0.0002 | prov |
| hold7 | +0.0217 | +0.0177 | **-0.0040** | 0.0089 | 0.0077 | 0.0089 | 223 | 223/18 | 0.44 | 0.43 | 0.16 | 36 | 0.44 | -0.1125 | -0.0025 | +0.0475 | 0.0573 | 0 | 0 | -0.0040 |  |
| quick35_t0 | +0.0089 | -0.0093 | **-0.0182** | 0.0174 | 0.0109 | 0.0174 | 223 | 223/18 | 0.39 | 0.32 | 0.11 | 51 | 0.29 | -0.2575 | -0.0625 | +0.0225 | 0.0815 | 0 | 0 | -0.0182 | sep0− |
| quick40_t0 | +0.0044 | -0.0032 | **-0.0076** | 0.0177 | 0.0133 | 0.0177 | 223 | 223/18 | 0.40 | 0.36 | 0.12 | 52 | 0.31 | -0.1725 | -0.0475 | +0.0725 | 0.0990 | 0 | 0 | -0.0076 |  |
| quick35_t1 | +0.0173 | -0.0037 | **-0.0210** | 0.0246 | 0.0156 | 0.0246 | 223 | 223/18 | 0.43 | 0.32 | 0.38 | 147 | 0.35 | -0.1525 | -0.0125 | +0.0225 | 0.1159 | 0 | 0 | -0.0210 |  |
| quick40_t1 | +0.0140 | -0.0081 | **-0.0221** | 0.0226 | 0.0172 | 0.0226 | 223 | 223/18 | 0.43 | 0.33 | 0.39 | 153 | 0.32 | -0.1625 | -0.0175 | +0.0225 | 0.1279 | 0 | 0 | -0.0221 |  |
| dump_twap | +0.0104 | +0.0058 | **-0.0047** | 0.0077 | 0.0057 | 0.0077 | 223 | 223/18 | 0.47 | 0.44 | 0.18 | 41 | 0.56 | -0.1675 | +0.0025 | +0.1025 | 0.0427 | 9 | 0 | -0.0047 |  |
| dump_h30 | +0.0081 | +0.0029 | **-0.0053** | 0.0059 | 0.0047 | 0.0059 | 223 | 223/18 | 0.45 | 0.43 | 0.14 | 34 | 0.53 | -0.1625 | +0.0025 | +0.0225 | 0.0352 | 0 | 0 | -0.0053 |  |
| twap | -0.0122 | -0.0198 | **-0.0076** | 0.0115 | 0.0073 | 0.0115 | 223 | 223/18 | 0.38 | 0.35 | 0.13 | 98 | 0.48 | -0.1075 | -0.0025 | +0.0725 | 0.0544 | 23 | 0 | -0.0076 |  |
| 40late | +0.0016 | -0.0050 | **-0.0066** | 0.0159 | 0.0099 | 0.0159 | 223 | 223/18 | 0.42 | 0.35 | 0.13 | 73 | 0.26 | -0.1175 | -0.0175 | +0.0875 | 0.0740 | 0 | 0 | -0.0066 |  |
| 20x5 | -0.0163 | -0.0251 | **-0.0088** | 0.0115 | 0.0074 | 0.0115 | 223 | 223/18 | 0.36 | 0.32 | 0.12 | 86 | 0.45 | -0.1575 | -0.0025 | +0.0425 | 0.0554 | 1 | 0 | -0.0088 |  |
| 17x5_15 | -0.0213 | -0.0263 | **-0.0049** | 0.0103 | 0.0084 | 0.0103 | 223 | 223/18 | 0.36 | 0.35 | 0.11 | 85 | 0.52 | -0.1275 | +0.0025 | +0.0375 | 0.0628 | 22 | 0 | -0.0049 |  |
| 35_60 | +0.0027 | -0.0052 | **-0.0080** | 0.0178 | 0.0124 | 0.0178 | 223 | 223/18 | 0.38 | 0.32 | 0.13 | 69 | 0.38 | -0.1875 | -0.0075 | +0.0675 | 0.0926 | 0 | 0 | -0.0080 |  |
| 40_30 | -0.0059 | -0.0105 | **-0.0045** | 0.0111 | 0.0082 | 0.0111 | 223 | 223/18 | 0.36 | 0.32 | 0.12 | 72 | 0.43 | -0.1275 | -0.0175 | +0.0525 | 0.0608 | 0 | 0 | -0.0045 |  |
| late60 | -0.0006 | -0.0018 | **-0.0012** | 0.0103 | 0.0087 | 0.0103 | 223 | 223/18 | 0.38 | 0.35 | 0.13 | 53 | 0.40 | -0.1125 | -0.0125 | +0.0475 | 0.0650 | 0 | 0 | -0.0012 |  |
| 35_30_30 | -0.0092 | -0.0157 | **-0.0065** | 0.0100 | 0.0073 | 0.0100 | 223 | 223/18 | 0.34 | 0.30 | 0.13 | 89 | 0.51 | -0.1325 | +0.0025 | +0.0425 | 0.0548 | 1 | 0 | -0.0065 |  |

Diff tie set at 2 two-way clustered SEs (families whose skip-difference cannot be separated from the largest, conservative unpaired SE): {flip, hold7, quick40_t0, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} — 13 of 16 ranked families; means inside the set span -0.0088 … +0.0113.


## Circular vs second-half vs split, side by side (faithful, 1 SOL, position 1, all-wallet flow)

Diff ± 2 two-way SE (n, discordant). `deployed_2h` and `split` score the same second-half row window, so their gap is universe selection alone; `deployed` vs `deployed_2h` is the time-period effect.

### window since · uncapped

| lane | family | deployed | deployed_2h | split |
|---|---|---|---|---|
| W | flip | -0.0138±0.0129 (1306, 704) | -0.0148±0.0180 (626, 322) | -0.0098±0.0139 (3121, 1374) |
| W | hold5 | -0.0110±0.0150 (1306, 792) | -0.0140±0.0190 (626, 357) | -0.0148±0.0173 (3121, 1511) |
| W | hold6 | -0.0112±0.0148 (1306, 796) | -0.0168±0.0194 (626, 362) | -0.0122±0.0175 (3121, 1476) |
| W | hold7 | -0.0104±0.0143 (1306, 779) | -0.0141±0.0185 (626, 364) | -0.0114±0.0172 (3121, 1481) |
| W | quick35_t0 | -0.0087±0.0104 (1306, 741) | -0.0142±0.0123 (626, 351) | -0.0097±0.0116 (3121, 1399) |
| W | quick40_t0 | -0.0068±0.0096 (1306, 744) | -0.0135±0.0115 (626, 350) | -0.0078±0.0106 (3121, 1378) |
| W | quick35_t1 | -0.0134±0.0172 (1306, 982) | -0.0220±0.0219 (626, 457) | -0.0141±0.0190 (3121, 2042) |
| W | quick40_t1 | -0.0129±0.0170 (1306, 986) | -0.0264±0.0206 (626, 455) | -0.0146±0.0184 (3121, 2027) |
| W | dump_twap | -0.0021±0.0135 (1306, 902) | -0.0115±0.0166 (626, 401) | -0.0077±0.0162 (3121, 1558) |
| W | dump_h30 | -0.0014±0.0140 (1306, 852) | -0.0141±0.0171 (626, 377) | -0.0075±0.0163 (3121, 1493) |
| W | twap | +0.0000±0.0148 (1306, 1228) | -0.0101±0.0184 (626, 577) | -0.0049±0.0191 (3121, 2739) |
| W | 40late | -0.0040±0.0176 (1306, 1167) | -0.0177±0.0208 (626, 546) | -0.0085±0.0206 (3121, 2514) |
| W | 20x5 | +0.0029±0.0170 (1306, 1189) | -0.0134±0.0210 (626, 558) | -0.0055±0.0209 (3121, 2577) |
| W | 17x5_15 | +0.0048±0.0142 (1306, 1202) | -0.0066±0.0185 (626, 572) | -0.0015±0.0186 (3121, 2681) |
| W | 35_60 | -0.0083±0.0103 (1306, 981) | -0.0161±0.0130 (626, 452) | -0.0087±0.0117 (3121, 1979) |
| W | 40_30 | -0.0031±0.0107 (1306, 949) | -0.0154±0.0133 (626, 442) | -0.0099±0.0108 (3121, 1932) |
| W | late60 | -0.0090±0.0162 (1306, 968) | -0.0222±0.0206 (626, 443) | -0.0147±0.0175 (3121, 1934) |
| W | 35_30_30 | -0.0002±0.0111 (1306, 1069) | -0.0121±0.0134 (626, 503) | -0.0050±0.0131 (3121, 2287) |
| C | flip | -0.0360±0.0219 (364, 220) | -0.0194±0.0340 (186, 104) | -0.0105±0.0253 (223, 131) |
| C | hold5 | -0.0603±0.0290 (364, 204) | -0.0479±0.0407 (186, 96) | -0.0304±0.0353 (223, 128) |
| C | hold6 | -0.0577±0.0271 (364, 199) | -0.0473±0.0386 (186, 94) | -0.0238±0.0323 (223, 122) |
| C | hold7 | -0.0575±0.0301 (364, 194) | -0.0468±0.0428 (186, 92) | -0.0242±0.0366 (223, 121) |
| C | quick35_t0 | -0.0290±0.0195 (364, 186) | -0.0279±0.0351 (186, 85) | -0.0140±0.0292 (223, 117) |
| C | quick40_t0 | -0.0243±0.0175 (364, 181) | -0.0212±0.0308 (186, 82) | -0.0100±0.0254 (223, 116) |
| C | quick35_t1 | -0.0435±0.0240 (364, 275) | -0.0345±0.0457 (186, 137) | -0.0181±0.0360 (223, 165) |
| C | quick40_t1 | -0.0378±0.0229 (364, 272) | -0.0297±0.0413 (186, 135) | -0.0192±0.0331 (223, 164) |
| C | dump_twap | -0.0255±0.0188 (364, 209) | -0.0149±0.0277 (186, 97) | -0.0130±0.0244 (223, 127) |
| C | dump_h30 | -0.0221±0.0168 (364, 193) | -0.0118±0.0198 (186, 88) | -0.0103±0.0188 (223, 122) |
| C | twap | -0.0192±0.0230 (364, 319) | -0.0067±0.0362 (186, 160) | -0.0063±0.0296 (223, 186) |
| C | 40late | -0.0345±0.0258 (364, 291) | -0.0270±0.0389 (186, 141) | -0.0162±0.0351 (223, 160) |
| C | 20x5 | -0.0155±0.0240 (364, 300) | -0.0055±0.0323 (186, 152) | -0.0042±0.0275 (223, 175) |
| C | 17x5_15 | -0.0112±0.0202 (364, 309) | +0.0028±0.0262 (186, 155) | -0.0012±0.0196 (223, 183) |
| C | 35_60 | -0.0272±0.0188 (364, 244) | -0.0214±0.0310 (186, 120) | -0.0095±0.0252 (223, 143) |
| C | 40_30 | -0.0179±0.0146 (364, 239) | -0.0157±0.0182 (186, 117) | -0.0058±0.0159 (223, 138) |
| C | late60 | -0.0316±0.0260 (364, 241) | -0.0306±0.0416 (186, 114) | -0.0147±0.0347 (223, 137) |
| C | 35_30_30 | -0.0141±0.0144 (364, 268) | -0.0064±0.0156 (186, 134) | -0.0045±0.0147 (223, 157) |

### window since · cap1

| lane | family | deployed | deployed_2h | split |
|---|---|---|---|---|
| W | flip | +0.0035±0.0026 (1306, 704) | +0.0025±0.0039 (626, 322) | +0.0030±0.0031 (3121, 1374) |
| W | hold5 | -0.0001±0.0029 (1306, 792) | +0.0008±0.0035 (626, 357) | -0.0021±0.0028 (3121, 1511) |
| W | hold6 | -0.0011±0.0024 (1306, 796) | -0.0016±0.0034 (626, 362) | -0.0017±0.0024 (3121, 1476) |
| W | hold7 | -0.0008±0.0025 (1306, 779) | +0.0003±0.0038 (626, 364) | -0.0015±0.0023 (3121, 1481) |
| W | quick35_t0 | -0.0067±0.0055 (1306, 741) | -0.0009±0.0066 (626, 351) | -0.0022±0.0054 (3121, 1399) |
| W | quick40_t0 | -0.0045±0.0048 (1306, 744) | -0.0004±0.0056 (626, 350) | -0.0018±0.0049 (3121, 1378) |
| W | quick35_t1 | -0.0059±0.0080 (1306, 982) | -0.0048±0.0101 (626, 457) | -0.0085±0.0070 (3121, 2042) |
| W | quick40_t1 | -0.0078±0.0075 (1306, 986) | -0.0066±0.0089 (626, 455) | -0.0085±0.0070 (3121, 2027) |
| W | dump_twap | -0.0028±0.0037 (1306, 902) | -0.0043±0.0048 (626, 401) | -0.0010±0.0046 (3121, 1558) |
| W | dump_h30 | -0.0030±0.0043 (1306, 852) | -0.0066±0.0060 (626, 377) | -0.0022±0.0040 (3121, 1493) |
| W | twap | -0.0004±0.0061 (1306, 1228) | -0.0040±0.0077 (626, 577) | -0.0013±0.0077 (3121, 2739) |
| W | 40late | -0.0028±0.0057 (1306, 1167) | -0.0016±0.0063 (626, 546) | -0.0016±0.0058 (3121, 2514) |
| W | 20x5 | +0.0003±0.0063 (1306, 1189) | -0.0054±0.0077 (626, 558) | -0.0015±0.0065 (3121, 2577) |
| W | 17x5_15 | +0.0017±0.0063 (1306, 1202) | -0.0050±0.0087 (626, 572) | -0.0009±0.0075 (3121, 2681) |
| W | 35_60 | -0.0037±0.0048 (1306, 981) | -0.0011±0.0057 (626, 452) | -0.0014±0.0045 (3121, 1979) |
| W | 40_30 | -0.0031±0.0031 (1306, 949) | -0.0039±0.0042 (626, 442) | -0.0020±0.0036 (3121, 1932) |
| W | late60 | -0.0036±0.0048 (1306, 968) | -0.0016±0.0055 (626, 443) | -0.0030±0.0043 (3121, 1934) |
| W | 35_30_30 | -0.0007±0.0035 (1306, 1069) | -0.0038±0.0047 (626, 503) | -0.0006±0.0042 (3121, 2287) |
| C | flip | +0.0041±0.0121 (364, 220) | +0.0083±0.0219 (186, 104) | +0.0090±0.0185 (223, 131) |
| C | hold5 | -0.0058±0.0061 (364, 204) | -0.0049±0.0078 (186, 96) | -0.0085±0.0054 (223, 128) |
| C | hold6 | -0.0015±0.0060 (364, 199) | -0.0014±0.0095 (186, 94) | -0.0005±0.0062 (223, 122) |
| C | hold7 | -0.0066±0.0064 (364, 194) | -0.0122±0.0100 (186, 92) | -0.0093±0.0084 (223, 121) |
| C | quick35_t0 | -0.0193±0.0130 (364, 186) | -0.0181±0.0250 (186, 85) | -0.0118±0.0206 (223, 117) |
| C | quick40_t0 | -0.0161±0.0112 (364, 181) | -0.0156±0.0216 (186, 82) | -0.0102±0.0177 (223, 116) |
| C | quick35_t1 | -0.0262±0.0138 (364, 275) | -0.0238±0.0250 (186, 137) | -0.0162±0.0208 (223, 165) |
| C | quick40_t1 | -0.0195±0.0139 (364, 272) | -0.0191±0.0228 (186, 135) | -0.0179±0.0169 (223, 164) |
| C | dump_twap | -0.0109±0.0076 (364, 209) | -0.0092±0.0137 (186, 97) | -0.0091±0.0115 (223, 127) |
| C | dump_h30 | -0.0044±0.0082 (364, 193) | -0.0072±0.0072 (186, 88) | -0.0082±0.0087 (223, 122) |
| C | twap | -0.0144±0.0101 (364, 319) | -0.0122±0.0184 (186, 160) | -0.0094±0.0157 (223, 186) |
| C | 40late | -0.0169±0.0083 (364, 291) | -0.0216±0.0147 (186, 141) | -0.0114±0.0105 (223, 160) |
| C | 20x5 | -0.0095±0.0091 (364, 300) | -0.0082±0.0136 (186, 152) | -0.0048±0.0128 (223, 175) |
| C | 17x5_15 | -0.0057±0.0088 (364, 309) | -0.0013±0.0102 (186, 155) | -0.0023±0.0092 (223, 183) |
| C | 35_60 | -0.0159±0.0101 (364, 244) | -0.0139±0.0196 (186, 120) | -0.0074±0.0156 (223, 143) |
| C | 40_30 | -0.0060±0.0056 (364, 239) | -0.0087±0.0110 (186, 117) | -0.0044±0.0088 (223, 138) |
| C | late60 | -0.0136±0.0119 (364, 241) | -0.0110±0.0208 (186, 114) | -0.0073±0.0167 (223, 137) |
| C | 35_30_30 | -0.0047±0.0066 (364, 268) | -0.0025±0.0075 (186, 134) | -0.0017±0.0081 (223, 157) |

### window since · cap2

| lane | family | deployed | deployed_2h | split |
|---|---|---|---|---|
| W | flip | +0.0029±0.0039 (1306, 704) | +0.0029±0.0063 (626, 322) | +0.0027±0.0040 (3121, 1374) |
| W | hold5 | -0.0007±0.0042 (1306, 792) | +0.0000±0.0050 (626, 357) | -0.0035±0.0040 (3121, 1511) |
| W | hold6 | -0.0022±0.0038 (1306, 796) | -0.0020±0.0056 (626, 362) | -0.0035±0.0038 (3121, 1476) |
| W | hold7 | -0.0009±0.0035 (1306, 779) | +0.0012±0.0053 (626, 364) | -0.0028±0.0032 (3121, 1481) |
| W | quick35_t0 | -0.0081±0.0066 (1306, 741) | -0.0044±0.0088 (626, 351) | -0.0020±0.0064 (3121, 1399) |
| W | quick40_t0 | -0.0065±0.0060 (1306, 744) | -0.0055±0.0072 (626, 350) | -0.0034±0.0064 (3121, 1378) |
| W | quick35_t1 | -0.0114±0.0111 (1306, 982) | -0.0109±0.0140 (626, 457) | -0.0104±0.0100 (3121, 2042) |
| W | quick40_t1 | -0.0136±0.0111 (1306, 986) | -0.0138±0.0126 (626, 455) | -0.0088±0.0109 (3121, 2027) |
| W | dump_twap | -0.0053±0.0054 (1306, 902) | -0.0091±0.0069 (626, 401) | -0.0044±0.0068 (3121, 1558) |
| W | dump_h30 | -0.0046±0.0066 (1306, 852) | -0.0118±0.0081 (626, 377) | -0.0032±0.0067 (3121, 1493) |
| W | twap | -0.0005±0.0086 (1306, 1228) | -0.0065±0.0109 (626, 577) | -0.0030±0.0114 (3121, 2739) |
| W | 40late | -0.0036±0.0091 (1306, 1167) | -0.0055±0.0098 (626, 546) | -0.0050±0.0090 (3121, 2514) |
| W | 20x5 | +0.0005±0.0094 (1306, 1189) | -0.0097±0.0125 (626, 558) | -0.0036±0.0114 (3121, 2577) |
| W | 17x5_15 | +0.0032±0.0092 (1306, 1202) | -0.0051±0.0125 (626, 572) | -0.0016±0.0113 (3121, 2681) |
| W | 35_60 | -0.0066±0.0058 (1306, 981) | -0.0034±0.0072 (626, 452) | -0.0037±0.0053 (3121, 1979) |
| W | 40_30 | -0.0027±0.0051 (1306, 949) | -0.0054±0.0066 (626, 442) | -0.0028±0.0054 (3121, 1932) |
| W | late60 | -0.0070±0.0064 (1306, 968) | -0.0033±0.0083 (626, 443) | -0.0026±0.0065 (3121, 1934) |
| W | 35_30_30 | -0.0010±0.0062 (1306, 1069) | -0.0076±0.0076 (626, 503) | -0.0022±0.0072 (3121, 2287) |
| C | flip | +0.0073±0.0121 (364, 220) | +0.0131±0.0202 (186, 104) | +0.0127±0.0173 (223, 131) |
| C | hold5 | -0.0078±0.0080 (364, 204) | -0.0073±0.0119 (186, 96) | -0.0090±0.0080 (223, 128) |
| C | hold6 | -0.0082±0.0069 (364, 199) | -0.0136±0.0093 (186, 94) | -0.0097±0.0067 (223, 122) |
| C | hold7 | -0.0078±0.0063 (364, 194) | -0.0169±0.0101 (186, 92) | -0.0112±0.0083 (223, 121) |
| C | quick35_t0 | -0.0194±0.0158 (364, 186) | -0.0216±0.0298 (186, 85) | -0.0128±0.0242 (223, 117) |
| C | quick40_t0 | -0.0184±0.0133 (364, 181) | -0.0174±0.0249 (186, 82) | -0.0098±0.0198 (223, 116) |
| C | quick35_t1 | -0.0331±0.0186 (364, 275) | -0.0281±0.0333 (186, 137) | -0.0249±0.0266 (223, 165) |
| C | quick40_t1 | -0.0287±0.0173 (364, 272) | -0.0265±0.0305 (186, 135) | -0.0211±0.0224 (223, 164) |
| C | dump_twap | -0.0121±0.0091 (364, 209) | -0.0094±0.0148 (186, 97) | -0.0114±0.0129 (223, 127) |
| C | dump_h30 | -0.0096±0.0100 (364, 193) | -0.0119±0.0085 (186, 88) | -0.0114±0.0097 (223, 122) |
| C | twap | -0.0134±0.0148 (364, 319) | -0.0086±0.0260 (186, 160) | -0.0092±0.0232 (223, 186) |
| C | 40late | -0.0257±0.0149 (364, 291) | -0.0262±0.0252 (186, 141) | -0.0159±0.0208 (223, 160) |
| C | 20x5 | -0.0122±0.0146 (364, 300) | -0.0095±0.0196 (186, 152) | -0.0063±0.0196 (223, 175) |
| C | 17x5_15 | -0.0107±0.0128 (364, 309) | -0.0046±0.0168 (186, 155) | -0.0051±0.0141 (223, 183) |
| C | 35_60 | -0.0159±0.0154 (364, 244) | -0.0165±0.0248 (186, 120) | -0.0107±0.0206 (223, 143) |
| C | 40_30 | -0.0087±0.0075 (364, 239) | -0.0091±0.0143 (186, 117) | -0.0039±0.0128 (223, 138) |
| C | late60 | -0.0189±0.0147 (364, 241) | -0.0191±0.0260 (186, 114) | -0.0143±0.0200 (223, 137) |
| C | 35_30_30 | -0.0079±0.0094 (364, 268) | -0.0062±0.0096 (186, 134) | -0.0049±0.0125 (223, 157) |

### window slot · uncapped

| lane | family | deployed | deployed_2h | split |
|---|---|---|---|---|
| W | flip | -0.0061±0.0078 (1306, 704) | -0.0084±0.0100 (626, 322) | -0.0023±0.0067 (3121, 1374) |
| W | hold5 | +0.0015±0.0057 (1306, 366) | +0.0063±0.0116 (626, 174) | -0.0004±0.0048 (3121, 795) |
| W | hold6 | +0.0015±0.0049 (1306, 330) | +0.0049±0.0090 (626, 151) | -0.0014±0.0044 (3121, 713) |
| W | hold7 | +0.0020±0.0053 (1306, 308) | +0.0055±0.0093 (626, 162) | -0.0013±0.0046 (3121, 749) |
| W | quick35_t0 | -0.0066±0.0083 (1306, 449) | -0.0077±0.0102 (626, 209) | -0.0072±0.0091 (3121, 980) |
| W | quick40_t0 | -0.0037±0.0093 (1306, 476) | -0.0092±0.0102 (626, 217) | -0.0053±0.0096 (3121, 1000) |
| W | quick35_t1 | -0.0124±0.0136 (1306, 892) | -0.0199±0.0166 (626, 414) | -0.0132±0.0150 (3121, 1892) |
| W | quick40_t1 | -0.0127±0.0164 (1306, 898) | -0.0206±0.0180 (626, 416) | -0.0109±0.0151 (3121, 1893) |
| W | dump_twap | -0.0011±0.0077 (1306, 553) | -0.0027±0.0118 (626, 249) | -0.0035±0.0068 (3121, 1007) |
| W | dump_h30 | -0.0043±0.0078 (1306, 470) | -0.0048±0.0127 (626, 209) | -0.0009±0.0086 (3121, 886) |
| W | twap | +0.0002±0.0099 (1306, 925) | -0.0063±0.0121 (626, 422) | -0.0016±0.0152 (3121, 2080) |
| W | 40late | +0.0014±0.0108 (1306, 835) | -0.0074±0.0129 (626, 382) | -0.0015±0.0134 (3121, 1841) |
| W | 20x5 | +0.0014±0.0119 (1306, 872) | -0.0111±0.0126 (626, 393) | -0.0018±0.0168 (3121, 1916) |
| W | 17x5_15 | +0.0019±0.0095 (1306, 882) | -0.0049±0.0130 (626, 393) | -0.0003±0.0155 (3121, 1998) |
| W | 35_60 | -0.0035±0.0094 (1306, 663) | -0.0113±0.0104 (626, 292) | -0.0063±0.0084 (3121, 1426) |
| W | 40_30 | -0.0020±0.0095 (1306, 684) | -0.0120±0.0126 (626, 301) | -0.0043±0.0113 (3121, 1474) |
| W | late60 | +0.0018±0.0116 (1306, 519) | -0.0073±0.0111 (626, 239) | -0.0039±0.0077 (3121, 1230) |
| W | 35_30_30 | +0.0006±0.0096 (1306, 794) | -0.0091±0.0108 (626, 354) | +0.0004±0.0125 (3121, 1728) |
| C | flip | -0.0285±0.0216 (364, 220) | -0.0182±0.0236 (186, 104) | -0.0091±0.0197 (223, 131) |
| C | hold5 | -0.0097±0.0086 (364, 77) | -0.0002±0.0130 (186, 27, prov) | -0.0056±0.0066 (223, 25, prov) |
| C | hold6 | -0.0097±0.0047 (364, 87) | -0.0082±0.0056 (186, 40) | -0.0023±0.0024 (223, 25, prov) |
| C | hold7 | -0.0105±0.0075 (364, 96) | -0.0137±0.0125 (186, 46) | -0.0082±0.0098 (223, 36) |
| C | quick35_t0 | -0.0275±0.0154 (364, 136) | -0.0312±0.0261 (186, 57) | -0.0238±0.0200 (223, 51) |
| C | quick40_t0 | -0.0259±0.0141 (364, 133) | -0.0195±0.0234 (186, 55) | -0.0125±0.0178 (223, 52) |
| C | quick35_t1 | -0.0402±0.0212 (364, 258) | -0.0359±0.0377 (186, 123) | -0.0275±0.0268 (223, 147) |
| C | quick40_t1 | -0.0394±0.0180 (364, 260) | -0.0312±0.0346 (186, 126) | -0.0263±0.0250 (223, 153) |
| C | dump_twap | -0.0096±0.0082 (364, 118) | -0.0072±0.0115 (186, 49) | -0.0066±0.0077 (223, 41) |
| C | dump_h30 | -0.0097±0.0105 (364, 98) | -0.0043±0.0113 (186, 33) | -0.0081±0.0073 (223, 34) |
| C | twap | -0.0142±0.0126 (364, 208) | -0.0121±0.0173 (186, 101) | -0.0107±0.0115 (223, 98) |
| C | 40late | -0.0172±0.0135 (364, 198) | -0.0111±0.0228 (186, 94) | -0.0128±0.0177 (223, 73) |
| C | 20x5 | -0.0172±0.0153 (364, 214) | -0.0110±0.0208 (186, 105) | -0.0143±0.0149 (223, 86) |
| C | 17x5_15 | -0.0113±0.0128 (364, 197) | -0.0039±0.0189 (186, 94) | -0.0079±0.0126 (223, 85) |
| C | 35_60 | -0.0271±0.0150 (364, 178) | -0.0194±0.0249 (186, 78) | -0.0114±0.0189 (223, 69) |
| C | 40_30 | -0.0171±0.0114 (364, 183) | -0.0144±0.0143 (186, 85) | -0.0097±0.0096 (223, 72) |
| C | late60 | -0.0041±0.0133 (364, 135) | -0.0043±0.0163 (186, 65) | -0.0036±0.0114 (223, 53) |
| C | 35_30_30 | -0.0148±0.0123 (364, 192) | -0.0078±0.0135 (186, 96) | -0.0081±0.0096 (223, 89) |

### window slot · cap1

| lane | family | deployed | deployed_2h | split |
|---|---|---|---|---|
| W | flip | +0.0035±0.0026 (1306, 704) | +0.0025±0.0039 (626, 322) | +0.0030±0.0031 (3121, 1374) |
| W | hold5 | +0.0004±0.0022 (1306, 366) | +0.0005±0.0032 (626, 174) | +0.0008±0.0021 (3121, 795) |
| W | hold6 | +0.0003±0.0019 (1306, 330) | +0.0009±0.0027 (626, 151) | +0.0002±0.0019 (3121, 713) |
| W | hold7 | +0.0013±0.0017 (1306, 308) | +0.0017±0.0028 (626, 162) | +0.0001±0.0020 (3121, 749) |
| W | quick35_t0 | -0.0041±0.0051 (1306, 449) | +0.0007±0.0061 (626, 209) | -0.0016±0.0053 (3121, 980) |
| W | quick40_t0 | -0.0023±0.0051 (1306, 476) | -0.0002±0.0056 (626, 217) | -0.0003±0.0049 (3121, 1000) |
| W | quick35_t1 | -0.0028±0.0074 (1306, 892) | -0.0020±0.0091 (626, 414) | -0.0071±0.0067 (3121, 1892) |
| W | quick40_t1 | -0.0055±0.0073 (1306, 898) | -0.0042±0.0086 (626, 416) | -0.0070±0.0070 (3121, 1893) |
| W | dump_twap | -0.0004±0.0031 (1306, 553) | -0.0037±0.0044 (626, 249) | -0.0006±0.0032 (3121, 1007) |
| W | dump_h30 | -0.0018±0.0031 (1306, 470) | -0.0038±0.0043 (626, 209) | +0.0008±0.0030 (3121, 886) |
| W | twap | +0.0027±0.0045 (1306, 925) | -0.0014±0.0055 (626, 422) | -0.0007±0.0065 (3121, 2080) |
| W | 40late | +0.0000±0.0040 (1306, 835) | -0.0004±0.0054 (626, 382) | -0.0006±0.0048 (3121, 1841) |
| W | 20x5 | +0.0011±0.0045 (1306, 872) | -0.0035±0.0046 (626, 393) | +0.0004±0.0054 (3121, 1916) |
| W | 17x5_15 | +0.0026±0.0043 (1306, 882) | -0.0005±0.0058 (626, 393) | +0.0004±0.0065 (3121, 1998) |
| W | 35_60 | -0.0019±0.0051 (1306, 663) | -0.0003±0.0057 (626, 292) | +0.0002±0.0043 (3121, 1426) |
| W | 40_30 | -0.0018±0.0028 (1306, 684) | -0.0033±0.0041 (626, 301) | -0.0018±0.0038 (3121, 1474) |
| W | late60 | -0.0003±0.0040 (1306, 519) | -0.0016±0.0052 (626, 239) | -0.0001±0.0028 (3121, 1230) |
| W | 35_30_30 | -0.0008±0.0033 (1306, 794) | -0.0029±0.0046 (626, 354) | +0.0005±0.0043 (3121, 1728) |
| C | flip | +0.0041±0.0121 (364, 220) | +0.0083±0.0219 (186, 104) | +0.0090±0.0185 (223, 131) |
| C | hold5 | -0.0024±0.0052 (364, 77) | -0.0007±0.0064 (186, 27, prov) | -0.0015±0.0026 (223, 25, prov) |
| C | hold6 | +0.0016±0.0037 (364, 87) | +0.0032±0.0056 (186, 40) | +0.0015±0.0019 (223, 25, prov) |
| C | hold7 | -0.0017±0.0059 (364, 96) | -0.0036±0.0100 (186, 46) | -0.0041±0.0077 (223, 36) |
| C | quick35_t0 | -0.0144±0.0117 (364, 136) | -0.0189±0.0199 (186, 57) | -0.0147±0.0164 (223, 51) |
| C | quick40_t0 | -0.0110±0.0102 (364, 133) | -0.0110±0.0196 (186, 55) | -0.0093±0.0160 (223, 52) |
| C | quick35_t1 | -0.0201±0.0131 (364, 258) | -0.0190±0.0240 (186, 123) | -0.0128±0.0200 (223, 147) |
| C | quick40_t1 | -0.0166±0.0128 (364, 260) | -0.0187±0.0217 (186, 126) | -0.0160±0.0166 (223, 153) |
| C | dump_twap | -0.0054±0.0053 (364, 118) | -0.0066±0.0085 (186, 49) | -0.0053±0.0071 (223, 41) |
| C | dump_h30 | -0.0015±0.0055 (364, 98) | -0.0018±0.0057 (186, 33) | -0.0038±0.0053 (223, 34) |
| C | twap | -0.0085±0.0081 (364, 208) | -0.0099±0.0127 (186, 101) | -0.0082±0.0111 (223, 98) |
| C | 40late | -0.0079±0.0063 (364, 198) | -0.0074±0.0111 (186, 94) | -0.0074±0.0101 (223, 73) |
| C | 20x5 | -0.0047±0.0077 (364, 214) | -0.0018±0.0091 (186, 105) | -0.0052±0.0095 (223, 86) |
| C | 17x5_15 | -0.0019±0.0062 (364, 197) | -0.0001±0.0099 (186, 94) | -0.0008±0.0081 (223, 85) |
| C | 35_60 | -0.0083±0.0091 (364, 178) | -0.0095±0.0172 (186, 78) | -0.0068±0.0137 (223, 69) |
| C | 40_30 | -0.0049±0.0062 (364, 183) | -0.0056±0.0115 (186, 85) | -0.0048±0.0089 (223, 72) |
| C | late60 | +0.0033±0.0084 (364, 135) | +0.0015±0.0118 (186, 65) | -0.0006±0.0085 (223, 53) |
| C | 35_30_30 | -0.0046±0.0054 (364, 192) | -0.0017±0.0081 (186, 96) | -0.0026±0.0073 (223, 89) |

### window slot · cap2

| lane | family | deployed | deployed_2h | split |
|---|---|---|---|---|
| W | flip | +0.0037±0.0035 (1306, 704) | +0.0040±0.0057 (626, 322) | +0.0033±0.0037 (3121, 1374) |
| W | hold5 | +0.0010±0.0026 (1306, 366) | +0.0015±0.0043 (626, 174) | +0.0014±0.0030 (3121, 795) |
| W | hold6 | +0.0014±0.0024 (1306, 330) | +0.0018±0.0037 (626, 151) | +0.0007±0.0026 (3121, 713) |
| W | hold7 | +0.0019±0.0019 (1306, 308) | +0.0033±0.0032 (626, 162) | +0.0003±0.0029 (3121, 749) |
| W | quick35_t0 | -0.0053±0.0060 (1306, 449) | -0.0007±0.0077 (626, 209) | -0.0026±0.0057 (3121, 980) |
| W | quick40_t0 | -0.0029±0.0060 (1306, 476) | -0.0031±0.0068 (626, 217) | -0.0007±0.0058 (3121, 1000) |
| W | quick35_t1 | -0.0088±0.0099 (1306, 892) | -0.0074±0.0127 (626, 414) | -0.0089±0.0090 (3121, 1892) |
| W | quick40_t1 | -0.0109±0.0107 (1306, 898) | -0.0109±0.0121 (626, 416) | -0.0058±0.0103 (3121, 1893) |
| W | dump_twap | -0.0009±0.0042 (1306, 553) | -0.0040±0.0056 (626, 249) | -0.0019±0.0043 (3121, 1007) |
| W | dump_h30 | -0.0028±0.0049 (1306, 470) | -0.0052±0.0067 (626, 209) | +0.0015±0.0054 (3121, 886) |
| W | twap | +0.0027±0.0065 (1306, 925) | -0.0027±0.0066 (626, 422) | -0.0022±0.0086 (3121, 2080) |
| W | 40late | -0.0008±0.0055 (1306, 835) | -0.0031±0.0066 (626, 382) | +0.0003±0.0071 (3121, 1841) |
| W | 20x5 | +0.0013±0.0067 (1306, 872) | -0.0070±0.0065 (626, 393) | -0.0004±0.0097 (3121, 1916) |
| W | 17x5_15 | +0.0024±0.0071 (1306, 882) | -0.0026±0.0097 (626, 393) | -0.0002±0.0099 (3121, 1998) |
| W | 35_60 | -0.0030±0.0058 (1306, 663) | -0.0015±0.0068 (626, 292) | -0.0012±0.0047 (3121, 1426) |
| W | 40_30 | -0.0018±0.0046 (1306, 684) | -0.0042±0.0061 (626, 301) | -0.0013±0.0054 (3121, 1474) |
| W | late60 | -0.0001±0.0053 (1306, 519) | -0.0017±0.0067 (626, 239) | +0.0000±0.0037 (3121, 1230) |
| W | 35_30_30 | +0.0002±0.0053 (1306, 794) | -0.0042±0.0061 (626, 354) | +0.0012±0.0063 (3121, 1728) |
| C | flip | +0.0033±0.0119 (364, 220) | +0.0086±0.0212 (186, 104) | +0.0113±0.0181 (223, 131) |
| C | hold5 | -0.0012±0.0064 (364, 77) | +0.0027±0.0096 (186, 27, prov) | -0.0016±0.0031 (223, 25, prov) |
| C | hold6 | -0.0010±0.0040 (364, 87) | +0.0003±0.0052 (186, 40) | -0.0002±0.0013 (223, 25, prov) |
| C | hold7 | -0.0020±0.0078 (364, 96) | -0.0058±0.0119 (186, 46) | -0.0040±0.0089 (223, 36) |
| C | quick35_t0 | -0.0171±0.0124 (364, 136) | -0.0219±0.0225 (186, 57) | -0.0182±0.0174 (223, 51) |
| C | quick40_t0 | -0.0134±0.0130 (364, 133) | -0.0116±0.0229 (186, 55) | -0.0076±0.0177 (223, 52) |
| C | quick35_t1 | -0.0251±0.0181 (364, 258) | -0.0230±0.0315 (186, 123) | -0.0210±0.0246 (223, 147) |
| C | quick40_t1 | -0.0227±0.0173 (364, 260) | -0.0215±0.0308 (186, 126) | -0.0221±0.0226 (223, 153) |
| C | dump_twap | -0.0050±0.0068 (364, 118) | -0.0024±0.0122 (186, 49) | -0.0047±0.0077 (223, 41) |
| C | dump_h30 | -0.0047±0.0094 (364, 98) | -0.0018±0.0091 (186, 33) | -0.0053±0.0059 (223, 34) |
| C | twap | -0.0089±0.0095 (364, 208) | -0.0071±0.0143 (186, 101) | -0.0076±0.0115 (223, 98) |
| C | 40late | -0.0069±0.0099 (364, 198) | -0.0052±0.0191 (186, 94) | -0.0066±0.0159 (223, 73) |
| C | 20x5 | -0.0073±0.0094 (364, 214) | -0.0036±0.0122 (186, 105) | -0.0088±0.0115 (223, 86) |
| C | 17x5_15 | -0.0073±0.0092 (364, 197) | -0.0029±0.0137 (186, 94) | -0.0049±0.0103 (223, 85) |
| C | 35_60 | -0.0120±0.0120 (364, 178) | -0.0106±0.0214 (186, 78) | -0.0080±0.0178 (223, 69) |
| C | 40_30 | -0.0067±0.0071 (364, 183) | -0.0061±0.0133 (186, 85) | -0.0045±0.0111 (223, 72) |
| C | late60 | +0.0020±0.0105 (364, 135) | +0.0006±0.0150 (186, 65) | -0.0012±0.0103 (223, 53) |
| C | 35_30_30 | -0.0069±0.0078 (364, 192) | -0.0060±0.0096 (186, 96) | -0.0065±0.0100 (223, 89) |

## Tier cuts (all-wallet flow, window since, uncapped, faithful base, 1 SOL, position 1)

Diff ± 2 two-way SE per family, by the registry tier of the tracked wallet / creator: n, discordant; `prov` marks < 30 discordant trades. A tier with one wallet carries the mint SE only.

### deployed · lane W

| family | all | class:hot | class:neutral | class:strict | conf:confirmed | conf:provisional | group:leader | group:leader_provisional | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|---|---|
| flip | -0.0138±0.0129 n1306 w220 d704 | -0.0312±0.0306 n235 w33 d117 | -0.0013±0.0094 n665 w78 d358 | -0.0241±0.0293 n406 w109 d229 | -0.0151±0.0140 n1181 w200 d641 | -0.0010±0.0234 n125 w20 d63 | -0.0151±0.0147 n1068 w119 d583 | -0.0076±0.0242 n238 w101 d121 | +0.0089±0.0191 n177 w30 d94 | -0.0173±0.0141 n1129 w190 d610 |
| hold5 | -0.0110±0.0150 n1306 w220 d792 | -0.0312±0.0298 n235 w33 d117 | -0.0012±0.0191 n665 w78 d429 | -0.0152±0.0302 n406 w109 d246 | -0.0123±0.0162 n1181 w200 d719 | +0.0020±0.0233 n125 w20 d73 | -0.0141±0.0165 n1068 w119 d654 | +0.0029±0.0293 n238 w101 d138 | +0.0047±0.0233 n177 w30 d109 | -0.0134±0.0163 n1129 w190 d683 |
| hold6 | -0.0112±0.0148 n1306 w220 d796 | -0.0255±0.0285 n235 w33 d118 | -0.0029±0.0181 n665 w78 d428 | -0.0167±0.0301 n406 w109 d250 | -0.0126±0.0160 n1181 w200 d722 | +0.0012±0.0233 n125 w20 d74 | -0.0143±0.0164 n1068 w119 d656 | +0.0025±0.0266 n238 w101 d140 | +0.0068±0.0197 n177 w30 d107 | -0.0141±0.0162 n1129 w190 d689 |
| hold7 | -0.0104±0.0143 n1306 w220 d779 | -0.0191±0.0287 n235 w33 d116 | -0.0021±0.0181 n665 w78 d419 | -0.0191±0.0281 n406 w109 d244 | -0.0125±0.0152 n1181 w200 d703 | +0.0087±0.0315 n125 w20 d76 | -0.0145±0.0159 n1068 w119 d645 | +0.0076±0.0267 n238 w101 d134 | +0.0166±0.0253 n177 w30 d111 | -0.0147±0.0153 n1129 w190 d668 |
| quick35_t0 | -0.0087±0.0104 n1306 w220 d741 | -0.0185±0.0239 n235 w33 d121 | -0.0023±0.0116 n665 w78 d388 | -0.0135±0.0182 n406 w109 d232 | -0.0096±0.0111 n1181 w200 d664 | +0.0000±0.0242 n125 w20 d77 | -0.0079±0.0114 n1068 w119 d604 | -0.0125±0.0201 n238 w101 d137 | +0.0091±0.0172 n177 w30 d109 | -0.0115±0.0114 n1129 w190 d632 |
| quick40_t0 | -0.0068±0.0096 n1306 w220 d744 | -0.0116±0.0222 n235 w33 d127 | -0.0008±0.0105 n665 w78 d381 | -0.0139±0.0176 n406 w109 d236 | -0.0080±0.0103 n1181 w200 d667 | +0.0046±0.0193 n125 w20 d77 | -0.0072±0.0104 n1068 w119 d608 | -0.0050±0.0203 n238 w101 d136 | +0.0171±0.0196 n177 w30 d109 | -0.0106±0.0104 n1129 w190 d635 |
| quick35_t1 | -0.0134±0.0172 n1306 w220 d982 | -0.0331±0.0411 n235 w33 d173 | +0.0012±0.0185 n665 w78 d500 | -0.0258±0.0296 n406 w109 d309 | -0.0149±0.0186 n1181 w200 d893 | +0.0015±0.0348 n125 w20 d89 | -0.0128±0.0185 n1068 w119 d806 | -0.0159±0.0359 n238 w101 d176 | +0.0268±0.0342 n177 w30 d130 | -0.0197±0.0185 n1129 w190 d852 |
| quick40_t1 | -0.0129±0.0170 n1306 w220 d986 | -0.0244±0.0443 n235 w33 d172 | +0.0015±0.0167 n665 w78 d501 | -0.0296±0.0304 n406 w109 d313 | -0.0150±0.0185 n1181 w200 d897 | +0.0073±0.0324 n125 w20 d89 | -0.0121±0.0183 n1068 w119 d807 | -0.0162±0.0376 n238 w101 d179 | +0.0317±0.0389 n177 w30 d132 | -0.0198±0.0184 n1129 w190 d854 |
| dump_twap | -0.0021±0.0135 n1306 w220 d902 | -0.0130±0.0275 n235 w33 d137 | +0.0041±0.0159 n665 w78 d444 | -0.0060±0.0269 n406 w109 d321 | -0.0024±0.0148 n1181 w200 d828 | +0.0006±0.0190 n125 w20 d74 | -0.0023±0.0146 n1068 w119 d724 | -0.0012±0.0292 n238 w101 d178 | +0.0105±0.0164 n177 w30 d112 | -0.0041±0.0152 n1129 w190 d790 |
| dump_h30 | -0.0014±0.0140 n1306 w220 d852 | -0.0030±0.0319 n235 w33 d132 | +0.0039±0.0160 n665 w78 d427 | -0.0092±0.0262 n406 w109 d293 | -0.0015±0.0153 n1181 w200 d778 | -0.0008±0.0185 n125 w20 d74 | -0.0011±0.0148 n1068 w119 d691 | -0.0029±0.0319 n238 w101 d161 | +0.0141±0.0203 n177 w30 d111 | -0.0038±0.0156 n1129 w190 d741 |
| twap | +0.0000±0.0148 n1306 w220 d1228 | -0.0117±0.0341 n235 w33 d209 | +0.0077±0.0167 n665 w78 d634 | -0.0058±0.0234 n406 w109 d385 | -0.0004±0.0162 n1181 w200 d1108 | +0.0043±0.0265 n125 w20 d120 | +0.0016±0.0162 n1068 w119 d1005 | -0.0069±0.0284 n238 w101 d223 | +0.0197±0.0299 n177 w30 d170 | -0.0031±0.0161 n1129 w190 d1058 |
| 40late | -0.0040±0.0176 n1306 w220 d1167 | -0.0108±0.0395 n235 w33 d201 | +0.0067±0.0198 n665 w78 d604 | -0.0176±0.0281 n406 w109 d362 | -0.0055±0.0191 n1181 w200 d1053 | +0.0109±0.0314 n125 w20 d114 | -0.0041±0.0194 n1068 w119 d959 | -0.0033±0.0324 n238 w101 d208 | +0.0287±0.0365 n177 w30 d162 | -0.0091±0.0191 n1129 w190 d1005 |
| 20x5 | +0.0029±0.0170 n1306 w220 d1189 | -0.0003±0.0419 n235 w33 d201 | +0.0107±0.0191 n665 w78 d616 | -0.0081±0.0256 n406 w109 d372 | +0.0024±0.0187 n1181 w200 d1073 | +0.0073±0.0249 n125 w20 d116 | +0.0048±0.0184 n1068 w119 d972 | -0.0055±0.0344 n238 w101 d217 | +0.0275±0.0392 n177 w30 d162 | -0.0010±0.0184 n1129 w190 d1027 |
| 17x5_15 | +0.0048±0.0142 n1306 w220 d1202 | -0.0052±0.0326 n235 w33 d202 | +0.0121±0.0157 n665 w78 d620 | -0.0012±0.0226 n406 w109 d380 | +0.0052±0.0156 n1181 w200 d1086 | +0.0014±0.0190 n125 w20 d116 | +0.0062±0.0154 n1068 w119 d986 | -0.0014±0.0299 n238 w101 d216 | +0.0184±0.0306 n177 w30 d167 | +0.0027±0.0154 n1129 w190 d1035 |
| 35_60 | -0.0083±0.0103 n1306 w220 d981 | -0.0125±0.0236 n235 w33 d171 | -0.0011±0.0115 n665 w78 d515 | -0.0174±0.0182 n406 w109 d295 | -0.0093±0.0111 n1181 w200 d885 | +0.0013±0.0235 n125 w20 d96 | -0.0085±0.0111 n1068 w119 d803 | -0.0072±0.0218 n238 w101 d178 | +0.0153±0.0226 n177 w30 d137 | -0.0119±0.0111 n1129 w190 d844 |
| 40_30 | -0.0031±0.0107 n1306 w220 d949 | -0.0011±0.0271 n235 w33 d170 | +0.0001±0.0126 n665 w78 d494 | -0.0095±0.0168 n406 w109 d285 | -0.0040±0.0116 n1181 w200 d855 | +0.0054±0.0202 n125 w20 d94 | -0.0034±0.0117 n1068 w119 d779 | -0.0017±0.0220 n238 w101 d170 | +0.0212±0.0272 n177 w30 d139 | -0.0069±0.0113 n1129 w190 d810 |
| late60 | -0.0090±0.0162 n1306 w220 d968 | -0.0095±0.0361 n235 w33 d163 | +0.0013±0.0187 n665 w78 d513 | -0.0256±0.0280 n406 w109 d292 | -0.0105±0.0176 n1181 w200 d873 | +0.0049±0.0367 n125 w20 d95 | -0.0093±0.0177 n1068 w119 d797 | -0.0078±0.0342 n238 w101 d171 | +0.0276±0.0390 n177 w30 d136 | -0.0147±0.0174 n1129 w190 d832 |
| 35_30_30 | -0.0002±0.0111 n1306 w220 d1069 | -0.0014±0.0253 n235 w33 d183 | +0.0045±0.0130 n665 w78 d552 | -0.0072±0.0160 n406 w109 d334 | -0.0005±0.0121 n1181 w200 d955 | +0.0026±0.0172 n125 w20 d114 | +0.0004±0.0119 n1068 w119 d881 | -0.0030±0.0220 n238 w101 d188 | +0.0190±0.0249 n177 w30 d157 | -0.0032±0.0119 n1129 w190 d912 |

### deployed · lane C

| family | all | class:good | class:strong | conf:confirmed | group:confirmed | group:stable | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|
| flip | -0.0360±0.0219 n364 w63 d220 | -0.0406±0.0262 n291 w52 d185 | -0.0175±0.0277 n73 w11 d35 | -0.0360±0.0219 n364 w63 d220 | -0.0922±0.0603 n48 w12 d38 | -0.0274±0.0214 n316 w51 d182 | -0.0922±0.0603 n48 w12 d38 | -0.0274±0.0214 n316 w51 d182 |
| hold5 | -0.0603±0.0290 n364 w63 d204 | -0.0657±0.0340 n291 w52 d173 | -0.0387±0.0460 n73 w11 d31 | -0.0603±0.0290 n364 w63 d204 | -0.1029±0.0421 n48 w12 d35 | -0.0539±0.0307 n316 w51 d169 | -0.1029±0.0421 n48 w12 d35 | -0.0539±0.0307 n316 w51 d169 |
| hold6 | -0.0577±0.0271 n364 w63 d199 | -0.0624±0.0320 n291 w52 d166 | -0.0390±0.0434 n73 w11 d33 | -0.0577±0.0271 n364 w63 d199 | -0.1092±0.0322 n48 w12 d34 | -0.0499±0.0283 n316 w51 d165 | -0.1092±0.0322 n48 w12 d34 | -0.0499±0.0283 n316 w51 d165 |
| hold7 | -0.0575±0.0301 n364 w63 d194 | -0.0628±0.0365 n291 w52 d164 | -0.0360±0.0336 n73 w11 d30 | -0.0575±0.0301 n364 w63 d194 | -0.1192±0.0488 n48 w12 d33 | -0.0481±0.0303 n316 w51 d161 | -0.1192±0.0488 n48 w12 d33 | -0.0481±0.0303 n316 w51 d161 |
| quick35_t0 | -0.0290±0.0195 n364 w63 d186 | -0.0314±0.0234 n291 w52 d157 | -0.0194±0.0243 n73 w11 d29 prov | -0.0290±0.0195 n364 w63 d186 | -0.0626±0.0477 n48 w12 d26 prov | -0.0239±0.0191 n316 w51 d160 | -0.0626±0.0477 n48 w12 d26 prov | -0.0239±0.0191 n316 w51 d160 |
| quick40_t0 | -0.0243±0.0175 n364 w63 d181 | -0.0249±0.0210 n291 w52 d156 | -0.0219±0.0251 n73 w11 d25 prov | -0.0243±0.0175 n364 w63 d181 | -0.0445±0.0328 n48 w12 d25 prov | -0.0212±0.0185 n316 w51 d156 | -0.0445±0.0328 n48 w12 d25 prov | -0.0212±0.0185 n316 w51 d156 |
| quick35_t1 | -0.0435±0.0240 n364 w63 d275 | -0.0461±0.0291 n291 w52 d230 | -0.0330±0.0270 n73 w11 d45 | -0.0435±0.0240 n364 w63 d275 | -0.1040±0.0626 n48 w12 d42 | -0.0343±0.0220 n316 w51 d233 | -0.1040±0.0626 n48 w12 d42 | -0.0343±0.0220 n316 w51 d233 |
| quick40_t1 | -0.0378±0.0229 n364 w63 d272 | -0.0422±0.0275 n291 w52 d228 | -0.0207±0.0247 n73 w11 d44 | -0.0378±0.0229 n364 w63 d272 | -0.0896±0.0653 n48 w12 d41 | -0.0300±0.0213 n316 w51 d231 | -0.0896±0.0653 n48 w12 d41 | -0.0300±0.0213 n316 w51 d231 |
| dump_twap | -0.0255±0.0188 n364 w63 d209 | -0.0304±0.0226 n291 w52 d176 | -0.0058±0.0199 n73 w11 d33 | -0.0255±0.0188 n364 w63 d209 | -0.0823±0.0200 n48 w12 d34 | -0.0168±0.0189 n316 w51 d175 | -0.0823±0.0200 n48 w12 d34 | -0.0168±0.0189 n316 w51 d175 |
| dump_h30 | -0.0221±0.0168 n364 w63 d193 | -0.0271±0.0204 n291 w52 d162 | -0.0019±0.0150 n73 w11 d31 | -0.0221±0.0168 n364 w63 d193 | -0.0740±0.0215 n48 w12 d32 | -0.0142±0.0170 n316 w51 d161 | -0.0740±0.0215 n48 w12 d32 | -0.0142±0.0170 n316 w51 d161 |
| twap | -0.0192±0.0230 n364 w63 d319 | -0.0245±0.0274 n291 w52 d252 | +0.0016±0.0251 n73 w11 d67 | -0.0192±0.0230 n364 w63 d319 | -0.0747±0.0325 n48 w12 d44 | -0.0108±0.0235 n316 w51 d275 | -0.0747±0.0325 n48 w12 d44 | -0.0108±0.0235 n316 w51 d275 |
| 40late | -0.0345±0.0258 n364 w63 d291 | -0.0402±0.0313 n291 w52 d234 | -0.0121±0.0269 n73 w11 d57 | -0.0345±0.0258 n364 w63 d291 | -0.1107±0.0314 n48 w12 d43 | -0.0230±0.0248 n316 w51 d248 | -0.1107±0.0314 n48 w12 d43 | -0.0230±0.0248 n316 w51 d248 |
| 20x5 | -0.0155±0.0240 n364 w63 d300 | -0.0210±0.0286 n291 w52 d234 | +0.0066±0.0255 n73 w11 d66 | -0.0155±0.0240 n364 w63 d300 | -0.0678±0.0368 n48 w12 d43 | -0.0075±0.0250 n316 w51 d257 | -0.0678±0.0368 n48 w12 d43 | -0.0075±0.0250 n316 w51 d257 |
| 17x5_15 | -0.0112±0.0202 n364 w63 d309 | -0.0172±0.0237 n291 w52 d243 | +0.0127±0.0226 n73 w11 d66 | -0.0112±0.0202 n364 w63 d309 | -0.0569±0.0504 n48 w12 d41 | -0.0042±0.0204 n316 w51 d268 | -0.0569±0.0504 n48 w12 d41 | -0.0042±0.0204 n316 w51 d268 |
| 35_60 | -0.0272±0.0188 n364 w63 d244 | -0.0307±0.0224 n291 w52 d204 | -0.0134±0.0247 n73 w11 d40 | -0.0272±0.0188 n364 w63 d244 | -0.0399±0.0271 n48 w12 d33 | -0.0253±0.0207 n316 w51 d211 | -0.0399±0.0271 n48 w12 d33 | -0.0253±0.0207 n316 w51 d211 |
| 40_30 | -0.0179±0.0146 n364 w63 d239 | -0.0207±0.0171 n291 w52 d196 | -0.0068±0.0209 n73 w11 d43 | -0.0179±0.0146 n364 w63 d239 | -0.0507±0.0172 n48 w12 d32 | -0.0129±0.0152 n316 w51 d207 | -0.0507±0.0172 n48 w12 d32 | -0.0129±0.0152 n316 w51 d207 |
| late60 | -0.0316±0.0260 n364 w63 d241 | -0.0351±0.0310 n291 w52 d200 | -0.0180±0.0365 n73 w11 d41 | -0.0316±0.0260 n364 w63 d241 | -0.0595±0.0326 n48 w12 d36 | -0.0274±0.0284 n316 w51 d205 | -0.0595±0.0326 n48 w12 d36 | -0.0274±0.0284 n316 w51 d205 |
| 35_30_30 | -0.0141±0.0144 n364 w63 d268 | -0.0174±0.0173 n291 w52 d213 | -0.0009±0.0140 n73 w11 d55 | -0.0141±0.0144 n364 w63 d268 | -0.0422±0.0216 n48 w12 d41 | -0.0098±0.0155 n316 w51 d227 | -0.0422±0.0216 n48 w12 d41 | -0.0098±0.0155 n316 w51 d227 |

### deployed_2h · lane W

| family | all | class:hot | class:neutral | class:strict | conf:confirmed | conf:provisional | group:leader | group:leader_provisional | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|---|---|
| flip | -0.0148±0.0180 n626 w165 d322 | +0.0048±0.0347 n91 w24 d41 | -0.0091±0.0141 n329 w70 d171 | -0.0327±0.0423 n206 w71 d110 | -0.0169±0.0200 n539 w149 d279 | -0.0016±0.0305 n87 w16 d43 | -0.0138±0.0222 n491 w101 d259 | -0.0187±0.0207 n135 w64 d63 | +0.0106±0.0290 n111 w25 d61 | -0.0203±0.0192 n515 w140 d261 |
| hold5 | -0.0140±0.0190 n626 w165 d357 | -0.0173±0.0296 n91 w24 d44 | -0.0108±0.0165 n329 w70 d194 | -0.0177±0.0474 n206 w71 d119 | -0.0172±0.0210 n539 w149 d308 | +0.0056±0.0280 n87 w16 d49 | -0.0193±0.0229 n491 w101 d283 | +0.0051±0.0316 n135 w64 d74 | +0.0096±0.0277 n111 w25 d67 | -0.0191±0.0203 n515 w140 d290 |
| hold6 | -0.0168±0.0194 n626 w165 d362 | -0.0155±0.0278 n91 w24 d44 | -0.0149±0.0168 n329 w70 d195 | -0.0205±0.0466 n206 w71 d123 | -0.0201±0.0213 n539 w149 d311 | +0.0034±0.0292 n87 w16 d51 | -0.0202±0.0237 n491 w101 d286 | -0.0046±0.0250 n135 w64 d76 | +0.0082±0.0277 n111 w25 d67 | -0.0222±0.0206 n515 w140 d295 |
| hold7 | -0.0141±0.0185 n626 w165 d364 | -0.0035±0.0354 n91 w24 d50 | -0.0131±0.0195 n329 w70 d195 | -0.0203±0.0410 n206 w71 d119 | -0.0185±0.0191 n539 w149 d310 | +0.0132±0.0403 n87 w16 d54 | -0.0186±0.0224 n491 w101 d287 | +0.0025±0.0285 n135 w64 d77 | +0.0255±0.0343 n111 w25 d72 | -0.0226±0.0179 n515 w140 d292 |
| quick35_t0 | -0.0142±0.0123 n626 w165 d351 | -0.0062±0.0256 n91 w24 d51 | -0.0136±0.0137 n329 w70 d187 | -0.0188±0.0245 n206 w71 d113 | -0.0169±0.0126 n539 w149 d296 | +0.0026±0.0298 n87 w16 d55 | -0.0140±0.0141 n491 w101 d272 | -0.0150±0.0233 n135 w64 d79 | +0.0102±0.0243 n111 w25 d72 | -0.0195±0.0120 n515 w140 d279 |
| quick40_t0 | -0.0135±0.0115 n626 w165 d350 | -0.0072±0.0205 n91 w24 d53 | -0.0104±0.0127 n329 w70 d183 | -0.0211±0.0228 n206 w71 d114 | -0.0173±0.0119 n539 w149 d295 | +0.0100±0.0223 n87 w16 d55 | -0.0123±0.0132 n491 w101 d272 | -0.0179±0.0199 n135 w64 d78 | +0.0151±0.0182 n111 w25 d70 | -0.0196±0.0115 n515 w140 d280 |
| quick35_t1 | -0.0220±0.0219 n626 w165 d457 | -0.0193±0.0429 n91 w24 d65 | -0.0143±0.0259 n329 w70 d242 | -0.0354±0.0387 n206 w71 d150 | -0.0266±0.0237 n539 w149 d395 | +0.0066±0.0425 n87 w16 d62 | -0.0180±0.0256 n491 w101 d358 | -0.0364±0.0311 n135 w64 d99 | +0.0259±0.0389 n111 w25 d83 | -0.0323±0.0215 n515 w140 d374 |
| quick40_t1 | -0.0264±0.0206 n626 w165 d455 | -0.0209±0.0351 n91 w24 d63 | -0.0179±0.0221 n329 w70 d242 | -0.0425±0.0404 n206 w71 d150 | -0.0319±0.0217 n539 w149 d394 | +0.0076±0.0422 n87 w16 d61 | -0.0216±0.0243 n491 w101 d356 | -0.0440±0.0276 n135 w64 d99 | +0.0165±0.0325 n111 w25 d82 | -0.0357±0.0207 n515 w140 d373 |
| dump_twap | -0.0115±0.0166 n626 w165 d401 | -0.0192±0.0233 n91 w24 d47 | -0.0100±0.0154 n329 w70 d201 | -0.0105±0.0402 n206 w71 d153 | -0.0140±0.0185 n539 w149 d351 | +0.0039±0.0221 n87 w16 d50 | -0.0127±0.0188 n491 w101 d307 | -0.0072±0.0337 n135 w64 d94 | +0.0111±0.0238 n111 w25 d69 | -0.0164±0.0180 n515 w140 d332 |
| dump_h30 | -0.0141±0.0171 n626 w165 d377 | -0.0186±0.0271 n91 w24 d45 | -0.0121±0.0165 n329 w70 d194 | -0.0155±0.0392 n206 w71 d138 | -0.0168±0.0190 n539 w149 d327 | +0.0023±0.0211 n87 w16 d50 | -0.0138±0.0184 n491 w101 d289 | -0.0155±0.0381 n135 w64 d88 | +0.0104±0.0235 n111 w25 d69 | -0.0194±0.0186 n515 w140 d308 |
| twap | -0.0101±0.0184 n626 w165 d577 | -0.0203±0.0259 n91 w24 d79 | -0.0064±0.0237 n329 w70 d307 | -0.0113±0.0337 n206 w71 d191 | -0.0124±0.0204 n539 w149 d494 | +0.0045±0.0324 n87 w16 d83 | -0.0082±0.0214 n491 w101 d453 | -0.0167±0.0301 n135 w64 d124 | +0.0222±0.0377 n111 w25 d106 | -0.0170±0.0180 n515 w140 d471 |
| 40late | -0.0177±0.0208 n626 w165 d546 | -0.0159±0.0276 n91 w24 d74 | -0.0116±0.0248 n329 w70 d292 | -0.0282±0.0398 n206 w71 d180 | -0.0225±0.0224 n539 w149 d466 | +0.0120±0.0392 n87 w16 d80 | -0.0173±0.0246 n491 w101 d430 | -0.0190±0.0291 n135 w64 d116 | +0.0298±0.0400 n111 w25 d103 | -0.0279±0.0198 n515 w140 d443 |
| 20x5 | -0.0134±0.0210 n626 w165 d558 | -0.0219±0.0308 n91 w24 d77 | -0.0073±0.0269 n329 w70 d298 | -0.0194±0.0368 n206 w71 d183 | -0.0165±0.0234 n539 w149 d478 | +0.0060±0.0311 n87 w16 d80 | -0.0107±0.0237 n491 w101 d436 | -0.0234±0.0361 n135 w64 d122 | +0.0220±0.0384 n111 w25 d101 | -0.0210±0.0208 n515 w140 d457 |
| 17x5_15 | -0.0066±0.0185 n626 w165 d572 | -0.0298±0.0279 n91 w24 d79 | +0.0023±0.0233 n329 w70 d300 | -0.0107±0.0336 n206 w71 d193 | -0.0077±0.0211 n539 w149 d493 | +0.0003±0.0239 n87 w16 d79 | -0.0046±0.0212 n491 w101 d448 | -0.0141±0.0322 n135 w64 d124 | +0.0192±0.0387 n111 w25 d103 | -0.0122±0.0187 n515 w140 d469 |
| 35_60 | -0.0161±0.0130 n626 w165 d452 | -0.0108±0.0262 n91 w24 d63 | -0.0125±0.0146 n329 w70 d248 | -0.0242±0.0255 n206 w71 d141 | -0.0195±0.0136 n539 w149 d384 | +0.0052±0.0286 n87 w16 d68 | -0.0147±0.0153 n491 w101 d355 | -0.0210±0.0206 n135 w64 d97 | +0.0123±0.0229 n111 w25 d86 | -0.0222±0.0131 n515 w140 d366 |
| 40_30 | -0.0154±0.0133 n626 w165 d442 | -0.0108±0.0164 n91 w24 d65 | -0.0140±0.0178 n329 w70 d236 | -0.0197±0.0236 n206 w71 d141 | -0.0188±0.0143 n539 w149 d377 | +0.0054±0.0243 n87 w16 d65 | -0.0150±0.0157 n491 w101 d347 | -0.0169±0.0173 n135 w64 d95 | +0.0141±0.0244 n111 w25 d86 | -0.0218±0.0129 n515 w140 d356 |
| late60 | -0.0222±0.0206 n626 w165 d443 | -0.0150±0.0306 n91 w24 d59 | -0.0148±0.0244 n329 w70 d245 | -0.0371±0.0392 n206 w71 d139 | -0.0279±0.0217 n539 w149 d378 | +0.0130±0.0426 n87 w16 d65 | -0.0198±0.0247 n491 w101 d348 | -0.0307±0.0289 n135 w64 d95 | +0.0227±0.0360 n111 w25 d84 | -0.0319±0.0204 n515 w140 d359 |
| 35_30_30 | -0.0121±0.0134 n626 w165 d503 | -0.0197±0.0150 n91 w24 d71 | -0.0078±0.0181 n329 w70 d271 | -0.0154±0.0219 n206 w71 d161 | -0.0148±0.0148 n539 w149 d424 | +0.0048±0.0193 n87 w16 d79 | -0.0109±0.0155 n491 w101 d397 | -0.0164±0.0203 n135 w64 d106 | +0.0154±0.0255 n111 w25 d99 | -0.0180±0.0127 n515 w140 d404 |

### deployed_2h · lane C

| family | all | class:good | class:strong | conf:confirmed | group:confirmed | group:stable | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|
| flip | -0.0194±0.0340 n186 w44 d104 | -0.0200±0.0410 n152 w35 d89 | -0.0171±0.0365 n34 w9 d15 prov | -0.0194±0.0340 n186 w44 d104 | -0.1075±0.0375 n28 w7 d22 prov | -0.0039±0.0332 n158 w37 d82 | -0.1075±0.0375 n28 w7 d22 prov | -0.0039±0.0332 n158 w37 d82 |
| hold5 | -0.0479±0.0407 n186 w44 d96 | -0.0492±0.0483 n152 w35 d85 | -0.0418±0.0579 n34 w9 d11 prov | -0.0479±0.0407 n186 w44 d96 | -0.1098±0.0334 n28 w7 d19 prov | -0.0369±0.0432 n158 w37 d77 | -0.1098±0.0334 n28 w7 d19 prov | -0.0369±0.0432 n158 w37 d77 |
| hold6 | -0.0473±0.0386 n186 w44 d94 | -0.0492±0.0453 n152 w35 d82 | -0.0390±0.0634 n34 w9 d12 prov | -0.0473±0.0386 n186 w44 d94 | -0.1246±0.0342 n28 w7 d20 prov | -0.0336±0.0391 n158 w37 d74 | -0.1246±0.0342 n28 w7 d20 prov | -0.0336±0.0391 n158 w37 d74 |
| hold7 | -0.0468±0.0428 n186 w44 d92 | -0.0485±0.0505 n152 w35 d81 | -0.0394±0.0644 n34 w9 d11 prov | -0.0468±0.0428 n186 w44 d92 | -0.1552±0.0521 n28 w7 d20 prov | -0.0276±0.0394 n158 w37 d72 | -0.1552±0.0521 n28 w7 d20 prov | -0.0276±0.0394 n158 w37 d72 |
| quick35_t0 | -0.0279±0.0351 n186 w44 d85 | -0.0270±0.0419 n152 w35 d75 | -0.0319±0.0483 n34 w9 d10 prov | -0.0279±0.0351 n186 w44 d85 | -0.0794±0.0605 n28 w7 d14 prov | -0.0188±0.0351 n158 w37 d71 | -0.0794±0.0605 n28 w7 d14 prov | -0.0188±0.0351 n158 w37 d71 |
| quick40_t0 | -0.0212±0.0308 n186 w44 d82 | -0.0205±0.0366 n152 w35 d73 | -0.0240±0.0453 n34 w9 d9 prov | -0.0212±0.0308 n186 w44 d82 | -0.0582±0.0369 n28 w7 d13 prov | -0.0146±0.0331 n158 w37 d69 | -0.0582±0.0369 n28 w7 d13 prov | -0.0146±0.0331 n158 w37 d69 |
| quick35_t1 | -0.0345±0.0457 n186 w44 d137 | -0.0293±0.0551 n152 w35 d115 | -0.0575±0.0604 n34 w9 d22 prov | -0.0345±0.0457 n186 w44 d137 | -0.1259±0.0670 n28 w7 d25 prov | -0.0183±0.0441 n158 w37 d112 | -0.1259±0.0670 n28 w7 d25 prov | -0.0183±0.0441 n158 w37 d112 |
| quick40_t1 | -0.0297±0.0413 n186 w44 d135 | -0.0281±0.0497 n152 w35 d113 | -0.0367±0.0503 n34 w9 d22 prov | -0.0297±0.0413 n186 w44 d135 | -0.1124±0.0647 n28 w7 d24 prov | -0.0150±0.0395 n158 w37 d111 | -0.1124±0.0647 n28 w7 d24 prov | -0.0150±0.0395 n158 w37 d111 |
| dump_twap | -0.0149±0.0277 n186 w44 d97 | -0.0147±0.0331 n152 w35 d84 | -0.0157±0.0360 n34 w9 d13 prov | -0.0149±0.0277 n186 w44 d97 | -0.0740±0.0244 n28 w7 d18 prov | -0.0044±0.0290 n158 w37 d79 | -0.0740±0.0244 n28 w7 d18 prov | -0.0044±0.0290 n158 w37 d79 |
| dump_h30 | -0.0118±0.0198 n186 w44 d88 | -0.0115±0.0238 n152 w35 d75 | -0.0133±0.0234 n34 w9 d13 prov | -0.0118±0.0198 n186 w44 d88 | -0.0632±0.0245 n28 w7 d16 prov | -0.0027±0.0199 n158 w37 d72 | -0.0632±0.0245 n28 w7 d16 prov | -0.0027±0.0199 n158 w37 d72 |
| twap | -0.0067±0.0362 n186 w44 d160 | -0.0050±0.0435 n152 w35 d131 | -0.0143±0.0461 n34 w9 d29 prov | -0.0067±0.0362 n186 w44 d160 | -0.0706±0.0552 n28 w7 d26 prov | +0.0046±0.0374 n158 w37 d134 | -0.0706±0.0552 n28 w7 d26 prov | +0.0046±0.0374 n158 w37 d134 |
| 40late | -0.0270±0.0389 n186 w44 d141 | -0.0274±0.0465 n152 w35 d118 | -0.0252±0.0503 n34 w9 d23 prov | -0.0270±0.0389 n186 w44 d141 | -0.1306±0.0322 n28 w7 d25 prov | -0.0086±0.0357 n158 w37 d116 | -0.1306±0.0322 n28 w7 d25 prov | -0.0086±0.0357 n158 w37 d116 |
| 20x5 | -0.0055±0.0323 n186 w44 d152 | -0.0054±0.0385 n152 w35 d123 | -0.0059±0.0459 n34 w9 d29 prov | -0.0055±0.0323 n186 w44 d152 | -0.0631±0.0618 n28 w7 d25 prov | +0.0047±0.0324 n158 w37 d127 | -0.0631±0.0618 n28 w7 d25 prov | +0.0047±0.0324 n158 w37 d127 |
| 17x5_15 | +0.0028±0.0262 n186 w44 d155 | +0.0020±0.0310 n152 w35 d126 | +0.0064±0.0387 n34 w9 d29 prov | +0.0028±0.0262 n186 w44 d155 | -0.0370±0.0732 n28 w7 d23 prov | +0.0099±0.0265 n158 w37 d132 | -0.0370±0.0732 n28 w7 d23 prov | +0.0099±0.0265 n158 w37 d132 |
| 35_60 | -0.0214±0.0310 n186 w44 d120 | -0.0208±0.0368 n152 w35 d104 | -0.0241±0.0459 n34 w9 d16 prov | -0.0214±0.0310 n186 w44 d120 | -0.0497±0.0296 n28 w7 d17 prov | -0.0164±0.0344 n158 w37 d103 | -0.0497±0.0296 n28 w7 d17 prov | -0.0164±0.0344 n158 w37 d103 |
| 40_30 | -0.0157±0.0182 n186 w44 d117 | -0.0146±0.0211 n152 w35 d99 | -0.0209±0.0355 n34 w9 d18 prov | -0.0157±0.0182 n186 w44 d117 | -0.0531±0.0287 n28 w7 d17 prov | -0.0091±0.0182 n158 w37 d100 | -0.0531±0.0287 n28 w7 d17 prov | -0.0091±0.0182 n158 w37 d100 |
| late60 | -0.0306±0.0416 n186 w44 d114 | -0.0296±0.0495 n152 w35 d99 | -0.0348±0.0604 n34 w9 d15 prov | -0.0306±0.0416 n186 w44 d114 | -0.0722±0.0306 n28 w7 d19 prov | -0.0232±0.0464 n158 w37 d95 | -0.0722±0.0306 n28 w7 d19 prov | -0.0232±0.0464 n158 w37 d95 |
| 35_30_30 | -0.0064±0.0156 n186 w44 d134 | -0.0049±0.0185 n152 w35 d108 | -0.0129±0.0240 n34 w9 d26 prov | -0.0064±0.0156 n186 w44 d134 | -0.0302±0.0331 n28 w7 d23 prov | -0.0021±0.0163 n158 w37 d111 | -0.0302±0.0331 n28 w7 d23 prov | -0.0021±0.0163 n158 w37 d111 |

### split · lane W

| family | all | class:cold | class:hot | class:neutral | class:strict | conf:confirmed | conf:provisional | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|---|
| flip | -0.0098±0.0139 n3121 w244 d1374 | +0.0006±0.0251 n1128 w58 d462 | -0.0088±0.0370 n144 w17 d56 | -0.0194±0.0136 n1562 w134 d699 | +0.0004±0.0587 n287 w35 d157 | -0.0189±0.0201 n1140 w115 d538 | -0.0046±0.0171 n1981 w129 d836 | -0.0072±0.0167 n2094 w142 d900 | -0.0152±0.0206 n1027 w102 d474 |
| hold5 | -0.0148±0.0173 n3121 w244 d1511 | -0.0007±0.0303 n1128 w58 d464 | -0.0302±0.0416 n144 w17 d64 | -0.0264±0.0171 n1562 w134 d801 | +0.0004±0.0636 n287 w35 d182 | -0.0217±0.0226 n1140 w115 d612 | -0.0109±0.0208 n1981 w129 d899 | -0.0129±0.0206 n2094 w142 d972 | -0.0187±0.0228 n1027 w102 d539 |
| hold6 | -0.0122±0.0175 n3121 w244 d1476 | -0.0003±0.0306 n1128 w58 d445 | -0.0213±0.0365 n144 w17 d59 | -0.0215±0.0175 n1562 w134 d797 | -0.0032±0.0579 n287 w35 d175 | -0.0142±0.0218 n1140 w115 d584 | -0.0110±0.0207 n1981 w129 d892 | -0.0125±0.0204 n2094 w142 d961 | -0.0114±0.0220 n1027 w102 d515 |
| hold7 | -0.0114±0.0172 n3121 w244 d1481 | +0.0000±0.0291 n1128 w58 d455 | -0.0163±0.0282 n144 w17 d60 | -0.0211±0.0176 n1562 w134 d797 | -0.0009±0.0605 n287 w35 d169 | -0.0138±0.0220 n1140 w115 d571 | -0.0100±0.0201 n1981 w129 d910 | -0.0113±0.0197 n2094 w142 d978 | -0.0116±0.0227 n1027 w102 d503 |
| quick35_t0 | -0.0097±0.0116 n3121 w244 d1399 | -0.0019±0.0196 n1128 w58 d410 | -0.0143±0.0256 n144 w17 d65 | -0.0176±0.0119 n1562 w134 d766 | +0.0057±0.0360 n287 w35 d158 | -0.0143±0.0147 n1140 w115 d561 | -0.0070±0.0136 n1981 w129 d838 | -0.0081±0.0133 n2094 w142 d905 | -0.0128±0.0151 n1027 w102 d494 |
| quick40_t0 | -0.0078±0.0106 n3121 w244 d1378 | -0.0010±0.0178 n1128 w58 d397 | -0.0182±0.0264 n144 w17 d66 | -0.0147±0.0116 n1562 w134 d757 | +0.0084±0.0308 n287 w35 d158 | -0.0119±0.0136 n1140 w115 d552 | -0.0054±0.0124 n1981 w129 d826 | -0.0066±0.0122 n2094 w142 d892 | -0.0102±0.0139 n1027 w102 d486 |
| quick35_t1 | -0.0141±0.0190 n3121 w244 d2042 | -0.0063±0.0285 n1128 w58 d682 | -0.0222±0.0357 n144 w17 d88 | -0.0229±0.0204 n1562 w134 d1065 | +0.0070±0.0519 n287 w35 d207 | -0.0188±0.0260 n1140 w115 d782 | -0.0114±0.0212 n1981 w129 d1260 | -0.0120±0.0212 n2094 w142 d1350 | -0.0185±0.0239 n1027 w102 d692 |
| quick40_t1 | -0.0146±0.0184 n3121 w244 d2027 | -0.0070±0.0285 n1128 w58 d677 | -0.0251±0.0367 n144 w17 d83 | -0.0224±0.0192 n1562 w134 d1062 | +0.0032±0.0525 n287 w35 d205 | -0.0206±0.0251 n1140 w115 d778 | -0.0111±0.0207 n1981 w129 d1249 | -0.0117±0.0206 n2094 w142 d1339 | -0.0205±0.0233 n1027 w102 d688 |
| dump_twap | -0.0077±0.0162 n3121 w244 d1558 | +0.0075±0.0284 n1128 w58 d469 | -0.0211±0.0325 n144 w17 d64 | -0.0212±0.0179 n1562 w134 d826 | +0.0127±0.0458 n287 w35 d199 | -0.0150±0.0218 n1140 w115 d646 | -0.0035±0.0191 n1981 w129 d912 | -0.0044±0.0191 n2094 w142 d984 | -0.0143±0.0192 n1027 w102 d574 |
| dump_h30 | -0.0075±0.0163 n3121 w244 d1493 | +0.0097±0.0286 n1128 w58 d449 | -0.0254±0.0316 n144 w17 d63 | -0.0211±0.0184 n1562 w134 d795 | +0.0082±0.0441 n287 w35 d186 | -0.0179±0.0217 n1140 w115 d611 | -0.0015±0.0192 n1981 w129 d882 | -0.0025±0.0193 n2094 w142 d952 | -0.0176±0.0190 n1027 w102 d541 |
| twap | -0.0049±0.0191 n3121 w244 d2739 | +0.0059±0.0299 n1128 w58 d977 | -0.0155±0.0300 n144 w17 d116 | -0.0141±0.0199 n1562 w134 d1397 | +0.0077±0.0349 n287 w35 d249 | -0.0072±0.0220 n1140 w115 d1011 | -0.0036±0.0217 n1981 w129 d1728 | -0.0040±0.0218 n2094 w142 d1826 | -0.0070±0.0199 n1027 w102 d913 |
| 40late | -0.0085±0.0206 n3121 w244 d2514 | +0.0044±0.0319 n1128 w58 d881 | -0.0224±0.0312 n144 w17 d108 | -0.0177±0.0213 n1562 w134 d1289 | -0.0025±0.0464 n287 w35 d236 | -0.0128±0.0244 n1140 w115 d934 | -0.0061±0.0234 n1981 w129 d1580 | -0.0065±0.0236 n2094 w142 d1674 | -0.0127±0.0221 n1027 w102 d840 |
| 20x5 | -0.0055±0.0209 n3121 w244 d2577 | +0.0044±0.0317 n1128 w58 d893 | -0.0107±0.0337 n144 w17 d115 | -0.0138±0.0219 n1562 w134 d1333 | +0.0035±0.0353 n287 w35 d236 | -0.0078±0.0239 n1140 w115 d955 | -0.0042±0.0233 n1981 w129 d1622 | -0.0043±0.0236 n2094 w142 d1714 | -0.0080±0.0214 n1027 w102 d863 |
| 17x5_15 | -0.0015±0.0186 n3121 w244 d2681 | +0.0081±0.0297 n1128 w58 d946 | -0.0135±0.0255 n144 w17 d119 | -0.0085±0.0185 n1562 w134 d1360 | +0.0048±0.0299 n287 w35 d256 | -0.0037±0.0203 n1140 w115 d1004 | -0.0002±0.0210 n1981 w129 d1677 | -0.0003±0.0212 n2094 w142 d1770 | -0.0040±0.0184 n1027 w102 d911 |
| 35_60 | -0.0087±0.0117 n3121 w244 d1979 | +0.0002±0.0192 n1128 w58 d655 | -0.0189±0.0252 n144 w17 d85 | -0.0164±0.0128 n1562 w134 d1041 | +0.0032±0.0347 n287 w35 d198 | -0.0137±0.0151 n1140 w115 d750 | -0.0059±0.0136 n1981 w129 d1229 | -0.0069±0.0133 n2094 w142 d1311 | -0.0123±0.0152 n1027 w102 d668 |
| 40_30 | -0.0099±0.0108 n3121 w244 d1932 | -0.0012±0.0171 n1128 w58 d645 | -0.0155±0.0225 n144 w17 d93 | -0.0173±0.0126 n1562 w134 d1006 | -0.0008±0.0277 n287 w35 d188 | -0.0146±0.0130 n1140 w115 d736 | -0.0072±0.0129 n1981 w129 d1196 | -0.0079±0.0127 n2094 w142 d1275 | -0.0140±0.0129 n1027 w102 d657 |
| late60 | -0.0147±0.0175 n3121 w244 d1934 | -0.0053±0.0289 n1128 w58 d651 | -0.0248±0.0361 n144 w17 d77 | -0.0244±0.0195 n1562 w134 d1019 | +0.0069±0.0495 n287 w35 d187 | -0.0194±0.0214 n1140 w115 d721 | -0.0119±0.0209 n1981 w129 d1213 | -0.0130±0.0204 n2094 w142 d1295 | -0.0181±0.0215 n1027 w102 d639 |
| 35_30_30 | -0.0050±0.0131 n3121 w244 d2287 | +0.0030±0.0200 n1128 w58 d787 | -0.0180±0.0180 n144 w17 d106 | -0.0100±0.0137 n1562 w134 d1177 | -0.0026±0.0250 n287 w35 d217 | -0.0093±0.0147 n1140 w115 d856 | -0.0025±0.0148 n1981 w129 d1431 | -0.0028±0.0148 n2094 w142 d1514 | -0.0094±0.0137 n1027 w102 d773 |

### split · lane C

| family | all | class:bad | class:good | class:neutral | class:strong | conf:confirmed | conf:provisional | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|---|
| flip | -0.0105±0.0253 n223 w18 d131 | +0.1066±0.3232 n9 w1 d4 prov | -0.0193±0.0299 n163 w14 d93 | +0.0121±0.0255 n29 w1 d26 prov | -0.0235±0.0162 n22 w2 d8 prov | -0.0175±0.0369 n133 w12 d79 | -0.0002±0.0280 n90 w6 d52 | -0.0195±0.0466 n106 w7 d67 | -0.0024±0.0282 n117 w11 d64 |
| hold5 | -0.0304±0.0353 n223 w18 d128 | -0.1368±0.1006 n9 w1 d7 prov | -0.0327±0.0456 n163 w14 d91 | +0.0008±0.0329 n29 w1 d27 prov | -0.0118±0.0172 n22 w2 d3 prov | -0.0451±0.0530 n133 w12 d72 | -0.0088±0.0329 n90 w6 d56 | -0.0273±0.0481 n106 w7 d68 | -0.0333±0.0537 n117 w11 d60 |
| hold6 | -0.0238±0.0323 n223 w18 d122 | -0.0987±0.0781 n9 w1 d6 prov | -0.0278±0.0421 n163 w14 d86 | +0.0075±0.0265 n29 w1 d27 prov | -0.0054±0.0079 n22 w2 d3 prov | -0.0376±0.0482 n133 w12 d68 | -0.0035±0.0310 n90 w6 d54 | -0.0227±0.0481 n106 w7 d67 | -0.0249±0.0463 n117 w11 d55 |
| hold7 | -0.0242±0.0366 n223 w18 d121 | -0.1054±0.0970 n9 w1 d6 prov | -0.0285±0.0480 n163 w14 d86 | +0.0075±0.0265 n29 w1 d27 prov | -0.0013±0.0019 n22 w2 d2 prov | -0.0381±0.0559 n133 w12 d68 | -0.0038±0.0316 n90 w6 d53 | -0.0279±0.0570 n106 w7 d66 | -0.0209±0.0505 n117 w11 d55 |
| quick35_t0 | -0.0140±0.0292 n223 w18 d117 | -0.0639±0.0644 n9 w1 d5 prov | -0.0162±0.0390 n163 w14 d82 | +0.0074±0.0167 n29 w1 d27 prov | -0.0054±0.0079 n22 w2 d3 prov | -0.0232±0.0464 n133 w12 d64 | -0.0004±0.0195 n90 w6 d53 | -0.0190±0.0420 n106 w7 d65 | -0.0094±0.0429 n117 w11 d52 |
| quick40_t0 | -0.0100±0.0254 n223 w18 d116 | -0.0593±0.0643 n9 w1 d5 prov | -0.0113±0.0339 n163 w14 d82 | +0.0069±0.0154 n29 w1 d27 prov | -0.0025±0.0037 n22 w2 d2 prov | -0.0155±0.0403 n133 w12 d62 | -0.0019±0.0201 n90 w6 d54 | -0.0143±0.0312 n106 w7 d65 | -0.0061±0.0410 n117 w11 d51 |
| quick35_t1 | -0.0181±0.0360 n223 w18 d165 | -0.0426±0.1638 n9 w1 d6 prov | -0.0218±0.0481 n163 w14 d121 | +0.0133±0.0254 n29 w1 d27 prov | -0.0219±0.0007 n22 w2 d11 prov | -0.0301±0.0554 n133 w12 d100 | -0.0005±0.0299 n90 w6 d65 | -0.0265±0.0595 n106 w7 d81 | -0.0105±0.0467 n117 w11 d84 |
| quick40_t1 | -0.0192±0.0331 n223 w18 d164 | -0.0402±0.1803 n9 w1 d6 prov | -0.0243±0.0438 n163 w14 d120 | +0.0133±0.0254 n29 w1 d27 prov | -0.0158±0.0098 n22 w2 d11 prov | -0.0287±0.0492 n133 w12 d99 | -0.0051±0.0356 n90 w6 d65 | -0.0281±0.0569 n106 w7 d80 | -0.0111±0.0407 n117 w11 d84 |
| dump_twap | -0.0130±0.0244 n223 w18 d127 | -0.0651±0.1037 n9 w1 d7 prov | -0.0153±0.0318 n163 w14 d89 | +0.0114±0.0255 n29 w1 d27 prov | -0.0070±0.0198 n22 w2 d4 prov | -0.0199±0.0343 n133 w12 d71 | -0.0029±0.0317 n90 w6 d56 | -0.0153±0.0381 n106 w7 d67 | -0.0109±0.0339 n117 w11 d60 |
| dump_h30 | -0.0103±0.0188 n223 w18 d122 | -0.0546±0.1079 n9 w1 d7 prov | -0.0122±0.0240 n163 w14 d84 | +0.0113±0.0255 n29 w1 d27 prov | -0.0065±0.0214 n22 w2 d4 prov | -0.0153±0.0227 n133 w12 d66 | -0.0029±0.0318 n90 w6 d56 | -0.0128±0.0345 n106 w7 d66 | -0.0080±0.0208 n117 w11 d56 |
| twap | -0.0063±0.0296 n223 w18 d186 | -0.0697±0.1024 n9 w1 d8 prov | -0.0086±0.0394 n163 w14 d132 | +0.0128±0.0218 n29 w1 d29 prov | +0.0113±0.0187 n22 w2 d17 prov | -0.0079±0.0452 n133 w12 d111 | -0.0040±0.0339 n90 w6 d75 | -0.0172±0.0409 n106 w7 d89 | +0.0035±0.0449 n117 w11 d97 |
| 40late | -0.0162±0.0351 n223 w18 d160 | -0.1387±0.1176 n9 w1 d7 prov | -0.0173±0.0449 n163 w14 d115 | +0.0130±0.0254 n29 w1 d27 prov | +0.0036±0.0050 n22 w2 d11 prov | -0.0252±0.0519 n133 w12 d98 | -0.0029±0.0407 n90 w6 d62 | -0.0238±0.0561 n106 w7 d77 | -0.0094±0.0470 n117 w11 d83 |
| 20x5 | -0.0042±0.0275 n223 w18 d175 | -0.0682±0.1183 n9 w1 d7 prov | -0.0066±0.0364 n163 w14 d123 | +0.0139±0.0251 n29 w1 d28 prov | +0.0163±0.0265 n22 w2 d17 prov | -0.0057±0.0393 n133 w12 d105 | -0.0019±0.0388 n90 w6 d70 | -0.0142±0.0426 n106 w7 d83 | +0.0049±0.0380 n117 w11 d92 |
| 17x5_15 | -0.0012±0.0196 n223 w18 d183 | -0.0141±0.1338 n9 w1 d8 prov | -0.0053±0.0264 n163 w14 d129 | +0.0098±0.0196 n29 w1 d29 prov | +0.0200±0.0303 n22 w2 d17 prov | +0.0023±0.0269 n133 w12 d109 | -0.0063±0.0318 n90 w6 d74 | -0.0122±0.0303 n106 w7 d87 | +0.0088±0.0273 n117 w11 d96 |
| 35_60 | -0.0095±0.0252 n223 w18 d143 | -0.0575±0.0610 n9 w1 d8 prov | -0.0110±0.0337 n163 w14 d102 | +0.0083±0.0167 n29 w1 d27 prov | -0.0023±0.0037 n22 w2 d6 prov | -0.0147±0.0397 n133 w12 d85 | -0.0019±0.0220 n90 w6 d58 | -0.0124±0.0292 n106 w7 d69 | -0.0070±0.0418 n117 w11 d74 |
| 40_30 | -0.0058±0.0159 n223 w18 d138 | -0.0841±0.0722 n9 w1 d7 prov | -0.0048±0.0194 n163 w14 d97 | +0.0079±0.0152 n29 w1 d27 prov | +0.0006±0.0010 n22 w2 d7 prov | -0.0110±0.0218 n133 w12 d81 | +0.0017±0.0223 n90 w6 d57 | -0.0061±0.0252 n106 w7 d65 | -0.0056±0.0216 n117 w11 d73 |
| late60 | -0.0147±0.0347 n223 w18 d137 | -0.1185±0.1258 n9 w1 d6 prov | -0.0153±0.0453 n163 w14 d98 | +0.0121±0.0253 n29 w1 d27 prov | -0.0033±0.0072 n22 w2 d6 prov | -0.0220±0.0528 n133 w12 d78 | -0.0040±0.0368 n90 w6 d59 | -0.0169±0.0422 n106 w7 d71 | -0.0127±0.0564 n117 w11 d66 |
| 35_30_30 | -0.0045±0.0147 n223 w18 d157 | -0.0643±0.0669 n9 w1 d7 prov | -0.0051±0.0184 n163 w14 d109 | +0.0088±0.0164 n29 w1 d27 prov | +0.0063±0.0074 n22 w2 d14 prov | -0.0056±0.0172 n133 w12 d93 | -0.0029±0.0280 n90 w6 d64 | -0.0068±0.0253 n106 w7 d77 | -0.0025±0.0181 n117 w11 d80 |

## Tier cuts (all-wallet flow, window slot, uncapped, faithful base, 1 SOL, position 1)

Diff ± 2 two-way SE per family, by the registry tier of the tracked wallet / creator: n, discordant; `prov` marks < 30 discordant trades. A tier with one wallet carries the mint SE only.

### deployed · lane W

| family | all | class:hot | class:neutral | class:strict | conf:confirmed | conf:provisional | group:leader | group:leader_provisional | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|---|---|
| flip | -0.0061±0.0078 n1306 w220 d704 | -0.0124±0.0167 n235 w33 d117 | +0.0017±0.0070 n665 w78 d358 | -0.0152±0.0188 n406 w109 d229 | -0.0073±0.0084 n1181 w200 d641 | +0.0049±0.0116 n125 w20 d63 | -0.0065±0.0088 n1068 w119 d583 | -0.0044±0.0157 n238 w101 d121 | +0.0071±0.0095 n177 w30 d94 | -0.0082±0.0088 n1129 w190 d610 |
| hold5 | +0.0015±0.0057 n1306 w220 d366 | +0.0023±0.0104 n235 w33 d55 | -0.0037±0.0036 n665 w78 d185 | +0.0097±0.0135 n406 w109 d126 | +0.0016±0.0063 n1181 w200 d348 | +0.0010±0.0012 n125 w20 d18 prov | -0.0026±0.0042 n1068 w119 d299 | +0.0203±0.0242 n238 w101 d67 | +0.0043±0.0124 n177 w30 d34 | +0.0011±0.0055 n1129 w190 d332 |
| hold6 | +0.0015±0.0049 n1306 w220 d330 | +0.0031±0.0130 n235 w33 d52 | -0.0036±0.0031 n665 w78 d158 | +0.0087±0.0124 n406 w109 d120 | +0.0017±0.0054 n1181 w200 d312 | -0.0012±0.0021 n125 w20 d18 prov | -0.0015±0.0039 n1068 w119 d267 | +0.0148±0.0195 n238 w101 d63 | +0.0058±0.0173 n177 w30 d32 | +0.0008±0.0050 n1129 w190 d298 |
| hold7 | +0.0020±0.0053 n1306 w220 d308 | +0.0034±0.0100 n235 w33 d56 | -0.0018±0.0034 n665 w78 d150 | +0.0076±0.0127 n406 w109 d102 | +0.0022±0.0058 n1181 w200 d292 | +0.0001±0.0012 n125 w20 d16 prov | -0.0016±0.0039 n1068 w119 d242 | +0.0184±0.0221 n238 w101 d66 | +0.0035±0.0142 n177 w30 d34 | +0.0018±0.0050 n1129 w190 d274 |
| quick35_t0 | -0.0066±0.0083 n1306 w220 d449 | -0.0006±0.0242 n235 w33 d74 | -0.0032±0.0089 n665 w78 d217 | -0.0155±0.0159 n406 w109 d158 | -0.0070±0.0091 n1181 w200 d421 | -0.0024±0.0104 n125 w20 d28 prov | -0.0077±0.0087 n1068 w119 d366 | -0.0015±0.0213 n238 w101 d83 | +0.0048±0.0221 n177 w30 d49 | -0.0084±0.0089 n1129 w190 d400 |
| quick40_t0 | -0.0037±0.0093 n1306 w220 d476 | -0.0012±0.0293 n235 w33 d76 | +0.0014±0.0107 n665 w78 d230 | -0.0135±0.0153 n406 w109 d170 | -0.0047±0.0101 n1181 w200 d447 | +0.0059±0.0103 n125 w20 d29 prov | -0.0060±0.0090 n1068 w119 d382 | +0.0066±0.0280 n238 w101 d94 | +0.0247±0.0338 n177 w30 d50 | -0.0082±0.0091 n1129 w190 d426 |
| quick35_t1 | -0.0124±0.0136 n1306 w220 d892 | -0.0149±0.0419 n235 w33 d151 | -0.0032±0.0135 n665 w78 d448 | -0.0259±0.0241 n406 w109 d293 | -0.0139±0.0148 n1181 w200 d816 | +0.0022±0.0184 n125 w20 d76 | -0.0148±0.0136 n1068 w119 d735 | -0.0013±0.0386 n238 w101 d157 | +0.0303±0.0416 n177 w30 d117 | -0.0191±0.0138 n1129 w190 d775 |
| quick40_t1 | -0.0127±0.0164 n1306 w220 d898 | -0.0218±0.0502 n235 w33 d155 | +0.0025±0.0143 n665 w78 d446 | -0.0322±0.0293 n406 w109 d297 | -0.0152±0.0179 n1181 w200 d821 | +0.0113±0.0161 n125 w20 d77 | -0.0172±0.0165 n1068 w119 d733 | +0.0079±0.0458 n238 w101 d165 | +0.0377±0.0505 n177 w30 d117 | -0.0206±0.0169 n1129 w190 d781 |
| dump_twap | -0.0011±0.0077 n1306 w220 d553 | +0.0094±0.0248 n235 w33 d96 | -0.0024±0.0055 n665 w78 d231 | -0.0051±0.0139 n406 w109 d226 | -0.0014±0.0085 n1181 w200 d529 | +0.0016±0.0017 n125 w20 d24 prov | -0.0023±0.0062 n1068 w119 d438 | +0.0041±0.0310 n238 w101 d115 | +0.0124±0.0288 n177 w30 d44 | -0.0033±0.0072 n1129 w190 d509 |
| dump_h30 | -0.0043±0.0078 n1306 w220 d470 | +0.0061±0.0254 n235 w33 d84 | -0.0057±0.0048 n665 w78 d207 | -0.0080±0.0162 n406 w109 d179 | -0.0047±0.0087 n1181 w200 d447 | -0.0003±0.0047 n125 w20 d23 prov | -0.0052±0.0056 n1068 w119 d373 | -0.0000±0.0337 n238 w101 d97 | +0.0129±0.0307 n177 w30 d41 | -0.0069±0.0073 n1129 w190 d429 |
| twap | +0.0002±0.0099 n1306 w220 d925 | +0.0061±0.0293 n235 w33 d156 | +0.0035±0.0111 n665 w78 d470 | -0.0084±0.0139 n406 w109 d299 | +0.0003±0.0109 n1181 w200 d847 | -0.0001±0.0063 n125 w20 d78 | +0.0010±0.0104 n1068 w119 d769 | -0.0034±0.0252 n238 w101 d156 | +0.0139±0.0291 n177 w30 d116 | -0.0019±0.0102 n1129 w190 d809 |
| 40late | +0.0014±0.0108 n1306 w220 d835 | +0.0114±0.0307 n235 w33 d153 | +0.0029±0.0122 n665 w78 d432 | -0.0067±0.0148 n406 w109 d250 | +0.0014±0.0119 n1181 w200 d774 | +0.0016±0.0068 n125 w20 d61 | +0.0003±0.0104 n1068 w119 d684 | +0.0067±0.0309 n238 w101 d151 | +0.0268±0.0368 n177 w30 d97 | -0.0025±0.0106 n1129 w190 d738 |
| 20x5 | +0.0014±0.0119 n1306 w220 d872 | +0.0196±0.0349 n235 w33 d147 | +0.0010±0.0134 n665 w78 d456 | -0.0086±0.0145 n406 w109 d269 | +0.0012±0.0132 n1181 w200 d796 | +0.0031±0.0113 n125 w20 d76 | +0.0024±0.0125 n1068 w119 d720 | -0.0034±0.0280 n238 w101 d152 | +0.0203±0.0350 n177 w30 d116 | -0.0016±0.0124 n1129 w190 d756 |
| 17x5_15 | +0.0019±0.0095 n1306 w220 d882 | -0.0020±0.0248 n235 w33 d153 | +0.0047±0.0097 n665 w78 d451 | -0.0004±0.0160 n406 w109 d278 | +0.0019±0.0106 n1181 w200 d802 | +0.0022±0.0111 n125 w20 d80 | +0.0025±0.0095 n1068 w119 d744 | -0.0009±0.0261 n238 w101 d138 | +0.0123±0.0260 n177 w30 d114 | +0.0003±0.0099 n1129 w190 d768 |
| 35_60 | -0.0035±0.0094 n1306 w220 d663 | +0.0028±0.0296 n235 w33 d120 | +0.0019±0.0110 n665 w78 d322 | -0.0160±0.0159 n406 w109 d221 | -0.0042±0.0103 n1181 w200 d617 | +0.0029±0.0095 n125 w20 d46 | -0.0054±0.0089 n1068 w119 d540 | +0.0050±0.0299 n238 w101 d123 | +0.0211±0.0370 n177 w30 d73 | -0.0074±0.0093 n1129 w190 d590 |
| 40_30 | -0.0020±0.0095 n1306 w220 d684 | +0.0009±0.0251 n235 w33 d112 | +0.0011±0.0116 n665 w78 d346 | -0.0087±0.0148 n406 w109 d226 | -0.0028±0.0105 n1181 w200 d635 | +0.0059±0.0122 n125 w20 d49 | -0.0027±0.0102 n1068 w119 d555 | +0.0012±0.0215 n238 w101 d129 | +0.0208±0.0233 n177 w30 d78 | -0.0056±0.0101 n1129 w190 d606 |
| late60 | +0.0018±0.0116 n1306 w220 d519 | +0.0221±0.0408 n235 w33 d98 | +0.0051±0.0141 n665 w78 d260 | -0.0154±0.0139 n406 w109 d161 | +0.0015±0.0128 n1181 w200 d486 | +0.0044±0.0077 n125 w20 d33 | -0.0003±0.0104 n1068 w119 d426 | +0.0112±0.0397 n238 w101 d93 | +0.0299±0.0521 n177 w30 d56 | -0.0027±0.0106 n1129 w190 d463 |
| 35_30_30 | +0.0006±0.0096 n1306 w220 d794 | +0.0008±0.0252 n235 w33 d141 | +0.0059±0.0108 n665 w78 d391 | -0.0082±0.0145 n406 w109 d262 | -0.0004±0.0106 n1181 w200 d734 | +0.0103±0.0099 n125 w20 d60 | +0.0009±0.0104 n1068 w119 d654 | -0.0008±0.0203 n238 w101 d140 | +0.0209±0.0216 n177 w30 d93 | -0.0025±0.0105 n1129 w190 d701 |

### deployed · lane C

| family | all | class:good | class:strong | conf:confirmed | group:confirmed | group:stable | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|
| flip | -0.0285±0.0216 n364 w63 d220 | -0.0319±0.0260 n291 w52 d185 | -0.0151±0.0142 n73 w11 d35 | -0.0285±0.0216 n364 w63 d220 | -0.0493±0.0432 n48 w12 d38 | -0.0254±0.0241 n316 w51 d182 | -0.0493±0.0432 n48 w12 d38 | -0.0254±0.0241 n316 w51 d182 |
| hold5 | -0.0097±0.0086 n364 w63 d77 | -0.0098±0.0106 n291 w52 d64 | -0.0092±0.0094 n73 w11 d13 prov | -0.0097±0.0086 n364 w63 d77 | -0.0050±0.0054 n48 w12 d8 prov | -0.0104±0.0100 n316 w51 d69 | -0.0050±0.0054 n48 w12 d8 prov | -0.0104±0.0100 n316 w51 d69 |
| hold6 | -0.0097±0.0047 n364 w63 d87 | -0.0098±0.0056 n291 w52 d71 | -0.0090±0.0071 n73 w11 d16 prov | -0.0097±0.0047 n364 w63 d87 | -0.0162±0.0142 n48 w12 d20 prov | -0.0087±0.0049 n316 w51 d67 | -0.0162±0.0142 n48 w12 d20 prov | -0.0087±0.0049 n316 w51 d67 |
| hold7 | -0.0105±0.0075 n364 w63 d96 | -0.0135±0.0091 n291 w52 d85 | +0.0013±0.0029 n73 w11 d11 prov | -0.0105±0.0075 n364 w63 d96 | -0.0357±0.0279 n48 w12 d19 prov | -0.0067±0.0049 n316 w51 d77 | -0.0357±0.0279 n48 w12 d19 prov | -0.0067±0.0049 n316 w51 d77 |
| quick35_t0 | -0.0275±0.0154 n364 w63 d136 | -0.0308±0.0181 n291 w52 d114 | -0.0144±0.0201 n73 w11 d22 prov | -0.0275±0.0154 n364 w63 d136 | -0.0478±0.0390 n48 w12 d22 prov | -0.0245±0.0157 n316 w51 d114 | -0.0478±0.0390 n48 w12 d22 prov | -0.0245±0.0157 n316 w51 d114 |
| quick40_t0 | -0.0259±0.0141 n364 w63 d133 | -0.0271±0.0170 n291 w52 d107 | -0.0212±0.0194 n73 w11 d26 prov | -0.0259±0.0141 n364 w63 d133 | -0.0216±0.0166 n48 w12 d17 prov | -0.0266±0.0163 n316 w51 d116 | -0.0216±0.0166 n48 w12 d17 prov | -0.0266±0.0163 n316 w51 d116 |
| quick35_t1 | -0.0402±0.0212 n364 w63 d258 | -0.0422±0.0255 n291 w52 d214 | -0.0322±0.0242 n73 w11 d44 | -0.0402±0.0212 n364 w63 d258 | -0.0897±0.0550 n48 w12 d40 | -0.0327±0.0205 n316 w51 d218 | -0.0897±0.0550 n48 w12 d40 | -0.0327±0.0205 n316 w51 d218 |
| quick40_t1 | -0.0394±0.0180 n364 w63 d260 | -0.0425±0.0217 n291 w52 d212 | -0.0273±0.0176 n73 w11 d48 | -0.0394±0.0180 n364 w63 d260 | -0.0665±0.0597 n48 w12 d40 | -0.0353±0.0174 n316 w51 d220 | -0.0665±0.0597 n48 w12 d40 | -0.0353±0.0174 n316 w51 d220 |
| dump_twap | -0.0096±0.0082 n364 w63 d118 | -0.0103±0.0100 n291 w52 d96 | -0.0066±0.0106 n73 w11 d22 prov | -0.0096±0.0082 n364 w63 d118 | -0.0209±0.0169 n48 w12 d15 prov | -0.0078±0.0088 n316 w51 d103 | -0.0209±0.0169 n48 w12 d15 prov | -0.0078±0.0088 n316 w51 d103 |
| dump_h30 | -0.0097±0.0105 n364 w63 d98 | -0.0113±0.0130 n291 w52 d82 | -0.0031±0.0084 n73 w11 d16 prov | -0.0097±0.0105 n364 w63 d98 | -0.0196±0.0211 n48 w12 d13 prov | -0.0082±0.0115 n316 w51 d85 | -0.0196±0.0211 n48 w12 d13 prov | -0.0082±0.0115 n316 w51 d85 |
| twap | -0.0142±0.0126 n364 w63 d208 | -0.0147±0.0153 n291 w52 d173 | -0.0119±0.0154 n73 w11 d35 | -0.0142±0.0126 n364 w63 d208 | -0.0343±0.0255 n48 w12 d35 | -0.0111±0.0135 n316 w51 d173 | -0.0343±0.0255 n48 w12 d35 | -0.0111±0.0135 n316 w51 d173 |
| 40late | -0.0172±0.0135 n364 w63 d198 | -0.0189±0.0166 n291 w52 d166 | -0.0105±0.0107 n73 w11 d32 | -0.0172±0.0135 n364 w63 d198 | -0.0526±0.0349 n48 w12 d36 | -0.0119±0.0126 n316 w51 d162 | -0.0526±0.0349 n48 w12 d36 | -0.0119±0.0126 n316 w51 d162 |
| 20x5 | -0.0172±0.0153 n364 w63 d214 | -0.0191±0.0185 n291 w52 d176 | -0.0099±0.0158 n73 w11 d38 | -0.0172±0.0153 n364 w63 d214 | -0.0415±0.0269 n48 w12 d38 | -0.0135±0.0166 n316 w51 d176 | -0.0415±0.0269 n48 w12 d38 | -0.0135±0.0166 n316 w51 d176 |
| 17x5_15 | -0.0113±0.0128 n364 w63 d197 | -0.0126±0.0157 n291 w52 d163 | -0.0061±0.0136 n73 w11 d34 | -0.0113±0.0128 n364 w63 d197 | -0.0456±0.0463 n48 w12 d34 | -0.0061±0.0125 n316 w51 d163 | -0.0456±0.0463 n48 w12 d34 | -0.0061±0.0125 n316 w51 d163 |
| 35_60 | -0.0271±0.0150 n364 w63 d178 | -0.0299±0.0179 n291 w52 d147 | -0.0162±0.0203 n73 w11 d31 | -0.0271±0.0150 n364 w63 d178 | -0.0293±0.0144 n48 w12 d29 prov | -0.0268±0.0171 n316 w51 d149 | -0.0293±0.0144 n48 w12 d29 prov | -0.0268±0.0171 n316 w51 d149 |
| 40_30 | -0.0171±0.0114 n364 w63 d183 | -0.0203±0.0131 n291 w52 d151 | -0.0042±0.0170 n73 w11 d32 | -0.0171±0.0114 n364 w63 d183 | -0.0332±0.0157 n48 w12 d33 | -0.0146±0.0125 n316 w51 d150 | -0.0332±0.0157 n48 w12 d33 | -0.0146±0.0125 n316 w51 d150 |
| late60 | -0.0041±0.0133 n364 w63 d135 | -0.0028±0.0164 n291 w52 d105 | -0.0093±0.0105 n73 w11 d30 | -0.0041±0.0133 n364 w63 d135 | -0.0137±0.0130 n48 w12 d19 prov | -0.0026±0.0152 n316 w51 d116 | -0.0137±0.0130 n48 w12 d19 prov | -0.0026±0.0152 n316 w51 d116 |
| 35_30_30 | -0.0148±0.0123 n364 w63 d192 | -0.0176±0.0151 n291 w52 d161 | -0.0036±0.0112 n73 w11 d31 | -0.0148±0.0123 n364 w63 d192 | -0.0416±0.0216 n48 w12 d33 | -0.0107±0.0131 n316 w51 d159 | -0.0416±0.0216 n48 w12 d33 | -0.0107±0.0131 n316 w51 d159 |

### deployed_2h · lane W

| family | all | class:hot | class:neutral | class:strict | conf:confirmed | conf:provisional | group:leader | group:leader_provisional | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|---|---|
| flip | -0.0084±0.0100 n626 w165 d322 | +0.0042±0.0133 n91 w24 d41 | -0.0015±0.0100 n329 w70 d171 | -0.0252±0.0215 n206 w71 d110 | -0.0112±0.0109 n539 w149 d279 | +0.0083±0.0154 n87 w16 d43 | -0.0086±0.0118 n491 w101 d259 | -0.0078±0.0164 n135 w64 d63 | +0.0119±0.0141 n111 w25 d61 | -0.0128±0.0112 n515 w140 d261 |
| hold5 | +0.0063±0.0116 n626 w165 d174 | +0.0152±0.0335 n91 w24 d20 prov | -0.0035±0.0054 n329 w70 d87 | +0.0180±0.0247 n206 w71 d67 | +0.0071±0.0134 n539 w149 d162 | +0.0013±0.0017 n87 w16 d12 prov | -0.0011±0.0081 n491 w101 d131 | +0.0331±0.0433 n135 w64 d43 | +0.0130±0.0276 n111 w25 d18 prov | +0.0048±0.0109 n515 w140 d156 |
| hold6 | +0.0049±0.0090 n626 w165 d151 | +0.0152±0.0326 n91 w24 d21 prov | -0.0039±0.0054 n329 w70 d77 | +0.0145±0.0201 n206 w71 d53 | +0.0060±0.0104 n539 w149 d141 | -0.0018±0.0031 n87 w16 d10 prov | +0.0004±0.0079 n491 w101 d115 | +0.0213±0.0287 n135 w64 d36 | +0.0110±0.0273 n111 w25 d16 prov | +0.0036±0.0093 n515 w140 d135 |
| hold7 | +0.0055±0.0093 n626 w165 d162 | +0.0114±0.0254 n91 w24 d24 prov | -0.0020±0.0044 n329 w70 d80 | +0.0147±0.0197 n206 w71 d58 | +0.0063±0.0108 n539 w149 d149 | +0.0002±0.0018 n87 w16 d13 prov | +0.0003±0.0068 n491 w101 d116 | +0.0243±0.0347 n135 w64 d46 | +0.0085±0.0216 n111 w25 d20 prov | +0.0048±0.0086 n515 w140 d142 |
| quick35_t0 | -0.0077±0.0102 n626 w165 d209 | +0.0070±0.0247 n91 w24 d25 prov | -0.0073±0.0119 n329 w70 d104 | -0.0148±0.0197 n206 w71 d80 | -0.0091±0.0115 n539 w149 d188 | +0.0008±0.0122 n87 w16 d21 prov | -0.0087±0.0113 n491 w101 d163 | -0.0039±0.0221 n135 w64 d46 | +0.0046±0.0156 n111 w25 d30 | -0.0104±0.0116 n515 w140 d179 |
| quick40_t0 | -0.0092±0.0102 n626 w165 d217 | +0.0009±0.0205 n91 w24 d30 | -0.0052±0.0114 n329 w70 d107 | -0.0199±0.0203 n206 w71 d80 | -0.0124±0.0112 n539 w149 d196 | +0.0110±0.0114 n87 w16 d21 prov | -0.0081±0.0113 n491 w101 d165 | -0.0130±0.0195 n135 w64 d52 | +0.0169±0.0114 n111 w25 d29 prov | -0.0148±0.0109 n515 w140 d188 |
| quick35_t1 | -0.0199±0.0166 n626 w165 d414 | -0.0083±0.0383 n91 w24 d55 | -0.0189±0.0190 n329 w70 d218 | -0.0266±0.0306 n206 w71 d141 | -0.0244±0.0181 n539 w149 d361 | +0.0079±0.0222 n87 w16 d53 | -0.0199±0.0188 n491 w101 d330 | -0.0200±0.0285 n135 w64 d84 | +0.0175±0.0208 n111 w25 d74 | -0.0280±0.0176 n515 w140 d340 |
| quick40_t1 | -0.0206±0.0180 n626 w165 d416 | -0.0084±0.0369 n91 w24 d59 | -0.0112±0.0164 n329 w70 d214 | -0.0409±0.0355 n206 w71 d143 | -0.0262±0.0199 n539 w149 d363 | +0.0141±0.0208 n87 w16 d53 | -0.0193±0.0203 n491 w101 d326 | -0.0250±0.0310 n135 w64 d90 | +0.0270±0.0233 n111 w25 d73 | -0.0308±0.0190 n515 w140 d343 |
| dump_twap | -0.0027±0.0118 n626 w165 d249 | +0.0113±0.0405 n91 w24 d31 | -0.0061±0.0081 n329 w70 d108 | -0.0034±0.0227 n206 w71 d110 | -0.0035±0.0137 n539 w149 d230 | +0.0021±0.0022 n87 w16 d19 prov | -0.0047±0.0084 n491 w101 d182 | +0.0045±0.0442 n135 w64 d67 | +0.0147±0.0291 n111 w25 d27 prov | -0.0065±0.0111 n515 w140 d222 |
| dump_h30 | -0.0048±0.0127 n626 w165 d209 | +0.0093±0.0412 n91 w24 d27 prov | -0.0071±0.0087 n329 w70 d98 | -0.0074±0.0242 n206 w71 d84 | -0.0055±0.0147 n539 w149 d191 | -0.0006±0.0067 n87 w16 d18 prov | -0.0065±0.0078 n491 w101 d153 | +0.0012±0.0487 n135 w64 d56 | +0.0132±0.0320 n111 w25 d26 prov | -0.0087±0.0122 n515 w140 d183 |
| twap | -0.0063±0.0121 n626 w165 d422 | -0.0037±0.0198 n91 w24 d54 | -0.0050±0.0151 n329 w70 d220 | -0.0096±0.0220 n206 w71 d148 | -0.0071±0.0142 n539 w149 d370 | -0.0015±0.0082 n87 w16 d52 | -0.0031±0.0139 n491 w101 d335 | -0.0180±0.0225 n135 w64 d87 | +0.0098±0.0217 n111 w25 d66 | -0.0098±0.0127 n515 w140 d356 |
| 40late | -0.0074±0.0129 n626 w165 d382 | -0.0052±0.0227 n91 w24 d53 | -0.0047±0.0146 n329 w70 d206 | -0.0127±0.0241 n206 w71 d123 | -0.0087±0.0150 n539 w149 d339 | +0.0007±0.0088 n87 w16 d43 | -0.0057±0.0139 n491 w101 d294 | -0.0135±0.0278 n135 w64 d88 | +0.0152±0.0230 n111 w25 d58 | -0.0123±0.0132 n515 w140 d324 |
| 20x5 | -0.0111±0.0126 n626 w165 d393 | -0.0060±0.0221 n91 w24 d52 | -0.0089±0.0170 n329 w70 d220 | -0.0168±0.0195 n206 w71 d121 | -0.0126±0.0147 n539 w149 d343 | -0.0013±0.0072 n87 w16 d50 | -0.0070±0.0143 n491 w101 d313 | -0.0259±0.0206 n135 w64 d80 | +0.0111±0.0258 n111 w25 d67 | -0.0159±0.0126 n515 w140 d326 |
| 17x5_15 | -0.0049±0.0130 n626 w165 d393 | -0.0153±0.0218 n91 w24 d54 | +0.0022±0.0163 n329 w70 d214 | -0.0116±0.0231 n206 w71 d125 | -0.0056±0.0154 n539 w149 d343 | -0.0005±0.0093 n87 w16 d50 | -0.0009±0.0149 n491 w101 d321 | -0.0195±0.0246 n135 w64 d72 | +0.0115±0.0279 n111 w25 d62 | -0.0084±0.0134 n515 w140 d331 |
| 35_60 | -0.0113±0.0104 n626 w165 d292 | -0.0033±0.0226 n91 w24 d41 | -0.0069±0.0104 n329 w70 d150 | -0.0218±0.0235 n206 w71 d101 | -0.0142±0.0116 n539 w149 d258 | +0.0065±0.0112 n87 w16 d34 | -0.0111±0.0114 n491 w101 d230 | -0.0118±0.0221 n135 w64 d62 | +0.0085±0.0124 n111 w25 d44 | -0.0155±0.0120 n515 w140 d248 |
| 40_30 | -0.0120±0.0126 n626 w165 d301 | -0.0025±0.0161 n91 w24 d35 | -0.0096±0.0175 n329 w70 d161 | -0.0201±0.0222 n206 w71 d105 | -0.0155±0.0139 n539 w149 d270 | +0.0097±0.0149 n87 w16 d31 | -0.0107±0.0151 n491 w101 d232 | -0.0167±0.0171 n135 w64 d69 | +0.0198±0.0188 n111 w25 d44 | -0.0188±0.0129 n515 w140 d257 |
| late60 | -0.0073±0.0111 n626 w165 d239 | +0.0107±0.0306 n91 w24 d35 | -0.0026±0.0143 n329 w70 d131 | -0.0227±0.0189 n206 w71 d73 | -0.0098±0.0128 n539 w149 d216 | +0.0080±0.0103 n87 w16 d23 prov | -0.0057±0.0126 n491 w101 d194 | -0.0133±0.0195 n135 w64 d45 | +0.0194±0.0206 n111 w25 d32 | -0.0131±0.0121 n515 w140 d207 |
| 35_30_30 | -0.0091±0.0108 n626 w165 d354 | -0.0105±0.0136 n91 w24 d53 | -0.0045±0.0140 n329 w70 d180 | -0.0160±0.0192 n206 w71 d121 | -0.0120±0.0123 n539 w149 d312 | +0.0083±0.0105 n87 w16 d42 | -0.0083±0.0121 n491 w101 d281 | -0.0122±0.0196 n135 w64 d73 | +0.0146±0.0162 n111 w25 d56 | -0.0143±0.0114 n515 w140 d298 |

### deployed_2h · lane C

| family | all | class:good | class:strong | conf:confirmed | group:confirmed | group:stable | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|
| flip | -0.0182±0.0236 n186 w44 d104 | -0.0200±0.0288 n152 w35 d89 | -0.0099±0.0078 n34 w9 d15 prov | -0.0182±0.0236 n186 w44 d104 | -0.0491±0.0225 n28 w7 d22 prov | -0.0127±0.0269 n158 w37 d82 | -0.0491±0.0225 n28 w7 d22 prov | -0.0127±0.0269 n158 w37 d82 |
| hold5 | -0.0002±0.0130 n186 w44 d27 prov | +0.0007±0.0158 n152 w35 d21 prov | -0.0045±0.0096 n34 w9 d6 prov | -0.0002±0.0130 n186 w44 d27 prov | -0.0069±0.0072 n28 w7 d4 prov | +0.0010±0.0151 n158 w37 d23 prov | -0.0069±0.0072 n28 w7 d4 prov | +0.0010±0.0151 n158 w37 d23 prov |
| hold6 | -0.0082±0.0056 n186 w44 d40 | -0.0088±0.0065 n152 w35 d33 | -0.0053±0.0107 n34 w9 d7 prov | -0.0082±0.0056 n186 w44 d40 | -0.0146±0.0175 n28 w7 d12 prov | -0.0070±0.0056 n158 w37 d28 prov | -0.0146±0.0175 n28 w7 d12 prov | -0.0070±0.0056 n158 w37 d28 prov |
| hold7 | -0.0137±0.0125 n186 w44 d46 | -0.0163±0.0151 n152 w35 d42 | -0.0023±0.0037 n34 w9 d4 prov | -0.0137±0.0125 n186 w44 d46 | -0.0536±0.0287 n28 w7 d12 prov | -0.0067±0.0064 n158 w37 d34 | -0.0536±0.0287 n28 w7 d12 prov | -0.0067±0.0064 n158 w37 d34 |
| quick35_t0 | -0.0312±0.0261 n186 w44 d57 | -0.0335±0.0305 n152 w35 d51 | -0.0212±0.0428 n34 w9 d6 prov | -0.0312±0.0261 n186 w44 d57 | -0.0569±0.0573 n28 w7 d10 prov | -0.0267±0.0269 n158 w37 d47 | -0.0569±0.0573 n28 w7 d10 prov | -0.0267±0.0269 n158 w37 d47 |
| quick40_t0 | -0.0195±0.0234 n186 w44 d55 | -0.0196±0.0279 n152 w35 d49 | -0.0194±0.0332 n34 w9 d6 prov | -0.0195±0.0234 n186 w44 d55 | -0.0281±0.0148 n28 w7 d9 prov | -0.0180±0.0272 n158 w37 d46 | -0.0281±0.0148 n28 w7 d9 prov | -0.0180±0.0272 n158 w37 d46 |
| quick35_t1 | -0.0359±0.0377 n186 w44 d123 | -0.0320±0.0452 n152 w35 d104 | -0.0532±0.0578 n34 w9 d19 prov | -0.0359±0.0377 n186 w44 d123 | -0.1068±0.0661 n28 w7 d23 prov | -0.0233±0.0364 n158 w37 d100 | -0.1068±0.0661 n28 w7 d23 prov | -0.0233±0.0364 n158 w37 d100 |
| quick40_t1 | -0.0312±0.0346 n186 w44 d126 | -0.0287±0.0419 n152 w35 d105 | -0.0421±0.0409 n34 w9 d21 prov | -0.0312±0.0346 n186 w44 d126 | -0.0895±0.0582 n28 w7 d23 prov | -0.0208±0.0347 n158 w37 d103 | -0.0895±0.0582 n28 w7 d23 prov | -0.0208±0.0347 n158 w37 d103 |
| dump_twap | -0.0072±0.0115 n186 w44 d49 | -0.0073±0.0135 n152 w35 d39 | -0.0065±0.0176 n34 w9 d10 prov | -0.0072±0.0115 n186 w44 d49 | -0.0255±0.0212 n28 w7 d9 prov | -0.0039±0.0114 n158 w37 d40 | -0.0255±0.0212 n28 w7 d9 prov | -0.0039±0.0114 n158 w37 d40 |
| dump_h30 | -0.0043±0.0113 n186 w44 d33 | -0.0055±0.0137 n152 w35 d27 prov | +0.0011±0.0060 n34 w9 d6 prov | -0.0043±0.0113 n186 w44 d33 | -0.0241±0.0260 n28 w7 d8 prov | -0.0008±0.0107 n158 w37 d25 prov | -0.0241±0.0260 n28 w7 d8 prov | -0.0008±0.0107 n158 w37 d25 prov |
| twap | -0.0121±0.0173 n186 w44 d101 | -0.0117±0.0204 n152 w35 d87 | -0.0140±0.0283 n34 w9 d14 prov | -0.0121±0.0173 n186 w44 d101 | -0.0438±0.0351 n28 w7 d21 prov | -0.0065±0.0170 n158 w37 d80 | -0.0438±0.0351 n28 w7 d21 prov | -0.0065±0.0170 n158 w37 d80 |
| 40late | -0.0111±0.0228 n186 w44 d94 | -0.0109±0.0277 n152 w35 d81 | -0.0121±0.0170 n34 w9 d13 prov | -0.0111±0.0228 n186 w44 d94 | -0.0701±0.0373 n28 w7 d22 prov | -0.0007±0.0190 n158 w37 d72 | -0.0701±0.0373 n28 w7 d22 prov | -0.0007±0.0190 n158 w37 d72 |
| 20x5 | -0.0110±0.0208 n186 w44 d105 | -0.0107±0.0247 n152 w35 d90 | -0.0123±0.0314 n34 w9 d15 prov | -0.0110±0.0208 n186 w44 d105 | -0.0372±0.0460 n28 w7 d23 prov | -0.0064±0.0215 n158 w37 d82 | -0.0372±0.0460 n28 w7 d23 prov | -0.0064±0.0215 n158 w37 d82 |
| 17x5_15 | -0.0039±0.0189 n186 w44 d94 | -0.0042±0.0226 n152 w35 d81 | -0.0028±0.0253 n34 w9 d13 prov | -0.0039±0.0189 n186 w44 d94 | -0.0314±0.0533 n28 w7 d20 prov | +0.0010±0.0196 n158 w37 d74 | -0.0314±0.0533 n28 w7 d20 prov | +0.0010±0.0196 n158 w37 d74 |
| 35_60 | -0.0194±0.0249 n186 w44 d78 | -0.0192±0.0294 n152 w35 d68 | -0.0203±0.0391 n34 w9 d10 prov | -0.0194±0.0249 n186 w44 d78 | -0.0285±0.0160 n28 w7 d13 prov | -0.0178±0.0289 n158 w37 d65 | -0.0285±0.0160 n28 w7 d13 prov | -0.0178±0.0289 n158 w37 d65 |
| 40_30 | -0.0144±0.0143 n186 w44 d85 | -0.0150±0.0165 n152 w35 d74 | -0.0120±0.0285 n34 w9 d11 prov | -0.0144±0.0143 n186 w44 d85 | -0.0262±0.0161 n28 w7 d17 prov | -0.0123±0.0162 n158 w37 d68 | -0.0262±0.0161 n28 w7 d17 prov | -0.0123±0.0162 n158 w37 d68 |
| late60 | -0.0043±0.0163 n186 w44 d65 | -0.0031±0.0199 n152 w35 d54 | -0.0096±0.0109 n34 w9 d11 prov | -0.0043±0.0163 n186 w44 d65 | -0.0116±0.0201 n28 w7 d11 prov | -0.0030±0.0189 n158 w37 d54 | -0.0116±0.0201 n28 w7 d11 prov | -0.0030±0.0189 n158 w37 d54 |
| 35_30_30 | -0.0078±0.0135 n186 w44 d96 | -0.0083±0.0163 n152 w35 d83 | -0.0057±0.0138 n34 w9 d13 prov | -0.0078±0.0135 n186 w44 d96 | -0.0264±0.0204 n28 w7 d17 prov | -0.0045±0.0146 n158 w37 d79 | -0.0264±0.0204 n28 w7 d17 prov | -0.0045±0.0146 n158 w37 d79 |

### split · lane W

| family | all | class:cold | class:hot | class:neutral | class:strict | conf:confirmed | conf:provisional | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|---|
| flip | -0.0023±0.0067 n3121 w244 d1374 | -0.0014±0.0100 n1128 w58 d462 | -0.0021±0.0193 n144 w17 d56 | -0.0013±0.0071 n1562 w134 d699 | -0.0109±0.0193 n287 w35 d157 | -0.0051±0.0094 n1140 w115 d538 | -0.0006±0.0080 n1981 w129 d836 | -0.0014±0.0077 n2094 w142 d900 | -0.0041±0.0100 n1027 w102 d474 |
| hold5 | -0.0004±0.0048 n3121 w244 d795 | -0.0044±0.0053 n1128 w58 d310 | -0.0055±0.0081 n144 w17 d21 prov | -0.0016±0.0048 n1562 w134 d397 | +0.0245±0.0286 n287 w35 d67 | +0.0034±0.0093 n1140 w115 d302 | -0.0026±0.0049 n1981 w129 d493 | -0.0027±0.0045 n2094 w142 d518 | +0.0044±0.0103 n1027 w102 d277 |
| hold6 | -0.0014±0.0044 n3121 w244 d713 | -0.0031±0.0088 n1128 w58 d284 | -0.0065±0.0104 n144 w17 d23 prov | -0.0014±0.0043 n1562 w134 d346 | +0.0080±0.0130 n287 w35 d60 | +0.0003±0.0053 n1140 w115 d245 | -0.0024±0.0055 n1981 w129 d468 | -0.0028±0.0053 n2094 w142 d491 | +0.0015±0.0056 n1027 w102 d222 |
| hold7 | -0.0013±0.0046 n3121 w244 d749 | -0.0001±0.0091 n1128 w58 d286 | -0.0076±0.0107 n144 w17 d27 prov | -0.0013±0.0046 n1562 w134 d362 | -0.0027±0.0184 n287 w35 d74 | -0.0017±0.0054 n1140 w115 d268 | -0.0010±0.0059 n1981 w129 d481 | -0.0012±0.0057 n2094 w142 d507 | -0.0013±0.0059 n1027 w102 d242 |
| quick35_t0 | -0.0072±0.0091 n3121 w244 d980 | -0.0051±0.0155 n1128 w58 d366 | -0.0042±0.0172 n144 w17 d33 | -0.0128±0.0104 n1562 w134 d483 | +0.0131±0.0272 n287 w35 d98 | -0.0068±0.0115 n1140 w115 d343 | -0.0075±0.0111 n1981 w129 d637 | -0.0076±0.0107 n2094 w142 d671 | -0.0065±0.0124 n1027 w102 d309 |
| quick40_t0 | -0.0053±0.0096 n3121 w244 d1000 | -0.0092±0.0089 n1128 w58 d375 | -0.0066±0.0145 n144 w17 d37 | -0.0059±0.0132 n1562 w134 d498 | +0.0143±0.0260 n287 w35 d90 | +0.0003±0.0161 n1140 w115 d351 | -0.0085±0.0084 n1981 w129 d649 | -0.0070±0.0091 n2094 w142 d682 | -0.0017±0.0141 n1027 w102 d318 |
| quick35_t1 | -0.0132±0.0150 n3121 w244 d1892 | -0.0065±0.0273 n1128 w58 d671 | -0.0102±0.0274 n144 w17 d73 | -0.0235±0.0148 n1562 w134 d961 | +0.0150±0.0469 n287 w35 d187 | -0.0167±0.0173 n1140 w115 d702 | -0.0112±0.0191 n1981 w129 d1190 | -0.0120±0.0183 n2094 w142 d1265 | -0.0156±0.0185 n1027 w102 d627 |
| quick40_t1 | -0.0109±0.0151 n3121 w244 d1893 | -0.0081±0.0221 n1128 w58 d667 | -0.0245±0.0290 n144 w17 d78 | -0.0152±0.0167 n1562 w134 d964 | +0.0083±0.0465 n287 w35 d184 | -0.0104±0.0219 n1140 w115 d712 | -0.0113±0.0165 n1981 w129 d1181 | -0.0103±0.0164 n2094 w142 d1258 | -0.0121±0.0207 n1027 w102 d635 |
| dump_twap | -0.0035±0.0068 n3121 w244 d1007 | -0.0029±0.0067 n1128 w58 d358 | -0.0020±0.0140 n144 w17 d40 | -0.0057±0.0099 n1562 w134 d509 | +0.0051±0.0163 n287 w35 d100 | -0.0035±0.0123 n1140 w115 d414 | -0.0035±0.0057 n1981 w129 d593 | -0.0028±0.0062 n2094 w142 d629 | -0.0050±0.0111 n1027 w102 d378 |
| dump_h30 | -0.0009±0.0086 n3121 w244 d886 | -0.0002±0.0075 n1128 w58 d330 | -0.0050±0.0127 n144 w17 d32 | -0.0024±0.0128 n1562 w134 d447 | +0.0068±0.0187 n287 w35 d77 | -0.0020±0.0155 n1140 w115 d339 | -0.0003±0.0069 n1981 w129 d547 | +0.0008±0.0078 n2094 w142 d579 | -0.0044±0.0131 n1027 w102 d307 |
| twap | -0.0016±0.0152 n3121 w244 d2080 | +0.0061±0.0263 n1128 w58 d768 | +0.0005±0.0129 n144 w17 d81 | -0.0092±0.0133 n1562 w134 d1048 | +0.0083±0.0226 n287 w35 d183 | -0.0041±0.0147 n1140 w115 d756 | -0.0002±0.0179 n1981 w129 d1324 | +0.0001±0.0178 n2094 w142 d1392 | -0.0050±0.0135 n1027 w102 d688 |
| 40late | -0.0015±0.0134 n3121 w244 d1841 | +0.0036±0.0225 n1128 w58 d717 | -0.0096±0.0136 n144 w17 d65 | -0.0042±0.0123 n1562 w134 d898 | -0.0031±0.0266 n287 w35 d161 | -0.0013±0.0143 n1140 w115 d640 | -0.0016±0.0155 n1981 w129 d1201 | -0.0010±0.0154 n2094 w142 d1262 | -0.0027±0.0135 n1027 w102 d579 |
| 20x5 | -0.0018±0.0168 n3121 w244 d1916 | +0.0041±0.0280 n1128 w58 d741 | -0.0014±0.0154 n144 w17 d65 | -0.0065±0.0164 n1562 w134 d937 | -0.0001±0.0230 n287 w35 d173 | -0.0026±0.0182 n1140 w115 d671 | -0.0014±0.0193 n1981 w129 d1245 | -0.0005±0.0196 n2094 w142 d1311 | -0.0046±0.0155 n1027 w102 d605 |
| 17x5_15 | -0.0003±0.0155 n3121 w244 d1998 | +0.0069±0.0242 n1128 w58 d723 | -0.0066±0.0158 n144 w17 d77 | -0.0055±0.0151 n1562 w134 d1011 | +0.0023±0.0212 n287 w35 d187 | -0.0030±0.0168 n1140 w115 d738 | +0.0012±0.0171 n1981 w129 d1260 | +0.0013±0.0175 n2094 w142 d1327 | -0.0036±0.0147 n1027 w102 d671 |
| 35_60 | -0.0063±0.0084 n3121 w244 d1426 | -0.0039±0.0098 n1128 w58 d554 | -0.0030±0.0141 n144 w17 d53 | -0.0111±0.0106 n1562 w134 d697 | +0.0089±0.0305 n287 w35 d122 | -0.0043±0.0117 n1140 w115 d490 | -0.0074±0.0091 n1981 w129 d936 | -0.0071±0.0088 n2094 w142 d976 | -0.0046±0.0123 n1027 w102 d450 |
| 40_30 | -0.0043±0.0113 n3121 w244 d1474 | +0.0033±0.0164 n1128 w58 d547 | -0.0034±0.0084 n144 w17 d50 | -0.0101±0.0131 n1562 w134 d739 | -0.0032±0.0241 n287 w35 d138 | -0.0074±0.0136 n1140 w115 d534 | -0.0025±0.0127 n1981 w129 d940 | -0.0015±0.0128 n2094 w142 d992 | -0.0100±0.0132 n1027 w102 d482 |
| late60 | -0.0039±0.0077 n3121 w244 d1230 | -0.0020±0.0130 n1128 w58 d480 | +0.0017±0.0167 n144 w17 d51 | -0.0079±0.0069 n1562 w134 d622 | +0.0081±0.0206 n287 w35 d77 | -0.0025±0.0092 n1140 w115 d421 | -0.0047±0.0086 n1981 w129 d809 | -0.0044±0.0081 n2094 w142 d844 | -0.0028±0.0103 n1027 w102 d386 |
| 35_30_30 | +0.0004±0.0125 n3121 w244 d1728 | +0.0068±0.0208 n1128 w58 d662 | -0.0086±0.0140 n144 w17 d66 | -0.0036±0.0124 n1562 w134 d836 | +0.0022±0.0207 n287 w35 d164 | -0.0026±0.0131 n1140 w115 d616 | +0.0022±0.0146 n1981 w129 d1112 | +0.0024±0.0145 n2094 w142 d1164 | -0.0036±0.0122 n1027 w102 d564 |

### split · lane C

| family | all | class:bad | class:good | class:neutral | class:strong | conf:confirmed | conf:provisional | stable:false | stable:true |
|---|---|---|---|---|---|---|---|---|---|
| flip | -0.0091±0.0197 n223 w18 d131 | +0.1404±0.3106 n9 w1 d4 prov | -0.0194±0.0198 n163 w14 d93 | +0.0015±0.0012 n29 w1 d26 prov | -0.0078±0.0153 n22 w2 d8 prov | -0.0149±0.0324 n133 w12 d79 | -0.0006±0.0053 n90 w6 d52 | -0.0078±0.0152 n106 w7 d67 | -0.0102±0.0357 n117 w11 d64 |
| hold5 | -0.0056±0.0066 n223 w18 d25 prov | -0.0734±0.1157 n9 w1 d3 prov | -0.0036±0.0036 n163 w14 d19 prov | +0.0000±0.0000 n29 w1 d1 prov | +0.0000±0.0000 n22 w2 d2 prov | -0.0071±0.0105 n133 w12 d15 prov | -0.0034±0.0057 n90 w6 d10 prov | -0.0048±0.0057 n106 w7 d13 prov | -0.0064±0.0117 n117 w11 d12 prov |
| hold6 | -0.0023±0.0024 n223 w18 d25 prov | +0.0000±0.0000 n9 w1 d1 prov | -0.0031±0.0032 n163 w14 d21 prov | +0.0000±0.0000 n29 w1 d0 prov | +0.0000±0.0000 n22 w2 d3 prov | -0.0032±0.0039 n133 w12 d22 prov | -0.0009±0.0017 n90 w6 d3 prov | -0.0022±0.0030 n106 w7 d10 prov | -0.0024±0.0039 n117 w11 d15 prov |
| hold7 | -0.0082±0.0098 n223 w18 d36 | -0.0273±0.0365 n9 w1 d3 prov | -0.0097±0.0129 n163 w14 d33 | +0.0000±0.0000 n29 w1 d0 prov | +0.0000±0.0000 n22 w2 d0 prov | -0.0126±0.0160 n133 w12 d33 | -0.0017±0.0023 n90 w6 d3 prov | -0.0114±0.0197 n106 w7 d13 prov | -0.0053±0.0067 n117 w11 d23 prov |
| quick35_t0 | -0.0238±0.0200 n223 w18 d51 | -0.0561±0.0616 n9 w1 d5 prov | -0.0288±0.0258 n163 w14 d45 | +0.0000±0.0000 n29 w1 d0 prov | -0.0046±0.0066 n22 w2 d1 prov | -0.0364±0.0302 n133 w12 d41 | -0.0051±0.0115 n90 w6 d10 prov | -0.0192±0.0310 n106 w7 d19 prov | -0.0279±0.0274 n117 w11 d32 |
| quick40_t0 | -0.0125±0.0178 n223 w18 d52 | -0.0367±0.0641 n9 w1 d5 prov | -0.0143±0.0239 n163 w14 d44 | +0.0000±0.0000 n29 w1 d0 prov | -0.0051±0.0130 n22 w2 d3 prov | -0.0197±0.0291 n133 w12 d42 | -0.0017±0.0072 n90 w6 d10 prov | -0.0071±0.0128 n106 w7 d17 prov | -0.0173±0.0325 n117 w11 d35 |
| quick35_t1 | -0.0275±0.0268 n223 w18 d147 | -0.0375±0.1682 n9 w1 d6 prov | -0.0329±0.0352 n163 w14 d106 | +0.0007±0.0030 n29 w1 d26 prov | -0.0206±0.0028 n22 w2 d9 prov | -0.0395±0.0413 n133 w12 d91 | -0.0096±0.0166 n90 w6 d56 | -0.0314±0.0471 n106 w7 d72 | -0.0239±0.0318 n117 w11 d75 |
| quick40_t1 | -0.0263±0.0250 n223 w18 d153 | -0.0178±0.1758 n9 w1 d7 prov | -0.0321±0.0329 n163 w14 d108 | +0.0008±0.0028 n29 w1 d26 prov | -0.0222±0.0158 n22 w2 d12 prov | -0.0383±0.0387 n133 w12 d96 | -0.0085±0.0153 n90 w6 d57 | -0.0269±0.0401 n106 w7 d72 | -0.0258±0.0336 n117 w11 d81 |
| dump_twap | -0.0066±0.0077 n223 w18 d41 | -0.0164±0.0884 n9 w1 d5 prov | -0.0081±0.0102 n163 w14 d33 | +0.0000±0.0000 n29 w1 d1 prov | +0.0000±0.0000 n22 w2 d2 prov | -0.0084±0.0121 n133 w12 d30 | -0.0039±0.0062 n90 w6 d11 prov | -0.0095±0.0130 n106 w7 d17 prov | -0.0040±0.0095 n117 w11 d24 prov |
| dump_h30 | -0.0081±0.0073 n223 w18 d34 | -0.0426±0.0585 n9 w1 d3 prov | -0.0087±0.0087 n163 w14 d28 prov | +0.0000±0.0000 n29 w1 d1 prov | +0.0000±0.0000 n22 w2 d2 prov | -0.0110±0.0113 n133 w12 d23 prov | -0.0037±0.0059 n90 w6 d11 prov | -0.0096±0.0135 n106 w7 d17 prov | -0.0066±0.0077 n117 w11 d17 prov |
| twap | -0.0107±0.0115 n223 w18 d98 | -0.0287±0.0881 n9 w1 d8 prov | -0.0131±0.0153 n163 w14 d81 | +0.0001±0.0001 n29 w1 d6 prov | +0.0003±0.0004 n22 w2 d3 prov | -0.0138±0.0179 n133 w12 d64 | -0.0061±0.0109 n90 w6 d34 | -0.0134±0.0181 n106 w7 d46 | -0.0083±0.0156 n117 w11 d52 |
| 40late | -0.0128±0.0177 n223 w18 d73 | -0.0836±0.0653 n9 w1 d7 prov | -0.0128±0.0224 n163 w14 d64 | +0.0000±0.0000 n29 w1 d0 prov | -0.0008±0.0012 n22 w2 d2 prov | -0.0165±0.0289 n133 w12 d58 | -0.0073±0.0102 n90 w6 d15 prov | -0.0207±0.0294 n106 w7 d29 prov | -0.0056±0.0213 n117 w11 d44 |
| 20x5 | -0.0143±0.0149 n223 w18 d86 | -0.0715±0.0678 n9 w1 d7 prov | -0.0157±0.0186 n163 w14 d71 | +0.0000±0.0001 n29 w1 d4 prov | +0.0003±0.0008 n22 w2 d4 prov | -0.0188±0.0232 n133 w12 d64 | -0.0076±0.0140 n90 w6 d22 prov | -0.0150±0.0200 n106 w7 d35 | -0.0136±0.0229 n117 w11 d51 |
| 17x5_15 | -0.0079±0.0126 n223 w18 d85 | -0.0497±0.0291 n9 w1 d7 prov | -0.0081±0.0164 n163 w14 d72 | +0.0004±0.0006 n29 w1 d3 prov | +0.0000±0.0000 n22 w2 d3 prov | -0.0091±0.0190 n133 w12 d57 | -0.0061±0.0155 n90 w6 d28 prov | -0.0096±0.0154 n106 w7 d40 | -0.0064±0.0205 n117 w11 d45 |
| 35_60 | -0.0114±0.0189 n223 w18 d69 | -0.0347±0.0575 n9 w1 d6 prov | -0.0133±0.0255 n163 w14 d59 | +0.0000±0.0000 n29 w1 d0 prov | -0.0031±0.0078 n22 w2 d4 prov | -0.0184±0.0309 n133 w12 d54 | -0.0011±0.0071 n90 w6 d15 prov | -0.0069±0.0133 n106 w7 d24 prov | -0.0156±0.0346 n117 w11 d45 |
| 40_30 | -0.0097±0.0096 n223 w18 d72 | -0.0727±0.0621 n9 w1 d7 prov | -0.0093±0.0103 n163 w14 d62 | +0.0004±0.0009 n29 w1 d2 prov | +0.0000±0.0000 n22 w2 d1 prov | -0.0157±0.0142 n133 w12 d52 | -0.0008±0.0092 n90 w6 d20 prov | -0.0049±0.0115 n106 w7 d29 prov | -0.0141±0.0154 n117 w11 d43 |
| late60 | -0.0036±0.0114 n223 w18 d53 | -0.0409±0.0546 n9 w1 d4 prov | -0.0021±0.0150 n163 w14 d44 | +0.0000±0.0000 n29 w1 d1 prov | -0.0042±0.0114 n22 w2 d4 prov | -0.0019±0.0186 n133 w12 d39 | -0.0061±0.0088 n90 w6 d14 prov | -0.0059±0.0073 n106 w7 d19 prov | -0.0015±0.0212 n117 w11 d34 |
| 35_30_30 | -0.0081±0.0096 n223 w18 d89 | -0.0428±0.0553 n9 w1 d7 prov | -0.0088±0.0122 n163 w14 d79 | +0.0000±0.0000 n29 w1 d0 prov | +0.0005±0.0011 n22 w2 d3 prov | -0.0106±0.0131 n133 w12 d65 | -0.0043±0.0142 n90 w6 d24 prov | -0.0085±0.0151 n106 w7 d36 | -0.0077±0.0132 n117 w11 d53 |

## Position-2 and size sensitivity (all-wallet flow, since-window, uncapped, faithful base, tier = all)

| universe | lane | family | pos1 1 SOL | pos2 1 SOL | pos1 2 SOL | pos1 3 SOL |
|---|---|---|---|---|---|---|
| deployed | W | flip | -0.0138±0.0129 (1306, 704) | -0.0126±0.0124 (1306, 704) | -0.0134±0.0124 (1306, 704) | -0.0131±0.0120 (1306, 704) |
| deployed | W | hold5 | -0.0110±0.0150 (1306, 792) | -0.0102±0.0146 (1306, 792) | -0.0109±0.0144 (1306, 792) | -0.0108±0.0139 (1306, 792) |
| deployed | W | hold6 | -0.0112±0.0148 (1306, 796) | -0.0105±0.0144 (1306, 796) | -0.0112±0.0143 (1306, 796) | -0.0111±0.0137 (1306, 796) |
| deployed | W | hold7 | -0.0104±0.0143 (1306, 779) | -0.0096±0.0140 (1306, 779) | -0.0104±0.0138 (1306, 779) | -0.0103±0.0133 (1306, 779) |
| deployed | W | quick35_t0 | -0.0087±0.0104 (1306, 741) | -0.0081±0.0101 (1306, 741) | -0.0086±0.0100 (1306, 741) | -0.0085±0.0097 (1306, 741) |
| deployed | W | quick40_t0 | -0.0068±0.0096 (1306, 744) | -0.0063±0.0093 (1306, 744) | -0.0067±0.0092 (1306, 744) | -0.0066±0.0090 (1306, 744) |
| deployed | W | quick35_t1 | -0.0134±0.0172 (1306, 982) | -0.0121±0.0166 (1306, 982) | -0.0133±0.0166 (1306, 982) | -0.0132±0.0160 (1306, 982) |
| deployed | W | quick40_t1 | -0.0129±0.0170 (1306, 986) | -0.0116±0.0165 (1306, 986) | -0.0128±0.0164 (1306, 986) | -0.0127±0.0159 (1306, 986) |
| deployed | W | dump_twap | -0.0021±0.0135 (1306, 902) | -0.0051±0.0123 (1306, 836) | -0.0030±0.0131 (1306, 898) | -0.0038±0.0126 (1306, 896) |
| deployed | W | dump_h30 | -0.0014±0.0140 (1306, 852) | -0.0048±0.0122 (1306, 809) | -0.0023±0.0136 (1306, 849) | -0.0030±0.0130 (1306, 849) |
| deployed | W | twap | +0.0000±0.0148 (1306, 1228) | +0.0004±0.0142 (1306, 1228) | -0.0017±0.0141 (1306, 1228) | -0.0025±0.0136 (1306, 1228) |
| deployed | W | 40late | -0.0040±0.0176 (1306, 1167) | -0.0034±0.0170 (1306, 1167) | -0.0048±0.0169 (1306, 1167) | -0.0052±0.0162 (1306, 1167) |
| deployed | W | 20x5 | +0.0029±0.0170 (1306, 1189) | +0.0032±0.0163 (1306, 1189) | +0.0014±0.0163 (1306, 1189) | +0.0005±0.0156 (1306, 1189) |
| deployed | W | 17x5_15 | +0.0048±0.0142 (1306, 1202) | +0.0049±0.0136 (1306, 1202) | +0.0029±0.0135 (1306, 1202) | +0.0019±0.0130 (1306, 1202) |
| deployed | W | 35_60 | -0.0083±0.0103 (1306, 981) | -0.0076±0.0100 (1306, 981) | -0.0082±0.0099 (1306, 981) | -0.0081±0.0096 (1306, 981) |
| deployed | W | 40_30 | -0.0031±0.0107 (1306, 949) | -0.0028±0.0103 (1306, 949) | -0.0033±0.0104 (1306, 949) | -0.0034±0.0100 (1306, 949) |
| deployed | W | late60 | -0.0090±0.0162 (1306, 968) | -0.0082±0.0157 (1306, 968) | -0.0091±0.0156 (1306, 968) | -0.0092±0.0151 (1306, 968) |
| deployed | W | 35_30_30 | -0.0002±0.0111 (1306, 1069) | +0.0000±0.0106 (1306, 1069) | -0.0008±0.0107 (1306, 1069) | -0.0010±0.0103 (1306, 1069) |
| deployed | C | flip | -0.0360±0.0219 (364, 220) | -0.0353±0.0210 (364, 220) | -0.0348±0.0210 (364, 220) | -0.0336±0.0201 (364, 220) |
| deployed | C | hold5 | -0.0603±0.0290 (364, 204) | -0.0579±0.0282 (364, 204) | -0.0580±0.0277 (364, 204) | -0.0557±0.0265 (364, 204) |
| deployed | C | hold6 | -0.0577±0.0271 (364, 199) | -0.0553±0.0263 (364, 199) | -0.0555±0.0259 (364, 199) | -0.0533±0.0248 (364, 199) |
| deployed | C | hold7 | -0.0575±0.0301 (364, 194) | -0.0550±0.0293 (364, 194) | -0.0552±0.0287 (364, 194) | -0.0530±0.0275 (364, 194) |
| deployed | C | quick35_t0 | -0.0290±0.0195 (364, 186) | -0.0284±0.0191 (364, 186) | -0.0281±0.0187 (364, 186) | -0.0272±0.0180 (364, 186) |
| deployed | C | quick40_t0 | -0.0243±0.0175 (364, 181) | -0.0238±0.0170 (364, 181) | -0.0236±0.0168 (364, 181) | -0.0229±0.0162 (364, 181) |
| deployed | C | quick35_t1 | -0.0435±0.0240 (364, 275) | -0.0430±0.0234 (364, 275) | -0.0424±0.0231 (364, 275) | -0.0412±0.0222 (364, 275) |
| deployed | C | quick40_t1 | -0.0378±0.0229 (364, 272) | -0.0376±0.0221 (364, 272) | -0.0370±0.0220 (364, 272) | -0.0361±0.0211 (364, 272) |
| deployed | C | dump_twap | -0.0255±0.0188 (364, 209) | -0.0236±0.0180 (364, 203) | -0.0260±0.0179 (364, 208) | -0.0253±0.0179 (364, 207) |
| deployed | C | dump_h30 | -0.0221±0.0168 (364, 193) | -0.0215±0.0152 (364, 192) | -0.0230±0.0159 (364, 192) | -0.0221±0.0160 (364, 191) |
| deployed | C | twap | -0.0192±0.0230 (364, 319) | -0.0192±0.0223 (364, 319) | -0.0200±0.0220 (364, 319) | -0.0199±0.0212 (364, 319) |
| deployed | C | 40late | -0.0345±0.0258 (364, 291) | -0.0338±0.0250 (364, 291) | -0.0339±0.0247 (364, 291) | -0.0329±0.0237 (364, 291) |
| deployed | C | 20x5 | -0.0155±0.0240 (364, 300) | -0.0154±0.0230 (364, 300) | -0.0161±0.0231 (364, 300) | -0.0161±0.0222 (364, 300) |
| deployed | C | 17x5_15 | -0.0112±0.0202 (364, 309) | -0.0112±0.0193 (364, 309) | -0.0123±0.0193 (364, 309) | -0.0126±0.0185 (364, 309) |
| deployed | C | 35_60 | -0.0272±0.0188 (364, 244) | -0.0267±0.0183 (364, 244) | -0.0265±0.0180 (364, 244) | -0.0257±0.0173 (364, 244) |
| deployed | C | 40_30 | -0.0179±0.0146 (364, 239) | -0.0177±0.0140 (364, 239) | -0.0175±0.0141 (364, 239) | -0.0171±0.0136 (364, 239) |
| deployed | C | late60 | -0.0316±0.0260 (364, 241) | -0.0313±0.0252 (364, 241) | -0.0308±0.0248 (364, 241) | -0.0299±0.0238 (364, 241) |
| deployed | C | 35_30_30 | -0.0141±0.0144 (364, 268) | -0.0141±0.0139 (364, 268) | -0.0141±0.0139 (364, 268) | -0.0139±0.0134 (364, 268) |
| deployed_2h | W | flip | -0.0148±0.0180 (626, 322) | -0.0140±0.0175 (626, 322) | -0.0144±0.0174 (626, 322) | -0.0141±0.0169 (626, 322) |
| deployed_2h | W | hold5 | -0.0140±0.0190 (626, 357) | -0.0135±0.0185 (626, 357) | -0.0138±0.0184 (626, 357) | -0.0136±0.0178 (626, 357) |
| deployed_2h | W | hold6 | -0.0168±0.0194 (626, 362) | -0.0162±0.0188 (626, 362) | -0.0165±0.0187 (626, 362) | -0.0163±0.0181 (626, 362) |
| deployed_2h | W | hold7 | -0.0141±0.0185 (626, 364) | -0.0133±0.0179 (626, 364) | -0.0138±0.0179 (626, 364) | -0.0136±0.0173 (626, 364) |
| deployed_2h | W | quick35_t0 | -0.0142±0.0123 (626, 351) | -0.0134±0.0118 (626, 351) | -0.0139±0.0119 (626, 351) | -0.0136±0.0115 (626, 351) |
| deployed_2h | W | quick40_t0 | -0.0135±0.0115 (626, 350) | -0.0128±0.0111 (626, 350) | -0.0131±0.0111 (626, 350) | -0.0128±0.0108 (626, 350) |
| deployed_2h | W | quick35_t1 | -0.0220±0.0219 (626, 457) | -0.0206±0.0212 (626, 457) | -0.0216±0.0212 (626, 457) | -0.0211±0.0205 (626, 457) |
| deployed_2h | W | quick40_t1 | -0.0264±0.0206 (626, 455) | -0.0248±0.0199 (626, 455) | -0.0259±0.0199 (626, 455) | -0.0253±0.0193 (626, 455) |
| deployed_2h | W | dump_twap | -0.0115±0.0166 (626, 401) | -0.0110±0.0165 (626, 370) | -0.0117±0.0164 (626, 399) | -0.0118±0.0159 (626, 397) |
| deployed_2h | W | dump_h30 | -0.0141±0.0171 (626, 377) | -0.0135±0.0171 (626, 358) | -0.0143±0.0172 (626, 375) | -0.0143±0.0166 (626, 373) |
| deployed_2h | W | twap | -0.0101±0.0184 (626, 577) | -0.0092±0.0176 (626, 577) | -0.0112±0.0177 (626, 577) | -0.0115±0.0170 (626, 577) |
| deployed_2h | W | 40late | -0.0177±0.0208 (626, 546) | -0.0167±0.0200 (626, 546) | -0.0178±0.0201 (626, 546) | -0.0177±0.0194 (626, 546) |
| deployed_2h | W | 20x5 | -0.0134±0.0210 (626, 558) | -0.0124±0.0200 (626, 558) | -0.0141±0.0201 (626, 558) | -0.0141±0.0193 (626, 558) |
| deployed_2h | W | 17x5_15 | -0.0066±0.0185 (626, 572) | -0.0059±0.0177 (626, 572) | -0.0079±0.0177 (626, 572) | -0.0083±0.0170 (626, 572) |
| deployed_2h | W | 35_60 | -0.0161±0.0130 (626, 452) | -0.0152±0.0126 (626, 452) | -0.0158±0.0126 (626, 452) | -0.0154±0.0122 (626, 452) |
| deployed_2h | W | 40_30 | -0.0154±0.0133 (626, 442) | -0.0147±0.0128 (626, 442) | -0.0152±0.0129 (626, 442) | -0.0148±0.0125 (626, 442) |
| deployed_2h | W | late60 | -0.0222±0.0206 (626, 443) | -0.0210±0.0198 (626, 443) | -0.0217±0.0199 (626, 443) | -0.0212±0.0192 (626, 443) |
| deployed_2h | W | 35_30_30 | -0.0121±0.0134 (626, 503) | -0.0113±0.0128 (626, 503) | -0.0121±0.0129 (626, 503) | -0.0119±0.0125 (626, 503) |
| deployed_2h | C | flip | -0.0194±0.0340 (186, 104) | -0.0203±0.0319 (186, 104) | -0.0191±0.0323 (186, 104) | -0.0188±0.0307 (186, 104) |
| deployed_2h | C | hold5 | -0.0479±0.0407 (186, 96) | -0.0462±0.0400 (186, 96) | -0.0461±0.0387 (186, 96) | -0.0445±0.0369 (186, 96) |
| deployed_2h | C | hold6 | -0.0473±0.0386 (186, 94) | -0.0454±0.0379 (186, 94) | -0.0456±0.0368 (186, 94) | -0.0439±0.0351 (186, 94) |
| deployed_2h | C | hold7 | -0.0468±0.0428 (186, 92) | -0.0450±0.0419 (186, 92) | -0.0451±0.0408 (186, 92) | -0.0434±0.0390 (186, 92) |
| deployed_2h | C | quick35_t0 | -0.0279±0.0351 (186, 85) | -0.0275±0.0345 (186, 85) | -0.0270±0.0337 (186, 85) | -0.0262±0.0324 (186, 85) |
| deployed_2h | C | quick40_t0 | -0.0212±0.0308 (186, 82) | -0.0210±0.0303 (186, 82) | -0.0205±0.0296 (186, 82) | -0.0199±0.0285 (186, 82) |
| deployed_2h | C | quick35_t1 | -0.0345±0.0457 (186, 137) | -0.0345±0.0444 (186, 137) | -0.0337±0.0436 (186, 137) | -0.0329±0.0417 (186, 137) |
| deployed_2h | C | quick40_t1 | -0.0297±0.0413 (186, 135) | -0.0299±0.0400 (186, 135) | -0.0291±0.0394 (186, 135) | -0.0284±0.0376 (186, 135) |
| deployed_2h | C | dump_twap | -0.0149±0.0277 (186, 97) | -0.0142±0.0267 (186, 95) | -0.0150±0.0263 (186, 97) | -0.0162±0.0265 (186, 97) |
| deployed_2h | C | dump_h30 | -0.0118±0.0198 (186, 88) | -0.0130±0.0197 (186, 89) | -0.0118±0.0189 (186, 88) | -0.0135±0.0204 (186, 88) |
| deployed_2h | C | twap | -0.0067±0.0362 (186, 160) | -0.0069±0.0355 (186, 160) | -0.0078±0.0344 (186, 160) | -0.0080±0.0328 (186, 160) |
| deployed_2h | C | 40late | -0.0270±0.0389 (186, 141) | -0.0265±0.0381 (186, 141) | -0.0266±0.0370 (186, 141) | -0.0259±0.0354 (186, 141) |
| deployed_2h | C | 20x5 | -0.0055±0.0323 (186, 152) | -0.0056±0.0316 (186, 152) | -0.0063±0.0309 (186, 152) | -0.0065±0.0296 (186, 152) |
| deployed_2h | C | 17x5_15 | +0.0028±0.0262 (186, 155) | +0.0024±0.0254 (186, 155) | +0.0013±0.0250 (186, 155) | +0.0007±0.0239 (186, 155) |
| deployed_2h | C | 35_60 | -0.0214±0.0310 (186, 120) | -0.0212±0.0304 (186, 120) | -0.0209±0.0297 (186, 120) | -0.0203±0.0285 (186, 120) |
| deployed_2h | C | 40_30 | -0.0157±0.0182 (186, 117) | -0.0156±0.0179 (186, 117) | -0.0154±0.0175 (186, 117) | -0.0150±0.0168 (186, 117) |
| deployed_2h | C | late60 | -0.0306±0.0416 (186, 114) | -0.0304±0.0408 (186, 114) | -0.0297±0.0396 (186, 114) | -0.0288±0.0377 (186, 114) |
| deployed_2h | C | 35_30_30 | -0.0064±0.0156 (186, 134) | -0.0065±0.0151 (186, 134) | -0.0066±0.0150 (186, 134) | -0.0065±0.0144 (186, 134) |
| split | W | flip | -0.0098±0.0139 (3121, 1374) | -0.0097±0.0137 (3121, 1374) | -0.0098±0.0134 (3121, 1374) | -0.0098±0.0129 (3121, 1374) |
| split | W | hold5 | -0.0148±0.0173 (3121, 1511) | -0.0144±0.0170 (3121, 1511) | -0.0147±0.0166 (3121, 1511) | -0.0146±0.0160 (3121, 1511) |
| split | W | hold6 | -0.0122±0.0175 (3121, 1476) | -0.0118±0.0172 (3121, 1476) | -0.0121±0.0168 (3121, 1476) | -0.0121±0.0162 (3121, 1476) |
| split | W | hold7 | -0.0114±0.0172 (3121, 1481) | -0.0110±0.0169 (3121, 1481) | -0.0114±0.0165 (3121, 1481) | -0.0113±0.0159 (3121, 1481) |
| split | W | quick35_t0 | -0.0097±0.0116 (3121, 1399) | -0.0094±0.0114 (3121, 1399) | -0.0096±0.0112 (3121, 1399) | -0.0094±0.0108 (3121, 1399) |
| split | W | quick40_t0 | -0.0078±0.0106 (3121, 1378) | -0.0075±0.0104 (3121, 1378) | -0.0077±0.0103 (3121, 1378) | -0.0076±0.0100 (3121, 1378) |
| split | W | quick35_t1 | -0.0141±0.0190 (3121, 2042) | -0.0138±0.0186 (3121, 2042) | -0.0143±0.0182 (3121, 2042) | -0.0143±0.0175 (3121, 2042) |
| split | W | quick40_t1 | -0.0146±0.0184 (3121, 2027) | -0.0142±0.0181 (3121, 2027) | -0.0147±0.0177 (3121, 2027) | -0.0147±0.0170 (3121, 2027) |
| split | W | dump_twap | -0.0077±0.0162 (3121, 1558) | -0.0082±0.0160 (3121, 1529) | -0.0084±0.0155 (3121, 1550) | -0.0085±0.0149 (3121, 1545) |
| split | W | dump_h30 | -0.0075±0.0163 (3121, 1493) | -0.0080±0.0161 (3121, 1486) | -0.0079±0.0156 (3121, 1486) | -0.0081±0.0150 (3121, 1482) |
| split | W | twap | -0.0049±0.0191 (3121, 2739) | -0.0046±0.0187 (3121, 2739) | -0.0064±0.0183 (3121, 2739) | -0.0070±0.0176 (3121, 2739) |
| split | W | 40late | -0.0085±0.0206 (3121, 2514) | -0.0081±0.0202 (3121, 2514) | -0.0092±0.0198 (3121, 2514) | -0.0095±0.0190 (3121, 2514) |
| split | W | 20x5 | -0.0055±0.0209 (3121, 2577) | -0.0051±0.0205 (3121, 2577) | -0.0066±0.0200 (3121, 2577) | -0.0071±0.0192 (3121, 2577) |
| split | W | 17x5_15 | -0.0015±0.0186 (3121, 2681) | -0.0012±0.0182 (3121, 2681) | -0.0031±0.0177 (3121, 2681) | -0.0038±0.0169 (3121, 2681) |
| split | W | 35_60 | -0.0087±0.0117 (3121, 1979) | -0.0084±0.0114 (3121, 1979) | -0.0087±0.0113 (3121, 1979) | -0.0087±0.0109 (3121, 1979) |
| split | W | 40_30 | -0.0099±0.0108 (3121, 1932) | -0.0095±0.0106 (3121, 1932) | -0.0099±0.0105 (3121, 1932) | -0.0098±0.0102 (3121, 1932) |
| split | W | late60 | -0.0147±0.0175 (3121, 1934) | -0.0142±0.0172 (3121, 1934) | -0.0147±0.0169 (3121, 1934) | -0.0147±0.0162 (3121, 1934) |
| split | W | 35_30_30 | -0.0050±0.0131 (3121, 2287) | -0.0048±0.0128 (3121, 2287) | -0.0053±0.0127 (3121, 2287) | -0.0055±0.0122 (3121, 2287) |
| split | C | flip | -0.0105±0.0253 (223, 131) | -0.0104±0.0246 (223, 131) | -0.0105±0.0241 (223, 131) | -0.0104±0.0230 (223, 131) |
| split | C | hold5 | -0.0304±0.0353 (223, 128) | -0.0300±0.0347 (223, 128) | -0.0294±0.0337 (223, 128) | -0.0284±0.0322 (223, 128) |
| split | C | hold6 | -0.0238±0.0323 (223, 122) | -0.0235±0.0317 (223, 122) | -0.0231±0.0309 (223, 122) | -0.0223±0.0295 (223, 122) |
| split | C | hold7 | -0.0242±0.0366 (223, 121) | -0.0238±0.0359 (223, 121) | -0.0235±0.0350 (223, 121) | -0.0227±0.0335 (223, 121) |
| split | C | quick35_t0 | -0.0140±0.0292 (223, 117) | -0.0139±0.0288 (223, 117) | -0.0136±0.0280 (223, 117) | -0.0132±0.0270 (223, 117) |
| split | C | quick40_t0 | -0.0100±0.0254 (223, 116) | -0.0101±0.0251 (223, 116) | -0.0098±0.0244 (223, 116) | -0.0095±0.0235 (223, 116) |
| split | C | quick35_t1 | -0.0181±0.0360 (223, 165) | -0.0179±0.0355 (223, 165) | -0.0179±0.0344 (223, 165) | -0.0176±0.0330 (223, 165) |
| split | C | quick40_t1 | -0.0192±0.0331 (223, 164) | -0.0191±0.0327 (223, 164) | -0.0190±0.0317 (223, 164) | -0.0187±0.0303 (223, 164) |
| split | C | dump_twap | -0.0130±0.0244 (223, 127) | -0.0126±0.0236 (223, 126) | -0.0131±0.0233 (223, 127) | -0.0141±0.0236 (223, 127) |
| split | C | dump_h30 | -0.0103±0.0188 (223, 122) | -0.0106±0.0188 (223, 122) | -0.0103±0.0180 (223, 122) | -0.0118±0.0192 (223, 122) |
| split | C | twap | -0.0063±0.0296 (223, 186) | -0.0064±0.0292 (223, 186) | -0.0075±0.0281 (223, 186) | -0.0079±0.0268 (223, 186) |
| split | C | 40late | -0.0162±0.0351 (223, 160) | -0.0160±0.0346 (223, 160) | -0.0164±0.0334 (223, 160) | -0.0162±0.0320 (223, 160) |
| split | C | 20x5 | -0.0042±0.0275 (223, 175) | -0.0043±0.0272 (223, 175) | -0.0052±0.0262 (223, 175) | -0.0055±0.0252 (223, 175) |
| split | C | 17x5_15 | -0.0012±0.0196 (223, 183) | -0.0013±0.0194 (223, 183) | -0.0026±0.0186 (223, 183) | -0.0031±0.0178 (223, 183) |
| split | C | 35_60 | -0.0095±0.0252 (223, 143) | -0.0096±0.0249 (223, 143) | -0.0095±0.0242 (223, 143) | -0.0093±0.0232 (223, 143) |
| split | C | 40_30 | -0.0058±0.0159 (223, 138) | -0.0058±0.0158 (223, 138) | -0.0059±0.0153 (223, 138) | -0.0059±0.0148 (223, 138) |
| split | C | late60 | -0.0147±0.0347 (223, 137) | -0.0147±0.0344 (223, 137) | -0.0146±0.0331 (223, 137) | -0.0143±0.0316 (223, 137) |
| split | C | 35_30_30 | -0.0045±0.0147 (223, 157) | -0.0045±0.0146 (223, 157) | -0.0048±0.0141 (223, 157) | -0.0049±0.0136 (223, 157) |

## Base-level tie sets (which exit families are indistinguishable on P&L/SOL, faithful, 1 SOL, position 1)

Conservative unpaired 2-SE tie set (two-way clustered) on the **base** P&L/SOL and on the **base+skip (all-wallet, since, uncapped)** P&L/SOL. The set is the honest reading of the row; no member is named a winner. Families with n < 30 are left out.

- **deployed · lane W** — base: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means +0.0793 … +0.0993; base+skip: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means +0.0769 … +0.0884.
- **deployed · lane C** — base: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means +0.0495 … +0.0992; base+skip: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means +0.0312 … +0.0554.
- **deployed_2h · lane W** — base: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means +0.0699 … +0.0933; base+skip: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means +0.0626 … +0.0785.
- **deployed_2h · lane C** — base: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means +0.0301 … +0.0784; base+skip: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means +0.0175 … +0.0545.
- **split · lane W** — base: tie set {flip, hold5, hold6, hold7, quick40_t1} of 18, means +0.0139 … +0.0272; base+skip: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means -0.0101 … +0.0174.
- **split · lane C** — base: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, 40late, 35_60, late60} of 18, means -0.0006 … +0.0330; base+skip: tie set {flip, hold5, hold6, hold7, quick35_t0, quick40_t0, quick35_t1, quick40_t1, dump_twap, dump_h30, twap, 40late, 20x5, 17x5_15, 35_60, 40_30, late60, 35_30_30} of 18, means -0.0225 … +0.0186.

## Data facts, deviations from the task spec, and interpretation choices

- **Holder-reward coins are 33,278 of 174,255 row lines (19.1%)** in this window and are excluded as the spec asks; non-pump venues are 72,861 (41.8%). The in-scope share is far below the raw row count.
- **The uncapped since-window arm is mostly the 90-slot clamp on multi-chunk ladders** (see the summary's censored shares and the `cens` column). The `slot` window is the arm that isolates "buying has faded this slot"; cap 1 with either window isolates one deferral.
- **The dump-or-hold checkpoint is decided at T+5 and never deferred**; only its 100% sale passes through the overlay (which then re-checks at T+6, T+7, …). A passed checkpoint is not a landed chunk: the next sale (T+10 on `dump_twap`, T+19 on `dump_h30`) is the ladder's *first* chunk, anchored on `price_end_{k−1}` with flow since the fill, like every other family's first chunk. The bounded-test build deferred the verdict itself and could sell everything at T+6 where the base laddered — an early sale the overlay must never make (`exit_engine.rs:1474` invariant); that is fixed here.
- **The first chunk's price reference is held while it is deferred** (`price_end` at the slot before it first came due; `exit_engine.rs:665-672`). For the plain holds this makes "≥ 1.10× the slot-0 close" a hold condition for as long as the price stays there.
- **A T+0 quick chunk is never skipped**: there is no slot −1 to anchor on and slot 0's flow vectors include trades ahead of our fill (`exit_engine.rs:786-797`: the replay reports nothing at k = 0).
- **Base schedules are the blueprint's p50 offsets, half slots rounded half up** (`exit_classes.*.offsets_p50`, `schedule_after_quick_chunk`, `timeout.final_chunk_p50_p90_max`): TWAP 10/19/28/39/49/58; 40late 7/13/19/28 (18.5 → 19; the blueprint's final 28 is also the timeout block's p50 for 40/20/20/20, whereas `ANALYSIS_REPORT.md:205`'s "+7,+6,+5,+5" would give 23 — gap medians do not add to the median of the sum; the blueprint's offset is used as the spec says); 20x5 13/20/29/35/42 (28.5 → 29, 41.5 → 42 = the timeout block's 42); 17x5+15 18/27/35/43/51/60; 35/rest → 0/10, 40/rest → 0/11, 35/60/rest → 0/11/19, 40/30/rest → 0/14/22, 60/rest → 11/16 (15.5 → 16), 35/30/30/rest → 0/19/29/39 (the `hold_then_30_30_rest` offsets). The target's clock is +8 chained with jitter; the p50 gaps of 9–11 embed his skips, so the base already carries some of his holding.
- **The dump checkpoint's continuation is our pairing.** The blueprint documents the T+5/6 dump-or-hold rule and, separately, the schedules that exist; it does not say which schedule follows a passed checkpoint. `dump_twap` (TWAP) and `dump_h30` (hold-then-30/30/rest at 19/29/39) are both reported. The checkpoint reads the live price / entry (< 1.14) and `positions[P].F5_lam` (< 2 SOL, non-affiliated, the reference simulator's `f5_lam`).
- **Chunk arithmetic is the target's** (`unit = R // 100`, chunk = `unit × P`), not the reference simulator's `int(t_us × frac)` (`curve.rs:1689`); the two differ by < 100 raw token units per chunk. The refcheck's ladder comparison uses the reference's sizing, so it gates the carried-position arithmetic, not the chunk rounding.
- **Protection (ours) from slot 1**: the engine's replay reports nothing sold in the fill slot (`exit_engine.rs:786-797` `slot_obs` `after_fill`, `:641-643`), because the row's slot-0 vectors cover the whole trigger slot including sells ahead of our fill. A lead/creator sell between the trigger and our fill in slot 0 is therefore ignored by this variant.
- **Two clocks in the recorder**: rows rotate on their own schedule and tails on theirs, so the measure pass ingests every rows file before any tails file rather than merging by timestamp.
- **The follow list is rewritten by the scorer during the run**; the scan embeds the snapshot it used in `scan.json`, and the measure pass reads only that snapshot.
- **Split universe**: the median is computed over the in-scope joinable rows of the files passed (DAY5_EXECUTION_PLAN.md C trap 2), and membership counts distinct mints (trap 1). The split universe's second-half window is the same as `deployed_2h`'s.
- `skip rate` counts chunks postponed at least once over chunks that came due (a passed checkpoint is not a chunk); `disc` counts trades whose sale list (slot, tokens) differs between the two arms; `cens` counts trades in which any deferral or chunk was cut to slot 90; `postc` counts trades with a sale at or after the completion slot in either arm.

## Review findings: what was verified against the sources, and what changed in v2

Every finding was re-checked against the file and line it cites before anything was changed. "Confirmed" means the cited code says what the finding says.

| # | Finding (lens, severity) | Verdict | Evidence checked | What v2 does |
|---|---|---|---|---|
| 1 | Completion gate is not the reference's convention and biases the skip arm on the strongest trades (arithmetic, major) | **Confirmed** | `curve.rs:1660-1663` `Position::sell` refuses a sale only when `live()` is `None`; `study_v3.py:388-395` the same; `tail.rs:326-330` holds `vs_end_k`/`vt_end_k`/`price_end_k` at the final state after `complete_slot`. Data: the first tails file has 21 of 6,391 pump tails with a `complete_slot`; the sampled ones completed at k = 0 with reserves 115.005 SOL / 279.9 M tokens — priceable, so the reference sells there while the v1 gate booked −1.0011 on every arm. The full pass has 1,056 such tails. | Gate removed; a post-completion sale is priced on the frozen reserves as the reference does. The strict convention is kept as `diff strict` beside every `diff`, with `postc` = trades it touches, and its bias direction is stated. |
| 2 | The refcheck establishes agreement only at r5 resolution and only for single-sale policies (arithmetic, minor) | **Confirmed** | `recorder.rs:1150` `r5`; v1 compared flip/hold5/hold10/oracle only. | The refcheck now also reproduces the row's stored multi-sale `ladder` (`study_v3.py:500-552`, reference `int(t_us × frac)` sizing) through this script's `live()`/sell arithmetic: 18,000 comparisons, 3,600 ladder (513 with ≥ 2 sales), **0 mismatches**. Identity beyond r5 rests on the reviewer's `review_carry_check.py` (bit-exact vs `study_v3.simulate`), whose arithmetic this build did not change. |
| 3 | The all-wallet flow arm decides on the micro-SOL grid (arithmetic, minor) | **Confirmed** | `recorder.rs:1156` `sol6`, `:1291-1292`; `tail.rs:275-301`; no `buys_all_lam_k` on the row (`recorder.rs:1883`); the live engine reads the same grid (`exit_engine.rs` header). | Stated in the biases; the exact `net_lam_k` arm is reported beside it. |
| 4 | The price test is the only float comparison on a decision boundary (arithmetic, minor) | **Confirmed** | `curve.rs:259-265` `price = vs / vt`; `curve.rs:1432`, `tail.rs:242`. | Integer form `10·vs_k·vt_ref ≥ 11·vs_ref·vt_k`; `invariant_check.json` agrees with the float form on 200,000 random draws away from ties. |
| 5 | Chunk sizing is the blueprint's, not the simulator's (arithmetic, minor) | Confirmed as a design choice | blueprint `chunk_arithmetic`; `curve.rs:1688-1690`; < 100 raw units apart. | No change; stated. |
| 6 | "Protected from slot 1" was not established by the citation (arithmetic, minor) | **Confirmed** (citation) | `exit_engine.rs:786-797` `slot_obs` `after_fill` zeroes k = 0 lead/creator sells; `:641-643`. | Citation corrected; the choice and what it ignores are stated. |
| 7 | The overlay on the dump checkpoint made the skip arm sell EARLIER than the base (schedule, major) | **Confirmed** | v1 `:374-400` deferred the verdict and re-evaluated it at the deferred slot; the reviewer's synthetic scenario dumped 100% at T+6 while the base laddered from T+10; `exit_engine.rs:1474` asserts `sold_through(skip) ≤ sold_through(base)`; blueprint: "there is never an early sell". | Verdict decided at T+5, never deferred; only a dump verdict's sale passes through the overlay; a passed checkpoint is not a chunk. `invariant_check.json`: the scenario no longer sells early on any arm; 129,600 randomized family × protection × arm replays with 0 early sales, all fully sold by 90. |
| 8 | The uncapped since-landed arm is hold-to-90 on most ladder trades; no arm had the engine's per-slot window (schedule, major) | **Confirmed** | v1 tables: deployed-W twap 81/96 censored; `exit_engine.rs:236-244` `FlowWindow::Slot` ("Pre-registered for H2") beside `SinceLastChunk`; `:675-679`. | A `flow_window` axis (`since`, `slot`) × flow arm × cap; the summary states the censored shares and names the slot arm as the literal "until the buying fades". |
| 9 | SEs clustered on mint only; the wallet is the other, more concentrated cluster (schedule, major) | **Confirmed** | `DAY5_EXECUTION_PLAN.md:96` prescribes two-way; v1 subset split-W 40 rows / 27 mints / 6 wallets. | Three cluster levels (mint, wallet/creator, pair); the two-way CR1 SE drives every flag and tie set; both one-way SEs printed. |
| 10 | Circular and split universes compared on different row sets (schedule, minor) | **Confirmed** | v1 `:896-904`. | `deployed_2h` universe added and shown side by side. |
| 11 | A passed dump checkpoint was treated as a landed chunk (schedule, minor) | **Confirmed** | v1 `:395-407`. | A passed checkpoint anchors nothing and resets no window. |
| 12 | Half-slot p50 offsets rounded inconsistently; 40late's final differs between sources (schedule, minor) | **Confirmed** | blueprint `late60` [11, 15.5], `40late` [7, 13, 18.5, 28], `20x5` [13, 20, 28.5, 35, 41.5], timeout finals 42 / 28; `ANALYSIS_REPORT.md:205` "+7,+6,+5,+5". | Round half up everywhere: late60 11/16, 40late 7/13/19/28, 20x5 13/20/29/35/42; 23-vs-28 named; the blueprint's offset used as the spec says. |
| 13 | The multi-sale carry was not cross-checked (schedule, minor) | **Confirmed** (= #2) | as #2 | as #2. |
| 14 | Tie sets named a leader; no `conf` tier; sd / share-positive not printed (schedule, minor) | **Confirmed** | v1 `:1264-1265`, `:898-903`, `:1009`, `:1041`. | No leader named (set + mean range); `conf` tier everywhere; `d sd` and `share+` columns. |

Found while building v2, not in the review: (a) the first full-pass launch selected rows files with a shell glob that skipped `triggers_20260913T145920Z.jsonl.gz` (the first hour with tails); it was stopped before any output and relaunched with a name comparison (`full.log` lists the files); (b) the scorer rotates the live `.jsonl` into `.jsonl.gz` between phases, so the reader falls back to the gzipped name and counts a truncated final line instead of failing.

## Reference checks that gate the arithmetic

- `refcheck.json`: 400 in-scope rows × positions 0/1/2 × sizes 1/2/3 × {flip, hold5, hold10, oracle, ladder} = 18,000 comparisons against the row's own `sim` block, **0 mismatches**, max |diff| 0.0 after the recorder's `r5` rounding (`recorder.rs:1150`, 1e-5 SOL per SOL). Per policy: flip 3600, hold10 3600, hold5 3600, ladder 3600, oracle 3600. Ladder cases with ≥ 2 sales: 513 — the multi-sale carry (`out_gross`, `vt = K // vs_live`, one tip per sell) is gated at the stored resolution.
- `invariant_check.json` (synthetic, no data): for every family × protection × arm the skip arm never sells more than the base through any slot, both arms sell everything by slot 90, and the base equals the arm with the overlay switched off.

## What this does not show

- It does not show the skip rule's value on the target's own trades: the rule is replayed on *our* follow list's trades, with the target's schedules as fixed clocks, not his adaptive checkpoints.
- It does not separate a real momentum effect from post-impact mean reversion: the skip fires on slots where the price just rose or buying was just positive, so the comparison inherits whatever reversion those slots carry.
- It does not cover the rows without tails (broken, voided, restart-lost, hibernation) — a selection on unobserved later slots, not noise.
- It does not model landing later than the fire slot, partial fills, or selling after migration (a post-completion sale is valued at the completion price; `diff_strict` values it at zero).
- It says nothing about the *live* engine: this list of arms was not pre-registered (`PRE_REGISTRATION.md` §5.7), so any positive cell is a hypothesis for the next recording, not an adoption.
- With 18 families × 12 arms × 2 protections × 3 sizes × 2 positions × 3 universes, best-of-N noise is large: read tie sets and the sign consistency across arms and universes, never a single best cell. The deployed universe is in-sample by construction.

## Definitions used

- Entry: `s_net = int(size·1e9 / 1.0125)`, tokens `t = vt − vs·vt // (vs + s_net) − 1` on `positions[P].vs/vt` (`curve.rs:1612-1633`, `study_v3.py:365-370`).
- Sale at slot k: live reserves `vs' = vs_end_k + s_net − Σgross`, `vt' = vs_end_k·vt_end_k // vs'`; `gross = vs' − vs'·vt' // (vt' + amt)`; proceeds `gross·(1−0.0125)/1e9` (`curve.rs:1644-1680`, `study_v3.py:376-401`). P&L = proceeds − (size + 0.0011 + 0.000005 + n_sells·(0.001 + 0.000005)) (`curve.rs:1692-1695`). No sale only when `vs' ≤ 0` or `vt' = 0` (the reference's rule).
- Chunk: `unit = t // 100`, chunk = `unit × P`; last chunk sells the remainder (blueprint `exit_engine.chunk_arithmetic`).
- Skip: at the due slot k, postpone when `10·vs_k·vt_ref ≥ 11·vs_ref·vt_k` (price ≥ 1.10 × ref) or the window's net flow `> 0`; ref = the slot the previous chunk landed (first chunk: slot k−1 at first evaluation, held while deferred; none at T+0). Flow: `all` = `Σ(buys_all_k − sells_all_k)` in micro-SOL, `net` = `Σ net_lam_k`; window `since` = slots (landed+1 .. k), `slot` = slot k. Tick: 1 on single-sale bases and the T+5 checkpoint's dump sale; on ladders the gap to the next chunk (last: from its predecessor). Later chunks are re-based on the actual landing slot. Clamp 90.
- Dump checkpoint (T+5): sell all if live price / entry < 1.14 or `positions[P].F5_lam` < 2 SOL (`curve.rs:1823-1829` uses 1.13 / 2 SOL; blueprint range 1.13–1.15 / 1.9–2.6). Decided on time; the sale may be deferred.
- Protection (ours): sell all at the first slot k ≥ 1 with `lead_sell_lam_k ≥ 0.5 SOL` or `creator_sell_lam_k ≥ 0.5 SOL` (`exit_engine.rs:300-318` Protect, `:786-797`, `curve.rs:139`).
- Clustered SE: CR1 at each level, `sqrt(G/(G−1) · Σ_g (S_g − n_g μ)²) / n`; two-way = mint + wallet − (mint × wallet) pair.
