# Storage and backups

The relay uses SQLite for identity registration and personal account records. Personal mode protects account metadata with an encryption key wrapped by a passphrase. This is not whole-database encryption: identity registration and database structure are not promised confidential. Plugin files are separate and are not automatically encrypted by the relay.

Public mode creates its database on first startup. Personal mode needs `ucs-relay --init-storage` once, before any database or key exists in that directory. Use different `UCS_RELAY_DATA_DIR` values for public and personal demos. The default for both modes is the same directory.

Personal startup prompts for the storage passphrase every time. The key is stored in `storage.key`; initialization refuses to overwrite an existing key or database. The passphrase must be 12–4096 bytes. No password reset/recovery workflow is implemented.

The code also supports systemd-style credentials: if `CREDENTIALS_DIRECTORY` is present, it reads `ucs-storage-unlock` from there instead of prompting. Bytes are used verbatim, including any newline. Do not set this variable manually to a shared directory or store plaintext secrets in a repository. There is no supplied service unit or unattended deployment recipe in this snapshot.

## Backup

Stop clients and relay cleanly first. Copy the complete relay directory (including `storage.key`, database and any sidecars), identity directory, approvals, plugin packages and any persistent plugin data, plus TLS keys/certificates needed for your setup, to a protected backup. Preserve permissions and ownership; protect the backup at rest and keep passphrases separately. Restore the matching key and database together under the same service user. Do not run multiple relays against the same storage directory. No automated backup/restore or key rotation command exists.

See [filesystem](../reference/filesystem.md) for locations. Never delete or recreate a key to fix an unlock failure.
