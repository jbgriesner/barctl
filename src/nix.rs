use anyhow::{anyhow, Context, Result};
use serde::Deserialize;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rev(pub String);

impl Rev {
    fn parse(s: &str) -> Result<Self> {
        let s = s.trim();
        let ok = s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit());
        ok.then(|| Rev(s.to_owned()))
            .ok_or_else(|| anyhow!("revision git invalide: {s:?}"))
    }
    pub fn short(&self) -> &str {
        &self.0[..7]
    }
}

#[derive(Deserialize)]
struct NixosVersion {
    #[serde(rename = "nixpkgsRevision")]
    nixpkgs_revision: Option<String>,
}

pub fn booted_rev() -> Result<Rev> {
    let out = Command::new("nixos-version")
        .arg("--json")
        .output()
        .context("nixos-version introuvable")?;
    let parsed: NixosVersion = serde_json::from_slice(&out.stdout)?;
    parsed
        .nixpkgs_revision
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("nixpkgsRevision absent"))
        .and_then(|s| Rev::parse(&s))
}

pub fn local_channel_rev() -> Result<Rev> {
    let out = Command::new("nix-instantiate")
        .args(["--find-file", "nixpkgs"])
        .output()
        .context("nix-instantiate introuvable")?;
    let path = String::from_utf8(out.stdout)
        .context("sortie de nix-instantiate invalide")?
        .trim()
        .to_owned();
    if path.is_empty() {
        return Err(anyhow!(
            "nix-instantiate --find-file nixpkgs n'a rien retourne"
        ));
    }
    let rev_file = format!("{path}/.git-revision");
    let content =
        std::fs::read_to_string(&rev_file).with_context(|| format!("lecture de {rev_file}"))?;
    Rev::parse(&content)
}

pub fn remote_channel_rev(channel: &str) -> Result<Rev> {
    let url = format!("https://channels.nixos.org/{channel}/git-revision");
    let body = ureq::get(&url).call()?.into_string()?;
    Rev::parse(&body)
}

#[derive(Deserialize)]
struct Compare {
    ahead_by: u32,
}

/// Nombre de commits que `head` a en plus de `base` sur `repo` (ex: "NixOS/nixpkgs"),
/// via l'API GitHub. 60 req/h sans authentification : ne pas appeler sans cache.
pub fn commits_ahead(repo: &str, base: &Rev, head: &Rev) -> Result<u32> {
    if base == head {
        return Ok(0);
    }
    let url = format!(
        "https://api.github.com/repos/{repo}/compare/{}...{}",
        base.0, head.0
    );
    let cmp: Compare = ureq::get(&url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "barctl")
        .call()?
        .into_json()?;
    Ok(cmp.ahead_by)
}

#[derive(Deserialize)]
struct CommitRef {
    sha: String,
}

/// Revision HEAD de `branch` sur `repo` (ex: "nix-community/nixvim", "nixos-26.05").
pub fn latest_commit_on_branch(repo: &str, branch: &str) -> Result<Rev> {
    let url = format!("https://api.github.com/repos/{repo}/commits/{branch}");
    let c: CommitRef = ureq::get(&url)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", "barctl")
        .call()?
        .into_json()?;
    Rev::parse(&c.sha)
}
