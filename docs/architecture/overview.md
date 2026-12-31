# Architecture overview

```text
UCS terminal A ---- TLS / UCS packets ----+---- TLS / UCS packets ---- UCS terminal B
                                        |
                                     UCS relay
                                        |
                       personal mode: owner operations
                                        |
                           plugin manager / supervisor
                                        |
                        authenticated gRPC / Unix socket
                                        |
                              sandboxed plugin process
```

Native messages are forwarded by the relay in active sessions. Personal requests are authorized independently of native routing. The relay persists identity bindings and account metadata in SQLite; account state is updated from authenticated plugin events. The dev-host exercises the plugin runtime without the native relay.

| Component | Responsibility |
|---|---|
| `apps/relay` | TLS server, auth, routing, personal API, storage and plugin supervision |
| `apps/terminal` | Native messaging terminal and encrypted identity loading |
| `apps/dev-host` | Interactive standalone plugin test harness |
| `crates/ucs-client` | Authenticated native protocol client |
| `crates/ucs-transport` | TLS transport and channel binding |
| `crates/ucs-protocol` | Native packet framing and personal requests |
| `crates/ucs-crypto` | Identity signatures and encryption |
| `crates/ucs-storage` | SQLite and account encryption |
| `crates/ucs-models` | Unified account, conversation, message and event models |
| `crates/ucs-plugin-protocol` | Generated Protobuf/gRPC bindings |
| `crates/ucs-runtime` | Manifest validation, approvals, sandbox, IPC and process lifecycle |
| `plugins/echo` | Reference mock plugin |
| `proto/ucs/plugin/v1` | Plugin API schema |

See [plugin runtime](plugin-runtime.md), [security model](security-model.md) and [existing plugin spec](../../specs/plugin-api.md).
