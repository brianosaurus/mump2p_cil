//! Keypair loading for transaction signing.

use std::path::PathBuf;

use anyhow::{anyhow, Result};
use solana_sdk::signature::{read_keypair_file, Keypair};

use crate::config;

/// Resolve the keypair path: an explicit override, else `~/.config/solana/id.json`.
pub fn resolve_keypair_path(override_path: Option<&str>) -> Result<PathBuf> {
    if let Some(p) = override_path {
        return Ok(expand_tilde(p));
    }
    let home = dirs::home_dir().ok_or_else(|| anyhow!("could not determine home directory"))?;
    Ok(home.join(config::DEFAULT_KEYPAIR_REL))
}

/// Load a signing keypair from the given (or default) path.
pub fn load_keypair(override_path: Option<&str>) -> Result<Keypair> {
    let path = resolve_keypair_path(override_path)?;
    read_keypair_file(&path).map_err(|e| {
        anyhow!(
            "failed to read keypair from {}: {e}\nTip: run `solana-keygen new` or pass --keypair",
            path.display()
        )
    })
}

fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(path)
}
