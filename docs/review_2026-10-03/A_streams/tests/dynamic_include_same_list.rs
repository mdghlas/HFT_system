// Review 2026-10-03, surface A, finding A4.
// Belongs in: bot/src/streams/merge.rs, inside `mod tests` (uses `super::*`, `Pubkey`).
// Run:        cargo test --lib streams::merge::tests::a_reload_with_the_same_addresses_does_not_end_the_session
//
// main.rs:1430-1449 (`spawn_list_reloader`) calls `DynamicInclude::set` whenever the FILE's sha256
// changed (list.rs:150 hashes the whole text, `generated_at` and every score included), and its
// comment says "the pre-confirmation subscription is re-sent only when the ADDRESSES changed".
// `set` bumps the version unconditionally (merge.rs:111-117), and a bumped version ends the
// pre-confirmation and decoded-shred sessions at their next clock mark (ws.rs:676-681) — so every
// scorer report round (900 s, `follow_dirty` on any new outcome) reconnects both trigger feeds
// even when not one address changed.  FAILS on the current tree.

    #[test]
    fn a_reload_with_the_same_addresses_does_not_end_the_session() {
        let (a, b) = (Pubkey::new_from_array([1; 32]), Pubkey::new_from_array([2; 32]));
        let d = DynamicInclude::new(vec![a, b]);
        let v0 = d.version();
        // the scorer rewrote the file (new generated_at, new scores), the addresses are the same
        d.set(vec![a, b]);
        assert_eq!(d.version(), v0, "an unchanged address list must not re-subscribe the trigger feeds");
        // a real change still does
        d.set(vec![a]);
        assert_ne!(d.version(), v0);
    }
