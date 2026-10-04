// G_scorer review test 2 — belongs in bot/src/decide.rs `mod tests` (uses fx / launch_trigger).
// Claim: lane C ignores the list's `consistent` flag (engine_class_of, decide.rs:329-333), and the
// scorer does not drop an inconsistent creator from follow_list.json (registry.rs:2207-2227 only
// rejects WALLETS; `rejected()` registry.rs:701 is wallet-only). The engine's creator rows and
// list.consistency say lane C acts on CONSISTENT creators only (+0.0617 vs -0.0164 held out).
// On disk today: registry.json has creator 83wnFWXn... class good, consistent false, active.
// EXPECTED TODAY: FAILS (the inconsistent creator acts).

    #[test]
    fn an_inconsistent_creator_does_not_act() {
        let f = fx("good", Some(false), Role2::Creator);
        let mut c = f.curve.clone();
        c.create_slot = Some(1_010);
        let f = Fx { curve: c, ..f };
        let d = decide(&launch_trigger(pk(4), 1_010), &f.ctx(true));
        assert!(!matches!(d, Decision::Act(_)), "a creator the consistency gate failed must not act: {d:?}");
    }
