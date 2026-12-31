# Personal accounts

An account is a relay record with a UCS UUID, plugin ID, display name, external ID (when known), capabilities and current status. It is not your UCS signing identity. Personal mode and owner authentication are required.

The relay currently handles these `PersonalOperation` variants in `crates/ucs-protocol/src/personal.rs`:

| Operation | Meaning |
|---|---|
| `ListPlugins` | Registered approved plugins and state |
| `ListAccounts` | Current account records |
| `AddAccount { plugin_id, display_name }` | Create record and request plugin connection |
| `RestoreAccount { account_id }` | Request reconnection |
| `DisconnectAccount { account_id }` | Set disconnected intent and request disconnect |
| `RemoveAccount { account_id }` | Set removal intent; delete record after accepted removal |
| `SubscribeEvents` / `UnsubscribeEvents` | Receive or stop live personal events |

The terminal does not expose these operations yet. Developers can send `ClientPacket::Personal { request: PersonalRequest { request_id, operation } }` using the authenticated Rust client's `ClientSender::send`; correlate `RelayPacket::PersonalResponse` with the request UUID and process `PersonalEvent` separately. Use non-nil UUIDs and the ID returned by account creation. See `apps/relay/src/personal/mod.rs` for dispatch and `crates/ucs-protocol/src/personal.rs` for response types. Do not send JSON with curl: this is a framed UCS protocol over TLS.

An accepted operation is not proof of final connection status; observe account updates. Rejected means the plugin refused; unknown means completion is uncertain, so inspect the current account list before retrying. Display names must be nonempty after trimming, <=128 bytes, without control characters. Maximum 64 accounts.

## Recovery

Desired state is persisted separately from live status. When a plugin connection changes, the relay marks affected accounts and attempts to restore desired-connected accounts or complete pending removals. Desired-disconnected accounts are not automatically restored. Recovery depends on the plugin retaining or reconstructing the external session. Echo's accounts are in memory; restoration after a process restart can fail. A pending removal can remain pending if the plugin cannot confirm it.

Events are live only; no durable replay is implemented. If `ResyncRequired` arrives, refresh plugin/account lists and re-subscribe if needed. Conversation listing, message sending/history and QR challenges are not yet dispatched by the personal relay. The [dev-host demo](plugins.md#try-echo-with-the-development-host) tests plugin commands separately.
