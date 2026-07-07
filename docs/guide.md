# mump2p CLI — User Guide

`mump2p` is a Rust CLI for **publish/subscribe on Solana over gRPC**:

- **publish** writes a message on-chain as an [SPL Memo](https://spl.solana.com/memo) transaction.
- **subscribe** streams transactions touching a program ID via [Yellowstone gRPC](https://github.com/rpcpool/yellowstone-grpc) (Geyser) and extracts memo payloads.

Point `subscribe` at the Memo program and you will see everything `publish` sends.

---

## Prerequisites

- A Rust toolchain (`cargo build --release`).
- A Solana keypair for signing. Create one with `solana-keygen new`; the default
  path is `~/.config/solana/id.json`.
- For `subscribe`: access to a Yellowstone gRPC endpoint (many RPC providers
  offer one, usually with an `x-token`). There is no universal public endpoint.
- For `publish` on devnet: airdrop some SOL with `solana airdrop 1`.

## Global configuration

Every command accepts these flags:

| Flag | Default | Meaning |
|------|---------|---------|
| `--rpc-url` | `https://api.devnet.solana.com` | Solana JSON-RPC endpoint |
| `--grpc-url` | _(none)_ | Yellowstone gRPC endpoint (required for `subscribe`) |
| `--grpc-x-token` | _(none)_ | Auth token for the gRPC endpoint |
| `--keypair` | `~/.config/solana/id.json` | Signing key |
| `--commitment` | `confirmed` | `processed` / `confirmed` / `finalized` |
| `--output` | `table` | `table` / `json` / `yaml` |
| `--debug` | off | Verbose output (slot / signature detail) |

## Publishing

```sh
mump2p publish --message "hello solana"
mump2p publish --file ./payload.bin
```

The message is placed in a Memo instruction signed by your keypair and submitted
with `send_and_confirm_transaction`. The command prints the signature and an
explorer link. Message size is bounded by Solana's ~1232-byte transaction limit.

## Subscribing

```sh
mump2p subscribe \
  --grpc-url https://your-geyser-endpoint:443 \
  --grpc-x-token "$GEYSER_TOKEN" \
  --topic MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr
```

`--topic` is a **program ID**. The subscription filters transactions whose
account list includes that program. For each matching transaction, memo payloads
found in the program logs are printed as `[<program>] <memo>`.

### Persistence

```sh
mump2p subscribe --grpc-url ... --topic <PROGRAM_ID> --persist ./messages.log
```

Each memo is appended with an RFC3339 timestamp. Passing a directory (or a path
ending in `/`) writes to `messages.log` inside it.

### Webhook forwarding

```sh
mump2p subscribe --grpc-url ... --topic <PROGRAM_ID> \
  --webhook https://example.com/hook \
  --webhook-schema '{"content":"{{.Message}}"}' \
  --webhook-queue-size 100 \
  --webhook-timeout 3
```

Supported template fields: `{{.Message}}`, `{{.Timestamp}}`, `{{.Topic}}`,
`{{.ClientID}}`, `{{.MessageID}}`. An empty schema forwards the raw message. The
rendered payload must be valid JSON. The queue drops messages when full.

## Identity and health

```sh
mump2p whoami           # pubkey, cluster, balance
mump2p health           # RPC health, node version, current slot
mump2p version          # CLI version and commit
```

All three honor `--output json|yaml`.

## Notes and limitations

- `publish` uses standard RPC `sendTransaction`; only `subscribe` uses gRPC
  (Yellowstone is a read-only streaming interface).
- The subscription does not currently respond to server pings; the client's
  built-in reconnect handles dropped connections.
- Cluster is inferred from the RPC URL for display/explorer links.
