# Configuration reference

All paths below are Linux paths. Variables are read from the process environment; UCS does not load a `.env` file automatically. Use `export` in Bash or prefix a command with assignments. `$XDG_DATA_HOME` and `$XDG_CONFIG_HOME` must be absolute when set; defaults below assume they are unset.

## Relay

| Variable | Default | Meaning |
|---|---|---|
| `UCS_MODE` | `public` | `public` or `personal` |
| `UCS_BIND` | `127.0.0.1:7443` | Loopback IP and port; required to stay local in both modes |
| `UCS_TLS_CERT` | Required | Relay PEM certificate |
| `UCS_TLS_KEY` | Required | Relay PEM private key |
| `UCS_OWNER_ADDRESS` | Required in personal mode | Owner's UCS address |
| `UCS_OWNER_PUBLIC_KEY` | Required in personal mode | 32-byte Ed25519 public key, hexadecimal |
| `UCS_RELAY_DATA_DIR` | `~/.local/share/ucs/relay` | Absolute relay storage directory |
| `UCS_PLUGIN_PACKAGES_DIR` | `~/.local/share/ucs/packages` | Absolute installed package root |
| `UCS_PLUGIN_DATA_DIR` | `~/.local/share/ucs/plugins` | Absolute persistent plugin data root |
| `UCS_PLUGIN_APPROVALS_FILE` | `~/.config/ucs/plugins.toml` | Absolute owner approval file |
| `CREDENTIALS_DIRECTORY` | Unset | Optional systemd credential directory containing `ucs-storage-unlock` |

Plugin options are read only in personal mode. Packages and data roots must not overlap. The obsolete `UCS_ECHO_PLUGIN` is no longer needed. `--init-storage` is handled before normal relay/TLS configuration.

## Terminal

| Variable | Default | Meaning |
|---|---|---|
| `UCS_TLS_CA` | Required for connection | Trusted CA PEM file |
| `UCS_TLS_SERVER_NAME` | Required for connection | Expected server identity, e.g. `localhost` |
| `UCS_PRINT_PUBLIC_KEY` | Unset | Exactly `1` prints local public key and exits |

The relay endpoint is a positional argument, not an environment variable. Identity paths derive from XDG data directories. There is no terminal identity-directory-specific override.

## Runtime-managed plugin environment

The host supplies `UCS_PLUGIN_ID`, `UCS_INSTANCE_ID`, `UCS_INSTANCE_TOKEN`, `UCS_SOCKET_PATH`, `UCS_DATA_DIR`, `UCS_HOST_VERSION`. These are internal IPC settings, not user configuration. Never disclose instance tokens. The runtime forwards `XDG_RUNTIME_DIR` and `DBUS_SESSION_BUS_ADDRESS` to systemd-run as needed. Do not start the Echo binary manually.

The current tracing initialization does not install an environment filter, so `RUST_LOG` is not a supported log-level control in this snapshot.
