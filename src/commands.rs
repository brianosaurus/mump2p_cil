//! Command handlers. Each maps a CLI subcommand onto Solana RPC / gRPC calls.

use anyhow::{anyhow, Result};
use serde::Serialize;
use solana_sdk::native_token::LAMPORTS_PER_SOL;
use solana_sdk::signature::Signer;

use crate::config;
use crate::formatter::Formatter;
use crate::solana::subscribe::{self, SubscribeParams};
use crate::solana::{rpc, signer};
use crate::{GlobalOpts, PublishArgs, SubscribeArgs};

#[derive(Serialize)]
struct WhoamiResponse {
    pubkey: String,
    keypair_path: String,
    cluster: String,
    rpc_url: String,
    balance_sol: f64,
    balance_lamports: u64,
}

#[derive(Serialize)]
struct HealthResponse {
    healthy: bool,
    rpc_url: String,
    node_version: String,
    slot: u64,
}

#[derive(Serialize)]
struct VersionResponse {
    version: String,
    commit_hash: String,
}

#[derive(Serialize)]
struct PublishResponse {
    signature: String,
    explorer_url: String,
    bytes: usize,
}

/// `whoami` — show the signing identity, cluster, and balance.
pub async fn whoami(g: &GlobalOpts) -> Result<()> {
    let keypair = signer::load_keypair(g.keypair.as_deref())?;
    let path = signer::resolve_keypair_path(g.keypair.as_deref())?;
    let pubkey = keypair.pubkey();

    let rpc = rpc::client(&g.rpc_url, rpc::parse_commitment(&g.commitment));
    let lamports = rpc::get_balance(&rpc, &pubkey).await.unwrap_or(0);

    let resp = WhoamiResponse {
        pubkey: pubkey.to_string(),
        keypair_path: path.to_string_lossy().into_owned(),
        cluster: cluster_label(&g.rpc_url),
        rpc_url: g.rpc_url.clone(),
        balance_sol: lamports as f64 / LAMPORTS_PER_SOL as f64,
        balance_lamports: lamports,
    };

    let f = Formatter::new(&g.output);
    if f.is_table() {
        println!("Identity:");
        println!("---------");
        println!("Pubkey:   {}", resp.pubkey);
        println!("Keypair:  {}", resp.keypair_path);
        println!("Cluster:  {}", resp.cluster);
        println!("RPC:      {}", resp.rpc_url);
        println!(
            "Balance:  {:.9} SOL ({} lamports)",
            resp.balance_sol, resp.balance_lamports
        );
    } else {
        println!("{}", f.format(&resp)?);
    }
    Ok(())
}

/// `health` — check the configured RPC endpoint.
pub async fn health(g: &GlobalOpts) -> Result<()> {
    let rpc = rpc::client(&g.rpc_url, rpc::parse_commitment(&g.commitment));

    let healthy = rpc::get_health(&rpc).await.is_ok();
    let node_version = rpc::get_version(&rpc)
        .await
        .unwrap_or_else(|_| "unknown".into());
    let slot = rpc::get_slot(&rpc).await.unwrap_or(0);

    let resp = HealthResponse {
        healthy,
        rpc_url: g.rpc_url.clone(),
        node_version,
        slot,
    };

    let f = Formatter::new(&g.output);
    if f.is_table() {
        println!("RPC Health Status:");
        println!("------------------");
        println!(
            "Status:    {}",
            if resp.healthy { "ok" } else { "unhealthy" }
        );
        println!("RPC:       {}", resp.rpc_url);
        println!("Version:   {}", resp.node_version);
        println!("Slot:      {}", resp.slot);
    } else {
        println!("{}", f.format(&resp)?);
    }
    Ok(())
}

/// `version` — build metadata.
pub fn version(g: &GlobalOpts) -> Result<()> {
    let resp = VersionResponse {
        version: config::version().to_string(),
        commit_hash: config::commit_hash().to_string(),
    };
    let f = Formatter::new(&g.output);
    if f.is_table() {
        println!("Version: {}", resp.version);
        println!("Commit:  {}", resp.commit_hash);
    } else {
        println!("{}", f.format(&resp)?);
    }
    Ok(())
}

/// `publish` — wrap a message in a memo transaction and submit it.
pub async fn publish(g: &GlobalOpts, args: &PublishArgs) -> Result<()> {
    let data: Vec<u8> = match (&args.message, &args.file) {
        (Some(_), Some(_)) => {
            return Err(anyhow!(
                "only one of --message or --file should be used at a time"
            ))
        }
        (None, None) => return Err(anyhow!("either --message or --file must be provided")),
        (Some(m), None) => m.clone().into_bytes(),
        (None, Some(path)) => {
            std::fs::read(path).map_err(|e| anyhow!("failed to read file: {e}"))?
        }
    };

    let keypair = signer::load_keypair(g.keypair.as_deref())?;
    let rpc = rpc::client(&g.rpc_url, rpc::parse_commitment(&g.commitment));

    if g.debug {
        println!(
            "Publishing {} byte(s) as memo, signer {}",
            data.len(),
            keypair.pubkey()
        );
    }

    let sig = rpc::publish_memo(&rpc, &keypair, &data).await?;
    let explorer = explorer_url(&g.rpc_url, &sig.to_string());

    let resp = PublishResponse {
        signature: sig.to_string(),
        explorer_url: explorer,
        bytes: data.len(),
    };

    let f = Formatter::new(&g.output);
    if f.is_table() {
        println!("Published memo ({} bytes)", resp.bytes);
        println!("Signature: {}", resp.signature);
        println!("Explorer:  {}", resp.explorer_url);
    } else {
        println!("{}", f.format(&resp)?);
    }
    Ok(())
}

/// `subscribe` — stream program transactions over Yellowstone gRPC.
pub async fn subscribe(g: &GlobalOpts, args: &SubscribeArgs) -> Result<()> {
    // Best-effort identity for webhook payloads.
    let client_id = signer::load_keypair(g.keypair.as_deref())
        .map(|k| k.pubkey().to_string())
        .unwrap_or_else(|_| "anonymous".to_string());

    let params = SubscribeParams {
        grpc_url: g.grpc_url.clone(),
        x_token: g.grpc_x_token.clone(),
        program_id: args.topic.clone(),
        commitment: g.commitment.clone(),
        persist_path: args.persist.clone(),
        webhook_url: args.webhook.clone(),
        webhook_schema: args.webhook_schema.clone(),
        webhook_queue_size: args.webhook_queue_size,
        webhook_timeout_secs: args.webhook_timeout,
        client_id,
        debug: g.debug,
    };
    subscribe::run(params).await
}

fn cluster_label(rpc_url: &str) -> String {
    if rpc_url.contains("devnet") {
        config::DEFAULT_CLUSTER.to_string()
    } else if rpc_url.contains("testnet") {
        "testnet".to_string()
    } else if rpc_url.contains("mainnet") {
        "mainnet-beta".to_string()
    } else {
        "custom".to_string()
    }
}

fn explorer_url(rpc_url: &str, sig: &str) -> String {
    let base = format!("https://explorer.solana.com/tx/{sig}");
    match cluster_label(rpc_url).as_str() {
        "devnet" => format!("{base}?cluster=devnet"),
        "testnet" => format!("{base}?cluster=testnet"),
        "mainnet-beta" => base,
        _ => format!("{base}?cluster=custom&customUrl={rpc_url}"),
    }
}
