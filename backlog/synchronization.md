# UCS Offline Delivery and Synchronization

Status: Accepted architecture, implementation pending.

## Principles

- Owner clients may disconnect while the personal relay and plugins remain online.
- Incoming durable events must not be discarded merely because no client is subscribed.
- The PersonalEventHub provides live notifications, not durable storage.
- Durable events must be persisted before being exposed to clients.
- Persistent message content must be encrypted at rest.
- Event delivery uses at-least-once semantics with deduplication.

## Relay responsibilities

- Maintain a bounded persistent event journal.
- Assign ordered event sequence numbers.
- Track client acknowledgments and synchronization cursors.
- Replay missed events when an owner reconnects.
- Preserve pending events across relay restarts.
- Detect and report synchronization gaps.
- Reconcile snapshots with concurrent live events.
- Apply configurable retention and storage limits.

## Plugin responsibilities

- Implement platform-specific synchronization.
- Advertise supported synchronization capabilities.
- Maintain opaque platform synchronization cursors.
- Recover missed messages where the platform permits.
- Support conversation snapshots and history retrieval where available.
- Report incomplete synchronization explicitly.
- Use stable external identifiers for deduplication.

Plugins may use push events, polling, incremental synchronization, history retrieval or combinations of these mechanisms. Polling is not mandatory.

## Storage policies

- Minimal: retain pending events, acknowledgments, synchronization cursors and essential state.
- Cached: additionally retain bounded recent message history.
- Archive: retain message history according to configured archival policy.

Minimal is the default.

## Event durability

Durable: messages, edits, deletions and relevant delivery updates.

Coalescible: account status, conversation state and presence snapshots.

Ephemeral: typing indicators, transient presence updates and expiring authentication challenges.

Authentication secrets must never enter the event journal.

## Pending implementation

- [ ] Persistent encrypted event journal.
- [ ] Ordered event sequence numbers.
- [ ] Resume and acknowledgment protocol.
- [ ] Event deduplication.
- [ ] Client synchronization cursors.
- [ ] Plugin synchronization capability negotiation.
- [ ] Platform-specific synchronization commands.
- [ ] Snapshot and live event reconciliation.
- [ ] Retention limits and gap detection.
- [ ] Offline delivery integration tests.
- [ ] Relay restart recovery tests.
- [ ] Plugin-specific recovery tests.

Complete offline recovery cannot be guaranteed for platforms that do not expose sufficient history or synchronization functionality.