# H3–H5 — do the v3 gates still hold?

Descriptive confirmations (section 3); none may change the engine on its own. A confirmation passes when the sign matches v3 and v3's point estimate sits inside the 2-clustered-SE interval. 1 SOL at fill position 1, pump.fun SOL curves, holder-reward rows out.

## whole window (lane C rows 38,295, lane W ≥2 SOL rows 32,061)

- **H3a** lane C good, rows with G < 0.5 SOL (62% of good rows): hold5 − flip = +0.0279 ± 0.0040 (n 5560, creators 1393); v3 +0.030; passes = True
- **H3b** the blanket G rule minus hold5 on every good row: -0.0172 ± 0.0025 (n 9006, discordant 3608); v3 −0.019; passes = True
- hold6 − hold5 on good (information): -0.0022 ± 0.0011 (n 9006)
- **H4** creator class, flip at position 1:

| class | mean/SOL | ± SE | win | n | creators | v3 | passes |
|---|---|---|---|---|---|---|---|
| good | +0.0424 | 0.0034 | 0.54 | 9006 | 1678 | +0.1117 | False |
| bad | -0.0188 | 0.0009 | 0.08 | 12499 | 3148 | -0.0161 | False |
| mid | +0.0008 | 0.0029 | 0.33 | 1547 | 416 | +0.0321 | None |
| unknown | +0.0108 | 0.0011 | 0.25 | 15243 | 15140 | +0.0420 | None |

- **H5** hot − cold within (quiet × size) contexts, lane W ≥2 SOL: +0.1248 ± 0.0060 (hot 3880, cold 28181, mints 6477); v3 +0.07 to +0.12; sign and v3 midpoint inside 2 SE = False; interval overlaps the v3 range = True
  - hot mean flip +0.1299 ± 0.0070 (n 3880)
  - cold mean flip +0.0052 ± 0.0014 (n 28181)

## derive (s < median) (lane C rows 21,203, lane W ≥2 SOL rows 15,564)

- **H3a** lane C good, rows with G < 0.5 SOL (61% of good rows): hold5 − flip = +0.0167 ± 0.0042 (n 2736, creators 795); v3 +0.030; passes = False
- **H3b** the blanket G rule minus hold5 on every good row: -0.0102 ± 0.0026 (n 4469, discordant 1914); v3 −0.019; passes = False
- hold6 − hold5 on good (information): -0.0043 ± 0.0014 (n 4469)
- **H4** creator class, flip at position 1:

| class | mean/SOL | ± SE | win | n | creators | v3 | passes |
|---|---|---|---|---|---|---|---|
| good | +0.0439 | 0.0042 | 0.55 | 4469 | 985 | +0.1117 | False |
| bad | -0.0200 | 0.0010 | 0.07 | 7405 | 1936 | -0.0161 | False |
| mid | +0.0051 | 0.0043 | 0.37 | 944 | 228 | +0.0321 | None |
| unknown | +0.0097 | 0.0015 | 0.24 | 8385 | 8340 | +0.0420 | None |

- **H5** hot − cold within (quiet × size) contexts, lane W ≥2 SOL: +0.1149 ± 0.0084 (hot 1559, cold 14005, mints 3186); v3 +0.07 to +0.12; sign and v3 midpoint inside 2 SE = False; interval overlaps the v3 range = True
  - hot mean flip +0.1110 ± 0.0084 (n 1559)
  - cold mean flip -0.0019 ± 0.0012 (n 14005)

## confirm (s > median) (lane C rows 17,092, lane W ≥2 SOL rows 16,497)

- **H3a** lane C good, rows with G < 0.5 SOL (62% of good rows): hold5 − flip = +0.0387 ± 0.0061 (n 2824, creators 804); v3 +0.030; passes = True
- **H3b** the blanket G rule minus hold5 on every good row: -0.0241 ± 0.0039 (n 4537, discordant 1694); v3 −0.019; passes = True
- hold6 − hold5 on good (information): -0.0002 ± 0.0017 (n 4537)
- **H4** creator class, flip at position 1:

| class | mean/SOL | ± SE | win | n | creators | v3 | passes |
|---|---|---|---|---|---|---|---|
| good | +0.0410 | 0.0039 | 0.53 | 4537 | 990 | +0.1117 | False |
| bad | -0.0170 | 0.0013 | 0.09 | 5094 | 1606 | -0.0161 | True |
| mid | -0.0061 | 0.0019 | 0.26 | 603 | 211 | +0.0321 | None |
| unknown | +0.0121 | 0.0017 | 0.26 | 6858 | 6801 | +0.0420 | None |

- **H5** hot − cold within (quiet × size) contexts, lane W ≥2 SOL: +0.1306 ± 0.0082 (hot 2321, cold 14176, mints 3294); v3 +0.07 to +0.12; sign and v3 midpoint inside 2 SE = False; interval overlaps the v3 range = True
  - hot mean flip +0.1426 ± 0.0102 (n 2321)
  - cold mean flip +0.0122 ± 0.0025 (n 14176)

## clean period (lane C rows 19,512, lane W ≥2 SOL rows 14,321)

- **H3a** lane C good, rows with G < 0.5 SOL (61% of good rows): hold5 − flip = +0.0136 ± 0.0040 (n 2519, creators 748); v3 +0.030; passes = False
- **H3b** the blanket G rule minus hold5 on every good row: -0.0083 ± 0.0025 (n 4131, discordant 1793); v3 −0.019; passes = False
- hold6 − hold5 on good (information): -0.0054 ± 0.0013 (n 4131)
- **H4** creator class, flip at position 1:

| class | mean/SOL | ± SE | win | n | creators | v3 | passes |
|---|---|---|---|---|---|---|---|
| good | +0.0445 | 0.0042 | 0.56 | 4131 | 931 | +0.1117 | False |
| bad | -0.0202 | 0.0009 | 0.07 | 6926 | 1819 | -0.0161 | False |
| mid | +0.0049 | 0.0046 | 0.36 | 877 | 212 | +0.0321 | None |
| unknown | +0.0089 | 0.0016 | 0.24 | 7578 | 7536 | +0.0420 | None |

- **H5** hot − cold within (quiet × size) contexts, lane W ≥2 SOL: +0.1188 ± 0.0092 (hot 1393, cold 12928, mints 2866); v3 +0.07 to +0.12; sign and v3 midpoint inside 2 SE = False; interval overlaps the v3 range = True
  - hot mean flip +0.1130 ± 0.0089 (n 1393)
  - cold mean flip -0.0033 ± 0.0012 (n 12928)

## pre-v1 (lane C rows 24,176, lane W ≥2 SOL rows 17,650)

- **H3a** lane C good, rows with G < 0.5 SOL (62% of good rows): hold5 − flip = +0.0173 ± 0.0039 (n 3137, creators 892); v3 +0.030; passes = False
- **H3b** the blanket G rule minus hold5 on every good row: -0.0107 ± 0.0024 (n 5081, discordant 2148); v3 −0.019; passes = False
- hold6 − hold5 on good (information): -0.0036 ± 0.0013 (n 5081)
- **H4** creator class, flip at position 1:

| class | mean/SOL | ± SE | win | n | creators | v3 | passes |
|---|---|---|---|---|---|---|---|
| good | +0.0422 | 0.0039 | 0.55 | 5081 | 1108 | +0.1117 | False |
| bad | -0.0197 | 0.0010 | 0.07 | 8311 | 2170 | -0.0161 | False |
| mid | +0.0041 | 0.0040 | 0.36 | 1075 | 250 | +0.0321 | None |
| unknown | +0.0089 | 0.0014 | 0.23 | 9709 | 9654 | +0.0420 | None |

- **H5** hot − cold within (quiet × size) contexts, lane W ≥2 SOL: +0.1168 ± 0.0075 (hot 1815, cold 15835, mints 3651); v3 +0.07 to +0.12; sign and v3 midpoint inside 2 SE = False; interval overlaps the v3 range = True
  - hot mean flip +0.1138 ± 0.0075 (n 1815)
  - cold mean flip -0.0013 ± 0.0012 (n 15835)

