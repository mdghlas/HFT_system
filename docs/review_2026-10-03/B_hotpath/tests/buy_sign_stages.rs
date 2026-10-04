// Proposed test — paste INSIDE `mod tests { ... }` at the end of bot/src/templates/buy.rs
// (it uses that module's private helpers `world()`, `params()`, and `test_support::*`).
//
// What it measures (review B, question 2 and 6): the per-copy cost of the BUY build on the hot
// thread, split into (a) `BuyCopyBuilder::new` (once per intent), (b) the first batch of 7, (c)
// the second batch of 28 — the live burst table has 35 paths (bot/engine/FINAL_MATH_ENGINE_L1.json
// landing.burst.buy) and `landing.burst_first_batch` = 7 (bot/config.burst.json) — and (d) the
// pieces of one copy: the raw ed25519 signature over the ~1.1 KB message, the base58 of one
// signature (`runtime/build.rs` `copy_signature`, 35 per intent before/around the sends), so the
// non-signing overhead per copy (compile + 2 serialisations + sha256 + clones) is the difference.
//
// Run (one job, release, on the laptop or the box; nothing else compiling):
//   cd bot && nice -n 10 cargo test --release --lib --jobs 2 \
//       templates::buy::tests::stage_costs_of_the_burst_build -- --ignored --nocapture
// Prints p50 / p99 in microseconds.  #[ignore] so the normal suite never runs it.

    #[test]
    #[ignore]
    fn stage_costs_of_the_burst_build() {
        use solana_signer::Signer;
        use std::time::Instant;

        fn pct(v: &mut Vec<f64>, q: f64) -> f64 {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[((v.len() as f64 - 1.0) * q).round() as usize]
        }
        fn report(name: &str, mut v: Vec<f64>) {
            let p50 = pct(&mut v, 0.50);
            let p99 = pct(&mut v, 0.99);
            eprintln!("{name:<44} n={:>5}  p50={p50:>9.1} us  p99={p99:>9.1} us", v.len());
        }

        let w = world();
        let p = params(&w, EnvelopeKind::Legacy);
        // 35 copies, each with its own tip account and a priority, like the burst table
        let fees: Vec<CopyFees> = (0..35u8)
            .map(|i| CopyFees {
                priority_fee_lamports: 10_000 + u64::from(i),
                tip: if i == 34 { None } else { Some(Tip { account: Pubkey::new_from_array([0x80 + i; 32]), lamports: 1_100_000 }) },
            })
            .collect();
        const N: usize = 300;
        let (mut t_new, mut t_b1, mut t_b2, mut t_all, mut t_per_copy) = (vec![], vec![], vec![], vec![], vec![]);
        let mut last_unsigned = Vec::new();
        // warm-up (page faults, lazy statics, CPU feature detection)
        for _ in 0..20 {
            let b = BuyCopyBuilder::new(&p).unwrap();
            let _ = b.build(&w.hot, &fees).unwrap();
        }
        for _ in 0..N {
            let t0 = Instant::now();
            let b = BuyCopyBuilder::new(&p).unwrap();
            let t1 = Instant::now();
            let first = b.build(&w.hot, &fees[..7]).unwrap();
            let t2 = Instant::now();
            let second = b.build(&w.hot, &fees[7..]).unwrap();
            let t3 = Instant::now();
            t_new.push((t1 - t0).as_secs_f64() * 1e6);
            t_b1.push((t2 - t1).as_secs_f64() * 1e6);
            t_b2.push((t3 - t2).as_secs_f64() * 1e6);
            t_all.push((t3 - t0).as_secs_f64() * 1e6);
            t_per_copy.push((t3 - t1).as_secs_f64() * 1e6 / 35.0);
            last_unsigned = first[0].built.unsigned.clone();
            std::hint::black_box((first, second));
        }
        // the signature alone, over the same message bytes
        let mut t_sign = vec![];
        for _ in 0..N {
            let t0 = Instant::now();
            let s = w.hot.sign_message(&last_unsigned);
            t_sign.push(t0.elapsed().as_secs_f64() * 1e6);
            std::hint::black_box(s);
        }
        // one base58 signature (runtime/build.rs copy_signature; 35 per BUY on the hot thread)
        let sig = w.hot.sign_message(&last_unsigned);
        let mut t_b58 = vec![];
        for _ in 0..N {
            let t0 = Instant::now();
            let s = bs58::encode(sig.as_ref()).into_string();
            t_b58.push(t0.elapsed().as_secs_f64() * 1e6);
            std::hint::black_box(s);
        }
        eprintln!("message bytes {}", last_unsigned.len());
        report("BuyCopyBuilder::new (once per intent)", t_new);
        report("first batch, 7 copies", t_b1);
        report("second batch, 28 copies", t_b2);
        report("new + all 35 copies", t_all);
        report("per copy (both batches / 35)", t_per_copy);
        report("ed25519 sign alone (1 copy)", t_sign);
        report("bs58 of one signature", t_b58);
    }
