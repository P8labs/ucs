# Command reference

## Executables

| Invocation | Purpose |
|---|---|
| `cargo run -p ucs-relay` | Start configured relay |
| `cargo run -p ucs-relay -- --init-storage` | Initialize personal storage key once |
| `cargo run -p ucs-terminal -- ADDRESS [RELAY]` | Connect; default relay is `127.0.0.1:7443` |
| `UCS_PRINT_PUBLIC_KEY=1 cargo run -p ucs-terminal -- ADDRESS` | Create/unlock identity and print key |
| `cargo run -p ucs-dev-host -- PACKAGE_DIRECTORY` | Standalone plugin testing; default `dist/plugins/echo` |

No `ucsctl` binary exists in this snapshot. No general `--help` argument parser is implemented. Use the in-program help commands.

## Terminal commands

| Command | Action |
|---|---|
| `/connect ADDRESS` | Request native chat |
| `/requests` | List incoming request UUIDs |
| `/accept [UUID]` | Accept matching request, latest if omitted |
| `/reject [UUID]` | Reject matching request, latest if omitted |
| `/disconnect` | End current session |
| `/status` | Local address, session and pending requests |
| `/ping` | Request pong |
| `/help` | Show help |
| `/quit` | Exit |
| Ordinary text | Send to active peer, maximum 4096 bytes |

## Development host commands (no slash)

| Command | Action |
|---|---|
| `health` | Check plugin health |
| `status` | Process state, PID, restart attempts |
| `capabilities` | Negotiated capabilities |
| `connect` | Create Echo account |
| `account` | Show selected UUID |
| `conversations` | Refresh numbered conversation list |
| `send INDEX TEXT` | Send text to a listed conversation (1-based index) |
| `disconnect` | Disconnect selected account |
| `restore` | Restore selected account |
| `remove` | Remove selected account |
| `restart` | Restart plugin and clear selected account/cache |
| `help` | Show help (send is implemented but omitted from current help text) |
| `quit` / `exit` | Shutdown |

The development host is independent of the personal relay. Its accounts are not the relay's accounts.
