# Plugins

A plugin is an executable with a `plugin.toml` manifest. The relay discovers installed packages at startup, checks owner approvals, and launches approved packages in a sandbox. Echo is the included mock plugin; no external service is contacted.

## Prerequisites

```bash
sudo apt install bubblewrap systemd
command -v bwrap
systemctl --user status
systemd-run --user --scope /bin/true
bwrap --unshare-all --ro-bind / / -- /bin/true
```

The final command is a simple namespace diagnostic, not UCS's full sandbox. All checks should succeed (the user manager can report a degraded state for unrelated services). On WSL2, enable systemd in `/etc/wsl.conf` if it is not already enabled (`[boot]` followed by `systemd=true`), then restart WSL from Windows using `wsl --shutdown` after saving work. Run UCS from the Linux filesystem under your normal user. If systemd user scopes or namespaces are unavailable, fix the environment rather than disabling isolation.

## Install Echo for the personal relay

Use the same shell as [personal setup](personal-relay.md). If using normal defaults instead, set the following only if the variables are not already exported:

```bash
export UCS_PLUGIN_PACKAGES_DIR="${UCS_PLUGIN_PACKAGES_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/ucs/packages}"
export UCS_PLUGIN_DATA_DIR="${UCS_PLUGIN_DATA_DIR:-${XDG_DATA_HOME:-$HOME/.local/share}/ucs/plugins}"
export UCS_PLUGIN_APPROVALS_FILE="${UCS_PLUGIN_APPROVALS_FILE:-${XDG_CONFIG_HOME:-$HOME/.config}/ucs/plugins.toml}"
cargo build -p ucs-echo
install -d -m 700 "$UCS_PLUGIN_PACKAGES_DIR/org.ucs.echo"
install -d -m 700 "$(dirname "$UCS_PLUGIN_APPROVALS_FILE")"
install -m 755 target/debug/ucs-echo "$UCS_PLUGIN_PACKAGES_DIR/org.ucs.echo/ucs-echo"
install -m 644 plugins/echo/plugin.toml "$UCS_PLUGIN_PACKAGES_DIR/org.ucs.echo/plugin.toml"
```

Do not replace an installed package while the relay is running. The directory name must match the manifest ID, and the executable name must match `runtime.entrypoint`.

### Approve Echo

Create the approval file if absent without overwriting existing entries:

```bash
(umask 077; touch "$UCS_PLUGIN_APPROVALS_FILE")
chmod 600 "$UCS_PLUGIN_APPROVALS_FILE"
nano "$UCS_PLUGIN_APPROVALS_FILE"
```

Add or update this single table (do not duplicate it):

```toml
[plugins."org.ucs.echo"]
version = "0.1.0"
enabled = true
network = false
persistent_storage = false
capabilities = ["send_text", "receive_text", "list_conversations"]
```

Approval must be a regular owner-owned file, mode 0600, not symlinked or hard-linked, at most 64 KiB. Unknown fields fail parsing. `enabled` defaults to false. Network and persistence default to false; capabilities default to empty. Grants must be a subset of the manifest. Version changes require new approval; approval is not cryptographic code signing.

Restart the relay. Look for `Approved plugin registered`, `Plugin ready` and `Plugin health check passed`. Missing or disabled approvals skip the plugin; malformed packages or failed startup can prevent the relay from starting. No `UCS_ECHO_PLUGIN` is needed.

### Disable or remove a plugin

Stop the relay, set `enabled = false`, and restart. To uninstall, stop the relay and move the package out of the discovery root; remove its approval entry if desired. Neither action removes existing account metadata or persistent plugin data. Remove accounts through the account API while the plugin is available before uninstalling if you want to clean up sessions. No hot reload or plugin-management CLI exists.

## Try Echo with the development host

This standalone test needs no TLS, owner identity, storage unlock or approval TOML. It grants the three Echo capabilities directly and uses temporary directories. Do not use it to run arbitrary third-party binaries.

```bash
cargo build -p ucs-echo -p ucs-dev-host
install -d -m 700 "$PWD/.ucs-dev/echo-demo"
install -m 755 target/debug/ucs-echo "$PWD/.ucs-dev/echo-demo/ucs-echo"
install -m 644 plugins/echo/plugin.toml "$PWD/.ucs-dev/echo-demo/plugin.toml"
cargo run -p ucs-dev-host -- "$PWD/.ucs-dev/echo-demo"
```

Wait for `[READY] org.ucs.echo`. At the `ucs>` prompt enter these commands one at a time (not in Bash):

```text
health
capabilities
connect
account
conversations
send 1 Hello Echo
```

Expected: `healthy: true`, an accepted account UUID, three conversations (Echo Chat, Personal Notes, Echo Group), a message acceptance and an incoming Echo event. Events can interleave with prompt output.

Try `disconnect`, `restore`, `conversations`, `send 1 Another message`, `remove`, then `quit`. `restart` clears the host's selected account and conversation cache; create a new account afterward. Echo keeps accounts in memory, so a process restart loses its sessions. The relay recovery machinery cannot restore an Echo account that no longer exists in the plugin.
