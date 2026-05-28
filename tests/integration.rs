//! Integration tests for `ngr`.
//!
//! Strategy: feed `ngr` a pcap file via `--read` and assert on `-o ndjson` output.
//! Fixtures live in `tests/fixtures/`.
//!
//! TODO Phase 1:
//! - http1_simple.pcap     → assert one HttpRequest event
//! - http1_split.pcap      → HTTP request spans 3 segments; assert match
//! - http2_h2c.pcap        → assert h2 HEADERS frame with decoded :path
//! - dns_mixed.pcap        → DNS queries over UDP and TCP
//! - tls13_handshake.pcap  → assert ClientHello SNI extracted

use std::process::Command;

fn ngr_bin() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ngr"));
    cmd.env_remove("RUST_LOG");
    cmd
}

#[test]
#[ignore = "phase 1: enable when http1_simple.pcap fixture lands"]
fn matches_simple_http_get() {
    // let out = ngr_bin()
    //     .args(["GET /", "--read", "tests/fixtures/http1_simple.pcap", "-o", "ndjson"])
    //     .output()
    //     .expect("run ngr");
    // let stdout = String::from_utf8_lossy(&out.stdout);
    // assert!(stdout.contains("\"method\":\"GET\""));
    // assert!(stdout.lines().count() >= 1);
}

#[test]
#[ignore = "phase 1: enable when http1_split.pcap fixture lands"]
fn matches_across_segment_boundary() {
    // Pattern straddles a TCP segment boundary; ngrep would miss, ngr must hit.
    // Run ngrep separately in CI just to record the contrast in benchmark output.
}

#[test]
#[ignore = "phase 1: enable when tls13_h2 fixture lands"]
fn decrypts_tls13_http2_with_keylog() {
    // let out = ngr_bin()
    //     .args([
    //         "Authorization",
    //         "--read", "tests/fixtures/tls13_h2/capture.pcap",
    //         "--keylog", "tests/fixtures/tls13_h2/sslkeylog.txt",
    //         "--tls",
    //         "-o", "ndjson",
    //     ])
    //     .output().unwrap();
    // let stdout = String::from_utf8_lossy(&out.stdout);
    // assert!(stdout.contains("\"Authorization: Bearer"));
}
