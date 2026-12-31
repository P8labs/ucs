# Plugin runtime

Startup: load manifests from direct child directories, validate IDs and packages, load approvals, register enabled version-matched plugins, start supervised processes, authenticate IPC and negotiate capabilities, check readiness and health, then expose the relay. Discovery is capped at 128 packages. Missing package root is valid; invalid discovered packages fail startup. Unapproved packages are not registered or shown by the personal plugin list.

The supervisor launches the executable through Bubblewrap and a systemd user scope. The sandbox mounts package read-only and data writable, drops Linux capabilities and uses namespace isolation. Network access is granted only when approved and requested. The manifest declares memory, CPU and process limits. The host generates an instance ID and authentication token and supplies the socket path. Runtime checks effective capabilities on commands/events; the relay checks event provenance and account ownership.

Echo uses on-failure restart, three attempts and a 1000 ms initial backoff. Runtime restart delay grows exponentially up to 300 seconds; stable uptime is 60 seconds. Connection monitoring invalidates affected live statuses and attempts recovery from persistent desired state. Session recovery is plugin-dependent, not a promise of successful reconnection. See [accounts](../guides/accounts.md).

Events use bounded in-memory broadcast; lag can trigger resynchronization, not durable replay. Current relay bridge handles account events; the dev-host supports more of the plugin protocol independently. QR linking and full external messaging relay handling remain unimplemented.

Security limitations: version-specific approval is not a code signature or executable hash. Filesystem validation is not a complete defense against a malicious local owner replacing files. No hot installation or live policy management. Use trusted packages only.
