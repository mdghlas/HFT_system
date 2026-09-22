//! `hft-quic-pin <host:port>` — one QUIC handshake, printing the SHA-256 fingerprint of the
//! certificate the endpoint presents (the pin for `relays.<name>.cert_pin_sha256`).
//! `hft-quic-pin <host:port> --auth <pin-hex>` — a pinned handshake plus the login of decision
//! 59(b) with `NODE1_API_KEY` from the environment / `.env`; prints the server's answer.
//! Nothing is sent but the handshake and the UUID; no signing key is involved.
#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let ep = args.get(1).cloned().unwrap_or_default();
    if ep.is_empty() {
        eprintln!("usage: hft-quic-pin <host:port> [--auth <pin-hex>]");
        std::process::exit(2);
    }
    let r = if let Some(i) = args.iter().position(|a| a == "--auth") {
        let pin = args.get(i + 1).cloned().unwrap_or_default();
        let key = hft_bot::config::load_named_key("NODE1_API_KEY");
        let Some(key) = key else {
            eprintln!("NODE1_API_KEY not set");
            std::process::exit(2);
        };
        let Some(uuid) = hft_bot::relay::parse_uuid(key.expose()) else {
            eprintln!("NODE1_API_KEY is not a UUID");
            std::process::exit(2);
        };
        hft_bot::relay::quic_auth_probe(&ep, &pin, uuid).await
    } else {
        hft_bot::relay::quic_pin_probe(&ep).await
    };
    match r {
        Ok(s) => println!("{s}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
