//! Build-time and default configuration.
//!
//! Version/commit are injected at build time via env vars (falling back to the
//! Cargo package version). Network defaults target Solana devnet.

/// CLI version (git tag or crate version).
pub fn version() -> &'static str {
    option_env!("MUMP2P_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// Git commit hash the binary was built from, if available.
pub fn commit_hash() -> &'static str {
    option_env!("MUMP2P_COMMIT").unwrap_or("unknown")
}

/// Default Solana JSON-RPC endpoint (devnet).
pub const DEFAULT_RPC_URL: &str = "https://api.devnet.solana.com";

/// Default Yellowstone gRPC endpoint. Empty means the user must supply
/// `--grpc-url`; there is no universal public devnet Geyser endpoint.
pub const DEFAULT_GRPC_URL: &str = "";

/// Default keypair path used for signing, relative to the home directory.
pub const DEFAULT_KEYPAIR_REL: &str = ".config/solana/id.json";

/// Human label for the default cluster.
pub const DEFAULT_CLUSTER: &str = "devnet";
