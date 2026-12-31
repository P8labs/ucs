# Public relay

Complete [installation and TLS setup](../INSTALLATION.md). From the repository root run:

```bash
UCS_MODE=public \
UCS_BIND=127.0.0.1:7443 \
UCS_RELAY_DATA_DIR="$PWD/.ucs-dev/public-relay" \
UCS_TLS_CERT="$PWD/.ucs-dev/tls/relay.crt" \
UCS_TLS_KEY="$PWD/.ucs-dev/tls/relay.key" \
cargo run -p ucs-relay
```

Public storage creates a SQLite database automatically. Do not run `--init-storage` for this mode. Plugins are not loaded. Open two new shells and run the following, changing `alice.com` to `bob.com` in the second:

```bash
UCS_TLS_CA="$PWD/.ucs-dev/tls/ca.crt" \
UCS_TLS_SERVER_NAME=localhost \
cargo run -p ucs-terminal -- alice.com
```

Create or unlock each identity. In Alice's client type `/connect bob.com`; in Bob's type `/requests` then `/accept` (latest request) or `/accept UUID`. Type ordinary text to chat. `/ping` checks connectivity; `/disconnect` closes the session; `/quit` exits. Stop the relay with Ctrl+C. Both clients must remain connected and only one native session per client is supported. Preserve the relay database and identity keys across restarts.
