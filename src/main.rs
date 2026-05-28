//! `ngr` — a modern ngrep in Rust.
//!
//! Usage examples (see README for more):
//!
//!   ngr "GET /api"                                  # grep matching the regex
//!   ngr "POST" --bpf "tcp port 80"                  # add BPF filter
//!   ngr "Authorization: Bearer" --tls               # match in decrypted HTTPS
//!   ngr "" --bpf "host example.com" -o ndjson | jq  # pipe to jq

use anyhow::Result;
use clap::Parser;
use obs_capture::Capturer;
use obs_decode::{DecodeConfig, Layer234};
use obs_render::{HumanRenderer, JsonRenderer, Renderer};

/// `ngr` — grep over network traffic, including HTTPS via SSLKEYLOGFILE.
#[derive(Parser, Debug)]
#[command(name = "ngr", version, about, long_about = None)]
struct Cli {
    /// Regex to match (Rust `regex::bytes` syntax). Empty matches everything.
    pattern: String,

    /// Network interface to capture from. Use `any` (Linux) for all interfaces.
    #[arg(short = 'i', long, default_value = "any")]
    iface: String,

    /// Optional tcpdump-style BPF filter (e.g. "tcp port 80").
    #[arg(long, value_name = "EXPR")]
    bpf: Option<String>,

    /// Decrypt TLS using the SSLKEYLOGFILE env var (curl / Firefox / Chrome set this).
    #[arg(long)]
    tls: bool,

    /// Override the keylog file path. Defaults to $SSLKEYLOGFILE.
    #[arg(long, value_name = "PATH", env = "SSLKEYLOGFILE")]
    keylog: Option<String>,

    /// Output format: human, json, ndjson, pcapng (P2).
    #[arg(short = 'o', long, default_value = "human")]
    output: String,

    /// Match only one direction (default: both).
    ///   c2s = client to server (initiator → responder)
    ///   s2c = the reverse
    #[arg(long, value_parser = ["c2s", "s2c", "both"], default_value = "both")]
    direction: String,

    /// Run with a TUI live-view instead of streaming to stdout.
    #[arg(long)]
    tui: bool,

    /// Print verbose diagnostics to stderr (-vv for tracing debug).
    #[arg(short = 'v', long, action = clap::ArgAction::Count)]
    verbose: u8,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    init_tracing(cli.verbose);

    if cli.tui {
        return run_tui(cli).await;
    }
    run_stream(cli).await
}

fn init_tracing(verbose: u8) {
    let level = match verbose {
        0 => "warn",
        1 => "info",
        _ => "debug",
    };
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(level)
        .init();
}

async fn run_stream(cli: Cli) -> Result<()> {
    // 1. Build the capture pipeline.
    let mut cap = obs_capture::auto(&cli.iface)?;
    if let Some(bpf) = &cli.bpf {
        cap.set_filter(bpf)?;
    }

    // 2. Optional TLS keylog watcher.
    let keylog = if cli.tls {
        match &cli.keylog {
            Some(p) => Some(obs_tls::KeyLog::watch(std::path::Path::new(p))?),
            None => anyhow::bail!("--tls requires SSLKEYLOGFILE env var or --keylog flag"),
        }
    } else {
        None
    };

    // 3. Decode layer 2-7.
    let mut decoder = Layer234::new(DecodeConfig::default(), keylog.map(Into::into));

    // 4. Match + render.
    let re = regex::bytes::Regex::new(&cli.pattern)?;
    let mut renderer: Box<dyn Renderer> = match cli.output.as_str() {
        "json" => Box::new(JsonRenderer::pretty(std::io::stdout())),
        "ndjson" => Box::new(JsonRenderer::ndjson(std::io::stdout())),
        "human" | _ => Box::new(HumanRenderer::new(std::io::stdout(), obs_render::detect_color())),
    };

    while let Some(pkt) = cap.next_packet().await? {
        for ev in decoder.feed(pkt)? {
            if event_matches(&ev, &re, &cli.direction) {
                renderer.emit(&ev)?;
            }
        }
    }
    renderer.flush()?;
    Ok(())
}

fn event_matches(ev: &obs_core::NetEvent, re: &regex::bytes::Regex, dir: &str) -> bool {
    use obs_core::{Direction, NetEvent};
    let (event_dir, payload): (Option<Direction>, &[u8]) = match ev {
        NetEvent::Reassembled { dir, payload, .. } => (Some(*dir), payload.as_ref()),
        NetEvent::Packet { dir, .. } => (Some(*dir), &[]),  // payload-less; only match meta
        _ => (None, &[]),
    };
    if dir != "both" {
        let want = if dir == "c2s" { Direction::AtoB } else { Direction::BtoA };
        if event_dir != Some(want) {
            return false;
        }
    }
    re.is_match(payload)
}

async fn run_tui(_cli: Cli) -> Result<()> {
    // TODO Phase 1 W15-16: ratatui live view.
    //  - top half: flow list (sortable: bytes / packets / duration / sni)
    //  - bottom half: detail pane for selected flow (hex dump + headers)
    //  - status bar with capture stats
    anyhow::bail!("--tui not yet implemented; planned for 0.1.0-rc2")
}
