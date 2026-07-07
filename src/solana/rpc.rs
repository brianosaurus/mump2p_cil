//! Thin async wrappers over the Solana JSON-RPC client.

use std::str::FromStr;

use anyhow::{anyhow, Context, Result};
use solana_client::nonblocking::rpc_client::RpcClient;
use solana_commitment_config::CommitmentConfig;
use solana_sdk::instruction::{AccountMeta, Instruction};
use solana_sdk::pubkey::Pubkey;
use solana_sdk::signature::{Keypair, Signature, Signer};
use solana_sdk::transaction::Transaction;

use super::MEMO_PROGRAM_ID;

/// Parse a commitment string ("processed" | "confirmed" | "finalized").
pub fn parse_commitment(s: &str) -> CommitmentConfig {
    match s.to_lowercase().as_str() {
        "processed" => CommitmentConfig::processed(),
        "finalized" => CommitmentConfig::finalized(),
        _ => CommitmentConfig::confirmed(),
    }
}

/// Build an RPC client for the given endpoint and commitment.
pub fn client(rpc_url: &str, commitment: CommitmentConfig) -> RpcClient {
    RpcClient::new_with_commitment(rpc_url.to_string(), commitment)
}

/// Fetch an account balance in lamports.
pub async fn get_balance(rpc: &RpcClient, pubkey: &Pubkey) -> Result<u64> {
    rpc.get_balance(pubkey)
        .await
        .context("failed to fetch balance")
}

/// RPC node health: Ok(()) means healthy.
pub async fn get_health(rpc: &RpcClient) -> Result<()> {
    rpc.get_health().await.context("health check failed")
}

/// RPC node software version string.
pub async fn get_version(rpc: &RpcClient) -> Result<String> {
    let v = rpc.get_version().await.context("failed to fetch version")?;
    Ok(v.solana_core)
}

/// Current processed slot.
pub async fn get_slot(rpc: &RpcClient) -> Result<u64> {
    rpc.get_slot().await.context("failed to fetch slot")
}

/// Publish `message` as an SPL Memo transaction, returning the signature.
pub async fn publish_memo(rpc: &RpcClient, payer: &Keypair, message: &[u8]) -> Result<Signature> {
    let memo_program =
        Pubkey::from_str(MEMO_PROGRAM_ID).map_err(|e| anyhow!("invalid memo program id: {e}"))?;

    // The signer is listed as a read-only signer account so the memo is
    // attributed on-chain, matching `spl-memo`'s `build_memo`.
    let ix = Instruction::new_with_bytes(
        memo_program,
        message,
        vec![AccountMeta::new_readonly(payer.pubkey(), true)],
    );

    let blockhash = rpc
        .get_latest_blockhash()
        .await
        .context("failed to fetch recent blockhash")?;

    let tx = Transaction::new_signed_with_payer(&[ix], Some(&payer.pubkey()), &[payer], blockhash);

    rpc.send_and_confirm_transaction(&tx)
        .await
        .context("failed to submit memo transaction")
}
