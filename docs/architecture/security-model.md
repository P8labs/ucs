# Security model

UCS is experimental. Do not equate cryptographic primitives with a production security guarantee.

| Boundary | Current mechanism | Limitation |
|---|---|---|
| Client to relay | TLS 1.3, hybrid key exchange, CA/server name verification | Relay sees native plaintext; no native E2EE |
| Client identity | Ed25519 challenge signing, persistent address/key registry | No DNS ownership proof or complete identity rotation/recovery |
| Personal API | Owner address and public key match; per-request authorization | Single owner configuration; normal terminal lacks controls |
| Local identity | Passphrase-protected encrypted key, restrictive file access | Lost key/passphrase can mean loss of identity |
| Relay storage | Wrapped storage key and encrypted account fields | Not whole SQLite encryption; plugin files separate |
| Plugin execution | Bubblewrap, systemd resource scope, explicit grants | Not a security audit or absolute isolation guarantee |
| Plugin IPC | Instance token and handshake, capability enforcement | Trust approved code with granted access |
| Events | Authenticated provenance, ownership checks, owner subscription | No durable event replay |

Run under an unprivileged user on Linux, keep loopback restriction, preserve private keys, use separate test data, and approve only known packages. Do not expose this release to public networks. See [existing security backlog](../../backlog/security-backlog.md) for outstanding work.
