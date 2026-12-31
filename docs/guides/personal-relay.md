# Personal relay setup

Personal mode enables owner-only plugin and account operations. It does not yet provide a complete external messaging UI. Complete [installation](../INSTALLATION.md), including TLS. Use Linux/WSL2. Stop any existing relay using port 7443.

## 1. Create your owner identity

```bash
UCS_PRINT_PUBLIC_KEY=1 cargo run -p ucs-terminal -- owner.ucs
```

Create and confirm a passphrase (at least 12 bytes), or unlock the existing identity. The program prints a 64-character hexadecimal public key and exits without connecting. Copy that key, not the fingerprint or a private key. Use the same lowercase address every time.

## 2. Configure this shell

```bash
export UCS_MODE=personal
export UCS_BIND=127.0.0.1:7443
export UCS_OWNER_ADDRESS=owner.ucs
export UCS_OWNER_PUBLIC_KEY='PASTE_THE_64_HEX_CHARACTERS_HERE'
export UCS_TLS_CERT="$PWD/.ucs-dev/tls/relay.crt"
export UCS_TLS_KEY="$PWD/.ucs-dev/tls/relay.key"
export UCS_RELAY_DATA_DIR="$PWD/.ucs-dev/personal-relay"
export UCS_PLUGIN_PACKAGES_DIR="$PWD/.ucs-dev/packages"
export UCS_PLUGIN_DATA_DIR="$PWD/.ucs-dev/plugin-data"
export UCS_PLUGIN_APPROVALS_FILE="$PWD/.ucs-dev/plugins.toml"
```

The final three overrides are optional; they isolate the tutorial from your normal installations. Environment variables apply only to this shell and its children. Re-export them in a new shell. Do not put passphrases in shell commands or config files.

## 3. Initialize encrypted storage (once)

```bash
cargo run -p ucs-relay -- --init-storage
```

Choose a separate strong storage passphrase (12–4096 bytes) and confirm it. Expected log: `Encrypted storage initialized`. This creates `storage.key`, not the database. If any existing database, sidecar or key is present, initialization refuses to proceed. Do not delete existing data; use the original passphrase or a fresh separate directory for testing.

## 4. Optional: install Echo

Follow [plugin installation](plugins.md#install-echo-for-the-personal-relay) using the same shell exports. For a first boot without plugins, skip this step.

## 5. Start the relay

```bash
cargo run -p ucs-relay
```

Unlock storage with the passphrase from step 3. Look for `Relay storage initialized`, `Persistent accounts loaded`, `Plugin discovery completed` and `UCS relay listening`. Zero registered plugins is valid. Approved plugins must become ready and pass startup health checks before the relay listens.

## 6. Connect as owner

Open a new shell at the repository root:

```bash
UCS_TLS_CA="$PWD/.ucs-dev/tls/ca.crt" \
UCS_TLS_SERVER_NAME=localhost \
cargo run -p ucs-terminal -- owner.ucs
```

Unlock the original identity. The relay should log an authenticated client with role `Owner`. `/ping` should return a pong. The terminal banner does not display owner privileges accurately enough to replace relay logs. Another address/key can connect as a native client but cannot perform personal operations.

**Current boundary:** the standard terminal has no `/plugins` or `/accounts` commands. Account operations are exposed through the Rust protocol/client API; use the independent [Echo development host](plugins.md#try-echo-with-the-development-host) for an interactive plugin demonstration. It does not manage accounts in your personal relay.

Stop with `/quit` and Ctrl+C. On later starts, repeat configuration and startup, not initialization. Keep the key and database together; see [storage](storage.md).
