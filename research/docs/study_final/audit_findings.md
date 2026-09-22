# Self-audit: confirmed errors (17)

Found by 5 auditors + per-finding independent verification (23 agents).

## [1] fatal -> serious

**Area:** PRE_REGISTRATION.md v2 — §0, the statistical standard everything else cites

**File:** /home/mdghlas/hft_system_decoded/docs/study_final/PRE_REGISTRATION.md:34 (against lines 26, 189, 146)

**Claim:** §0 defines the tie-set width twice, with two different numbers, four lines apart. The bullet list says a tie set is read at 2 clustered SEs; the bolded sentence immediately after says one standard error is the tie-set width used for reporting. The rest of the document follows the 2-SE version, so the bolded sentence is the error — and it also misstates the source §0 claims to adopt verbatim.

**Evidence:** §0 bullet (line 26): "**A tie set is read at 2 clustered standard errors**, not 1." §0 line 34: "**One standard error is the tie-set width used for reporting. It is never an adoption bar.**" §5.4 (line 189): "**Tie sets at 2 clustered SEs**, reported as a set, never as an argmax." §3 (line 146): "the v3 point estimate lies inside its **2-clustered-SE interval**." The cited source is unambiguous the other way: `docs/study_v3/ratio_test.py:114` — "n_within_2se_cluster = how many of the other advice policies are NOT separated from the leader at two CLUSTERED standard errors of the PAIRED difference; that is the bar a leader has to clear to be called separated ... n_within_1se is the old one-iid-standard-error count, kept only for comparison."

**Fix:** Replace line 34 with a sentence that keeps the two roles distinct without redefining the width, e.g.: "The tie-set width is 2 clustered SEs (above). v3's older one-iid-SE count is kept only for comparison and is never an adoption bar — 1 SE cannot simultaneously fail to separate a v3 winner from its runner-up and suffice to put a rule into the live engine."

**Correct value:** The tie-set width is 2 clustered standard errors (per ratio_test.py:114 n_within_2se_cluster, and PRE_REGISTRATION.md lines 27/146/189). The 1-SE figure is v3's legacy one-iid-SE count (n_within_1se), kept only for comparison, and is neither the tie-set width nor an adoption bar.

**Verdict:** CONFIRMED, with one severity downgrade. All four quotes reproduce to the character.

PRE_REGISTRATION.md:27 (a bullet in "§0. The standard this study is held to", introduced by "It is adopted here verbatim"): "**A tie set is read at 2 clustered standard errors**, not 1." Seven lines later, line 34: "**One standard error is the tie-set width used for reporting. It is never an adoption bar.**" Those cannot both describe this study's reporting width. The rest of the document follows the 2-SE version: line 146 ("the v3 point estimate lies inside its 2-clustered-SE interval") and line 189 ("Tie sets at 2 clustered SEs, reported as a set, never as an argmax"), so line 34 is the defective sentence.

The cited source says the same as line 27, not line 34. ratio_test.py:114 (identical text at RATIO_TEST.md:2355): "n_within_2se_cluster = how many of the other advice policies are NOT separated from the leader at two CLUSTERED standard errors of the PAIRED difference; that is the bar a leader has to clear to be called separated ... n_within_1se is the old one-iid-standard-error count, kept only for comparison." RATIO_TEST.md:2383 applies it at "within 2 clustered standard errors of the argmax". So the source's tie-set width is 2 clustered SEs and 1 iid SE is a legacy comparison figure - never "the tie-set width".

Evidence beyond the auditor's, showing this is a half-applied fix: line 34 is a verbatim paste of the red team's own recommended wording. redteam_findings.md finding [1], Fix: "Add one sentence to §5 reconciling the two uses of 'one standard error': 1 SE is the tie-set width used for reporting in §3.3, and is explicitly NOT the adoption bar." That was written against v1, whose §3.3 imported v3's n_within_1se. v2 replaced the 1-SE tie set with RATIO_TEST.md's 2-clustered-SE tie set at line 27 but pasted the sentence in unchanged, and v2 has no §3.3 at all (§3 has no subsections) - so the clause is stale relative to its own document.

Charitable reading tested and rejected: "1 SE is the tie-set width" is true of v3 specifically (MATH_ENGINE_V3.md:99, 235, 336; EXIT_VARIANTS.md best_guard defines n_within_1se as policies "NOT separated from the winner at one standard error"), which makes line 35's "1 SE cannot ... fail to separate a v3 winner from its runner-up" correct. But line 34 carries no scope qualifier, is present tense, and sits inside the section defining this study's adopted standard directly under a bullet that says "not 1". The legitimate comparison role is already correctly stated at line 188 ("report the iid SE only where the two are being compared"), matching ratio_test.py's "se is printed only so the two can be compared" - so line 34 is redundant as well as contradictory.

Severity downgraded from fatal to serious: no downstream step computes at 1 SE. §3 (line 146), §5.4 (line 189) and §6's adopt bar (sign-flip permutation at family-wise alpha = 0.05, lines 210-217) all use the 2-SE/permutation standard, and §6/§7 (lines 215, 239) explicitly repudiate the 1-SE bar. No figure in the study changes. It stays serious because it is a self-contradicting definition in the section of a pre-registration that fixes the reporting standard - the document type where a live ambiguity can be exploited after the data lands by reporting a 1-SE tie set and citing line 34. The proposed fix is correct in substance.

---

## [2] fatal -> serious

**Area:** PRE_REGISTRATION.md v2 — §2, the primary estimator

**File:** /home/mdghlas/hft_system_decoded/docs/study_final/PRE_REGISTRATION.md:93 (against line 26)

**Claim:** H1's estimator says "CR1 clustered standard errors per §0" and then names a cluster unit §0 forbids: the row. §0 (and the source it adopts) cluster on the creator in lane C and the mint in lane W. The primary cell is lane C, where rows repeat within creators, so row-clustering is not CR1-on-creator and understates the SE on which every verdict in §6 turns.

**Evidence:** §2 line 93: "Estimator: the difference in mean forward log-return between the two conditions, with CR1 clustered standard errors per §0, pooled across `k` with **the row as the cluster unit**." §0 line 26: "Every paired difference carries a **CR1 standard error clustered on creator (lane C) or mint (lane W)**, and the clustered error is the one every tie, separation and verdict uses." `docs/study_v3/ratio_test.py:113`: "clustered on the MINT in lane W and on the CREATOR in lane C (lane C has one row per mint but repeat creators). se_cluster is the one every separation and tie decision in this file uses." `docs/study_v3/RATIO_TEST.md:5`: "lane C's 2,849 rows sit on 2,849 mints but only 1,170 creators (2.44 rows per creator)."

**Fix:** Change line 93 to: "...pooled across `k`, clustered on the creator (lane C) / mint (lane W) per §0; the row is the unit of observation, never the cluster unit." Cross-`k` dependence within a row is then absorbed by the creator/mint cluster, which is strictly wider.

**Correct value:** (n/a)

**Verdict:** CONFIRMED, with a severity downgrade from fatal to serious.

The contradiction reproduces exactly. PRE_REGISTRATION.md:92-93 defines the primary hypothesis's estimator as "with CR1 clustered standard errors per §0, pooled across `k` with the row as the cluster unit." The §0 it cites (lines 24-26) says: "Lane C rows cluster on the creator, lane W rows on the mint. Every paired difference carries a CR1 standard error clustered on creator (lane C) or mint (lane W), and the clustered error is the one every tie, separation and verdict uses." So line 93 invokes §0 by name and then names a cluster unit §0 does not permit.

The mandated unit is confirmed in code, not only prose. ratio_test.py:943,952 reads `mk, ck = r.get("m"), r.get("creator")` then `rec["g"] = cre_id[ck]  # one row per mint in lane C; the repeat unit is the creator`. ratio_test.json -> structural.clustering.lane_C is machine-measured as {rows: 2849, distinct_mints: 2849, distinct_creators: 1170, rows_per_creator: 2.44, cluster_used: "creator"}, matching RATIO_TEST.md:5.

The direction of the error is as claimed. In lane C rows nest inside creators (one row per mint, 2.44 rows per creator), so creator clusters are unions of row clusters and row-clustering is strictly narrower, understating the SE under positive within-creator correlation. §4 names the primary cell as lane C x class `good`, and SPEC.md:93 defines `good` as requiring "at least one prior launch," so repeat creators are structurally concentrated in the primary cell rather than diluted. Creator-clustering is implementable: `creator` is a live row key (verified against rows_v3.jsonl.gz) and SPEC.md §4.1 states keys are "added, never renamed" in schema v4.

Refutation angles tested and rejected: (1) "§0 is scoped to paired differences while H1 is a two-sample mean contrast" fails because line 93 explicitly says "per §0" and §5.3 says "Clustered SEs everywhere (§0)"; §0's first sentence is a claim about the data's dependence structure, not a pairing-only convention. (2) "The row might be the wider unit" fails on the nesting above. (3) "Qualified elsewhere" fails: grep for "cluster unit" returns exactly one hit in the whole project, line 93.

Severity lowered to serious because one clause of the auditor's rationale overreaches. "Understates the SE on which every verdict in §6 turns" is not right: §6's adopt gate is the sign-flip permutation at family-wise alpha = 0.05, and in the precedent §0 adopts (ratio_test.py:516-560, maxt_perm) that statistic is the iid t (var = (sq[p] - n*m*m)/(n-1); m/sqrt(var/n)) with signs flipped per row, so se_cluster never enters it. The mis-specified unit instead corrupts §3's "2-clustered-SE interval", §4's secondary-cell reporting, §5.4's tie sets and §5.5's clustered SE on every figure - plus §0's own claim that the clustered error is what every verdict uses. Central and operative, since it is the estimator definition for the primary hypothesis on the primary cell, but a single-clause defect that disturbs no hypothesis, cell or constant, and the proposed fix is correct as written.

No number is wrong; the error is the named unit (row instead of creator/mint).

---

## [3] serious -> serious

**Area:** PRE_REGISTRATION.md v2 — §2.1, the pre-stated power bound for H2

**File:** /home/mdghlas/hft_system_decoded/docs/study_final/PRE_REGISTRATION.md:111-113

**Claim:** Two errors in one three-line paragraph. (a) The quoted figure is misattributed: EXIT_VARIANTS' "+0.000 ± 0.005" is the k→k+1 margin (hold_6 over hold_5) at the curve's peak, not a "k → k+2 difference" — the actual k→k+2 step on that curve is about −0.006. (b) The claim that H2 "is bounded by roughly that difference" is exactly the argument the red team this rewrite is based on checked and refuted, and v2 adopts it anyway.

**Evidence:** §2.1: "v3 measured the hold curve's `k → k+2` difference as **+0.000 ± 0.005 on n = 576**. H2 is bounded by roughly that difference." `docs/study_v3/EXIT_VARIANTS.md:10`: "hold 5 +0.142, hold 6 +0.142, hold 7 +0.136 ... the curve peaks at k=6 (+0.142) [the peak is not a choice the data supports: +0.000 +/- 0.005 **over k=5**...]" — i.e. hold_6 vs hold_5, one slot, which is also the step H2 actually uses (§2.1 defers "+1 slot", cap 1). `docs/study_final/redteam_findings.md` finding [13], section "WHAT DOES NOT CHECK OUT" (e): "The power/ceiling prong is wrong ... EXIT_VARIANTS' +0.000 +/- 0.005 over k=5 is the unconditional mean over all 576 rows; the deferred subset's k -> k+2 difference is unbounded by it in either direction ... the demand for a required-n power line rests on a bound that is not a bound", and "The proposed power line ... should not be adopted on the reasoning given."

**Fix:** Rewrite as: "v3's unconditional hold curve moves +0.000 ± 0.005 from k=5 to k=6 on n = 576 (`EXIT_VARIANTS.md` Finding 2). H2's effect is a *conditional-subset* difference and is **not** bounded by that number in either direction; the unconditional curve is quoted only to show the scale of the fixed-k differences this dataset can resolve." Drop "H2 is bounded by roughly that difference".

**Correct value:** The quoted "+0.000 ± 0.005 on n = 576" is the k=5 -> k=6 step (hold_6 over hold_5), not k -> k+2: exactly d = +0.0004, se = 0.0048, n = 576 (exit_variants.json -> hold_curve.lane_C_good.s1_p1.peak_guard, runner_up: 5). The actual k -> k+2 difference on that curve is NEGATIVE: -0.0063 from k=5 to k=7 (0.1355 - 0.1418), and -0.0076 from k=6 to k=8 (0.1346 - 0.1422), the latter being the step off §2.2's named base hold_6. H2's own step is k -> k+1 (cap 1, clamped to min(k+1, H)), so k -> k+2 is the wrong quantity to cite at all. The clause "H2 is bounded by roughly that difference" has no correct numeric value and should be deleted: H2's effect is a conditional-subset difference and is unbounded by the unconditional curve in either direction.

**Verdict:** Both prongs reproduce independently from the sources, and the underlying JSON settles the numeric one beyond the rounded prose.

PRONG (a) — MISATTRIBUTED FIGURE. CONFIRMED.
PRE_REGISTRATION.md:111-112: "v3 measured the hold curve's `k → k+2` difference as **+0.000 ± 0.005 on n = 576**."

The generating record is docs/study_v3/exit_variants.json -> hold_curve.lane_C_good.s1_p1.peak_guard:
{"k": 6, "n_candidates": 8, "runner_up": 5, "margin_over_runner_up": {"d": 0.0004, "se": 0.0048}, "n_within_1se": 2, "ks_within_1se": [4, 5]}
This is explicitly the peak (k=6) against its runner-up (k=5): a k -> k+1 margin, d = +0.0004, se = 0.0048, n = 576. EXIT_VARIANTS.md:10 renders it as "the curve peaks at k=6 (+0.142) [+0.000 +/- 0.005 over k=5]". The prereg relabels a one-slot margin as a two-slot difference.

The actual k -> k+2 steps on that exact curve (lane C good, s1_p1, n=576, exact means from the JSON: hold2 .1138, hold3 .1263, hold4 .1362, hold5 .1418, hold6 .1422, hold7 .1355, hold8 .1346, hold10 .1266) are +0.0224, +0.0155, +0.0060, -0.0063, -0.0076, -0.0080. None rounds to +0.000, and the two straddling the peak are NEGATIVE. So the quoted number is not merely mislabelled, it has the wrong sign relative to the quantity named.

Compounding this: §2.1's H2 is not a k -> k+2 policy at all. Lines 104-106 define it as "defer the exit by **+1 slot**", "at most **1** deferral", "clamped to `min(k + 1, H)`". The "k -> k+2" phrasing is stale carryover from the red team's proposed Fix (redteam_findings.md:420), which was written against v1's cap-2 / min(k+2, H) design. v2 changed the cap to 1 (§1.1 and §7 rows F6/F11) but kept the k+2 wording. Wrong step for the quoted number, and wrong step for v2's own hypothesis.

PRONG (b) — ADOPTING A REFUTED ARGUMENT. CONFIRMED.
PRE_REGISTRATION.md:112: "H2 is bounded by roughly that difference."
redteam_findings.md finding [13] ("fatal -> serious", "UPHELD IN SUBSTANCE"), under the heading "WHAT DOES NOT CHECK OUT", item (e): "The power/ceiling prong is wrong... It does not degenerate: B+skip defers only on rows where price >= 1.10x or net flow > 0, so the paired difference is a conditional-subset effect. EXIT_VARIANTS' +0.000 +/- 0.005 over k=5 is the unconditional mean over all 576 rows; the deferred subset's k -> k+2 difference is unbounded by it in either direction... the demand for a required-n power line rests on a bound that is not a bound." The NET paragraph (line 442) closes: "The proposed power line and the pre-registering of H1 as merely descriptive should not be adopted on the reasoning given."

PRE_REGISTRATION.md:7-12 states this document IS the rewrite produced from that red-team record ("Version 2 replaces the first draft, which was red-teamed... full text... as `redteam_findings.md`"). So v2 took the red team's proposed Fix text (line 420) verbatim while ignoring that the same finding's verification section refuted that exact prong. This is an internal contradiction between the prereg and the cited record it is built on.

NOTHING RESCUES IT ELSEWHERE. grep for conditional/subset/unconditional/ceiling in PRE_REGISTRATION.md returns only line 42 (the target's exit rule) and line 140 (H3's G rule) — neither qualifies H2's power claim. §5.6 notes "deferral is triggered by exactly the rally condition" but never retracts the bound. grep for "k -> k+2" across all project .md finds only PRE_REGISTRATION.md:111 and redteam_findings.md:420.

SEVERITY. Serious, as claimed. This is a pre-registration whose stated purpose (lines 10-12) is that it cannot be silently rewritten, and the defect sits in a paragraph headed "Power, stated before the result" — the sentence that licenses accepting a null as "legitimate and expected". A power statement resting on a bound that is not a bound, quoting a figure with the wrong sign, is exactly the kind of claim this document exists to prevent. Not fatal: H2's design (cap 1, the min(k+1, H) clamp, the §2.2 cell restriction) is unaffected, and §6's adopt bar does not depend on this sentence.

The auditor's proposed fix is sound, with one amendment: since v2's H2 defers by +1 slot, the unconditional figure to quote for scale is the k=5 -> k=6 margin, which is the number already in hand.

---

## [4] serious -> serious

**Area:** Memory file target-skip-rule-is-the-final-study-hypothesis.md — horizon-scope note

**File:** /home/mdghlas/.claude/projects/-home-mdghlas-hft-system-decoded/memory/target-skip-rule-is-the-final-study-hypothesis.md (final paragraph, "Practical note for whoever runs it")

**Claim:** The memory tells a future session that only the long TWAP ladder overflows H = 20 and that the short ladders fit. That is the exact arithmetic the red team flagged as wrong (F8) and PRE_REGISTRATION §7.1 corrected; the memory was left stale, so the next session that trusts it will re-derive the corrected error.

**Evidence:** Memory: "The five-slot ladders and the T+5/6 and T+10/11 checkpoints fit inside the recorded horizon; the long TWAP ladder does not, so state that scope limit." Contradicted by `math_engine_blueprint.json` → `exit_engine.exit_classes`: `40late.offsets_p50 = [7, 13, 18.5, 28]` and `other.20x5_offsets_p50 = [13, 20, 28.5, 35, 41.5]`, `other.17x5_15_offsets_p50 = [18, 27, ...]` — all past slot 20 with zero deferrals. And by `docs/study_final/PRE_REGISTRATION.md` §7 (F8): "§1.3's horizon arithmetic was **wrong**: several of the target's ladders already exceed T+20 with zero deferrals", and §7.1: "it does not cover 40late, TWAP or the long ladders."

**Fix:** Replace that sentence with: "H = 20 covers the quick, dump and late60 families and the median path of the quick-then-60%+moonbag schedule. It does **not** cover 40late (p50 offsets 7/13/18.5/28), TWAP (10/19/28/39/49/58) or the 20×5 and 17×5+15 ladders; those arms are untestable on this recording. A future recording aimed at them must start at `--horizon 38` (the flag maximum, `recovered/session3/crate/src/config.rs:78 MAX_HORIZON = 38`)."

**Correct value:** H = 20 covers the quick, dump and late60 families and the median path of the 35/60/rest (quick-then-60%+moonbag) schedule. It does NOT cover 40late (p50 offsets 7/13/18.5/28), TWAP (10/19/28/39/49/58), 20x5 (13/20/28.5/35/41.5) or 17x5+15 (18/27/35/43/51/60) — four families exceed T+20 with zero deferrals, not one. Those arms are untestable on this recording; a future recording aimed at them must start at `--horizon 38` (the flag maximum, recovered/session3/crate/src/config.rs:78 MAX_HORIZON = 38; 60 would require changing that constant and a rebuild).

**Verdict:** CONFIRMED — reproduced independently from the primary sources.

The memory's final paragraph tells a future session that the TWAP ladder is the one thing that overflows the recorded horizon: "The five-slot ladders and the T+5/6 and T+10/11 checkpoints fit inside the recorded horizon; the long TWAP ladder does not, so state that scope limit rather than silently truncating it."

That is contradicted by math_engine_blueprint.json -> exit_engine.exit_classes, which I dumped directly: 40late.offsets_p50 = [7, 13, 18.5, 28]; other.20x5_offsets_p50 = [13, 20, 28.5, 35, 41.5]; other.17x5_15_offsets_p50 = [18, 27, 35, 43, 51, 60]. Each of these base schedules passes slot 20 with zero deferrals, so TWAP is not the only family that fails to fit.

No reading of "five-slot ladders" saves the sentence. Under the project's own vocabulary (exit_engine.tick_schedule.rule: "+5/6 for 5-slot ladders") the +5/6-chained 40late still runs to 28. Under the alternative "ladder of five chunks" reading, 20x5 runs to 41.5 and 17x5+15 to 60. The narrow sub-claim about the first ticks (T+5/6, T+10/11) is true in isolation, but the sentence asserts the *ladders* fit, and they do not.

This is precisely the error the red team raised and the pre-registration retracted. redteam_findings.md:235: "Most of the target's non-quick ladders already run past T+20 with zero deferrals, so they do not 'fit inside' H = 20." PRE_REGISTRATION.md Section 7, row F8: "Section 1.3's horizon arithmetic was **wrong**: several of the target's ladders already exceed T+20 with zero deferrals". Section 7.1 tabulates it per family and concludes: "So H = 20 covers the quick, dump and late60 families and the median path of 35/60/rest; it does not cover 40late, TWAP or the long ladders."

The staleness is demonstrable rather than inferred. The offending Section 1.3 was deleted outright from PRE_REGISTRATION v2 (the document now runs 1.1 -> 1.2 -> 2, with no 1.3), so the memory is the last surviving copy of the retracted arithmetic. Memory mtime Sep 12 14:48 (front matter modified 2026-09-12T11:48Z) predates PRE_REGISTRATION mtime Sep 12 15:14. The memory is not labelled historical anywhere; it is written as a forward instruction ("Practical note for whoever runs it"), and memories auto-load into a future session while PRE_REGISTRATION may not be opened. A session trusting it would state a scope limit naming only TWAP and would wrongly treat the 40late and long-ladder arms as testable at H = 20, when Section 7.1 says they are "untestable on this dataset and is not claimed".

Aggravating rather than mitigating: the newest memory, propagate-corrections-instead-of-waiting-to-trip-over-them.md (written 44 minutes after this one), sets the rule "a correction is not finished when the file in front of me is fixed" and never names this file — so the stale memory is an instance of the exact failure its sibling records.

The proposed fix's code citation also checks out: recovered/session3/crate/src/config.rs:78 "pub const MAX_HORIZON: u64 = 38;", enforced at line 257 with "--horizon must be between 10 and 38", matching Section 7.1's "--horizon 38 (the flag maximum)".

Severity serious, not fatal: the authoritative study protocol (PRE_REGISTRATION Section 7.1) is correct, so a session reading both documents is safe. The harm is confined to the auto-loading memory propagating a retracted scope claim.

---

## [5] fatal -> fatal

**Area:** stale action item that would trigger a rebuild/restart of the live scorer

**File:** /home/mdghlas/hft_system_decoded/recovered/RESUME_STATE.md:528-534 ("## STILL OPEN (the run is live…)" item 1)

**Claim:** The first item on the doc's live to-do list tells a future session to BUILD THE RESOLVER, including "(a) a recorder writer for prices/wanted.jsonl on a Missing lookup". The resolver was built, shipped and has been running for 17 hours, and the wanted.jsonl recorder change was explicitly decided against. Acting on this item means rebuilding and restarting the live Rust scorer mid-run for work already done.

**Evidence:** Doc line 529-534: "1. BUILD THE RESOLVER. … it needs (a) a recorder writer for prices/wanted.jsonl on a Missing lookup, (b) a mutable asset list in the sidecar under a lock, (c) the resolver on its OWN THREAD". Contradicted three ways: (i) same doc line 377-382, "RESOLVER DESIGN - IT NEEDS NO CHANGE TO THE SCORER. The original plan was to change the Rust recorder to write prices/wanted.jsonl on a Missing lookup, which would have meant rebuilding and RESTARTING the live scorer mid-run. Unnecessary"; (ii) same doc line 410, "## RESOLVER LIVE AND WORKING 2026-09-11 19:30:19 UTC"; (iii) reality — /home/mdghlas/pump_scorer/prices/sidecar.log:127 "2026-09-11T19:30:19Z INFO resolver: watching /home/mdghlas/pump_scorer/out/rows, depth floor 100 SOL, 3 rows before a lookup" and still deciding at "2026-09-12T12:34:29Z INFO resolver: 4TC5nT1B…", with sidecar/book.json carrying 110 assets and a 45-entry `_rejected` map.

**Fix:** Delete item 1 of "## STILL OPEN (the run is live…)", or replace it with the true remaining work (the in-memory-vs-persisted cooldown note at line 435 is already persisted per line 472-474). Nothing about wanted.jsonl or a recorder change should survive.

**Correct value:** (n/a)

**Verdict:** CONFIRMED on independent reproduction of every leg.

THE TEXT (RESUME_STATE.md:528-534, verbatim, first item of the live action list):
"## STILL OPEN (the run is live; none of this blocks it) / 1. BUILD THE RESOLVER. ... it needs (a) a recorder writer for prices/wanted.jsonl on a Missing lookup, (b) a mutable asset list in the sidecar under a lock, (c) the resolver on its OWN THREAD".

CONTRADICTION 1 - same document, 150 lines earlier (377-379): "RESOLVER DESIGN - IT NEEDS NO CHANGE TO THE SCORER. The original plan was to change the Rust recorder to write prices/wanted.jsonl on a Missing lookup, which would have meant rebuilding and RESTARTING the live scorer mid-run. Unnecessary". Line 410: "## RESOLVER LIVE AND WORKING 2026-09-11 19:30:19 UTC".

CONTRADICTION 2 - the code, all three sub-items:
 (a) `grep -rn "wanted.jsonl\|discovered.jsonl" src/ sidecar/` returns rc=1, zero hits; /home/mdghlas/pump_scorer/prices/wanted.jsonl does not exist. Deliberately never built.
 (b) sidecar/quote_prices.py:604 `self.lock = threading.RLock()`; :646 `def add_asset(...)`. Built.
 (c) sidecar/quote_prices.py:1092 `class Resolver(threading.Thread):`, started at :1375 `resolver.start()`. Its own docstring: "needs no change to the scorer and no restart of a run in progress". Built.

CONTRADICTION 3 - the running system: prices/sidecar.log:127 "2026-09-11T19:30:19Z INFO resolver: watching /home/mdghlas/pump_scorer/out/rows, depth floor 100 SOL, 3 rows before a lookup", running through "2026-09-12T12:34:29Z INFO resolver: 4TC5nT1B...", 149 resolver decision lines logged; sidecar/book.json carries 110 assets plus a `_rejected` map; sidecar pid 147272 up 7h50m, scorer pid 93413 up 18h46m.

BOTH REFUTATION ROUTES FAIL. (i) Not labelled historical: the only [HISTORICAL] marker in the 570-line file is line 26, and the header at 5-7 scopes its warning to exactly one section ("The 'STOPPED ON PURPOSE' section below is HISTORY ... Do not act on it"), which entitles a reader to treat everything else as current. Nothing between 509 and 528 dates or archives the section; its own heading asserts present tense, "the run is live". (ii) Not a dead archive list: item 2 of the same list still checks out against source (src/recorder.rs:819 lists decimals "6, 8, 9 and 12" and "5, 6, 8 and 9" - no 11, exactly as the doc says), so a reader working the list top-down hits the stale item first.

SEVERITY: fatal stands. This is RESUME_STATE.md, whose stated purpose is "Read this first on resume", and the stale item is #1 on its live to-do list. Sub-item (a) is a change to src/recorder.rs, so acting on it means a cargo compile on the 3.7 GB WSL box against the live recorder (a documented connection-drop risk) plus a mid-run restart of a 5-day recording that does not end until 2026-09-16 - the exact outcome line 378 was written to prevent - for work shipped ~20 hours ago.

AUDITOR NITS, immaterial: `_rejected` now holds 46 entries, not the claimed 45 (a rejection was logged at 12:34:29Z after the audit), and resolver uptime is now ~20h rather than 17h. Both are live-growing values, not errors in the document, so no correct_value applies - the defect is stale text, not a wrong figure.

ADJACENT, correctly noted in the proposed fix: line 435 "the 24 h cooldown on a rejected asset is IN MEMORY ONLY ... DELIBERATELY NOT FIXED" is itself superseded by lines 472-474 "Rejections persist in book.json under `_rejected`", confirmed by the 46-entry map on disk.

No files were modified, nothing was compiled, and no process was signalled.

---

## [6] serious -> serious

**Area:** unmarked historical sections contradicting the rewritten top

**File:** /home/mdghlas/hft_system_decoded/recovered/RESUME_STATE.md:33-45 and :544-553

**Claim:** Two whole sections still describe the pre-launch world as the present and carry no [HISTORICAL] tag, unlike line 26 which was relabelled. "Two background workflows running" and "STILL OPEN before deploy" both assert a state that ended 18 hours ago, and the latter also contradicts the doc's own corrected cost arithmetic.

**Evidence:** Line 33: "## Two background workflows running … INTERRUPT WARNING: interrupting my reply while these run KILLS them" — but line 84 of the same doc says "## BUILD workflow finished 2026-09-11 ~15:40 UTC … All 13 agents completed", and `ps -eo pid,etime,args` shows no workflow process at all. Line 544: "## STILL OPEN before deploy … 4. REBUILD the scratch release binary — the existing one was built from the pre-fix tree" — the deploy happened (tmux `pump_scorer` created Fri Sep 11 20:52:09 local = 17:52:09 UTC; scorer pid 93413 etime 18:41) and /home/mdghlas/pump_scorer/target/release/pump-scorer is dated Sep 11 20:50 local, i.e. the post-fix build that is running now. Item 3 of that section says "3-way chunking of 206 accounts", contradicting line 232-237: "the publishable book is 96 pool accounts, not the 191 I told the user earlier … a tick is 2 getMultipleAccounts calls, NOT 3."

**Fix:** Tag both sections "[HISTORICAL — superseded by the top]" the way line 26 is, or delete them; the only line worth keeping from :544-553 is MAJOR 8 (P1 sidecar acceptance never evaluated), which should move into the live STILL OPEN list.

**Correct value:** Line 547's "3-way chunking of 206 accounts" is wrong as written; 206 came from the superseded 191-pool merged book. The doc's own correction at line 232 ("96 pool accounts ... 2 calls, NOT 3") is now stale too. The current live figure is 110 assets / 199 pool routes in sidecar/book.json, priced in 3 getMultipleAccounts calls per tick (prices/latest.json carries 3 distinct per-mint slots, e.g. 446431643/446431644/446431646).

**Verdict:** CONFIRMED, independently reproduced on both halves.

PART A (33-45). grep -n -i 'historical|superseded' over the whole file returns only line 7, line 26's "[HISTORICAL - 2026-09-11 morning, superseded above]", and line 397 (about state.json backups, unrelated). The section at line 33 carries no tag and is present tense: "## Two background workflows running", "As of 6/13 agents", and the actionable line 45 "INTERRUPT WARNING: interrupting my reply while these run KILLS them". Line 84 of the same document says "## BUILD workflow finished 2026-09-11 ~15:40 UTC ... All 13 agents completed", and line 47 records the PRICES workflow's final verify-agent verdict. `ps -eo pid,etime,args` shows no workflow process. The top-of-doc correction at lines 6-7 names ONLY the "STOPPED ON PURPOSE" section as history ("is no longer true. Do not act on it"), which by implication leaves the neighbouring untagged sections reading as current. So the auditor's framing -- one section was relabelled and its neighbours were not -- is exactly what the file shows.

PART B (544-553). The deploy is 18h46m old, not pending: pid 93413 running `target/release/pump-scorer --venue pump,launchlab ...`, lstart Fri Sep 11 20:52:08 local (+03) = 17:52:08 UTC, which matches the doc's own line 273 "## BOTH STREAMS LIVE 2026-09-11 17:52 UTC" and line 245 "## LAUNCH ... binary rebuilt and installed". The section header "STILL OPEN before deploy" sits BELOW the live list "## STILL OPEN (the run is live; none of this blocks it)" at line 528, so the stale list is the one a reader reaches last. Item by item:
- Item 4 ("REBUILD the scratch release binary -- the existing one was built from the pre-fix tree") is done and now un-performable: the installed binary is 7,922,992 bytes dated 2026-09-11 20:50:32 local, distinct from the pre-fix scratch build of 7,920,552 bytes recorded at line 88; and `find` shows no v4build tree anywhere -- the doc's own line 398 deleted it ("removed ... ~1.7 GB of spent scratch (v4, v4build, ...)").
- Item 3's rework is live: resolver on its own thread (line 386), 2 s ticks, 100 SOL depth floor (line 371), different-venue second route, and the PRICE_COVERAGE.md corrections landed -- /home/mdghlas/hft_system_decoded/docs/launchlab/price_coverage/PRICE_COVERAGE.md line 199 reads "was false and is withdrawn" and line 161 carries the 85.9% out-of-sample figure.
- Item 5 duplicates the live list's item 3 (line 538) with no cross-reference.
- Only MAJOR 8 (item 1, P1 sidecar acceptance) is absent from the live list at 528-542, so the proposed remedy is correct.
The numeric contradiction also reproduces: line 547 "3-way chunking of 206 accounts" against lines 232-234 "the publishable book is 96 pool accounts, not the 191 I told the user earlier ... a tick is 2 getMultipleAccounts calls, NOT 3", which is explicitly flagged there as a correction that "supersedes the earlier ... figure".

ONE REFINEMENT the auditor got slightly wrong, which does not refute the finding. The live book is now 110 assets / 199 routes (sidecar/book.json) and prices/latest.json shows THREE distinct per-mint slots, i.e. the tick really is 3 calls today -- consistent with line 431 "+100 -> 3 calls/tick". So "3-way chunking" is accidentally correct now; what is wrong at line 547 is the 206-account figure and its premise (the superseded 191-pool merged book). A side effect is that line 232-237's own "96 pool accounts ... 2 calls, NOT 3" is ALSO stale and uncorrected -- a second instance of the same reactive-correction pattern that the auditor did not flag.

SEVERITY. I keep "serious" rather than downgrading. This file is the designated read-first document for a live 5-day recording ("Read this first on resume"), and the untagged list instructs a resuming session to rebuild a release binary -- a cargo compile, which on this 3.7 GB WSL box is the exact action under a standing user prohibition and has previously dropped the connection and killed a running job -- and to redo a price-feed rework that is already running. An untagged stale instruction that points at a deleted directory and invites a dangerous action during a live run is an operational hazard, not a cosmetic label problem.

---

## [7] serious -> serious

**Area:** credit budget — number disagrees with the running flag and with the top

**File:** /home/mdghlas/hft_system_decoded/recovered/RESUME_STATE.md:265-268 ("CREDIT BUDGET")

**Claim:** The CREDIT BUDGET section states the ceiling was set to 7,200,000 and that this stops the scorer by itself after about five days. The running process uses 9,000,000, and at that ceiling the budget will not stop the run anywhere near the five-day mark — nothing in the doc reconciles the two numbers.

**Evidence:** Doc line 267-268: "Ceiling set from arithmetic instead: lifetime meter 1,847,336 + ~5.1M for five days of dual-venue streaming => --credit-budget 7200000, which stops the scorer by itself after about five days." Actual `ps` line: "target/release/pump-scorer --venue pump,launchlab --quote-prices prices/latest.json --credit-budget 9000000 …", matching the doc's own top (line 14) and line 275. /home/mdghlas/pump_scorer/logs/watchdog.log at 2026-09-12T11:21Z: "credits 2,442,141 (34,004/h, 193h left)" — 193 h is ~8 days, not 5, so the budget is not the stop.

**Fix:** Correct the CREDIT BUDGET section to 9,000,000 (or mark it historical), and state plainly that the budget is NOT what ends the run at five days — the operator/time is; at the observed ~34k/h the 9 M ceiling gives ~8 days of headroom.

**Correct value:** 9,000,000

**Verdict:** FINDING HOLDS — independently reproduced on both sub-claims.

1) WRONG NUMBER. RESUME_STATE.md:266-268 states "=> --credit-budget 7200000, which stops the scorer by itself after about five days." The ceiling actually in force is 9,000,000, confirmed by four independent sources: (a) ps, pid 93413: "target/release/pump-scorer --venue pump,launchlab --quote-prices prices/latest.json --credit-budget 9000000 --dev-trigger-no-buy --record-custom-quote --record-triggers out/rows --record-keep 168"; (b) /home/mdghlas/pump_scorer/logs/run_forever.log: "2026-09-11T17:52:09Z run_forever started (pid 93407): ... --credit-budget 9000000 ..."; (c) the same document's own lines 14 and 275, which both say 9000000; (d) the binary's startup banner.

2) NEVER TRUE, SO NOT MERELY STALE. `grep -h "^credit budget" logs/scorer.log*` over every run in the log history yields 13 banners at 8,500,000 (the pre-v4 pump-only default) and exactly ONE at 9,000,000 — no startup banner ever showed 7,200,000. The strings "7200000"/"7,200,000" appear nowhere else in /home/mdghlas/hft_system_decoded or /home/mdghlas/pump_scorer except this one line, so nothing in the doc or the tree reconciles the two figures.

3) THE "STOPS ITSELF AFTER FIVE DAYS" MECHANISM CLAIM IS FALSE, refuted by the program itself. scorer.log.2026-09-11 line 8425: "credit budget   9,000,000 credits (--credit-budget) (about 212 h of streaming at the planned 42,500 credits/h of both subscriptions, SCORER_V4_PLAN.md 1.3); the program stops when it is reached". 212 h = 8.8 days, not five. Confirmed by watchdog.log 2026-09-12T11:21Z "credits 2,442,141 (34,004/h, 193h left)": (9,000,000 - 2,442,141)/34,004 = 192.9 h, matching a 9M ceiling exactly; against 7.2M it would be 139.9 h, which does not match. The run's stated end (line 17, "THE RUN ENDS ~2026-09-16 17:52 UTC (5 days)") therefore arrives with ~2-3 days of budget headroom left, so time/the operator is the stop, not the budget.

4) INTERNAL CONTRADICTION, AND NOT LABELLED HISTORICAL. The doc's own line 18 says "credits 2,438,507 at ~34,000/h with 192 h of headroom" — arithmetic that only works against 9M — while line 267 asserts 7.2M, 250 lines later, with no reconciliation. The enclosing heading (line 245) is "## LAUNCH 2026-09-11 ~20:50 UTC — sidecar verified live, binary rebuilt and installed", carrying no historical tag, in contrast to line 26's "## Live scorer: STOPPED ON PURPOSE  [HISTORICAL - 2026-09-11 morning, superseded above]" — this document demonstrably tags superseded sections when it means to, and did not tag this one.

Checked-and-rejected refutations: the two numbers do NOT measure different quantities (both are the scorer's own --credit-budget flag, same process, same meter); the sidecar's 432k is separately and correctly excluded by the doc's own next sentence; the paragraph is not qualified as historical anywhere; the auditor did not misread — the cited lines say exactly what was claimed.

Nuance for the fix: the paragraph's arithmetic is internally sound (120 h x 42,500/h = 5.1M; 1,847,336 + 5.1M ~= 6.95M -> 7.2M). The defect is that the plan described was never the plan executed, and the "stops itself after five days" conclusion followed only from a ceiling that was never passed.

Severity: serious, though slightly mitigated — the doc's "READ THIS FIRST" header (lines 13-18) carries the correct 9,000,000 and the correct ~192 h headroom, so a reader following the doc's own reading order gets the right value. But the CREDIT BUDGET paragraph is the ONLY place that explains why the ceiling is what it is and asserts a stop mechanism, and it gets both wrong. A future session trusting it would believe an unattended live 5-day recording self-terminates on budget when it actually has ~8 days of headroom and needs an operator stop — and might re-derive a 7.2M ceiling on a restart, which at the already-spent 2.4M+ meter would cut the run short.

---

## [8] fatal -> fatal

**Area:** PRICE_COVERAGE.md §6 vs the implemented resolver

**File:** /home/mdghlas/hft_system_decoded/docs/launchlab/price_coverage/PRICE_COVERAGE.md:198-224

**Claim:** §6 still declares the new-asset resolver to be an unbuilt specification and asserts that the sidecar has no run-time path to add a mint. The resolver is implemented, running right now, and has adopted 72 quote assets into the live book. Every guard-rail number in the section also disagrees with the constants the code actually uses.

**Evidence:** Doc §6: "**This section is a specification, not a shipped mechanism.** ... None of its plumbing exists: `wanted.jsonl`, `discovered.jsonl` and `unknown_quote` appear nowhere in `src/` or `sidecar/`; ... the sidecar's `ASSETS` is a compile-time dict whose derived `pool_keys` / `venue_of` / `priced_mints` are frozen in `Sidecar.__init__`, so there is no path that adds a mint at run time. ... Step 2 must additionally run on its **own thread**". Contradicted by quote_prices.py: `class Resolver(threading.Thread)` (line 1092, docstring "It runs on its **own thread with its own RPC connection**"), `Sidecar.add_asset` (line 646) which mutates `self.assets` / `self.mint_bytes` / `self.priced_mints` / `self.pool_keys` / `self.venue_of` under `self.lock`, and `resolver.start()` in `main` (line 1375). Live proof in /home/mdghlas/pump_scorer/prices/sidecar.log: "resolver: watching /home/mdghlas/pump_scorer/out/rows, depth floor 100 SOL, 3 rows before a lookup" and "start ... book=/home/mdghlas/pump_scorer/sidecar/book.json assets=109 interval=2.00s ... pools=199 priced_mints=110 calls_per_tick=3" (lines 858-859), plus 149 "resolver:" lines; 72 of the 110 entries in book.json carry `note: "resolved live by the sidecar resolver"`. Detail mismatches in the same section: step 1's `prices/wanted.jsonl` / `discovered.jsonl` are not what was built (Resolver.wanted() tails `out/rows/*.jsonl` for `quote_price_status == "missing"`, and the decision is persisted into book.json by `Resolver.persist`); step 2's "`getProgramAccountsV2` over the seven priceable programs" vs `RESOLVE_VENUES` (line 1002) which holds four (raydium_clmm, orca_whirlpool, meteora_dlmm, meteora_damm_v2); step 3's "at most, say, 60 per hour" vs `RESOLVE_MAX_PER_HOUR = 20` (line 203); step 3's "cache failures for 10 minutes before retrying" vs `RESOLVE_COOLDOWN_S = 86_400` (line 204, a full day, and persisted across restarts in book.json `_rejected`, currently 46 mints); step 3's "one new mint per tick" vs one mint per `RESOLVE_SCAN_EVERY_S = 30.0` scan on a separate thread.

**Fix:** Replace the §6 blockquote with a description of what shipped: a `Resolver` thread that tails `out/rows/*.jsonl` for `quote_price_status == "missing"`, requires `RESOLVE_MIN_ROWS = 3` sightings, resolves over four venues, applies the `--resolve-min-depth-sol` floor and the `--max-book-pools` cap, writes the choice into `sidecar/book.json` (and rejections into `_rejected` with a 24 h cooldown, not 10 minutes), and caps adoptions at 20/hour. Keep only the parts still unbuilt (recorder-side `wanted.jsonl` / `unknown_quote`) as specification, explicitly labelled.

**Correct value:** The resolver is shipped and running (quote_prices.py:1092 Resolver(threading.Thread), started at 1375). Guard rails as built: resolve venues 4, not 7 (RESOLVE_VENUES line 1002: raydium_clmm, orca_whirlpool, meteora_dlmm, meteora_damm_v2); RESOLVE_MAX_PER_HOUR = 20, not 60 (line 203); rejection cooldown RESOLVE_COOLDOWN_S = 86_400 s (24 h), not 10 minutes (line 204), persisted in book.json _rejected (46 mints now); one candidate per RESOLVE_SCAN_EVERY_S = 30.0 s scan on its own thread, not one per tick (line 205); plus RESOLVE_MIN_ROWS = 3 (line 202), RESOLVE_MIN_DEPTH_SOL = 100.0 (line 198) and MAX_BOOK_POOLS = 320 (line 214), none of which the doc mentions. Live book is 110 assets (not the fixed 97), 72 of them resolved live during the run - 61 written by the current persist() note format - with 46 mints rejected on depth.

**Verdict:** Independently reproduced. PRICE_COVERAGE.md:198-208 asserts in present tense that §6 is "a specification, not a shipped mechanism", that "None of its plumbing exists", that "the sidecar's ASSETS is a compile-time dict whose derived pool_keys / venue_of / priced_mints are frozen in Sidecar.__init__, so there is no path that adds a mint at run time", and that "Step 2 must additionally run on its own thread". Each is contradicted by /home/mdghlas/pump_scorer/sidecar/quote_prices.py as it stands today (file mtime 2026-09-12 07:29, doc mtime 2026-09-11 19:07): line 1092 `class Resolver(threading.Thread)` with docstring at 1101 "It runs on its own thread with its own RPC connection"; line 646 `add_asset` mutating self.assets / mint_bytes / priced_mints / pool_keys / venue_of under self.lock (648); lines 1372-1375 constructing and starting the thread unless --no-resolve; line 85 labelling the ASSETS literal "SUPERSEDED by book.json (loaded at run time, see load_book)" and 601-603 "The live book, loaded from book.json ... The resolver thread may add to it while the tick loop reads it"; 1195-1212 persist() writing adoptions into book.json and 1180 persist_rejection() writing _rejected. Live state confirms it is running, not merely present: pid 147272 started 07:48 today without --no-resolve; sidecar.log holds 149 "resolver:" lines, 61 of them "resolver: ADDED", plus "resolver: watching /home/mdghlas/pump_scorer/out/rows, depth floor 100 SOL, 3 rows before a lookup" and "start ... assets=109 ... pools=199 priced_mints=110"; book.json now holds 110 assets (book.json.bak of Sep 11 21:01 held 50) with 72 carrying a "resolved live" note and _rejected holding 46 mints; latest.json prices 110 and the last status line reads priced=110. The step 2/3 guard-rail numbers are all contradicted too: "seven priceable programs" vs RESOLVE_VENUES (1002-1007) holding four; "at most, say, 60 per hour" vs RESOLVE_MAX_PER_HOUR = 20 (203); "cache failures for 10 minutes" vs RESOLVE_COOLDOWN_S = 86_400 (204, persisted in book.json _rejected); "one new mint per tick" vs one mint per RESOLVE_SCAN_EVERY_S = 30.0 scan on a separate thread (205, 1218, 1248). Two auditor details are imprecise without affecting the finding: the persisted note is "resolved live by the sidecar resolver; chosen depth %.1f SOL" (1203), so the exact quoted string matches 0 entries (61 by prefix, 72 counting 11 in an earlier note format); and the blockquote's claims about wanted.jsonl / discovered.jsonl / unknown_quote and PriceStatus remain TRUE (only grep hit is the test fn src/decode.rs:3341 unknown_quote_fails_closed; src/quote_prices.rs:59-71 has Identity/Snapshot/Stale/Missing/NoFile), since the shipped resolver instead tails rows for quote_price_status == "missing" (quote_prices.py:1161) - so the fix must keep those parts, labelled as still-unbuilt. Standard refutation routes do not apply: the section is not labelled historical (grep for "as of"/"historical"/"superseded" in the doc returns nothing), the figures are not different quantities, and the stale claim is repeated rather than corrected elsewhere - line 16 "Reaching 98% depends on §6 shipping, which it has not" and lines 169-170 say the same thing, and §4's line 164 "A fixed book loses about one LaunchLab row in seven" rests on a book that has since grown 50 to 110 assets. Fatal is defensible because the doc's headline conclusion is inverted, not merely out of date in a detail.

---

## [9] serious -> serious

**Area:** Resolver depth floor: documented as 1% depth, computed as the whole counterpart vault

**File:** /home/mdghlas/pump_scorer/sidecar/quote_prices.py:1010-1068 (help text at 1339-1342)

**Claim:** The `--resolve-min-depth-sol` flag and book.json's `_meta.depth_rule` both describe the 100 SOL floor as a *1% pool depth*. The code measures the counterpart vault's entire balance, a quantity this project's own documentation explicitly defines as different and flattering. The floor therefore admits assets whose true 1% depth is far below 100 SOL.

**Evidence:** Flag help (quote_prices.py:1339-1342): "the smallest 1%% pool depth a new quote asset must have to be priced at all". book.json `_meta.depth_rule`: "only quote assets whose 1% pool depth is at or above the floor are priced." The code computes something else: `resolve_pools` docstring (line 1013) "Depth is the counterpart vault balance", and line 1063-1066 `raw = _u64(base64.b64decode(v["data"][0]), 64)` (the SPL token-account `amount`) then `o["depth_sol"] = (raw / 1e9) if o["vs"] == "SOL" else (raw / 1e6) / RESOLVE_USD_PER_SOL`. PRICE_COVERAGE.md:59-61 defines the documented quantity and rules this out: "`depth_1pct_sol` is the SOL that must be paid to move the pool price up 1% ... **It is not a vault total: a vault total flatters concentrated pools whose liquidity sits far from the current price.**" Almost every resolver pick is a concentrated venue (raydium_clmm / orca_whirlpool / meteora_dlmm), and the logged values are vault-sized: sidecar.log line 670 "ADDED CBBTCF ... chosen orca_whirlpool 33087.0 SOL deep". The constant's own comment (line 196-198) reasons as if the number were a 1% depth: "At 100 SOL of 1% depth a 3 SOL conversion moves the price about 0.03%."

**Fix:** Either rename the quantity everywhere it is stated (flag help, `RESOLVE_MIN_DEPTH_SOL` comment, `Resolver.persist`'s `"chosen depth %.1f SOL"` note, the ADDED log line, and book.json `_meta.depth_rule`) to "counterpart vault balance", or compute the real 1% depth per PRICE_COVERAGE.md §2 (active `L` at the current sqrt price for CLMM/Whirlpool/DAMM v2, summed bin reserves for DLMM) before comparing against the floor. Do not leave the two names attached to one number.

**Correct value:** The constant 100.0 is not itself wrong — the name attached to it is. The number that is wrong is the safety claim at quote_prices.py:196-198: "At 100 SOL of 1% depth a 3 SOL conversion moves the price about 0.03%." Since the gate measures a vault total, 100 SOL of vault corresponds to a true 1% depth of about 8.5 SOL at the observed median vault/1%-depth ratio of 11.8x, where a 3 SOL conversion moves the price by roughly 0.35% — about 10x the documented figure, and far worse in the p90 case (ratio 195.7x, true 1% depth ~0.5 SOL). Empirically, in the 100-400 SOL vault band the floor decides, 13 of 15 pools have a true 1% depth under 100 SOL and 8 under 25 SOL (minimum observed 2.22 SOL against a 243.9 SOL vault).

**Verdict:** CONFIRMED on every independently checkable point.

1. The code measures a vault total. `resolve_pools` (quote_prices.py:1034-1066) collects `cp_vault` from the venue vault offsets in RESOLVE_VENUES (1002-1007, matching the documented offsets at PRICE_COVERAGE.md:49-52), then reads `_u64(base64.b64decode(v["data"][0]), 64)` — the SPL token-account `amount`, i.e. the whole vault balance — and assigns it to `o["depth_sol"]` (1066). Its own docstring (1013) states it: "Depth is the counterpart vault balance."

2. Two user-facing statements name that number a 1% depth. Flag help (1339-1342): "the smallest 1%% pool depth a new quote asset must have to be priced at all". book.json `_meta.depth_rule`: "only quote assets whose 1% pool depth is at or above the floor are priced." The constant's comment (196-198) reasons from the wrong quantity: "At 100 SOL of 1% depth a 3 SOL conversion moves the price about 0.03%." So one file calls one number two different things 330 lines apart.

3. The project explicitly rules the two apart. PRICE_COVERAGE.md:59-61: "`depth_1pct_sol` is the SOL that must be paid to move the pool price up 1% ... It is not a vault total: a vault total flatters concentrated pools whose liquidity sits far from the current price."

4. Same pool, same file, 46x apart. book.json `4K3DYJ` carries note "resolved live 2026-09-11; chosen depth 10232.8 SOL" beside `"depth_1pct_sol": 220.7900034417294` for the same chosen pool 2AXXcN6oN9bBT5owwmTH53C7QHUXvhLeu718Kqt8rvY2. The discovery scan's vault figure for that pool is 10578.2 SOL, confirming the note is the vault reading.

5. Materially wrong, not merely nominal. Joining raw/ranked.json vault totals to pools_v2.json computed 1% depths over 97 paired pools: ratio vault/1%-depth median 11.8x, p90 195.7x, max 685x. In the band the 100 SOL floor actually decides (vault 100-400 SOL), 13 of 15 pools have a true 1% depth below 100 SOL and 8 below 25 (SILV: vault 243.9 SOL, true 1% depth 2.22 SOL; CASHCAT 109.6 -> 4.28; UNI 212.8 -> 7.41). Of the 62 assets the live resolver adopted (sidecar.log), 18 cleared the floor with a vault figure under 200 SOL and 12 under 150 — squarely in that band. So the floor demonstrably admits assets whose true 1% depth is far below 100 SOL, exactly as claimed.

6. Every resolver venue is concentrated — Raydium CLMM, Orca Whirlpool, Meteora DLMM, Meteora DAMM v2; there is no constant-product venue in RESOLVE_VENUES, so the flattering case is 100% of resolver picks (the auditor's "almost every" understates it). The auditor's log citation is verbatim correct: sidecar.log:670 "ADDED CBBTCF ... chosen orca_whirlpool 33087.0 SOL deep".

7. Not inherited boilerplate: book.json.bak's `_meta` contains neither `depth_floor_sol` nor `depth_rule`; both keys arrived with the 100 SOL resolver floor, so the wording was authored to describe the resolver's number. Also note the live `_meta` holds both `rules: ["the chosen pool 1% depth must be at least 25.0 SOL", ...]` (correct — pools_v2.json computes a real 1% depth) and `depth_rule` at 100.0 (the vault number) — two different quantities under one name inside one `_meta` block. And `persist()` (1195-1203) writes no `depth_1pct_sol` at all, so 61 of the 72 resolver-noted book entries have none.

Refutation paths I checked and rejected: the auditor did not misread the offset (64 is `amount`); the two quantities are not "both right under different names" — they are two names for one number; the correct qualification that does exist (the `resolve_pools` docstring at 1013, and PRICE_COVERAGE §6's "96 SOL on the counterpart side") does not reach the flag help or `_meta.depth_rule`, and in fact makes it an internal contradiction inside quote_prices.py rather than excusing it.

Severity serious, matching the auditor: the floor is the sole quality gate for run-time-adopted quote assets, and a reader of either statement believes it is roughly an order of magnitude stronger than it is. Not fatal — no price is directly fabricated — but the safety claim in the constant's comment is derived from the wrong quantity.

---

## [10] serious -> serious

**Area:** book.json _meta and load_book claim a different-venue second route; pick_routes does not enforce it

**File:** /home/mdghlas/pump_scorer/sidecar/book.json (_meta) and quote_prices.py:1071-1089

**Claim:** book.json's `_meta`, `load_book`'s docstring and the `--book` help all state that `routes[1]` is guaranteed to be on a different venue from `routes[0]`. `pick_routes` deliberately accepts a same-venue second route, and 14 of the 110 live assets now have one — which is precisely the failure mode PRICE_COVERAGE.md says made a +5,003 bp error read healthy.

**Evidence:** book.json `_meta.route_order`: "routes[1] is the second route on a DIFFERENT venue, used only for conf_bp"; `_meta.rules`: "the second route must be on a DIFFERENT venue from the chosen pool and also decodable". quote_prices.py:528-530 (`load_book`): "`routes[1]` the second route, which the book guarantees is on a **different venue** so that `conf_bp` is a real cross-check". `--book` help (line 1316-1317): "routes[1] the different-venue cross-check behind conf_bp". Contradicted by `pick_routes` (lines 1082-1085): `same = [c for c in cands[1:] if c["venue"] == ch["venue"] and c["vs"] != ch["vs"] and c["depth_sol"] >= second_min]` ... `sec = diff[0] if diff else (same[0] if same else None)`. In the live book 14 assets have `routes[0].venue == routes[1].venue` (OREO, 9PFYNC, SNAPCE, CM6FNN, AMC1QW, 6UPQCM, MGMUUB, LMT3I1, SH55HF, CASHCA, SPHRP8, RCZMT8, J8PSDN, METAWK), every one resolver-added; the 48 publishable assets of pools_v2.json have zero. Why it matters, from PRICE_COVERAGE.md:89-90 and §9: "whose recorded two-route spread reads a healthy 20 bp *because both of its routes are Meteora DLMM and move together* — so `conf_bp` cannot see it" (OPENAI, +5,003 bp error).

**Fix:** Pick one. Either drop the `same` fallback in `pick_routes` so an asset with no different-venue candidate ships single-route with a null `conf_bp` (which the publish path already supports), or restate the guarantee honestly in all three places — `_meta.route_order`, `_meta.rules`, `load_book`'s docstring and the `--book` help — as "a different venue where one exists, otherwise the same venue against a different counterpart asset", and mark those 14 assets in book.json so a reader of `conf_bp` knows which rows have a weaker cross-check.

**Correct value:** (n/a)

**Verdict:** CONFIRMED. I reproduced every element independently.

**The guarantee, stated in four places (all verbatim):**
1. `/home/mdghlas/pump_scorer/sidecar/book.json` `_meta.route_order`: "routes[0] is the chosen pool (the published price); routes[1] is the second route on a DIFFERENT venue, used only for conf_bp."
2. Same file, `_meta.rules[2]`: "the second route must be on a DIFFERENT venue from the chosen pool and also decodable".
3. `quote_prices.py:529-530` (`load_book` docstring): "`routes[1]` the second route, which the book guarantees is on a **different venue** so that `conf_bp` is a real cross-check rather than two pools of the same venue drifting together."
4. `quote_prices.py:1317` (`--book` help): "routes[1] the different-venue cross-check behind conf_bp".
(A fifth instance sits at `quote_prices.py:88`: "each with a second route on a DIFFERENT venue.")

**The code that does not provide it** — `quote_prices.py:1082-1085`, read at the cited lines:
`diff = [c for c in cands[1:] if c["venue"] != ch["venue"] and c["depth_sol"] >= second_min]`
`same = [c for c in cands[1:] if c["venue"] == ch["venue"] and c["vs"] != ch["vs"] and c["depth_sol"] >= second_min]`
`sec = diff[0] if diff else (same[0] if same else None)`
Its own docstring (1074-1077) states the opposite of the four doc sites: "A different venue is preferred; failing that, the same venue against a different counterpart asset (a SOL pool against a USDC pool) is still independent in the way that matters."

**Live rows:** my own count over book.json gives exactly 14 of 110 assets with `routes[0].venue == routes[1].venue`, and the symbol list matches the auditor's exactly (OREO, 9PFYNC, SNAPCE, CM6FNN, AMC1QW, 6UPQCM, MGMUUB, LMT3I1, SH55HF, CASHCA, SPHRP8, RCZMT8, J8PSDN, METAWK). All 14 carry resolver notes ("resolved live by the sidecar resolver; chosen depth …"), confirming "every one resolver-added" — 73 assets are resolver-added, 51 of those have two routes, 14 of those are same-venue. `pools_v2.json` (the book's declared source, `_meta.from`) has 97 assets, 48 publishable, and **zero** same-venue pairs — so the `_meta.rules` text was true of the source book and was copied forward verbatim while the resolver path began adding rows that disobey it.

**The severity claim also holds, and is exact rather than loose.** I checked whether `pick_routes`'s different-`vs` requirement makes its fallback narrower than the OPENAI failure. It does not. PRICE_COVERAGE.md:127 (§3 top-30 table, header at :114 `| venue | vs | 1% depth (SOL) | second route | spread bp |`) reads: `| 12 | OPENAI | PreweJ… | 206 / 0 | meteora_dlmm | USDC | 28.0 | meteora_dlmm SOL | 20 |` — chosen meteora_dlmm/USDC, second meteora_dlmm/**SOL**, 20 bp spread. That is same-venue *and* different-`vs`: precisely the shape `same` admits. So the docstring's rationale ("a SOL pool against a USDC pool is still independent in the way that matters") is falsified by the project's own worst documented case, PRICE_COVERAGE.md:89-90: "+5,003 bp**, whose recorded two-route spread reads a healthy 20 bp *because both of its routes are Meteora DLMM and move together* — so `conf_bp` cannot see it." §9:291-293 repeats it. Eleven other same-venue rows appear in that table (ANTHROPIC 239 bp, POLYMARKET 304 bp, MGM 159 bp).

**The prescribed remedy was not followed.** PRICE_COVERAGE.md:93-94 requires "the second route sit on a **different venue** wherever one exists, with the assets that fail it marked not-publishable rather than shipped." The 14 are shipped and unmarked: the union of asset keys across book.json is exactly `[decimals, depth_1pct_sol, mint, note, routes, token_program]` — no flag distinguishing a weaker cross-check. `publish()` (lines 852-858) sets `conf` whenever `len(priced) >= 2` regardless of venue, and the history line carries `pool2`/`spread_bp`/`n_routes` but no venue, so a `conf_bp` consumer cannot tell these 14 apart from genuine cross-venue rows.

**Two things I checked that could have refuted it, and did not.** (a) pools_v2.json shows OPENAI's `second` as orca_whirlpool, not DLMM — but it is tagged `"source": "reselected offline from raw/ranked.json"`, i.e. the corrected successor to the original pools.json selection that §3 describes; that is consistent, not a contradiction, and does not touch this finding. (b) The single-route path genuinely exists, supporting the proposed fix: comment at 199-200, "the asset then ships single-route with a null conf_bp instead," and `publish()` leaves `conf = None` when only one route priced.

Nothing currently misprices *because* of this, since conf_bp gates nothing at run time (§9: "recorded and never read — `quote_prices.rs` `lookup()` ignores it and `recorder.rs` only writes it"). The harm is that a documented safeguard reads stronger than it is for 12.7% of live rows, and the doc is the thing a future reader would wire a gate against. Serious, not fatal.

No number in the claim is wrong: the 14 is correct, as is 110, and pools_v2's 48 publishable with zero same-venue.

---

## [11] serious -> serious

**Area:** sidecar/README.md: flag table and cost section describe the pre-book.json sidecar

**File:** /home/mdghlas/pump_scorer/sidecar/README.md:8-9, 29, 135-143, 157-160

**Claim:** The README's CLI table gives a wrong default for `--interval` and omits six of the thirteen flags argparse defines, including every flag that controls the resolver. Its opening paragraph and Cost section describe a 41-pool, one-call-per-second sidecar priced off the `ASSETS` literal, which the script itself marks as superseded.

**Evidence:** README:29 "| `--interval` | `1.0` | seconds between polls |" vs quote_prices.py:1318 `ap.add_argument("--interval", type=float, default=2.0, ...)` (whose own help says "2.0 is about 5 slots") and the live log "interval=2.00s". Flags defined but absent from the table: `--book`, `--rows-dir`, `--no-resolve`, `--max-book-pools`, `--resolve-min-depth-sol`, `--rpc-host`. README:8-9 "Once a second it makes **one** HTTPS `getMultipleAccounts` call over 41 AMM pool accounts (plus the two PumpSwap vaults and, once a minute, the 17 quote mints)" vs sidecar.log:859 "assets=109 interval=2.00s ... pools=199 priced_mints=110 calls_per_tick=3". README:157-158 "It makes one call per second, each costing **1 credit** ... That is 86,400 credits/day" — at 3 calls per 2 s tick the run is ~129,600/day, and quote_prices.py:213 states the cost model that replaced it ("At 320 pools a tick is at most four calls (about 175,000 credits a day)"). README:135 and 143 "**Routes.** `ASSETS` in the script lists ..." / "To add an asset ... edit `ASSETS`" vs quote_prices.py:85-88 "SUPERSEDED by `book.json` (loaded at run time, see `load_book`): this 16-asset literal ... is no longer what the sidecar prices." The same stale "once a second" claim sits in the script's own module docstring (quote_prices.py:2). Related: README:79 "One line per priced mint per tick" and :95 "One line per tick" for `pools_*.jsonl` contradict `append_history` (lines 887-899), which writes only changed values and tags records `full`/`delta`.

**Fix:** Regenerate the flag table from argparse (13 rows, `--interval` default 2.0), rewrite the opening paragraph and Cost section against the live book (book.json, 110 assets / 199 pools / 3 calls per 2 s tick, ~129,600 credits/day), replace the `ASSETS` routes section with a pointer to book.json and `load_book`, document the dedup/`full`/`delta` shape of `history_*` and `pools_*`, and fix "once a second" in quote_prices.py's module docstring.

**Correct value:** --interval default is 2.0, not 1.0. Cost is ~129,000 credits/day (measured 43,091 calls in 28,861 s = 1.493 calls/s; 3.03 calls per 2 s tick), not 86,400/day; ~3.9 M/month, not 2.59 M. Live scope is 111 assets / 200 pools / 111 priced mints (book.json, latest.json), not 41 pools / 17 mints. The flag table should have 13 rows, not 7.

**Verdict:** Reproduced every sub-part from the sources.

1. Interval: README:29 "| `--interval` | `1.0` | seconds between polls |" vs quote_prices.py:1318 `ap.add_argument("--interval", type=float, default=2.0, help="seconds between polls. 2.0 is about 5 slots, well inside the recorder's 25-slot staleness limit, and halves what the book costs in credits")`. Live log line 859: `interval=2.00s`. Wrong number, confirmed.

2. Flags: argparse defines 13 (--out-dir, --env-file, --book, --interval, --mints-every, --commitment, --duration, --rpc-host, --rows-dir, --no-resolve, --max-book-pools, --resolve-min-depth-sol, --verbose); README table has 7 rows. The 6 missing are exactly --book, --rows-dir, --no-resolve, --max-book-pools, --resolve-min-depth-sol, --rpc-host. A grep of the README for book|resolve|resolver|delta|supersed returns a single hit, the phrase "Helius price book" — the resolver, the depth floor and the pool cap are undocumented entirely.

3. Scope: README:8-9 "Once a second it makes **one** HTTPS getMultipleAccounts call over 41 AMM pool accounts (plus the two PumpSwap vaults and, once a minute, the 17 quote mints)". Those figures are internally faithful to the ASSETS literal (I counted it: 16 assets, 39 unique route pools; +USDC = 17 mints, +2 cross pools = 41), so the paragraph was right when written — but quote_prices.py:85-88 says "SUPERSEDED by `book.json` (loaded at run time, see `load_book`): this 16-asset literal ... is no longer what the sidecar prices." Live state: book.json = 111 assets / 200 unique pools; latest.json = 111 priced mints; sidecar.log:859 "assets=109 interval=2.00s ... pools=199 priced_mints=110 calls_per_tick=3". So both "once a second" and "one call" are false for the running process.

4. Cost: README:157-158 "It makes one call per second ... That is 86,400 credits/day, or 2.59 M a month". Measured on the live run: calls=94 at 04:49:08Z and calls=43185 at 12:50:09Z, i.e. 43,091 calls over 28,861 s = 1.493 calls/s = ~129,000 credits/day (~3.9 M/month); 43,091 calls / 14,202 ok ticks = 3.03 calls per tick. quote_prices.py:213 carries the model that replaced it: "At 320 pools a tick is at most four calls (about 175,000 credits a day)."

5. Routes: README:135 "`ASSETS` in the script lists ..." and :143 "To add an asset, or to re-rank after liquidity migrates, edit `ASSETS`" — an instruction that now does nothing, since load_book (quote_prices.py:525) reads --book (default sidecar/book.json).

6. Output shapes: README:79 "One line per priced mint per tick" and :95 "One line per tick, `{"t_ms", "slot", "pools": {pool: raw}}`" vs append_history (quote_prices.py:886-941), which skips a mint whose num/den/pool is unchanged and a pool whose raw state is unchanged, and tags records `full` or `delta`. Measured on history_20260912.jsonl: 111 priced mints but a median of 67 lines per tick (min 5); every sampled pools_20260912.jsonl record has keys t_ms, slot, pools, delta — a key the documented schema omits.

7. quote_prices.py's own module docstring repeats the staleness: line 2 "once a second", line 19 "one line per mint per tick", line 20 "one line per tick".

Beyond the auditor's claim, same root cause: README:164-166 "**USD1** ... has no pool in PRICING.md, so it is not priced, and a USD1 row gets `quote_price_status = missing`. Adding one USD1/USDC or USD1/SOL pool to `ASSETS` fixes that." book.json contains USD1TT -> USD1ttGY1N17NEEHLmELoaybftRBUSErhqYiQzvEmuB and latest.json is publishing a price for that exact mint now.

Checked the usual refutation routes and none apply: the README is nowhere labelled historical or superseded (I read all 171 lines), it never mentions book.json or the resolver, and its mtime (Sep 11 13:22) predates quote_prices.py (Sep 12 07:29) and book.json (Sep 12 15:48). The two cost figures are not measuring different quantities — both are calls/day for the same process.

Serious rather than minor: this is the operator doc for a sidecar running inside a live 5-day recording. It misstates the poll interval, understates the credit burn by ~1.5x, tells an operator to edit a literal that has no effect, tells them USD1 is unpriced when it is being priced, and documents a JSONL shape that a downstream reader parsing history_*/pools_* without carrying forward deltas would silently misread.

---

## [12] serious -> serious

**Area:** code/doc drift — recorder.rs quote_decimals doc-string

**File:** /home/mdghlas/pump_scorer/src/recorder.rs:819

**Claim:** The FIELD_DOCS entry for `quote_decimals` still presents a closed decimals list that omits 11, and it attributes that list to LAUNCHLAB_STONKFUN.md section 2.8 — the one section that explicitly names 11. The cited source contradicts the claim it is cited for. Both SPEC.md copies were corrected; the code doc-string was not. This is the reported defect, still present.

**Evidence:** recorder.rs:819 reads: ("quote_decimals", "decimal places of the quote asset: ... Measured across both populations rather than assumed: 6, 8, 9 and 12 over the 96 pump.fun quote assets (src/quote_assets.rs; XMR is the single 12), and 5, 6, 8 and 9 over the LaunchLab allowlist (LAUNCHLAB_STONKFUN.md section 2.8). Never assume 9: ..."). The cited section, LAUNCHLAB_STONKFUN.md:618-619 (section 2.8, step 9), reads: "Read `quote_decimals` and `base_decimals` from `PoolState` (@19, @18) — **never assume 9**; measured 5, 6, 8, 9 and 11 across the allowlist." Both SPEC.md copies at line 212 say "Known to occur: 5, 6, 8, 9, 11 and 12" and flag the field "**Open-ended — read it, never assume it.**"

**Fix:** Rewrite the recorder.rs:819 doc-string to match the corrected SPEC wording: state the known set as 5, 6, 8, 9, 11 and 12, mark it open-ended rather than "measured across both populations" (which reads as exhaustive), and either drop the section-2.8 attribution for the 5/6/8/9 sub-list or correct it to 5, 6, 8, 9 and 11 as that section actually states.

**Correct value:** The known set is "5, 6, 8, 9, 11 and 12" (the LaunchLab sub-list attributed to section 2.8 is "5, 6, 8, 9 and 11"), and it must be framed as open-ended, not measured/closed. Separately, in the same sentence "96 pump.fun quote assets" is wrong: src/quote_assets.rs holds 95 entries (94 non-SOL).

**Verdict:** CONFIRMED, independently reproduced against both primary sources.

1. Code text reproduced verbatim. recorder.rs:819 reads: ("quote_decimals", "...Measured across both populations rather than assumed: 6, 8, 9 and 12 over the 96 pump.fun quote assets (src/quote_assets.rs; XMR is the single 12), and 5, 6, 8 and 9 over the LaunchLab allowlist (LAUNCHLAB_STONKFUN.md section 2.8). Never assume 9: ...").

2. The cited source contradicts it. LAUNCHLAB_STONKFUN.md section 2.8 begins at line 579 ("### 2.8 The ten-step recipe") and runs to line 624 (next heading "## 3" at line 625), so step 9 at lines 618-619 is inside the cited section. It reads: "Read `quote_decimals` and `base_decimals` from `PoolState` (@19, @18) - **never assume 9**; measured 5, 6, 8, 9 and 11 across the allowlist." The code attributes a 5/6/8/9 list to the one section that explicitly names 11.

3. Both SPEC copies were corrected, the code was not. /home/mdghlas/hft_system_decoded/docs/study_v3/SPEC.md:212 and /home/mdghlas/pump_scorer/docs/study_v3/SPEC.md:212 are byte-identical: "**Open-ended - read it, never assume it.** Known to occur: 5, 6, 8, 9, 11 and 12 ... 11 was found *live* on 2026-09-11 (the `oreoU2P8...` LaunchLab quote asset)". The code's "Measured across both populations rather than assumed" reads as exhaustive, the opposite of the SPEC's "Open-ended".

REFUTE ATTEMPTS THAT FAILED:
- No stale second copy: `find /home/mdghlas -name LAUNCHLAB_STONKFUN.md` returns exactly one file, so the code was not written against an older copy lacking 11.
- Not already qualified elsewhere in the code: recorder.rs:224-226 does say "never assumed to be 9 (`LAUNCHLAB_STONKFUN.md` section 2.8 step 9)" - that cross-reference is valid - but it lists no values, so it does not rescue line 819's closed list.
- Not a misread: I read both lines directly rather than relying on the auditor's quotes.

SEVERITY IS AT LEAST AS HIGH AS CLAIMED, because V4_DEFINITIONS is not an inert comment. recorder.rs:912 iterates V4_DEFINITIONS into the sidecar's `definitions`, and /home/mdghlas/pump_scorer/out/rows/recorder_meta.json (schema_version 4, 55 definitions, mtime 2026-09-12 14:56, alongside the live triggers_*.jsonl.gz files) contains the stale string verbatim. The live 5-day recording is shipping the contradicted definition into its own metadata now. Runtime behaviour is unaffected (engine.rs:1783 takes decimals from the embedded table; nothing branches on the prose list), so this is a doc/shipped-metadata defect, not a mis-scaling bug - which is why it is serious rather than fatal.

TWO ADDITIONAL FINDINGS THE AUDITOR MISSED:
(a) The 11-correction was applied reactively to 2.8 step 9 and the two SPECs only. LAUNCHLAB_STONKFUN.md:1038 (section 4.4) still says "40+ distinct quote mints with decimals 5, 6, 8 and 9" and :1239 (section 5.3) still says "`decimals` (measured 6 / 8 / 9 across the live set - never assume 9)". Both omit 11 and 12.
(b) A second wrong number inside the very same sentence, repeated in both SPEC copies: "the 96 pump.fun quote assets (src/quote_assets.rs)". That table has 95 entries - its own module header says index 0 is SOL, index 1 USDC, "2..=94 are QuoteControl entries 0..=92", "pins a hash of the first 95 entries", and the decimals tally "6 (41 entries), 8 (45), 9 (8) and 12 (XMR)" = 95, which I confirmed by counting the array (95 `QuoteAsset {` entries; distribution 6:41, 8:45, 9:8, 12:1; XMR is indeed the single 12). TARGET_CUSTOM_PAIRS.md:583 independently says "95 quote assets". So 96 matches no source.

Note on doc-vs-doc tension worth flagging to the parent: LAUNCHLAB:619 says 11 was "measured ... across the allowlist" while SPEC:212 says 11 was found live and is "in neither list". The two corrected texts disagree about whether 11 belongs to the allowlist, so the fix to recorder.rs should follow the SPEC's open-ended framing rather than copying either sub-list attribution uncritically.

---

## [13] serious -> minor

**Area:** doc/doc contradiction — SPEC.md provenance claim for decimals 11

**File:** /home/mdghlas/hft_system_decoded/docs/study_v3/SPEC.md:212 and /home/mdghlas/pump_scorer/docs/study_v3/SPEC.md:212 (identical copies)

**Claim:** SPEC.md explains decimals 11 as absent from the source lists because the asset launched after those lists were written. That provenance claim is false: two project documents written before SPEC.md already list 11 for that same allowlist. The correction to SPEC introduced a wrong justification.

**Evidence:** SPEC.md:212: "5, 6, 8 and 9 over the documented LaunchLab allowlist; 11 was found *live* on 2026-09-11 (the `oreoU2P8…` LaunchLab quote asset), **in neither list because it launched after both were written**." Contradicted by LAUNCHLAB_STONKFUN.md:619 (section 2.8, mtime Sep 11 10:21, before SPEC.md's Sep 11 20:57): "measured 5, 6, 8, 9 and 11 across the allowlist"; and by SCORER_V4_PLAN.md:218 (mtime Sep 11 10:21): "5 and 11 also exist in the allowlist." Both name 11 in the allowlist, so 11 was in the documented list, not absent from it.

**Fix:** Drop the "in neither list because it launched after both were written" clause. State instead that the documented LaunchLab allowlist already records 5, 6, 8, 9 and 11 (LAUNCHLAB_STONKFUN.md section 2.8 step 9; SCORER_V4_PLAN.md line 218), and that the 2026-09-11 live sighting of `oreoU2P8…` confirmed 11 rather than discovering it.

**Correct value:** The documented LaunchLab (StonkFun) allowlist decimals set is 5, 6, 8, 9 and 11 — not "5, 6, 8 and 9". The single 11-decimal allowlist asset is GODL (GodL6KZ9uuUoQwELggtVzQkKmU1LfqmDokPibPeDKkhF, SPL Token, 1 launch/48h), one of 384 allowlisted assets.

**Verdict:** CONFIRMED, and stronger than the auditor stated — I found the primary data file, which the auditor did not cite.

SPEC.md:212 (identical in /home/mdghlas/hft_system_decoded/docs/study_v3/SPEC.md and /home/mdghlas/pump_scorer/docs/study_v3/SPEC.md, mtime 2026-09-11 20:57) reads: "6, 8, 9 and 12 are measured over the 96 pump.fun quote assets (XMR is the single 12) and 5, 6, 8 and 9 over the documented LaunchLab allowlist; 11 was found *live* on 2026-09-11 (the `oreoU2P8…` LaunchLab quote asset), in neither list because it launched after both were written."

Contradicted by the allowlist's own source data, not merely by prose:
- /home/mdghlas/hft_system_decoded/docs/launchlab/stonkfun.json, key `.q3_quote_assets.table`: 384 rows, decimals histogram {5:3, 6:295, 8:34, 9:51, 11:1}. The single 11 is {"mint":"GodL6KZ9uuUoQwELggtVzQkKmU1LfqmDokPibPeDKkhF","symbol":"GODL","decimals":11,"token_program":"Tokenkeg…","launches_48h":1}.
- STONKFUN.md:358 (mtime Sep 11 07:50, ~13 h before SPEC): "Both StonkFun platform configs allow exactly the same 384 assets… Allowlist composition: 229 Token-2022 / 155 SPL Token; decimals 6 (295), 9 (51), 8 (34), 5 (3), 11 (1)." STONKFUN.md:575 repeats "182 non-SOL assets with 5, 6, 8, 9 or 11 decimals".
- LAUNCHLAB_STONKFUN.md:619 (mtime 10:21): "measured 5, 6, 8, 9 and 11 across the allowlist."
- SCORER_V4_PLAN.md:218 (mtime 10:25): "5 and 11 also exist in the allowlist."

So 11 was in the documented LaunchLab allowlist, recorded in three documents and one data file 10-13 hours before SPEC.md was corrected. Both halves of the offending clause are wrong: the enumeration omits 11, and the "because it launched after both were written" justification is false for the value 11.

Traced the origin of the wrong figure: LAUNCHLAB_STONKFUN.md:1038 says "The original census touched 303 distinct pools against 40+ distinct quote mints with decimals 5, 6, 8 and 9" — that is a census of one observation window, not the allowlist. SPEC took that window set and relabelled it "the documented LaunchLab allowlist".

Checked the standard refutation routes and none apply:
- Different quantities? No. STONKFUN.md:358 and SPEC.md:212 both claim to describe the same population, "the documented LaunchLab allowlist", and stonkfun.json shows it contains an 11.
- Qualified elsewhere? No. RESUME_STATE.md:535 ("STILL OPEN" item 2) flags only that src/recorder.rs omits 11 and asserts "Both SPEC.md copies are already fixed" — the bad provenance is believed correct, not labelled historical. RESUME_STATE.md:301 in fact propagates the same wrong set: "nor the documented LaunchLab allowlist (5/6/8/9)".
- Is the asset-level claim true? Partly, and it does not rescue the sentence. OREO itself (oreoU2P8…) is genuinely absent from stonkfun.json and custom_pairs.json, and book.json's note plus RESUME_STATE.md:287 confirm it "launched after that scan was taken". But the value 11 was already documented via GODL, and the enumeration "5, 6, 8 and 9 over the documented LaunchLab allowlist" is false on its own regardless of how the pronoun in "because it launched" is read.

Severity downgraded from the claimed "serious" to minor: the error is confined to provenance and to one enumeration inside a table cell. The operative instruction in the same cell ("Open-ended — read it, never assume it") is correct, the stated known set {5,6,8,9,11,12} is correct, and no code, threshold or downstream number depends on the clause. It is a real, reproducible factual contradiction introduced by a correction, worth fixing, but nothing computes from it.

Proposed fix is right, with one sharpening: the allowlist figure should read "5, 6, 8, 9 and 11 over the documented LaunchLab allowlist (384 assets; the single 11 is GODL, stonkfun.json .q3_quote_assets.table; STONKFUN.md section on allowlist composition)", and the live sighting of oreoU2P8… should be described as the first time 11 was seen in live traffic — the asset was new, the decimals value was not.

Adjacent, same sentence, NOT part of this claim and not verified as an error: SPEC says "the 96 pump.fun quote assets" while docs/custom_pairs/custom_pairs.json reports total_quote_assets 95, custom_allowlist_count 93, and an `assets` array of 93 with histogram {6:40, 8:45, 9:7, 12:1}. The decimals set 6/8/9/12 and "XMR is the single 12" (WXMRyRZhsa19ety5erZhHg4N3xj3EVN92u94422teJp) both check out exactly; only the count 96 is unreconciled, and it may legitimately count differently (93 custom + always_available). Flagging as a lead, not a finding.

---

## [14] serious -> minor

**Area:** number disagrees with cited source — pump.fun quote asset count

**File:** /home/mdghlas/pump_scorer/src/recorder.rs:819; /home/mdghlas/hft_system_decoded/docs/study_v3/SPEC.md:212; /home/mdghlas/pump_scorer/docs/study_v3/SPEC.md:212

**Claim:** Both the code doc-string and both SPEC copies size the pump.fun quote-asset population at 96. The file each cites contains 95. No source in the project states 96.

**Evidence:** recorder.rs:819: "6, 8, 9 and 12 over the **96** pump.fun quote assets (src/quote_assets.rs; XMR is the single 12)"; SPEC.md:212 repeats "measured over the **96** pump.fun quote assets (XMR is the single 12)". The cited file src/quote_assets.rs contains exactly 95 `QuoteAsset { ... }` literals, and pins that count in its own test: `const PINNED_LEN: usize = 95;` (quote_assets.rs:280) with `assert_eq!(QUOTE_ASSETS.len() - 2, 93);` (quote_assets.rs:345, i.e. 93 after SOL and USDC). The upstream source agrees: docs/custom_pairs/custom_pairs.json gives `quote_assets.total_quote_assets = 95` and `quote_assets.custom_allowlist_count = 93`. SCORER_V4_PLAN.md:192 likewise says "all 93 allowlisted quote assets".

**Fix:** Replace 96 with the figure the intended population actually has, in all three places: 95 if counting the whole embedded table (which is what carries the 6/8/9/12 decimals set, SOL and USDC included), or 93 if counting the custom-pair allowlist after SOL and USDC. Keep it consistent with `PINNED_LEN` so the assertion in quote_assets.rs remains the single source of truth.

**Correct value:** 95

**Verdict:** CONFIRMED, with two corrections to the auditor and a severity downgrade.

Reproduced independently:
- recorder.rs:819 says "6, 8, 9 and 12 over the 96 pump.fun quote assets (src/quote_assets.rs; XMR is the single 12)". Both SPEC.md copies at line 212 say "measured over the 96 pump.fun quote assets (XMR is the single 12)". The two SPEC copies are byte-identical (diff -q silent).
- src/quote_assets.rs contains exactly 95 array literals. A naive `grep -c 'QuoteAsset {'` returns 96, but the extra hit is the type declaration `pub struct QuoteAsset {` at line 56, not a table row. Index comments run "// 0: SOL" through "// 94: DELL" = 95 entries.

The decimals tally proves the 95-row table is the population the sentence means: parsing the array gives {6: 41, 8: 45, 9: 8, 12: 1}, summing to 95, with XMR the single 12 — exactly the set and the "single 12" the sentence attributes to its "96". The file's own module header states the same tally in prose ("The table holds 6 (41 entries), 8 (45), 9 (8) and 12 (XMR ...)"). The test pins the length at exactly 95: `const PINNED_LEN: usize = 95;` (line 280) and `assert_eq!(QUOTE_ASSETS.len() - 2, 93);` (line 345). Upstream agrees: custom_pairs.json has total_quote_assets = 95, custom_allowlist_count = 93, assets list length 93, always_available length 2; CUSTOM_PAIRS.md:145 says "Total quote assets = 95: the 93 above, plus SOL and USDC"; TARGET_CUSTOM_PAIRS.md:583 says "The address space is 95 quote assets".

No alternative reading gives 96. The only arithmetic that would (93 + SOL + USDC + wSOL) is explicitly excluded: wSOL is not a table entry, and lookup() folds it onto SOL index 0 (quote_assets.rs:72, asserted line 309); CUSTOM_PAIRS.md:145 states "USDC and wSOL are not in the 93".

Correction 1 to the auditor: "No source in the project states 96" is false. recovered/RESUME_STATE.md:136 states "MEASURED: pump quote table = 96 assets, decimals {6, 8, 9, 12} (XMR is the single 12)" and :301 repeats "the 96-asset pump table". That is the origin of the error rather than corroboration — my own working note, labelled MEASURED, contradicted by the file it claims to have measured. It makes the finding broader: five instances, not three.

Correction 2 (aggravating, missed by the auditor): the wrong number is live. /home/mdghlas/pump_scorer/out/rows/recorder_meta.json (schema_version 4, modified today 14:56, i.e. the running 5-day recording) carries the string verbatim in its definitions block.

Correct value is 95, not 93: the sentence cites src/quote_assets.rs as a whole, and the 6/8/9/12 distribution and the single 12 are properties of the full 95-entry table (including SOL and USDC). 95 also matches PINNED_LEN, keeping the test assertion as the single source of truth.

Severity downgraded from "serious" to "minor": nothing in the code reads the count — quote_decimals is read per asset from the table, never derived from its length — the decimals set reported is correct, and no row value, computation or decision changes. It is a provenance error in a definition string, aggravated only by being replicated five times and shipped into a live artifact.

Separate, adjacent issue found in the same sentence (not part of this claim, worth its own audit item): recorder.rs:819 and SPEC.md:212 cite "5, 6, 8 and 9 over the LaunchLab allowlist (LAUNCHLAB_STONKFUN.md section 2.8)", but that section's step 9 (LAUNCHLAB_STONKFUN.md:619) reads "measured 5, 6, 8, 9 and 11 across the allowlist". SPEC.md:212 further reasons that decimals 11 was "in neither list because it launched after both were written", which the cited source contradicts.

---

## [15] serious -> serious

**Area:** exit engine — quick class figures (blueprint + V2 vs ANALYSIS_REPORT)

**File:** math_engine_blueprint.json line 4576 (exit_engine.exit_classes.quick); MATH_ENGINE_V2.md line 137

**Claim:** The blueprint's quick-class block is the superseded pre-verification recount and contradicts ANALYSIS_REPORT §7 on five numbers at once (n, PnL, the 35/40 split, and both price percentiles). ANALYSIS_REPORT is the correct one; the blueprint was never updated after the verifier corrected it, and MATH_ENGINE_V2 §6 then propagated the wrong figures into the copycat spec. So the answer to 'is ANALYSIS_REPORT wrong' is no — the blueprint and V2 are.

**Evidence:** Blueprint: "quick": {"n": 758, "share": 0.377, "pnl_sol": 290.27, "P0": {"35": 0.7, "40": 0.28}, "slot_rel_hist": {"0": 479, "1": 214, "2": 65}, "price_x_at_sell": {p10 1, p50 1.11, p90 1.32}}. MATH_ENGINE_V2.md §6: "His quick class made +290 SOL on 758 positions (62% win) at 1.00 / 1.11 / 1.32x". ANALYSIS_REPORT.md §7: "Quick class (766 positions, +294 SOL, win 62%): 35% (59%) or 40% (37%) sold at T+0 (483) / T+1 (217) / T+2 (66) ... at price 1.00 / 1.13 / 1.37x". Contradicted by the verifier that produced the correction, recovered/session2/results/verdict_a85fde6f2a3049c69.json (E5 is in its "confirmed" list), additional_findings[0]: "E5 quick-chunk composition on full coverage: n=766 (P0 35: 451 = 59%, 40: 280 = 37%, 33: 19, 50: 8, 30: 8), slot_rel 0/1/2 = 483/217/66 ... PnL +294.4 SOL, win 0.624, price at sell p10/p50/p90 = 1.00/1.13/1.37x ... The agent's 0.70/0.28 P0 split came from a 449-position partial-coverage subset (decide2.out lines 8-9)." The 758 set is traceable to the pre-correction agent file recovered/session2/results/exit_engine_results.json, whose exit_classes note reads "counts on the 2,012 single-buy positions; slot0_share / slots_after_create from token_ctx coverage". The stale pair has since been re-cited as fact in docs/study_final/redteam_findings.md lines 376-388 ("exit_classes.quick: n 758, pnl_sol 290.27 ... Exact.").

**Fix:** Set exit_engine.exit_classes.quick to n 766, pnl_sol 294.4, win 0.624, P0 {35: 0.59, 40: 0.37, other: 0.04}, slot_rel_hist {0: 483, 1: 217, 2: 66}, price_x_at_sell {p10 1.00, p50 1.13, p90 1.37}, and recompute `share` against the stated denominator (766/2,012 = 0.381). Update MATH_ENGINE_V2.md line 137 to "+294 SOL on 766 positions (62% win) at 1.00 / 1.13 / 1.37x". Also fix the stale n in exit_engine.decision_thresholds_verified.T0_quick_chunk_trigger ("keep is exact vs actual balance in 758/758"), which counts the same population.

**Correct value:** exit_engine.exit_classes.quick should read n 766, pnl_sol 294.4, win 0.624, P0 {35: 0.59 (451), 40: 0.37 (280), 33: 19, 50: 8, 30: 8}, slot_rel_hist {0: 483, 1: 217, 2: 66}, price_x_at_sell {p10 1.00, p50 1.13, p90 1.37}. MATH_ENGINE_V2.md:137 and math_engine_v2.json:336 should read "+294 SOL on 766 positions (62% win) at 1.00 / 1.13 / 1.37x". EXCEPTION: do NOT change decision_thresholds_verified.T0_quick_chunk_trigger ("758/758") — a verifier independently asserts that figure; and share 0.381 is an inference, not a verified value.

**Verdict:** CONFIRMED — I reproduced every contradiction independently.

Blueprint line 4576 (exit_engine.exit_classes.quick): n 758, share 0.377, pnl_sol 290.27, P0 {35: 0.7, 40: 0.28}, slot_rel_hist {0:479, 1:214, 2:65}, price_x_at_sell {p10 1, p50 1.11, p90 1.32}. ANALYSIS_REPORT.md:205, under "## 7. Exit engine": "Quick class (766 positions, +294 SOL, win 62%): 35% (59%) or 40% (37%) sold at T+0 (483) / T+1 (217) / T+2 (66) ... at price 1.00 / 1.13 / 1.37x". The verifier verdict_a85fde6f2a3049c69.json additional_findings[0] matches ANALYSIS_REPORT digit for digit and says outright: "The agent's 0.70/0.28 P0 split came from a 449-position partial-coverage subset (decide2.out lines 8-9)." The blueprint's exact figures trace to the pre-correction agent file exit_engine_results.json, whose qualifying note ("counts on the 2,012 single-buy positions; slot0_share ... from token_ctx coverage") the blueprint dropped, along with the "33/50": 0.02 component — so its P0 sums to only 0.98.

Corroboration beyond the auditor's evidence:
1. The SECOND verifier file (verdict_a77982f43336bcdca.json), independent and same-timestamped, gives "20697: 35:255/40:99, 20698: 35:196/40:181" = 451/280 (n=731 for the 35+40 subset of 766) — the corrected split reached twice, independently.
2. Arithmetic impossibility: 0.70 x 758 = 531 positions at P0=35, but only 451 exist in the full set. The splits cannot both describe the quick class whichever n is right. Both histograms are self-consistent (479+214+65=758; 483+217+66=766).
3. The "73%/22%" in the second verdict is explicitly scoped "within the dominant 1.7M tier (471 quick sells)" — confirming tier subsets differ from the class-wide split, exactly as the verifier said of the 449-position subset.
4. The blueprint is uniformly pre-verification wherever ANALYSIS_REPORT differs, so this is systematic, not an isolated number: blueprint sell_mechanics.multicast.jito_share = 0.27 vs the verdict's "Jito share of multicast sells is 36%" (ANALYSIS_REPORT: "36-40%"); close_account_policy.standalone_close_sweep.ok = 133 vs the verdict's "114 ok ... The agent's '133 ok' included 19 WSOL-unwrap closes".
5. Timeline: exit_engine_results.json 09-06 20:45 -> both verdicts 09-06 21:07 -> blueprint snapshot 09-06 21:57 (byte-identical to the current top-level file) -> ANALYSIS_REPORT 09-07 18:30 (766) -> MATH_ENGINE_V2.md 09-07 18:43 (758). V2 was written 13 minutes AFTER the corrected report and still took the stale figures.

Refutation paths tested and rejected: (a) "different quantities, both right" — the verifier frames 766 as a correction of the same E5 composition on the same 2,012 single-buy population at full token_ctx coverage (2,012 vs the agent's 1,221); (b) "blueprint labelled historical" — _meta has no such label, exit_classes carries no note, README calls it "Machine-readable constants of that target system", and it lists ANALYSIS_REPORT.md as a companion; (c) "V2 is qualified" — MATH_ENGINE_V2.md:137 tags the statistics **[proven]**, defined in its own header as "exact on the target's 48 h dataset"; (d) "ANALYSIS_REPORT is the outlier" — it is the only file matching the verifiers, and 766 appears exactly once repo-wide.

Propagation: the auditor named three sites; there are four. The missed one is math_engine_v2.json:336 (exit_engine.T0_quick_chunk.target_evidence): "quick class 758 positions, +290 SOL, win 62%, ... 1.00/1.11/1.32x". Plus MATH_ENGINE_V2.md:137 and docs/study_final/redteam_findings.md:376/378/388 (stamped "Exact.").

PARTIAL OVERREACH IN THE PROPOSED FIX: changing decision_thresholds_verified.T0_quick_chunk_trigger ("keep is exact vs actual balance in 758/758") to 766/766 is NOT supported. That sentence is a verbatim lift from verdict_a77982f43336bcdca.json confirmed[E5]: "quick sells are built after the fill: keep is exact against the actual balance in 758/758 while the fill never equals the buy's min_tokens_out". A verifier asserts that 758/758, so it is plausibly a different denominator (quick sells with a checkable balance), not the stale class n. Likewise share 0.381 is an inference: neither verdict restates the class share, and the blueprint never states the 2,012 denominator (it lived in the dropped note).

Severity serious: seven figures wrong in the project's canonical machine-readable file, propagated into four documents, one of them tagged [proven]. The P0 error is qualitative (35% leading 2.5:1 vs the true 1.6:1), not a rounding drift. It is descriptive evidence text rather than an operative constant the scorer computes on, which is the only thing holding it below fatal.

---

## [16] serious -> serious

**Area:** exit engine — the 40% vs 35% first-chunk claim in the V2 design doc

**File:** MATH_ENGINE_V2.md line 137

**Claim:** MATH_ENGINE_V2 justifies its 40% quick-chunk default with a comparison that its own cited source does not support: the +53/+0.06 pair is the PnL of two specific two-chunk ladder families (40/rest and 35/rest), not of the 40%-first and 35%-first populations. Taken at the first-chunk level the claim inverts — the largest 35%-first families are the best performers in the table.

**Evidence:** MATH_ENGINE_V2.md §6: "the 40% first chunk beat the 35% one (+53 SOL at 65% win vs +0.06 SOL at 38%) **[proven]**". Source, math_engine_blueprint.json exit_engine.ladders_pct_of_original: {"P": [40, "rest"], positions 212, pnl_sol 53.28, win 0.65} and {"P": [35, "rest"], positions 223, pnl_sol 0.06, win 0.38} — two ladder families, not first-chunk classes. The same list gives the other 35%-first families: {"P": [35, 60, "rest"], 105, pnl_sol 53.36, win 0.88} and {"P": [35, 30, 30, "rest"], 63, pnl_sol 41.34, win 0.83}, against the 40%-first {"P": [40, 30, "rest"], 93, 39.05, 0.61} and {"P": [40, 20, 20, "rest"], 58, 4.67, 0.40}. ANALYSIS_REPORT.md §7 lists the same rows correctly as ladder families and attributes the first-chunk choice elsewhere: "The 35% vs 40% first chunk is a per-profile constant configured together with the quick sell's priority-fee tier" — matching blueprint exit_engine.decision_thresholds_verified.quick_chunk_pct_35_vs_40, which offers no PnL comparison at all.

**Fix:** Replace the parenthetical with the ladder-family statement the source actually supports — e.g. "the 40/rest ladder returned +53 SOL at 65% win against +0.06 SOL at 38% for 35/rest, while the 35/60/rest family returned +53 SOL at 88%" — and drop the [proven] tag from any first-chunk-level preference, since the blueprint records the 35-vs-40 choice as an unexplained per-profile constant tied to the sell fee tier.

**Correct value:** No individual number is wrong; the attribution and the confidence tag are. The +53 SOL / 65% win and +0.06 SOL / 38% win belong to the 40/rest and 35/rest ladder families (212 and 223 positions), not to 40%-first and 35%-first classes. At first-chunk level the blueprint supports no ranking at all: aggregating the rows that report PnL gives 35-first +94.76 SOL over 391 positions (+0.242/position) against 40-first +97.00 SOL over 363 positions (+0.267/position) — not separated, and not inverted either. Corrected sentence: "the 40/rest ladder returned +53 SOL at 65% win against +0.06 SOL at 38% for 35/rest, while the 35/60/rest family returned +53 SOL at 88% [proven, ladder level]"; the [proven] tag must be dropped from any 40-vs-35 first-chunk preference, which the blueprint records as a per-profile constant tied to the quick sell's priority-fee tier (P0=40 share drifting 0.11 to 0.68 per 3h block).

**Verdict:** CONFIRMED, with one sub-claim of the auditor's corrected.

What I reproduced independently:

1. MATH_ENGINE_V2.md:137 reads: "His quick class made +290 SOL on 758 positions (62% win) at 1.00 / 1.11 / 1.32x (p10/p50/p90), and the 40% first chunk beat the 35% one (+53 SOL at 65% win vs +0.06 SOL at 38%) **[proven]**."

2. The cited figures are verbatim two LADDER FAMILIES in math_engine_blueprint.json -> exit_engine.ladders_pct_of_original: {"P":[40,"rest"], positions 212, pnl_sol 53.28, win 0.65} and {"P":[35,"rest"], positions 223, pnl_sol 0.06, win 0.38}. They are not 40%-first and 35%-first populations.

3. The blueprint contains NO first-chunk-level PnL comparison anywhere. exit_engine.exit_classes.quick carries only "P0": {"35": 0.7, "40": 0.28} — usage shares, with no pnl split. And exit_engine.decision_thresholds_verified.quick_chunk_pct_35_vs_40 records: "verdict": "per-profile constant tied to the quick sell's priority-fee tier (cu_price 202,500 -> 40% 66/66; 4.8M -> 35% 55/55; 4.5M -> 35% 48/48; ...); regime drifts over time (P0=40 share per 3h block 0.11..0.68)" — a configuration fact, no performance claim. So the **[proven]** tag on a first-chunk-level preference has no support in the cited source.

4. Corroborated by a second project document: ANALYSIS_REPORT.md:243 lists "the 35% vs 40% first-chunk choice (unexplained)" under Inferred, and ANALYSIS_REPORT.md:208 gives the per-profile/fee-tier account. ANALYSIS_REPORT.md:204 lists the same rows correctly as ladder families.

5. Internal contradiction inside MATH_ENGINE_V2.md itself, three lines later. Line 140: "prefer the 40/30/rest or 35/60/rest families (+39 SOL at 61% and +53 SOL at 88% win)" — the document recommends a 35%-first ladder as one of its two best families immediately after declaring the 40% first chunk proven superior to the 35% one. The companion math_engine_v2.json:336 states the evidence CORRECTLY at ladder level ("the 40/rest +53 SOL win 65% vs 35/rest +0.06 win 38%"), and :355 repeats the 35/60/rest recommendation — the MD is the only place the ladder comparison is promoted to a first-chunk-class claim.

6. Refutation routes closed: MATH_ENGINE_V2.md never contains the words "profile", "fee tier" or "unexplained", so the blueprint's qualification is not restated elsewhere in that document.

WHERE THE AUDITOR OVERREACHED: its statement that "taken at the first-chunk level the claim inverts" is not supported. Aggregating every ladder row that reports PnL gives 35-first = +94.76 SOL over 391 positions (+0.242/position) against 40-first = +97.00 SOL over 363 positions (+0.267/position). The direction does not reverse; the two first-chunk classes are a wash, marginally favouring 40. What is true is that the single best row in the table is 35/60/rest (+53.36, win 0.88) against 40/rest (+53.28, win 0.65). The correct characterisation is "not separated", not "inverted", and the proposed fix should say so rather than asserting a reversal.

Net: the numbers quoted are individually right, but they are attributed to the wrong unit of analysis and stamped [proven] for a conclusion the blueprint explicitly records as an unexplained per-profile constant — and the same document contradicts that conclusion three lines later. Serious, because this parenthetical is the only evidence offered for the engine's 40% quick-chunk default.

---

## [17] serious -> serious

**Area:** exit engine — TWAP class entry age (blueprint field vs its own corrections log vs ANALYSIS_REPORT)

**File:** math_engine_blueprint.json line 4644 (exit_engine.exit_classes.twap.slots_after_create_p50) vs line 5349 (verifier_corrections_log X7)

**Claim:** The two figures are the same quantity — entry_slot minus create_slot, p50, for the TWAP class — not different measurements. 102 was refuted by the adversarial verifier and replaced by 333, but only the corrections log inside the blueprint was updated; the data field still holds the refuted value. ANALYSIS_REPORT's 333 is correct; the blueprint contradicts itself.

**Evidence:** math_engine_blueprint.json: "twap": {... "slots_after_create_p50": 102}, while the same file's verifier_corrections_log entry X7 reads "TWAP entries are old tokens (p50 333 slots after create), AMM entries only half TWAP". The verdict behind X7, recovered/session2/results/verdict_a85fde6f2a3049c69.json, lists E7 under "refuted": "Three of the numbers do not reproduce on full token_ctx coverage (2,012 single-buy positions, all covered now; the agent had 1,221). (a) TWAP entries are NOT '~102 slots after creation': entry_slot - create_slot p10/p50/p90 = 22/333/2,790,466 slots ... first_tx.create is False for 241/242 TWAP tokens", with corrected_claim "... entry p50 333 slots after creation". The 102 traces to the pre-correction agent output recovered/session2/results/exits.json, whose prose says "Class is tied to the ENTRY strategy (token_ctx, 1,221 covered positions) ... TWAP = cut-ins on existing curves (1% slot-0, entered ~102 slots after create ... all AMM entries)" — the same sentence whose 'all AMM entries' half X7 also refutes (33 of 67).

**Fix:** Set exit_engine.exit_classes.twap.slots_after_create_p50 to 333 (and ideally carry p10/p90 = 22/2,790,466 plus the note that the create tx predates the fetched window for 241 of 242 TWAP tokens, which is why the tail is unbounded). Delete or annotate the neighbouring refuted claim "includes_all_AMM_entries" in the same object. ANALYSIS_REPORT.md §7 needs no change.

**Correct value:** 333 (entry_slot - create_slot p50 for the TWAP exit class; full distribution p10/p50/p90 = 22 / 333 / 2,790,466 slots, n = 2,012 single-buy positions)

**Verdict:** Independently reproduced; the finding holds.

SAME FILE, TWO VALUES. math_engine_blueprint.json:4644 has exit_engine.exit_classes.twap.slots_after_create_p50 = 102, inside {"twap": {"n": 261, "share": 0.13, "pnl_sol": 6.78, "win": 0.4, ..., "slot0_share": 0.01, "slots_after_create_p50": 102}}. The same file's verifier_corrections_log at line 5349 reads "X7 TWAP entries are old tokens (p50 333 slots after create), AMM entries only half TWAP".

SAME QUANTITY, NOT TWO DIFFERENT MEASUREMENTS. recovered/session2/results/exits.json contains a byte-identical twap object (same n=261, same slot0_share 0.01, same slots_after_create_p50 102) and its prose defines the field: "TWAP = cut-ins on existing curves (1% slot-0, entered ~102 slots after create, 3.0/2.0/3.5/4.0 SOL buys, all AMM entries)" - i.e. entry_slot minus create_slot, p50, TWAP class. That is exactly the quantity the verifier recomputed.

THE 102 WAS EXPLICITLY REFUTED. recovered/session2/results/verdict_a85fde6f2a3049c69.json lists E7 under "refuted": "Three of the numbers do not reproduce on full token_ctx coverage (2,012 single-buy positions, all covered now; the agent had 1,221). (a) TWAP entries are NOT '~102 slots after creation': entry_slot - create_slot p10/p50/p90 = 22/333/2,790,466 slots ... first_tx.create is False for 241/242 TWAP tokens", corrected_claim "... entry p50 333 slots after creation". So 102 came from a 1,221-position partial-coverage subset and 333 from full coverage.

THE PROSE REPORT IS ALREADY FIXED; THE BLUEPRINT IS NOT. ANALYSIS_REPORT.md:205: "TWAP class (261, existing curves entered p50 333 slots after creation)". The correction was applied to the report and to the blueprint's own corrections log, but not to the blueprint's data field - exactly the reactive-fix pattern the user complained about.

REFUTATION AVENUES CHECKED AND CLOSED:
- Not labelled historical/superseded. _meta holds target_wallet, window, dataset, units, confidence_legend, companion_files, critic_open_gaps and says nothing about the corrections log. grep -i "supersede|takes precedence|overrides|corrections_log" over the whole file matches only the key declaration at line 5323. exit_engine's keys (chunk_arithmetic, ladders_pct_of_original, exit_classes, schedule_after_quick_chunk, tick_schedule, ...) include no provenance/note/confidence scalar flagging exit_classes as raw agent output - unlike math_engine_v2.json, which does use explicit "provenance" fields. README.md:10 calls the blueprint "Machine-readable constants of that target system", so a consumer reads the field, not a free-text log 700 lines later.
- Not a different population. The blueprint's only other slots_after_create entries are genuinely different quantities and do not conflict: /entry_engine/wallet_follow_cut_in/pre_entry_400ms_window/slots_after_create_p25_p50_p75 = [3.0, 46.0, 215.5] (all cut-in entries, a different subpopulation from the TWAP exit class) and two Spearman coefficients under /landing_engine/dynamic_scaling_verdict (null for SLOT0, 0.1989 for CUTIN). Line 4644 is the only TWAP-class p50.
- The corrected value is nowhere in the blueprint as data: 333, 2790466 and 0.033 appear as blueprint data values 0 times; the file's only "333" is the X7 log string.

SEVERITY. Serious, as claimed: the primary machine-readable deliverable contradicts itself by 3.3x on a figure its own adversarial verifier refuted, with no reader convention making the stale field safe. Not fatal - downstream use is limited, since math_engine_v2.json's derived gate "applies: T2 entries on curves older than ~100 slots" is a threshold rather than a central estimate and remains consistent with p50 333.

CORRECTION TO THE AUDITOR'S PROPOSED FIX (not to the finding): it says to delete or annotate a neighbouring key "includes_all_AMM_entries" in the same object. No such key exists - "AMM_entries" and "includes_all_AMM" each occur 0 times in math_engine_blueprint.json. The refuted "all AMM entries" half (in fact 33/67) survives only in the prose of the archived agent output recovered/session2/results/exits.json, not in a deliverable. The remediation is therefore the single field at line 4644: set it to 333, ideally carrying p10/p90 = 22/2,790,466 and the note that the create tx predates the fetched window for 241 of 242 TWAP tokens.

---

