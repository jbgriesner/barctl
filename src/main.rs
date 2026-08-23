mod cache;
mod nix;
mod waybar;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::time::Duration;
use waybar::Out;

#[derive(Parser)]
#[command(about = "Modules Waybar")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    Updates {
        #[arg(long, default_value = "nixos-26.05")]
        channel: String,
        #[arg(long, default_value_t = 1800)]
        ttl: u64,
    },
}

fn main() {
    match Cli::parse().cmd {
        Cmd::Updates { channel, ttl } => Out::emit(updates(&channel, Duration::from_secs(ttl))),
    }
}

fn updates(channel: &str, ttl: Duration) -> Result<Option<Out>> {
    let booted = nix::booted_rev()?;
    let local = nix::local_channel_rev().ok();

    let key = format!("updates-{channel}-{}", booted.short());
    let raw = cache::cached(&key, ttl, || {
        let remote = nix::remote_channel_rev(channel)?;
        let ahead = nix::commits_ahead(&booted, &remote)?;
        Ok(format!("{} {}", remote.0, ahead))
    })?;

    let mut parts = raw.split_whitespace();
    let remote = parts.next().unwrap_or_default().to_owned();
    let ahead: u32 = parts.next().unwrap_or("0").parse().unwrap_or(0);

    if ahead == 0 {
        return Ok(None); // a jour => module invisible
    }

    let pending = local
        .as_ref()
        .map(|l| {
            if *l == booted {
                ""
            } else {
                " . rebuild en attente"
            }
        })
        .unwrap_or("");

    let tip = format!(
        "{ahead} commits de retard sur {channel}\n{} -> {}{pending}",
        booted.short(),
        &remote[..7.min(remote.len())]
    );

    let class = if ahead > 500 { "stale" } else { "pending" };

    Ok(Some(Out::new("").class(class).tooltip(tip)))
}
