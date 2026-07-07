//! mump2p — direct Solana publish/subscribe over gRPC.
//!
//! `publish` writes a message as an SPL Memo transaction; `subscribe` streams
//! transactions touching a program ID via Yellowstone gRPC.

mod commands;
mod config;
mod formatter;
mod solana;
mod util;
mod webhook;

use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "mump2p",
    about = "Direct Solana publish/subscribe over gRPC",
    version,
    disable_help_subcommand = true
)]
struct Cli {
    #[command(flatten)]
    global: GlobalOpts,

    #[command(subcommand)]
    command: Commands,
}

/// Options available to every subcommand.
#[derive(Args, Clone)]
pub struct GlobalOpts {
    /// Solana JSON-RPC endpoint.
    #[arg(long, global = true, default_value = config::DEFAULT_RPC_URL)]
    pub rpc_url: String,

    /// Yellowstone gRPC endpoint (required for `subscribe`).
    #[arg(long, global = true, default_value = config::DEFAULT_GRPC_URL)]
    pub grpc_url: String,

    /// Optional x-token for the Yellowstone gRPC endpoint.
    #[arg(long, global = true)]
    pub grpc_x_token: Option<String>,

    /// Signing keypair path (default: ~/.config/solana/id.json).
    #[arg(long, global = true)]
    pub keypair: Option<String>,

    /// Commitment level: processed | confirmed | finalized.
    #[arg(long, global = true, default_value = "confirmed")]
    pub commitment: String,

    /// Output format: table | json | yaml.
    #[arg(long, global = true, default_value = "table")]
    pub output: String,

    /// Enable verbose debug output.
    #[arg(long, global = true)]
    pub debug: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Publish a message as an SPL Memo transaction.
    Publish(PublishArgs),
    /// Subscribe to a program's transactions via Yellowstone gRPC.
    Subscribe(SubscribeArgs),
    /// Show the signing identity, cluster, and balance.
    Whoami,
    /// Check the configured RPC endpoint's health.
    Health,
    /// Show CLI version and commit.
    Version,
}

#[derive(Args)]
pub struct PublishArgs {
    /// Message string to publish.
    #[arg(long)]
    pub message: Option<String>,

    /// Path of a file whose contents to publish.
    #[arg(long)]
    pub file: Option<String>,
}

#[derive(Args)]
pub struct SubscribeArgs {
    /// Program ID to watch (the topic).
    #[arg(long)]
    pub topic: String,

    /// Path to a file where messages will be stored.
    #[arg(long)]
    pub persist: Option<String>,

    /// URL to forward messages to.
    #[arg(long)]
    pub webhook: Option<String>,

    /// JSON template for the webhook payload.
    #[arg(long, default_value = "")]
    pub webhook_schema: String,

    /// Max webhook messages to queue before dropping.
    #[arg(long, default_value_t = 100)]
    pub webhook_queue_size: usize,

    /// Timeout in seconds for each webhook POST.
    #[arg(long, default_value_t = 3)]
    pub webhook_timeout: u64,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let g = &cli.global;

    let result = match &cli.command {
        Commands::Publish(args) => commands::publish(g, args).await,
        Commands::Subscribe(args) => commands::subscribe(g, args).await,
        Commands::Whoami => commands::whoami(g).await,
        Commands::Health => commands::health(g).await,
        Commands::Version => commands::version(g),
    };

    if let Err(e) = result {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}
