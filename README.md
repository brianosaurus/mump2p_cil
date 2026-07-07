# mump2p

A Rust CLI for **direct publish/subscribe on Solana over gRPC**.

- **`publish`** wraps your message in an [SPL Memo](https://spl.solana.com/memo) instruction and submits a signed transaction via RPC.
- **`subscribe --topic <PROGRAM_ID>`** streams transactions that touch a program ID using [Yellowstone gRPC](https://github.com/rpcpool/yellowstone-grpc) (Geyser), extracting memo payloads. Point it at the Memo program to see everything `publish` sends.

## Install / build

```sh
cargo build --release
# binary at target/release/mump2p
```

## Configuration

Global flags (apply to every command):

| Flag | Default | Meaning |
|------|---------|---------|
| `--rpc-url` | `https://api.devnet.solana.com` | Solana JSON-RPC endpoint |
| `--grpc-url` | _(none)_ | Yellowstone gRPC endpoint (required for `subscribe`) |
| `--grpc-x-token` | _(none)_ | Auth token for the gRPC endpoint |
| `--keypair` | `~/.config/solana/id.json` | Signing key |
| `--commitment` | `confirmed` | `processed` / `confirmed` / `finalized` |
| `--output` | `table` | `table` / `json` / `yaml` |
| `--debug` | off | Verbose output |

## Commands

```sh
# Publish a memo
mump2p publish --message "hello solana"
mump2p publish --file ./payload.txt

# Subscribe to the Memo program's transactions (see published memos)
mump2p subscribe --grpc-url https://your-geyser:443 --grpc-x-token $TOKEN \
  --topic MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr

# Persist + forward to a webhook
mump2p subscribe --grpc-url ... --topic <PROGRAM_ID> \
  --persist ./messages.log \
  --webhook https://example.com/hook --webhook-schema '{"content":"{{.Message}}"}'

# Identity + balance
mump2p whoami

# RPC health
mump2p health

# Version
mump2p version
```

## Notes

- There is no universal public devnet Yellowstone endpoint; supply your own with `--grpc-url` (many providers offer one with an `--grpc-x-token`).
- `publish` uses standard RPC `sendTransaction`; only `subscribe` uses gRPC (Yellowstone is read-only streaming).
- Message size is bounded by Solana's transaction size limit (~1232 bytes total).
