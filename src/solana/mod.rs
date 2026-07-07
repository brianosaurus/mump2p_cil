//! Solana integration: signing, RPC, and Yellowstone gRPC subscriptions.

pub mod rpc;
pub mod signer;
pub mod subscribe;

/// SPL Memo program ID (v2). `subscribe --topic <this>` sees `publish` memos.
pub const MEMO_PROGRAM_ID: &str = "MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr";
