//! Review batch 10 (2026-10-04): the paper book's side of `paper.age_out` — the row an age-out
//! copy writes, and that every other row stays the bytes it was.

use std::path::PathBuf;

use super::*;
use crate::engine_json::Base;
use crate::paper::{ArmSwitches, OwnFillIn, PaperLine};
use crate::types::Lane;
use crate::wire::events::{Trade, TradeTail};

fn pk(b: u8) -> Pubkey {
    Pubkey::new_from_array([b; 32])
}

fn spec() -> ExitSpecPinned {
    ExitSpecPinned { base: Base::Tick(1), lead_sell_lam: 500_000_000, creator_sell_lam: 500_000_000, timeout_k: 90, overlay_flow: None, overlay_green: None, protect: true }
}

fn key(mint: Pubkey, slot: u64) -> TriggerKey {
    TriggerKey { lane: Lane::W, mint, slot, lead: pk(4), lead_txi: 5 }
}

fn trade(mint: Pubkey, user: Pubkey, is_buy: bool, sol: u64, vs: u64, vt: u64) -> Trade {
    Trade {
        mint,
        sol_amount: sol,
        token_amount: 1_000_000,
        is_buy,
        user,
        timestamp: 0,
        virtual_sol_reserves: vs,
        virtual_token_reserves: vt,
        real_sol_reserves: vs.saturating_sub(30_000_000_000),
        real_token_reserves: 700_000_000_000_000,
        fee_recipient: pk(7),
        fee_basis_points: 95,
        fee: 0,
        creator: pk(9),
        creator_fee_basis_points: 30,
        creator_fee: 0,
        track_volume: false,
        total_unclaimed_tokens: 0,
        total_claimed_tokens: 0,
        current_sol_volume: 0,
        last_update_timestamp: 0,
        tail: TradeTail::default(),
    }
}

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("hft-paper-age-out-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const R1: (u64, u64) = (33_000_000_000, 1_000_000_000_000_000);
const UNKNOWN: AgeOutTag = AgeOutTag { age_slots: None, skip: AgeSkip::AgeUnknown };
const OLDER: AgeOutTag = AgeOutTag { age_slots: Some(459), skip: AgeSkip::AgeOutOfRange };

/// 96 slots of trades on `mint` from `first_slot`, a boundary after each.
fn market(book: &mut PaperBook, mints: &[Pubkey], first_slot: u64) {
    for k in 0..=95u64 {
        let slot = first_slot + k;
        for (i, mint) in mints.iter().enumerate() {
            let tr = trade(*mint, pk(7), k % 3 != 2, 100_000_000, R1.0 + k * 100_000_000 + i as u64, R1.1 - k * 1_000_000_000_000);
            book.on_trade(mint, slot, 10 + i as u32, &tr);
        }
        book.on_slot_boundary(slot + 1);
    }
}

fn lines(d: &std::path::Path, stamp: &str) -> Vec<String> {
    std::fs::read_to_string(d.join(format!("paper_positions_{stamp}.jsonl"))).unwrap().lines().map(String::from).collect()
}

/// What an age-out copy IS: the position an acted trigger opens — the same fill (`R1`, right
/// behind the lead's buy), the same two sizes, the same arms, the same figures — written with
/// `ev = "paper_age_out"` and two more fields, `age_slots` (a number, or `null` when the age is
/// unknown) and `skip`.  Take the two fields out and put the acted name back, and the line is
/// the acted trigger's line byte for byte.  An acted line carries neither key.
#[test]
fn an_age_out_row_is_the_acted_row_under_its_own_name() {
    let d = dir("row");
    let mint = pk(1);
    let scenarios = vec![("A".to_string(), 0.00211)];
    let run = |stamp: &str, tag: Option<AgeOutTag>| -> (Vec<String>, PaperBook) {
        let mut book = PaperBook::new(&d, stamp, scenarios.clone()).unwrap();
        match tag {
            None => book.open_trigger_key(&key(mint, 1_000), pk(9), "strict", Some("hot"), 0, R1, &spec()),
            Some(tag) => assert_eq!(book.open_age_out(&key(mint, 1_000), pk(9), "strict", Some("hot"), 0, R1, &spec(), tag), 2, "one position per paper size"),
        }
        market(&mut book, &[mint], 1_000);
        book.finish();
        (lines(&d, stamp), book)
    };
    let (acted, acted_book) = run("acted", None);
    let (unknown, unknown_book) = run("unknown", Some(UNKNOWN));
    let (older, _) = run("older", Some(OLDER));
    assert_eq!((acted.len(), unknown.len(), older.len()), (2, 2, 2), "3 SOL and 1 SOL");
    assert_eq!((acted_book.opened, acted_book.opened_age_out), (2, 0));
    assert_eq!((unknown_book.opened, unknown_book.opened_age_out, unknown_book.written), (2, 2, 2));
    for i in 0..2 {
        assert!(acted[i].starts_with("{\"ev\":\"paper_position\",") && !acted[i].contains("\"age_slots\"") && !acted[i].contains("\"skip\""), "an acted line carries neither key");
        assert!(unknown[i].starts_with("{\"ev\":\"paper_age_out\",\"lane\":\"W\","), "{}", &unknown[i][..80]);
        assert!(unknown[i].contains(",\"age_slots\":null,\"skip\":\"age_unknown\",\"fill_txi\":5,"), "an unknown age is written as null");
        assert!(older[i].contains(",\"age_slots\":459,\"skip\":\"age_out_of_range\",\"fill_txi\":5,"));
        let back = |line: &str, fields: &str| line.replacen("\"ev\":\"paper_age_out\"", "\"ev\":\"paper_position\"", 1).replacen(fields, "", 1);
        assert_eq!(back(&unknown[i], "\"age_slots\":null,\"skip\":\"age_unknown\","), acted[i], "size {i}: the acted line, byte for byte, but for the name and the two fields");
        assert_eq!(back(&older[i], "\"age_slots\":459,\"skip\":\"age_out_of_range\","), acted[i], "size {i}");
        // and it reads back
        let row: PaperLine = serde_json::from_str(&older[i]).expect("a paper line");
        assert_eq!((row.ev.as_str(), row.age_slots, row.skip, row.fill_position, row.arms.len()), ("paper_age_out", Some(Some(459)), Some(AgeSkip::AgeOutOfRange), 0, 27));
        // (a boundary writes the positions that are due last-opened first: 3 SOL, then 1 SOL — as it does for an acted trigger)
        assert_eq!((row.size_lamports, row.base_arm.as_str(), row.class.as_str(), row.engine_class.as_deref()), ([3_000_000_000, 1_000_000_000][i], "flip", "strict", Some("hot")));
        let row: PaperLine = serde_json::from_str(&unknown[i]).expect("a paper line");
        assert_eq!((row.age_slots, row.skip), (None, Some(AgeSkip::AgeUnknown)), "read back, a null age is no age; `skip` says the row is an age-out copy");
        let row: PaperLine = serde_json::from_str(&acted[i]).expect("a paper line");
        assert_eq!((row.age_slots, row.skip), (None, None));
    }
    // with both arm families off nothing opens (the config refuses the pairing; the book is safe without it)
    let mut off = PaperBook::new(&d, "off", Vec::new()).unwrap().with_arms(ArmSwitches { study: false, target: false });
    assert_eq!(off.open_age_out(&key(mint, 1_000), pk(9), "strict", Some("hot"), 0, R1, &spec(), UNKNOWN), 0);
    assert_eq!((off.opened, off.opened_age_out, off.open.len()), (0, 0, 0));
    // the study arms alone: the ten, as an acted trigger gets
    let mut ten = PaperBook::new(&d, "ten", Vec::new()).unwrap().with_arms(ArmSwitches { study: true, target: false });
    assert_eq!(ten.open_age_out(&key(mint, 1_000), pk(9), "strict", Some("hot"), 0, R1, &spec(), OLDER), 2);
    assert!(ten.open.iter().all(|p| p.specs.len() == 10 && p.age_out == Some(OLDER)));
    let _ = std::fs::remove_dir_all(&d);
}

/// Every other row is the bytes it was.  The same feed into two books — an acted trigger, a
/// late-default copy, our own landed fill — and, into one of them only, age-out copies on the
/// SAME coin as the acted trigger, on the late-default coin and on a third coin, opened before,
/// between and after the others.  Without its `paper_age_out` lines the second file is the
/// first, byte for byte.
#[test]
fn age_out_rows_leave_every_other_row_as_it_was() {
    let d = dir("others");
    let (m1, m2, m3) = (pk(1), pk(2), pk(3));
    let own = || OwnFillIn {
        position_id: 9,
        key: key(m1, 1_000),
        creator: pk(9),
        launcher: pk(9),
        class: "hot".into(),
        engine_class: Some("hot".into()),
        class_ix: 0,
        hot: pk(0x5A),
        fill_slot: 1_001,
        fill_txi: 3,
        size_lamports: 50_000_000,
        sol_amount: 49_382_716,
        token_amount: 1_400_000_000_000,
        vs: 33_050_000_000,
        vt: 998_500_000_000_000,
        spec: spec(),
    };
    let run = |stamp: &str, with_age_out: bool| -> (Vec<String>, PaperBook) {
        let mut book = PaperBook::new(&d, stamp, vec![("A".to_string(), 0.00211)]).unwrap();
        let age_out = |book: &mut PaperBook, mint: Pubkey, slot: u64, tag: AgeOutTag| {
            if with_age_out {
                assert_eq!(book.open_age_out(&key(mint, slot), pk(9), "hot", Some("hot"), 0, R1, &spec(), tag), 2);
            }
        };
        age_out(&mut book, m3, 1_000, UNKNOWN);
        book.open_trigger_key(&key(m1, 1_000), pk(9), "hot", Some("hot"), 0, R1, &spec());
        age_out(&mut book, m1, 1_000, OLDER);
        assert!(book.open_late_default(&m2, &pk(4), 1_000, 3, pk(9), "warm", Some("warm"), 1, R1, 1_000_000_000, &spec(), "axiom"));
        assert!(book.open_live_fill(own()));
        for k in 0..=99u64 {
            let slot = 1_000 + k;
            for (i, mint) in [m1, m2, m3].iter().enumerate() {
                let tr = trade(*mint, pk(7), k % 3 != 2, 100_000_000, R1.0 + k * 100_000_000 + i as u64, R1.1 - k * 1_000_000_000_000);
                book.on_trade(mint, slot, 10 + i as u32, &tr);
            }
            if k == 2 {
                // a second copy on the late-default coin, two slots in: its window ends later
                age_out(&mut book, m2, slot, UNKNOWN);
            }
            if k == 40 {
                book.on_complete(&m2, slot);
            }
            book.on_slot_boundary(slot + 1);
        }
        book.finish();
        (lines(&d, stamp), book)
    };
    let (plain, plain_book) = run("plain", false);
    let (mixed, mixed_book) = run("mixed", true);
    assert_eq!(plain.len(), 4, "the acted trigger at two sizes, the late-default copy, our own fill");
    let age_out: Vec<&String> = mixed.iter().filter(|l| l.starts_with("{\"ev\":\"paper_age_out\"")).collect();
    let others: Vec<&String> = mixed.iter().filter(|l| !l.starts_with("{\"ev\":\"paper_age_out\"")).collect();
    assert_eq!(age_out.len(), 6, "three copies at two sizes");
    assert_eq!(others, plain.iter().collect::<Vec<_>>(), "every other line, in its order, byte for byte");
    assert_eq!((mixed_book.written, mixed_book.opened_age_out, mixed_book.opened_own), (plain_book.written + 6, 6, 1));
    assert_eq!((mixed_book.broken, mixed_book.censored), (plain_book.broken, plain_book.censored));
    // a copy on the acted trigger's own coin, slot and fill is that trigger's line under its name
    let twin = age_out.iter().find(|l| l.contains(&format!("\"mint\":\"{m1}\"")) && l.contains("\"size_lamports\":1000000000,")).expect("the copy on the acted coin");
    let acted = plain.iter().find(|l| l.starts_with("{\"ev\":\"paper_position\"") && l.contains("\"size_lamports\":1000000000,")).expect("the acted line");
    assert_eq!(&twin.replacen("paper_age_out", "paper_position", 1).replacen("\"age_slots\":459,\"skip\":\"age_out_of_range\",", "", 1), acted);
    let _ = std::fs::remove_dir_all(&d);
}
