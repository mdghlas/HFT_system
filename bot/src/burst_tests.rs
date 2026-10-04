//! Unit tests of `burst.rs`: the table's shape, the plan against the config, the per-intent
//! targets, and — review E-03 — every send kind against its relay's published minimums.  Split
//! out of `burst.rs` on 2026-10-04 to keep that file inside the ~900-line rule; nothing else moved.

use super::*;

/// The shipped table's shape (`bot/engine/FINAL_MATH_ENGINE_*.json`, `landing.burst`).
pub(crate) fn table_json(max_bid: u64) -> Value {
    serde_json::json!({
        "buy": [
            {"path": "node1_quic", "relay": "node1_fra", "variant": "quic", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 0},
            {"path": "sender_max_leader", "relay": "helius_sender_fra", "variant": "sender_max", "region": "leader", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "sender_swqos", "relay": "helius_sender_fra", "variant": "sender_swqos", "region": "fra", "tip_lamports": 5000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "jito_bundle", "relay": "jito_fra", "variant": "jito_bundle", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 0.0, "priority_floor_lamports": 0},
            {"path": "sender_max_fra", "relay": "helius_sender_fra", "variant": "sender_max", "region": "fra", "tip_lamports": 1100000, "priority_multiplier": 1.0, "priority_floor_lamports": 10000},
            {"path": "plain_tipless", "relay": "helius_rpc", "variant": "plain", "region": "fra", "tip_lamports": 0, "priority_multiplier": 1.0, "priority_floor_lamports": 0}
        ],
        "max_bid_lamports": max_bid,
        "derivation": "test"
    })
}

fn http(min_tip: u64) -> RelayCfg {
    RelayCfg { endpoint: Some("http://x/fast".into()), protocol: Some("http_jsonrpc".into()), min_tip_lamports: Some(min_tip), min_tip_swqos_lamports: Some(5_000), min_priority_fee_lamports: Some(5_000), tip_accounts: vec![Pubkey::new_from_array([7; 32]).to_string()], ..RelayCfg::default() }
}

pub(crate) fn relays_live() -> BTreeMap<String, RelayCfg> {
    let mut m = BTreeMap::new();
    m.insert("helius_sender_fra".into(), http(1_000_000));
    m.insert("helius_sender_tyo".into(), http(1_000_000));
    m.insert("jito_fra".into(), RelayCfg { bundle_endpoint: Some("https://j/api/v1/bundles".into()), ..http(1_000) });
    m.insert("node1_fra".into(), RelayCfg { endpoint: Some("fra.node1.me:16666".into()), protocol: Some("quic".into()), min_tip_lamports: Some(1_000_000), tip_accounts: vec![Pubkey::new_from_array([8; 32]).to_string()], ..RelayCfg::default() });
    m.insert("helius_rpc".into(), RelayCfg { endpoint: Some("https://rpc".into()), protocol: Some("http_jsonrpc".into()), min_tip_lamports: Some(0), ..RelayCfg::default() });
    m
}

#[test]
fn table_parses_and_prices_every_path_against_the_rung() {
    let t = BurstTable::parse(&table_json(10_000_000)).unwrap();
    assert_eq!(t.buy.len(), 6);
    assert!(t.has_leader_path());
    assert_eq!(t.buy[1].region, PathRegion::Leader);
    assert_eq!(t.buy[3].region, PathRegion::Fixed(Region::Fra));
    // L1's rung: 1.8M lamports — node1, both Sender Max copies and the plain copy carry it,
    // the bundle carries 0 (his Jito winners bid no priority), the floors are under it
    let at = |i: usize, rung: u64| t.buy[i].priority_fee_lamports(rung);
    assert_eq!((at(0, 1_800_000), at(1, 1_800_000), at(2, 1_800_000), at(3, 1_800_000), at(5, 1_800_000)), (1_800_000, 1_800_000, 1_800_000, 0, 1_800_000));
    // v2's rung is 0: the Sender floors (Helius's recommended 10,000) hold the copies valid
    assert_eq!((at(0, 0), at(1, 0), at(2, 0), at(3, 0), at(5, 0)), (0, 10_000, 10_000, 0, 0));
    assert_eq!(t.max_bid(7_900_000), (9_000_000, "node1_quic".into()), "L2: 1.1M tip + 7.9M priority; the Sender Max rows tie and the first in table order is named");
    assert_eq!(t.max_bid(0), (1_110_000, "sender_max_leader".into()), "at a rung of 0 the Sender floor makes the leader copy the costliest");
    assert!(t.check_bar(7_900_000).is_ok());
    let names = t.relay_names();
    assert!(names.contains(&"helius_sender_tyo".to_string()) && names.contains(&"node1_fra".to_string()) && names.contains(&"helius_rpc".to_string()));
    assert_eq!(names.len(), 4 + 6, "four relays of the paths plus the six other regional Sender names");
}

#[test]
fn burst_bid_over_bar_is_refused() {
    let t = BurstTable::parse(&table_json(8_999_999)).unwrap();
    let e = t.check_bar(7_900_000).unwrap_err();
    assert!(e.contains("9000000") && e.contains("8999999"), "{e}");
    assert!(BurstPlan::resolve(&t, 7_900_000, &relays_live(), true).is_err());
    assert!(t.check_bar(1_800_000).is_ok(), "the same table is inside the bar at L1");
}

#[test]
fn table_shape_rules_refuse_what_cannot_be_sent() {
    let ok = table_json(10_000_000);
    let mutate = |f: &dyn Fn(&mut Value)| {
        let mut v = ok.clone();
        f(&mut v);
        BurstTable::parse(&v).unwrap_err()
    };
    assert!(mutate(&|v| v["buy"][2]["path"] = "node1_quic".into()).contains("twice"));
    assert!(mutate(&|v| v["buy"][0]["variant"] = "udp".into()).contains("variant"));
    assert!(mutate(&|v| v["buy"][0]["region"] = "leader".into()).contains("sender_max"), "leader only on Sender Max");
    assert!(mutate(&|v| v["buy"][0]["region"] = "nyc".into()).contains("region"));
    assert!(mutate(&|v| v["buy"][5]["tip_lamports"] = 1.into()).contains("plain"));
    assert!(mutate(&|v| v["buy"][0]["tip_lamports"] = 0.into()).contains("needs a tip"));
    assert!(mutate(&|v| { let first = v["buy"][5].clone(); v["buy"].as_array_mut().unwrap().insert(0, first); v["buy"][0]["path"] = "p0".into(); }).contains("first path"));
    assert!(mutate(&|v| v["buy"][0]["priority_multiplier"] = (-1.0).into()).contains("≥ 0"));
    assert!(mutate(&|v| v["derivation"] = "".into()).contains("derivation"));
    assert!(mutate(&|v| v["max_bid_lamports"] = 0.into()).contains("max_bid"));
    assert!(mutate(&|v| v["buy"] = serde_json::json!([])).contains("empty"));
    assert!(BurstTable::parse(&serde_json::json!({})).is_err());
}

#[test]
fn plan_resolves_lanes_and_enforces_the_floors_live() {
    let t = BurstTable::parse(&table_json(10_000_000)).unwrap();
    let plan = BurstPlan::resolve(&t, 1_800_000, &relays_live(), true).unwrap();
    let lanes: Vec<String> = plan.paths.iter().map(|p| p.lane.clone()).collect();
    assert_eq!(lanes, vec!["node1_fra", "helius_sender_fra", "helius_sender_fra/swqos", "jito_fra/bundle", "helius_sender_fra", "helius_rpc"]);
    assert_eq!(plan.region_lanes[Region::Tyo.index()].as_deref(), Some("helius_sender_tyo"));
    assert_eq!(plan.region_lanes[Region::Fra.index()].as_deref(), Some("helius_sender_fra"));
    assert!(plan.region_lanes[Region::Sg.index()].is_none(), "no relays.helius_sender_sg in this config");
    assert_eq!(plan.max_bid(), 2_900_000);
    assert!(plan.paths[5].tipless && plan.paths[5].tip_lamports == 0);
    let all: Vec<String> = plan.lanes().iter().map(|(l, _, _)| l.clone()).collect();
    assert_eq!(all, vec!["node1_fra", "helius_sender_fra", "helius_sender_fra/swqos", "jito_fra/bundle", "helius_rpc", "helius_sender_tyo"]);
    assert!(plan.summary().contains("6 paths at rung 1800000"));
    // live floors: a Sender tip under the provider's minimum, a SWQoS tip under its own, a
    // Sender priority under Helius's minimum, a relay without tip accounts, a bundle path
    // without its endpoint, a variant on the wrong protocol
    let mut low_tip = t.clone();
    low_tip.buy[1].tip_lamports = 999_999;
    assert!(BurstPlan::resolve(&low_tip, 1_800_000, &relays_live(), true).unwrap_err().contains("min_tip_lamports"));
    let mut low_swqos = t.clone();
    low_swqos.buy[2].tip_lamports = 4_999;
    assert!(BurstPlan::resolve(&low_swqos, 1_800_000, &relays_live(), true).unwrap_err().contains("min_tip_swqos_lamports"));
    let mut low_prio = t.clone();
    low_prio.buy[1].priority_floor_lamports = 0;
    assert!(BurstPlan::resolve(&low_prio, 0, &relays_live(), true).unwrap_err().contains("min_priority_fee_lamports"));
    let mut no_accounts = relays_live();
    no_accounts.get_mut("node1_fra").unwrap().tip_accounts.clear();
    assert!(BurstPlan::resolve(&t, 1_800_000, &no_accounts, true).unwrap_err().contains("tip_accounts"));
    let mut no_bundle = relays_live();
    no_bundle.get_mut("jito_fra").unwrap().bundle_endpoint = None;
    assert!(BurstPlan::resolve(&t, 1_800_000, &no_bundle, true).unwrap_err().contains("bundle_endpoint"));
    let mut wrong_proto = relays_live();
    wrong_proto.get_mut("node1_fra").unwrap().protocol = Some("http_jsonrpc".into());
    assert!(BurstPlan::resolve(&t, 1_800_000, &wrong_proto, true).unwrap_err().contains("protocol"));
    let mut missing = relays_live();
    missing.remove("helius_rpc");
    assert!(BurstPlan::resolve(&t, 1_800_000, &missing, false).unwrap_err().contains("relays.helius_rpc"));
    // shadow: bare relay blocks (tips only, no protocol, no minimums) resolve — nothing is sent
    let mut bare = BTreeMap::new();
    for n in ["helius_sender_fra", "jito_fra", "node1_fra", "helius_rpc"] {
        bare.insert(n.to_string(), RelayCfg::default());
    }
    let shadow = BurstPlan::resolve(&t, 0, &bare, false).unwrap();
    // `helius_sender_fra` is itself the fra regional lane; no other region is declared
    assert!(shadow.region_lanes.iter().enumerate().all(|(i, l)| (i == Region::Fra.index()) == l.is_some()), "{:?}", shadow.region_lanes);
    assert_eq!(shadow.paths[1].priority_fee_lamports, 10_000);
}

#[test]
fn burst_targets_one_per_path_with_its_own_fee_and_the_leader_region() {
    let t = BurstTable::parse(&table_json(10_000_000)).unwrap();
    let plan = BurstPlan::resolve(&t, 1_800_000, &relays_live(), true).unwrap();
    let mut accounts: BTreeMap<String, Vec<Pubkey>> = BTreeMap::new();
    // as the shipped `config.burst.json`: every regional Sender relay carries the SAME list
    let sender_list = vec![Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32])];
    accounts.insert("helius_sender_fra".into(), sender_list.clone());
    accounts.insert("helius_sender_tyo".into(), sender_list.clone());
    accounts.insert("jito_fra".into(), vec![Pubkey::new_from_array([4; 32])]);
    accounts.insert("node1_fra".into(), vec![Pubkey::new_from_array([5; 32])]);
    let placeholder = Pubkey::new_from_array([0x7A; 32]);
    // the leader is in Tokyo: six targets, the leader copy on the tyo lane — and since the
    // fixed fra copy draws list[11 % 2] = [2] at the same tip and priority, the leader copy
    // takes the next account, [1]: two copies, two signatures (2026-09-30 review)
    let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Tyo), None);
    assert!(b.leader_used && !b.leader_fallback && !b.leader_dropped);
    assert_eq!(b.targets.len(), 6);
    let lanes: Vec<&str> = b.targets.iter().map(|t| t.relay.as_str()).collect();
    assert_eq!(lanes, vec!["node1_fra", "helius_sender_tyo", "helius_sender_fra/swqos", "jito_fra/bundle", "helius_sender_fra", "helius_rpc"]);
    assert_eq!(b.targets[1].region, "tyo");
    assert_eq!(b.targets[1].tip_account, Pubkey::new_from_array([1; 32]), "the leader copy steps past the fixed fra copy's account");
    assert_eq!(b.targets[2].tip_account, Pubkey::new_from_array([2; 32]), "the swqos lane rotates its relay's list by intent id (11 % 2)");
    assert_eq!(b.targets[4].tip_account, Pubkey::new_from_array([2; 32]));
    let bytes: std::collections::BTreeSet<(Pubkey, u64, u64)> = b.targets.iter().map(|t| (t.tip_account, t.tip_lamports, t.priority_fee_lamports)).collect();
    assert_eq!(bytes.len(), 6, "no two copies sign the same (tip account, tip, priority)");
    // a different tyo list: the leader copy draws from it as before (no collision)
    let mut own = accounts.clone();
    own.insert("helius_sender_tyo".into(), vec![Pubkey::new_from_array([3; 32])]);
    let b = burst_targets(&plan, &own, placeholder, 11, Some(Region::Tyo), None);
    assert!(b.leader_used && !b.leader_dropped && b.targets[1].tip_account == Pubkey::new_from_array([3; 32]));
    // one shared account only: the leader copy would be the fra copy's bytes — dropped
    let mut one = accounts.clone();
    one.insert("helius_sender_fra".into(), vec![Pubkey::new_from_array([1; 32])]);
    one.insert("helius_sender_tyo".into(), vec![Pubkey::new_from_array([1; 32])]);
    let b = burst_targets(&plan, &one, placeholder, 11, Some(Region::Tyo), None);
    assert!(b.leader_used && b.leader_dropped, "{b:?}");
    assert_eq!(b.targets.len(), 5);
    assert!(b.targets.iter().all(|t| t.path != "sender_max_leader"));
    let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Tyo), None);
    let fees: Vec<(u64, u64)> = b.targets.iter().map(|t| (t.tip_lamports, t.priority_fee_lamports)).collect();
    assert_eq!(fees, vec![(1_100_000, 1_800_000), (1_100_000, 1_800_000), (5_000, 1_800_000), (1_100_000, 0), (1_100_000, 1_800_000), (0, 1_800_000)]);
    assert!(b.targets[5].tipless && !b.targets[5].placeholder && b.targets[5].tip_account == Pubkey::default());
    assert!(b.targets.iter().all(|t| !t.placeholder));
    let paths: Vec<&str> = b.targets.iter().map(|t| t.path.as_str()).collect();
    assert_eq!(paths, vec!["node1_quic", "sender_max_leader", "sender_swqos", "jito_bundle", "sender_max_fra", "plain_tipless"]);
    // no leader known: the leader copy falls back to fra, where the fixed fra copy already
    // goes — it is dropped, five targets, and both facts are reported
    let b = burst_targets(&plan, &accounts, placeholder, 11, None, None);
    assert!(!b.leader_used && b.leader_fallback && b.leader_dropped);
    assert_eq!(b.targets.len(), 5);
    assert!(b.targets.iter().all(|t| t.path != "sender_max_leader"));
    // a leader in a region without a lane (sg): the same fallback
    let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Sg), None);
    assert!(b.leader_fallback && b.leader_dropped && b.targets.len() == 5);
    // no accounts at all: placeholders on the tipped paths (shadow), never on the tipless
    // one; the leader copy keeps its lane (the placeholder makes it the fra copy's bytes,
    // which `send_copies` tolerates for placeholder copies only — they are never sent)
    let b = burst_targets(&plan, &BTreeMap::new(), placeholder, 3, Some(Region::Tyo), None);
    assert!(b.leader_used && !b.leader_dropped);
    assert_eq!(b.targets.iter().filter(|t| t.placeholder).count(), 5);
    assert!(!b.targets[5].placeholder && b.targets[5].tipless);
    // step 3B: the fee rule's rung re-prices every path by the table's own multiplier and
    // floor — the bundle stays at 0 (×0.0), the tips never move
    let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Tyo), Some(3_600_000));
    let fees: Vec<(u64, u64)> = b.targets.iter().map(|t| (t.tip_lamports, t.priority_fee_lamports)).collect();
    assert_eq!(fees, vec![(1_100_000, 3_600_000), (1_100_000, 3_600_000), (5_000, 3_600_000), (1_100_000, 0), (1_100_000, 3_600_000), (0, 3_600_000)]);
    assert_eq!(plan.max_bid_at(3_600_000), 4_700_000, "the costliest path at that rung: node1's tip + priority");
    assert_eq!(plan.max_bid_at(0), 1_110_000, "at a rung of 0 the costliest path is Sender Max: its 1.1M tip + the 10,000 floor");
}

/// Review E-03 (2026-10-03; the reviewer's test, widened): the published minimums were read
/// only for the burst's BUY paths.  Sells (every live run), a buy without the burst and the
/// service sends were never compared with `relays.<r>.min_tip_lamports` /
/// `min_priority_fee_lamports` — on engine v2 (priority 0) every sell copy would reach Sender
/// with no priority fee, which Sender refuses.  One check of every send kind, each line naming
/// the kind and the relay; RECLAIM / SWEEP stay legal, tipless, on the plain RPC service lane
/// (DECISIONS 67(c)).
#[test]
fn every_send_kind_is_checked_against_its_relays_minimums() {
    let tips = crate::landing::Tips { buy: 1_100_000, sell: 1_000_000, jito_sell: 110_000 };
    let relays = relays_live();
    let names = ["helius_sender_fra".to_string(), "jito_fra".to_string(), "node1_fra".to_string()];
    let table = BurstTable::parse(&table_json(10_000_000)).unwrap();
    let has = |v: &[String], kind: &str, relay: &str, key: &str| v.iter().any(|m| m.starts_with(kind) && m.contains(relay) && m.contains(key));
    // engine L1 (buy rung 1.8 M, sell rung 500,000), with and without the burst: nothing under
    // a minimum — the tipless RECLAIM and SWEEP on the plain RPC lane included
    let l1 = SendFees { engine_relays: &names, tips: &tips, priority: (1_800_000, 500_000), burst: Some(&table), service_relay: "helius_rpc" };
    assert_eq!(check_send_minimums(&l1, &relays, true), Vec::<String>::new(), "L1 with the burst");
    assert_eq!(check_send_minimums(&SendFees { burst: None, ..l1 }, &relays, true), Vec::<String>::new(), "L1 without the burst");
    // engine v2 (rung 0 / 0) without the burst: Sender would refuse every buy and sell copy
    let v = check_send_minimums(&SendFees { priority: (0, 0), burst: None, ..l1 }, &relays, true);
    assert!(has(&v, "SELL", "helius_sender_fra", "min_priority_fee_lamports"), "{v:?}");
    assert!(has(&v, "BUY", "helius_sender_fra", "min_priority_fee_lamports"), "{v:?}");
    assert_eq!(v.len(), 2, "Jito and node1 publish no priority minimum: {v:?}");
    // …with the burst the table's own Sender floors (10,000) carry the buys; the sell remains
    let v = check_send_minimums(&SendFees { priority: (0, 0), ..l1 }, &relays, true);
    assert_eq!(v.len(), 1, "{v:?}");
    assert!(has(&v, "SELL", "helius_sender_fra", "min_priority_fee_lamports"), "{v:?}");
    // a shadow config is told the same about the minimums it declares (it is never sent)
    assert_eq!(check_send_minimums(&SendFees { priority: (0, 0), ..l1 }, &relays, false), v);
    // node1 at its page's 0.002 SOL floor: the 1,000,000 sell tip and the 1,100,000 buy tip
    let mut r2 = relays.clone();
    r2.get_mut("node1_fra").unwrap().min_tip_lamports = Some(2_000_000);
    let v = check_send_minimums(&l1, &r2, true);
    assert!(has(&v, "SELL", "node1_fra", "min_tip_lamports") && v.iter().any(|m| m.contains("1000000") && m.contains("2000000")), "{v:?}");
    assert!(has(&v, "BUY", "node1_fra", "node1_quic"), "the burst's node1 path too: {v:?}");
    assert_eq!(v.len(), 2, "{v:?}");
    // a sell on a Jito relay tips `jito_sell`, not `sell`
    let mut r3 = relays.clone();
    r3.get_mut("jito_fra").unwrap().min_tip_lamports = Some(200_000);
    let v = check_send_minimums(&l1, &r3, true);
    assert_eq!(v.len(), 1, "the bundle path's 1.1 M tip passes: {v:?}");
    assert!(has(&v, "SELL", "jito_fra", "110000"), "{v:?}");
    // the leader copy goes to the leader's regional Sender relay with the path's own fees
    let mut r4 = relays.clone();
    r4.get_mut("helius_sender_tyo").unwrap().min_tip_lamports = Some(2_000_000);
    let v = check_send_minimums(&l1, &r4, true);
    assert!(v.len() == 1 && has(&v, "BUY", "helius_sender_tyo", "sender_max_leader"), "{v:?}");
    // the service sends carry no tip and no priority on purpose: a tip relay as the service
    // relay refuses them, a plain lane does not
    let v = check_send_minimums(&SendFees { service_relay: "helius_sender_fra", ..l1 }, &relays, true);
    assert!(has(&v, "RECLAIM", "helius_sender_fra", "service_relay") && has(&v, "SWEEP", "helius_sender_fra", "service_relay"), "{v:?}");
    assert_eq!(v.len(), 2, "{v:?}");
    let v = check_send_minimums(&SendFees { service_relay: "node1_fra", ..l1 }, &relays, true);
    assert!(has(&v, "RECLAIM", "node1_fra", "service_relay") && has(&v, "SWEEP", "node1_fra", "service_relay"), "{v:?}");
    // a run that sends needs every minimum declared; a shadow config is judged on what it carries
    let mut r5 = relays.clone();
    r5.get_mut("node1_fra").unwrap().min_tip_lamports = None;
    r5.get_mut("helius_sender_fra").unwrap().min_priority_fee_lamports = None;
    let v = check_send_minimums(&SendFees { burst: None, ..l1 }, &r5, true);
    assert!(has(&v, "SELL", "node1_fra", "not declared") && has(&v, "BUY", "node1_fra", "not declared"), "{v:?}");
    assert!(has(&v, "SELL", "helius_sender_fra", "not declared") && has(&v, "BUY", "helius_sender_fra", "not declared"), "{v:?}");
    assert_eq!(v.len(), 4, "{v:?}");
    assert_eq!(check_send_minimums(&SendFees { burst: None, ..l1 }, &r5, false), Vec::<String>::new());
    // a relay the engine names that the config lacks
    let mut r6 = relays.clone();
    r6.remove("jito_fra");
    let v = check_send_minimums(&SendFees { burst: None, ..l1 }, &r6, true);
    assert!(has(&v, "SELL", "jito_fra", "not in the config") && has(&v, "BUY", "jito_fra", "not in the config"), "{v:?}");
    assert_eq!((SendKind::BurstBuy.name(), SendKind::Buy.name(), SendKind::Sell.name(), SendKind::Reclaim.name(), SendKind::Sweep.name()), ("BUY", "BUY", "SELL", "RECLAIM", "SWEEP"));
}

/// 2026-10-01 (DECISIONS 84): a leader path with `on_shared_lane: second_copy` is sent as a
/// second copy through a lane a fixed path already uses — on the next tip account no fixed
/// copy signs with — instead of being dropped; with one shared account it is still dropped.
#[test]
fn a_second_copy_leader_path_doubles_the_leaders_region() {
    let mut v = table_json(10_000_000);
    v["buy"][1]["on_shared_lane"] = "second_copy".into();
    let t = BurstTable::parse(&v).unwrap();
    assert!(t.buy[1].second_copy && !t.buy[0].second_copy);
    let plan = BurstPlan::resolve(&t, 1_800_000, &relays_live(), true).unwrap();
    let mut accounts: BTreeMap<String, Vec<Pubkey>> = BTreeMap::new();
    let sender_list = vec![Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32])];
    accounts.insert("helius_sender_fra".into(), sender_list.clone());
    accounts.insert("helius_sender_tyo".into(), sender_list.clone());
    accounts.insert("jito_fra".into(), vec![Pubkey::new_from_array([4; 32])]);
    accounts.insert("node1_fra".into(), vec![Pubkey::new_from_array([5; 32])]);
    let placeholder = Pubkey::new_from_array([0x7A; 32]);
    // the leader is in fra, where the fixed fra copy goes: six copies, two of them on the fra
    // lane with different tip accounts
    let b = burst_targets(&plan, &accounts, placeholder, 11, Some(Region::Fra), None);
    assert!(b.leader_used && !b.leader_fallback && !b.leader_dropped, "{b:?}");
    assert_eq!(b.targets.len(), 6);
    let fra: Vec<&RelayTarget> = b.targets.iter().filter(|t| t.relay == "helius_sender_fra").collect();
    assert_eq!(fra.len(), 2);
    assert_ne!(fra[0].tip_account, fra[1].tip_account, "two copies, two signatures");
    assert_eq!((fra[0].tip_lamports, fra[0].priority_fee_lamports), (fra[1].tip_lamports, fra[1].priority_fee_lamports));
    // no leader known: the fallback is fra too — still a second copy, both facts counted
    let b = burst_targets(&plan, &accounts, placeholder, 11, None, None);
    assert!(!b.leader_used && b.leader_fallback && !b.leader_dropped);
    assert_eq!(b.targets.len(), 6);
    // one shared account: the second copy would repeat the fixed copy's bytes — dropped
    let mut one = accounts.clone();
    one.insert("helius_sender_fra".into(), vec![Pubkey::new_from_array([1; 32])]);
    let b = burst_targets(&plan, &one, placeholder, 11, Some(Region::Fra), None);
    assert!(b.leader_dropped && b.targets.len() == 5);
    // the key is refused on a fixed path and with an unknown value
    let mut bad = table_json(10_000_000);
    bad["buy"][0]["on_shared_lane"] = "second_copy".into();
    assert!(BurstTable::parse(&bad).unwrap_err().contains("leader"));
    let mut bad2 = table_json(10_000_000);
    bad2["buy"][1]["on_shared_lane"] = "twice".into();
    assert!(BurstTable::parse(&bad2).unwrap_err().contains("on_shared_lane"));
}
