//! Yellowstone gRPC subscription: stream transactions touching a program ID
//! (a `--topic`), extract memo payloads, and print / persist / forward them.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use futures::StreamExt;
use regex::Regex;
use solana_sdk::pubkey::Pubkey;
use solana_sdk::signature::Signature;
use yellowstone_grpc_client::{ClientTlsConfig, GeyserGrpcClient};
use yellowstone_grpc_proto::geyser::{
    subscribe_update::UpdateOneof, CommitmentLevel, SubscribeRequest,
    SubscribeRequestFilterTransactions,
};

use crate::webhook::TemplateFormatter;

/// Everything `subscribe` needs to run against Yellowstone.
pub struct SubscribeParams {
    pub grpc_url: String,
    pub x_token: Option<String>,
    /// Program ID to watch (the `--topic`).
    pub program_id: String,
    pub commitment: String,
    pub persist_path: Option<String>,
    pub webhook_url: Option<String>,
    pub webhook_schema: String,
    pub webhook_queue_size: usize,
    pub webhook_timeout_secs: u64,
    /// Identity used when rendering webhook payloads.
    pub client_id: String,
    pub debug: bool,
}

fn memo_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    // Matches `Memo (len N): "payload"` in program logs.
    RE.get_or_init(|| Regex::new(r#"Memo \(len \d+\): "(.*)"$"#).unwrap())
}

/// Pull memo payloads out of a transaction's program logs.
fn extract_memos(logs: &[String]) -> Vec<String> {
    logs.iter()
        .filter_map(|line| memo_re().captures(line).map(|c| c[1].to_string()))
        .collect()
}

fn commitment_level(s: &str) -> CommitmentLevel {
    match s.to_lowercase().as_str() {
        "processed" => CommitmentLevel::Processed,
        "finalized" => CommitmentLevel::Finalized,
        _ => CommitmentLevel::Confirmed,
    }
}

fn build_request(program_id: &str, commitment: &str) -> SubscribeRequest {
    let mut transactions = HashMap::new();
    transactions.insert(
        "topic".to_string(),
        SubscribeRequestFilterTransactions {
            vote: Some(false),
            failed: Some(false),
            account_include: vec![program_id.to_string()],
            ..Default::default()
        },
    );

    SubscribeRequest {
        transactions,
        commitment: Some(commitment_level(commitment) as i32),
        ..Default::default()
    }
}

async fn connect(params: &SubscribeParams) -> Result<GeyserGrpcClient> {
    let mut builder = GeyserGrpcClient::build_from_shared(params.grpc_url.clone())
        .context("invalid --grpc-url")?
        .x_token(params.x_token.clone())
        .context("invalid --grpc-x-token")?;

    if params.grpc_url.starts_with("https://") {
        builder = builder
            .tls_config(ClientTlsConfig::new().with_native_roots())
            .context("failed to configure TLS")?;
    }

    builder
        .connect()
        .await
        .context("failed to connect to Yellowstone gRPC endpoint")
}

/// Spawn a bounded webhook-forwarding worker, returning a sender or None.
fn spawn_webhook_worker(params: &SubscribeParams) -> Option<tokio::sync::mpsc::Sender<Vec<u8>>> {
    let url = params.webhook_url.clone()?;
    if params.webhook_queue_size == 0 {
        return None;
    }

    let formatter = match TemplateFormatter::new(&params.webhook_schema) {
        Ok(f) => Arc::new(f),
        Err(e) => {
            eprintln!("invalid webhook schema: {e}");
            return None;
        }
    };

    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(params.webhook_queue_size);
    let http = reqwest::Client::new();
    let topic = params.program_id.clone();
    let client_id = params.client_id.clone();
    let schema = params.webhook_schema.clone();
    let timeout = Duration::from_secs(params.webhook_timeout_secs);

    tokio::spawn(async move {
        while let Some(payload) = rx.recv().await {
            let http = http.clone();
            let url = url.clone();
            let topic = topic.clone();
            let client_id = client_id.clone();
            let schema = schema.clone();
            let formatter = Arc::clone(&formatter);
            tokio::spawn(async move {
                let body = match formatter.format_message(&payload, &topic, &client_id, "grpc-msg")
                {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("Failed to format webhook payload: {e}");
                        return;
                    }
                };
                let mut req = http.post(&url).timeout(timeout).body(body);
                if !schema.is_empty() {
                    req = req.header("Content-Type", "application/json");
                }
                match req.send().await {
                    Ok(resp) if resp.status().as_u16() >= 400 => {
                        println!(
                            "Webhook responded with status code: {}",
                            resp.status().as_u16()
                        );
                    }
                    Ok(_) => {}
                    Err(e) => println!("Webhook request error: {e}"),
                }
            });
        }
    });

    Some(tx)
}

/// Run the subscription until Ctrl-C or the stream ends.
pub async fn run(params: SubscribeParams) -> Result<()> {
    if params.grpc_url.is_empty() {
        return Err(anyhow!(
            "--grpc-url is required for subscribe (no default Yellowstone endpoint)"
        ));
    }
    Pubkey::from_str(&params.program_id)
        .map_err(|_| anyhow!("--topic must be a valid Solana program ID (base58 pubkey)"))?;

    // Persistence file (append).
    let mut persist_file = match &params.persist_path {
        Some(path) => {
            let path = resolve_persist_path(path)?;
            if let Some(parent) = std::path::Path::new(&path).parent() {
                std::fs::create_dir_all(parent)
                    .context("failed to create persistence directory")?;
            }
            let f = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .context("failed to open persistence file")?;
            println!("Persisting data to: {path}");
            Some(f)
        }
        None => None,
    };

    let webhook_tx = spawn_webhook_worker(&params);
    if let Some(url) = &params.webhook_url {
        let kind = if params.webhook_schema.is_empty() {
            "raw format"
        } else {
            "custom schema"
        };
        println!("Forwarding messages to webhook ({kind}): {url}");
    }

    let mut client = connect(&params).await?;
    let request = build_request(&params.program_id, &params.commitment);
    let (_sink, mut stream) = client
        .subscribe_with_request(Some(request))
        .await
        .context("failed to open subscription")?;

    println!(
        "Subscribed to program '{}' via {} (commitment: {})",
        params.program_id, params.grpc_url, params.commitment
    );

    let count = Arc::new(AtomicU64::new(0));
    let start = Instant::now();

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            item = stream.next() => {
                match item {
                    Some(Ok(update)) => {
                        if let Some(UpdateOneof::Transaction(tx)) = update.update_oneof {
                            handle_transaction(
                                &params,
                                tx,
                                &count,
                                persist_file.as_mut(),
                                webhook_tx.as_ref(),
                            );
                        }
                    }
                    Some(Err(status)) => {
                        eprintln!("stream error: {status}");
                        break;
                    }
                    None => break,
                }
            }
        }
    }

    let elapsed = start.elapsed();
    let n = count.load(Ordering::Relaxed);
    let throughput = if elapsed.as_secs_f64() > 1.0 && n > 0 {
        format!(" ({:.1} msg/s)", n as f64 / elapsed.as_secs_f64())
    } else {
        String::new()
    };
    let word = if n == 1 { "message" } else { "messages" };
    println!(
        "\nDisconnected — {n} {word} in {}{throughput}",
        crate::util::human_duration(elapsed)
    );
    Ok(())
}

fn handle_transaction(
    params: &SubscribeParams,
    tx: yellowstone_grpc_proto::geyser::SubscribeUpdateTransaction,
    count: &Arc<AtomicU64>,
    mut persist_file: Option<&mut std::fs::File>,
    webhook_tx: Option<&tokio::sync::mpsc::Sender<Vec<u8>>>,
) {
    let slot = tx.slot;
    let Some(info) = tx.transaction else { return };

    let sig = Signature::try_from(info.signature.as_slice())
        .map(|s| s.to_string())
        .unwrap_or_default();
    let logs = info.meta.map(|m| m.log_messages).unwrap_or_default();
    let memos = extract_memos(&logs);

    if memos.is_empty() {
        if params.debug {
            println!("[slot {slot}] {sig} (no memo, {} log line(s))", logs.len());
        }
        return;
    }

    for memo in memos {
        count.fetch_add(1, Ordering::Relaxed);
        if params.debug {
            println!("[{}] {memo}\n  slot: {slot}  sig: {sig}", params.program_id);
        } else {
            println!("[{}] {memo}", params.program_id);
        }

        if let Some(f) = persist_file.as_deref_mut() {
            let ts = chrono::Utc::now().to_rfc3339();
            if let Err(e) = writeln!(f, "[{ts}] {memo}") {
                println!("Error writing to persistence file: {e}");
            }
        }

        if let Some(tx) = webhook_tx {
            if tx.try_send(memo.clone().into_bytes()).is_err() {
                println!("Webhook queue full, message dropped");
            }
        }
    }
}

fn resolve_persist_path(path: &str) -> Result<String> {
    let is_dir = std::path::Path::new(path).is_dir() || path.ends_with('/') || path.ends_with('\\');
    if is_dir {
        Ok(std::path::Path::new(path)
            .join("messages.log")
            .to_string_lossy()
            .into_owned())
    } else {
        Ok(path.to_string())
    }
}
