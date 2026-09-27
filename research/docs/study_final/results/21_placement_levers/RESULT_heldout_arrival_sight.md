# 21e — held-out selection, the arrival curve, and the pre-execution-sight check

Rows read 525,642. Hypotheses and thresholds are declared in the script's docstring, written before the run. 1 SOL; SE = CR1 by coin. Target's decoded range 446744662–447600554 covers 37,987 of the hot lane-W rows used in A (outside it he cannot be removed as a rival).

## A. Does a lead's first-half contention predict its second-half edge? (target removed as a rival)

### terciles of the first-half share of triggers with ≥ 2 rivals

| tercile | leads | first-half range | second-half position-1 flip | second-half position-2 flip (rows with a rival) | 2nd-half triggers | first by arrival at gap 64 / 175 |
|---|---|---|---|---|---|---|
| low | 121 | 0.00 – 0.62 | +0.0376 ± 0.0024 (n 3,246) | +0.0210 ± 0.0025 (n 2,091) | 3,246 | 0.72 / 0.59 |
| mid | 121 | 0.62 – 0.80 | +0.1174 ± 0.0038 (n 3,283) | +0.0620 ± 0.0035 (n 2,771) | 3,283 | 0.46 / 0.32 |
| high | 121 | 0.80 – 1.00 | +0.1658 ± 0.0050 (n 3,524) | +0.1168 ± 0.0046 (n 3,136) | 3,524 | 0.38 / 0.24 |

high − low second-half position-1 edge: +0.1283 ± 0.0056 (z +22.9)

### terciles of the first-half fastest-rival index gap p50 (low = fast crowd)

| tercile | leads | first-half range | second-half position-1 flip | second-half position-2 flip (rows with a rival) | 2nd-half triggers | first by arrival at gap 64 / 175 |
|---|---|---|---|---|---|---|
| low | 118 | 2.00 – 10.00 | +0.1331 ± 0.0055 (n 3,539) | +0.1023 ± 0.0051 (n 3,103) | 3,539 | 0.27 / 0.21 |
| mid | 118 | 10.00 – 75.00 | +0.1347 ± 0.0038 (n 3,279) | +0.0727 ± 0.0034 (n 2,777) | 3,279 | 0.47 / 0.32 |
| high | 119 | 76.00 – 346.00 | +0.0566 ± 0.0029 (n 3,163) | +0.0302 ± 0.0026 (n 2,089) | 3,163 | 0.82 / 0.62 |

high − low second-half position-1 edge: -0.0765 ± 0.0062 (z -12.4)

Persistence (Spearman, first half vs second half): share with ≥ 2 rivals +0.55 over 363 leads; fastest-rival p50 0.75 over 355 leads.

## B. The arrival curve: value per send if our copy lands at index gap X behind the lead (inside its slot)

| population | half | X | first by arrival | edge of those fills | EV per send, guarded (position 1 only) | EV per send, unguarded |
|---|---|---|---|---|---|---|
| C | both | 0 | 1.00 | +0.0219 ± 0.0009 | +0.0196 ± 0.0009 | +0.0196 ± 0.0009 |
| C | both | 5 | 0.99 | +0.0199 ± 0.0009 | +0.0175 ± 0.0009 | +0.0178 ± 0.0009 |
| C | both | 10 | 0.99 | +0.0194 ± 0.0009 | +0.0169 ± 0.0009 | +0.0173 ± 0.0009 |
| C | both | 20 | 0.99 | +0.0186 ± 0.0008 | +0.0161 ± 0.0008 | +0.0165 ± 0.0008 |
| C | both | 35 | 0.98 | +0.0175 ± 0.0008 | +0.0148 ± 0.0008 | +0.0152 ± 0.0008 |
| C | both | 64 | 0.95 | +0.0152 ± 0.0008 | +0.0122 ± 0.0008 | +0.0126 ± 0.0008 |
| C | both | 113 | 0.91 | +0.0125 ± 0.0008 | +0.0091 ± 0.0008 | +0.0093 ± 0.0008 |
| C | both | 175 | 0.87 | +0.0097 ± 0.0008 | +0.0062 ± 0.0007 | +0.0062 ± 0.0008 |
| C | both | 300 | 0.82 | +0.0060 ± 0.0008 | +0.0027 ± 0.0007 | +0.0022 ± 0.0008 |
| C | first | 0 | 1.00 | +0.0153 ± 0.0012 | +0.0130 ± 0.0012 | +0.0130 ± 0.0012 |
| C | first | 5 | 0.99 | +0.0123 ± 0.0011 | +0.0100 ± 0.0011 | +0.0102 ± 0.0011 |
| C | first | 10 | 0.99 | +0.0117 ± 0.0011 | +0.0093 ± 0.0011 | +0.0097 ± 0.0011 |
| C | first | 20 | 0.99 | +0.0113 ± 0.0011 | +0.0088 ± 0.0010 | +0.0089 ± 0.0011 |
| C | first | 35 | 0.97 | +0.0099 ± 0.0011 | +0.0074 ± 0.0010 | +0.0076 ± 0.0010 |
| C | first | 64 | 0.94 | +0.0075 ± 0.0010 | +0.0048 ± 0.0010 | +0.0050 ± 0.0010 |
| C | first | 113 | 0.90 | +0.0046 ± 0.0010 | +0.0019 ± 0.0009 | +0.0016 ± 0.0010 |
| C | first | 175 | 0.86 | +0.0022 ± 0.0010 | -0.0003 ± 0.0009 | -0.0012 ± 0.0010 |
| C | first | 300 | 0.81 | -0.0004 ± 0.0009 | -0.0026 ± 0.0008 | -0.0044 ± 0.0009 |
| C | second | 0 | 1.00 | +0.0301 ± 0.0014 | +0.0278 ± 0.0014 | +0.0278 ± 0.0014 |
| C | second | 5 | 1.00 | +0.0293 ± 0.0014 | +0.0268 ± 0.0014 | +0.0272 ± 0.0014 |
| C | second | 10 | 0.99 | +0.0288 ± 0.0014 | +0.0264 ± 0.0014 | +0.0267 ± 0.0014 |
| C | second | 20 | 0.99 | +0.0277 ± 0.0014 | +0.0251 ± 0.0014 | +0.0258 ± 0.0014 |
| C | second | 35 | 0.98 | +0.0267 ± 0.0014 | +0.0239 ± 0.0013 | +0.0246 ± 0.0014 |
| C | second | 64 | 0.96 | +0.0247 ± 0.0014 | +0.0213 ± 0.0013 | +0.0221 ± 0.0013 |
| C | second | 113 | 0.92 | +0.0220 ± 0.0014 | +0.0179 ± 0.0013 | +0.0188 ± 0.0013 |
| C | second | 175 | 0.88 | +0.0188 ± 0.0014 | +0.0143 ± 0.0012 | +0.0153 ± 0.0013 |
| C | second | 300 | 0.82 | +0.0139 ± 0.0013 | +0.0092 ± 0.0011 | +0.0103 ± 0.0013 |
| W hot | both | 0 | 1.00 | +0.0890 ± 0.0013 | +0.0867 ± 0.0013 | +0.0867 ± 0.0013 |
| W hot | both | 5 | 0.82 | +0.0738 ± 0.0012 | +0.0586 ± 0.0010 | +0.0739 ± 0.0013 |
| W hot | both | 10 | 0.74 | +0.0640 ± 0.0011 | +0.0449 ± 0.0008 | +0.0623 ± 0.0011 |
| W hot | both | 20 | 0.68 | +0.0570 ± 0.0011 | +0.0365 ± 0.0007 | +0.0522 ± 0.0010 |
| W hot | both | 35 | 0.63 | +0.0511 ± 0.0011 | +0.0300 ± 0.0007 | +0.0444 ± 0.0009 |
| W hot | both | 64 | 0.56 | +0.0442 ± 0.0011 | +0.0228 ± 0.0006 | +0.0342 ± 0.0009 |
| W hot | both | 113 | 0.49 | +0.0359 ± 0.0011 | +0.0154 ± 0.0005 | +0.0221 ± 0.0008 |
| W hot | both | 175 | 0.43 | +0.0297 ± 0.0011 | +0.0107 ± 0.0005 | +0.0133 ± 0.0008 |
| W hot | both | 300 | 0.36 | +0.0216 ± 0.0012 | +0.0057 ± 0.0004 | +0.0034 ± 0.0007 |
| W hot | first | 0 | 1.00 | +0.0876 ± 0.0021 | +0.0853 ± 0.0021 | +0.0853 ± 0.0021 |
| W hot | first | 5 | 0.84 | +0.0706 ± 0.0017 | +0.0569 ± 0.0014 | +0.0714 ± 0.0019 |
| W hot | first | 10 | 0.76 | +0.0619 ± 0.0016 | +0.0448 ± 0.0012 | +0.0606 ± 0.0017 |
| W hot | first | 20 | 0.70 | +0.0551 ± 0.0015 | +0.0366 ± 0.0011 | +0.0513 ± 0.0015 |
| W hot | first | 35 | 0.65 | +0.0495 ± 0.0016 | +0.0299 ± 0.0010 | +0.0432 ± 0.0014 |
| W hot | first | 64 | 0.57 | +0.0426 ± 0.0016 | +0.0223 ± 0.0009 | +0.0318 ± 0.0013 |
| W hot | first | 113 | 0.49 | +0.0337 ± 0.0015 | +0.0144 ± 0.0008 | +0.0189 ± 0.0012 |
| W hot | first | 175 | 0.43 | +0.0283 ± 0.0016 | +0.0102 ± 0.0007 | +0.0107 ± 0.0011 |
| W hot | first | 300 | 0.36 | +0.0215 ± 0.0017 | +0.0057 ± 0.0006 | +0.0017 ± 0.0011 |
| W hot | second | 0 | 1.00 | +0.0901 ± 0.0017 | +0.0878 ± 0.0017 | +0.0878 ± 0.0017 |
| W hot | second | 5 | 0.81 | +0.0765 ± 0.0017 | +0.0600 ± 0.0014 | +0.0759 ± 0.0017 |
| W hot | second | 10 | 0.72 | +0.0657 ± 0.0016 | +0.0450 ± 0.0011 | +0.0637 ± 0.0015 |
| W hot | second | 20 | 0.66 | +0.0586 ± 0.0015 | +0.0365 ± 0.0010 | +0.0528 ± 0.0013 |
| W hot | second | 35 | 0.61 | +0.0524 ± 0.0015 | +0.0301 ± 0.0009 | +0.0455 ± 0.0013 |
| W hot | second | 64 | 0.56 | +0.0455 ± 0.0015 | +0.0232 ± 0.0008 | +0.0361 ± 0.0012 |
| W hot | second | 113 | 0.48 | +0.0378 ± 0.0015 | +0.0163 ± 0.0007 | +0.0247 ± 0.0011 |
| W hot | second | 175 | 0.42 | +0.0308 ± 0.0016 | +0.0111 ± 0.0007 | +0.0154 ± 0.0010 |
| W hot | second | 300 | 0.35 | +0.0217 ± 0.0016 | +0.0057 ± 0.0006 | +0.0048 ± 0.0010 |

## C. His guarded copies against the lead's recorded buy

| his copy | where the lead's buy was | n |
|---|---|---|
| 2801 not-bought-yet | lead bought in an EARLIER slot | 8 |
| 2801 not-bought-yet | no recorded buy by the lead within 5 slots | 8 |
| 2801 not-bought-yet | same slot, lead AFTER his copy (copy entered first) | 31 |
| 2801 not-bought-yet | same slot, lead BEFORE his copy | 20 |
| 481 slippage | lead bought in an EARLIER slot | 409 |
| 481 slippage | no recorded buy by the lead within 5 slots | 99 |
| 481 slippage | same slot, lead BEFORE his copy | 583 |
| landed | lead bought in an EARLIER slot | 3 |
| landed | no recorded buy by the lead within 5 slots | 4 |
| landed | same slot, lead BEFORE his copy | 5 |
