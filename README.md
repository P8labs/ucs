# ucs — universal communication system

A lightweight, experimental self-hosted communication system with a native messaging protocol and an extensible plugin runtime. Built in Rust under P8labs.

## Start here

- [Getting started](docs/guides/getting-started.md): choose what you want to try.
- [Installation](docs/INSTALLATION.md): build UCS, generate TLS certificates and exchange your first native messages.
- [Personal relay](docs/guides/personal-relay.md): configure your owner identity, encrypted storage and plugins.
- [Echo development demo](docs/guides/plugins.md#try-echo-with-the-development-host): test plugin messaging without a relay or external account.
- [Documentation index](docs/README.md): all guides and references.

## Current status (0.1.0 development snapshot)

Native one-to-one messaging, TLS 1.3 with hybrid X25519/ML-KEM-768 key exchange, Ed25519 client authentication, persistent address/key registration, encrypted local identities, personal account metadata, generic plugin discovery and permission approvals are implemented in source. The runtime supervises sandboxed plugins and attempts account recovery on new connections.

The terminal currently supports native messaging only. Echo is a mock integration; its development host supports test conversations and messages. WhatsApp, Instagram, QR linking, durable offline synchronization and native end-to-end encryption are not ready. Both relay modes are loopback-only. Do not use this experimental release for sensitive conversations or expose it to the internet.

See [architecture](docs/architecture/overview.md) and [security model](docs/architecture/security-model.md).

A little experiment by [PriyanshuPz](https://github.com/PriyanshuPz) under **P8labs**.
