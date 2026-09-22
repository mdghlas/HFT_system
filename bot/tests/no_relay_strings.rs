//! bot/SPEC.md §0, §10.6: the default build contains no relay client — no relay hostname and
//! none of the strings `sendTransaction` / `simulateTransaction` / `sendBundle` in the binary.
//!
//! The needles are stored XOR-obfuscated (key 0x5A) and decoded at run time: adjacent plain
//! literals would sit next to each other in the string pool and match themselves (that is
//! exactly what a first version of this test found).
#![cfg(not(feature = "live"))]

use std::path::PathBuf;

const KEY: u8 = 0x5A;

/// `sendTransaction`, `simulateTransaction`, `sendBundle`, `sender.helius-rpc.com`,
/// `block-engine`, `jito.wtf`, `nozomi.temporal` — each byte XOR 0x5A.
const NEEDLES: &[&[u8]] = &[
    &[0x29, 0x3f, 0x34, 0x3e, 0x0e, 0x28, 0x3b, 0x34, 0x29, 0x3b, 0x39, 0x2e, 0x33, 0x35, 0x34],
    &[0x29, 0x33, 0x37, 0x2f, 0x36, 0x3b, 0x2e, 0x3f, 0x0e, 0x28, 0x3b, 0x34, 0x29, 0x3b, 0x39, 0x2e, 0x33, 0x35, 0x34],
    &[0x29, 0x3f, 0x34, 0x3e, 0x18, 0x2f, 0x34, 0x3e, 0x36, 0x3f],
    &[0x29, 0x3f, 0x34, 0x3e, 0x3f, 0x28, 0x74, 0x32, 0x3f, 0x36, 0x33, 0x2f, 0x29, 0x77, 0x28, 0x2a, 0x39, 0x74, 0x39, 0x35, 0x37],
    &[0x38, 0x36, 0x35, 0x39, 0x31, 0x77, 0x3f, 0x34, 0x3d, 0x33, 0x34, 0x3f],
    &[0x30, 0x33, 0x2e, 0x35, 0x74, 0x2d, 0x2e, 0x3c],
    &[0x34, 0x35, 0x20, 0x35, 0x37, 0x33, 0x74, 0x2e, 0x3f, 0x37, 0x2a, 0x35, 0x28, 0x3b, 0x36],
];

fn decode(x: &[u8]) -> Vec<u8> {
    x.iter().map(|b| b ^ KEY).collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

fn binaries() -> Vec<PathBuf> {
    let mut out = vec![std::env::current_exe().expect("current_exe")];
    // the `hft-bot` binary of the same profile, when it has been built
    if let Some(dir) = out[0].parent().and_then(|p| p.parent()) {
        let bin = dir.join("hft-bot");
        if bin.is_file() {
            out.push(bin);
        }
    }
    out
}

#[test]
fn default_build_has_no_relay_strings() {
    assert!(!hft_bot::live_feature(), "this test is the default build's");
    // the decoder works (and the needles are what the doc says)
    assert_eq!(String::from_utf8(decode(NEEDLES[0])).unwrap().len(), 15);
    for bin in binaries() {
        let bytes = std::fs::read(&bin).unwrap_or_else(|e| panic!("{}: {e}", bin.display()));
        assert!(bytes.len() > 100_000, "{}: a real binary", bin.display());
        for (i, n) in NEEDLES.iter().enumerate() {
            let needle = decode(n);
            assert!(
                !contains(&bytes, &needle),
                "{}: contains needle #{i} ({}) — a relay client leaked into the default build",
                bin.display(),
                String::from_utf8_lossy(&needle)
            );
        }
    }
}
