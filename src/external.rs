use crate::nix;
use anyhow::{anyhow, Context, Result};
use std::cmp::Ordering;
use std::path::PathBuf;

/// Paquet de la config dont la source n'est pas suivie par nixpkgs : la version/rev
/// épinglée doit être relevée et bumpée à la main (cf. commentaires dans les .nix
/// concernés). `check` relit le pin directement dans ~/dotfiles et interroge la
/// source amont, pour ne jamais désynchroniser barctl des fichiers qu'il surveille.
pub struct ExternalPkg {
    pub name: &'static str,
    pub check: fn() -> Result<(String, String)>,
}

pub const PACKAGES: &[ExternalPkg] = &[
    ExternalPkg {
        name: "claude-desktop",
        check: check_claude_desktop,
    },
    ExternalPkg {
        name: "nixvim",
        check: check_nixvim,
    },
];

fn dotfiles_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/home/jb"))
        .join("dotfiles")
}

fn read_dotfile(rel: &str) -> Result<String> {
    let path = dotfiles_dir().join(rel);
    std::fs::read_to_string(&path).with_context(|| format!("lecture de {}", path.display()))
}

fn extract_between(haystack: &str, start: &str, end: &str) -> Result<String> {
    let from = haystack
        .find(start)
        .ok_or_else(|| anyhow!("marqueur {start:?} introuvable"))?
        + start.len();
    let rest = &haystack[from..];
    let to = rest
        .find(end)
        .ok_or_else(|| anyhow!("marqueur {end:?} introuvable apres {start:?}"))?;
    Ok(rest[..to].to_owned())
}

fn parse_version(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Compare deux versions `X.Y.Z...` composant par composant (pas lexicographique :
/// "5.11492.5" < "6.28899.6" mais aussi "1.9.0" < "1.10.0").
fn version_cmp(a: &str, b: &str) -> Ordering {
    let (va, vb) = (parse_version(a), parse_version(b));
    for i in 0..va.len().max(vb.len()) {
        match va.get(i).unwrap_or(&0).cmp(vb.get(i).unwrap_or(&0)) {
            Ordering::Equal => continue,
            o => return o,
        }
    }
    Ordering::Equal
}

fn check_claude_desktop() -> Result<(String, String)> {
    let content = read_dotfile("modules/packages/claude-desktop.nix")?;
    let pinned = extract_between(&content, "version = \"", "\"")?;

    let packages = ureq::get(
        "https://downloads.claude.ai/claude-desktop/apt/stable/dists/stable/main/binary-amd64/Packages",
    )
    .call()?
    .into_string()?;

    let latest = packages
        .lines()
        .filter_map(|l| l.strip_prefix("Version: "))
        .map(str::trim)
        .max_by(|a, b| version_cmp(a, b))
        .ok_or_else(|| anyhow!("aucune version dans le flux apt d'Anthropic"))?
        .to_owned();

    Ok((pinned, latest))
}

fn check_nixvim() -> Result<(String, String)> {
    const REPO: &str = "nix-community/nixvim";
    const BRANCH: &str = "nixos-26.05";

    let content = read_dotfile("modules/home/nvim/default.nix")?;
    let pinned = extract_between(&content, "/nixvim/archive/", ".tar.gz")?;

    let latest = nix::latest_commit_on_branch(REPO, BRANCH)?;

    Ok((pinned, latest.0))
}
