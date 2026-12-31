# Filesystem reference

Default Linux locations (when XDG overrides are unset):

```text
~/.config/ucs/
  plugins.toml                    # owner approval policy
~/.local/share/ucs/
  identities/
    alice.com.key                 # encrypted client identity
  relay/
    ucs.db                        # SQLite registry/account metadata
    storage.key                   # wrapped storage key, personal mode only
    ucs.db-wal / ucs.db-shm         # possible SQLite sidecars
  packages/
    org.ucs.echo/
      plugin.toml
      ucs-echo
  plugins/
    <plugin-id>/                  # only if persistent storage is granted
```

`XDG_DATA_HOME` replaces `~/.local/share`; `XDG_CONFIG_HOME` replaces `~/.config`. See [configuration](configuration.md) for per-component overrides. The tutorials explicitly isolate relay and plugin data under `.ucs-dev/`; terminal identities still use XDG defaults.

| Item | Required or recommended permissions |
|---|---|
| Identity and relay directories | 0700, owned by process user |
| Identity and database files | 0600, regular files, single link, owner-owned |
| Storage key | 0600, owner-owned |
| Approval file | 0600, owner-owned, regular file, single link |
| Package directories | Recommend 0700, trusted owner |
| Package executable | Executable; example 0755 inside private directory |
| TLS private keys | Recommend 0600 |

Runtime creates temporary directories under `/tmp` with `ucs-relay-` or `ucs-dev-` prefixes. Plugin sandbox sees `/plugin` (read-only package), `/data` (writable plugin data), `/run/ucs/ipc.sock` and private `/tmp`. Without persistent-storage permission the plugin receives ephemeral data. Never copy secrets from runtime directories into bug reports.
