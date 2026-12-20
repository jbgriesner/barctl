mod cache;
mod external;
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
    /// Paquets hors nixpkgs (version/rev épinglée à la main dans les .nix) en retard
    /// sur leur source amont.
    ExternalUpdates {
        #[arg(long, default_value_t = 1800)]
        ttl: u64,
    },
}

fn main() {
    match Cli::parse().cmd {
        Cmd::Updates { channel, ttl } => Out::emit(updates(&channel, Duration::from_secs(ttl))),
        Cmd::ExternalUpdates { ttl } => Out::emit(external_updates(Duration::from_secs(ttl))),
    }
}

fn updates(channel: &str, ttl: Duration) -> Result<Option<Out>> {
    let booted = nix::booted_rev()?;
    let local = nix::local_channel_rev().ok();

    let key = format!("updates-{channel}-{}", booted.short());
    let raw = cache::cached(&key, ttl, || {
        let remote = nix::remote_channel_rev(channel)?;
        let ahead = nix::commits_ahead("NixOS/nixpkgs", &booted, &remote)?;
        Ok(format!("{} {}", remote.0, ahead))
    })?;

    let mut parts = raw.split_whitespace();
    let remote = parts.next().unwrap_or_default().to_owned();
    let ahead: u32 = parts.next().unwrap_or("0").parse().unwrap_or(0);

    let class = if ahead == 0 {
        "ok"
    } else if ahead > 500 {
        "stale"
    } else {
        "pending"
    };

    let tip = if ahead == 0 {
        format!("A jour sur {channel}\n{}", booted.short())
    } else {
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

        format!(
            "{ahead} commits de retard sur {channel}\n{} -> {}{pending}",
            booted.short(),
            &remote[..7.min(remote.len())]
        )
    };

    Ok(Some(Out::new(ahead.to_string()).class(class).tooltip(tip)))
}

fn external_updates(ttl: Duration) -> Result<Option<Out>> {
    let mut outdated = Vec::new();

    for pkg in external::PACKAGES {
        let key = format!("ext-{}", pkg.name);
        let raw = match cache::cached(&key, ttl, || {
            let (pinned, latest) = (pkg.check)()?;
            Ok(format!("{pinned}\n{latest}"))
        }) {
            Ok(raw) => raw,
            Err(_) => continue, // source amont injoignable : on ignore ce paquet pour ce tick
        };

        let mut lines = raw.lines();
        let pinned = lines.next().unwrap_or_default();
        let latest = lines.next().unwrap_or_default();
        if !pinned.is_empty() && pinned != latest {
            outdated.push(format!("{}: {pinned} -> {latest}", pkg.name));
        }
    }

    let count = outdated.len();

    // Pas de mesure de "distance" uniforme entre un paquet apt versionne et un rev
    // git (cf. check_claude_desktop/check_nixvim) : on degrade en "stale" quand TOUS
    // les paquets suivis sont en retard, "pending" si certains seulement.
    let class = if count == 0 {
        "ok"
    } else if count >= external::PACKAGES.len() {
        "stale"
    } else {
        "pending"
    };

    let tip = if count == 0 {
        "Tous les paquets hors nixpkgs sont a jour".to_owned()
    } else {
        outdated.join("\n")
    };

    Ok(Some(Out::new(count.to_string()).class(class).tooltip(tip)))
}
