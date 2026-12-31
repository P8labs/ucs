# Identities, TLS and authentication

A UCS identity is an Ed25519 key pair associated with a domain-style address such as `alice.com`. Use lowercase addresses. The first terminal launch creates an encrypted identity file; later launches unlock it. New passphrases must be at least 12 bytes. The local identity is distinct from a TLS certificate and a personal relay storage key.

```bash
UCS_PRINT_PUBLIC_KEY=1 cargo run -p ucs-terminal -- alice.com
```

This loads or creates the identity and prints its raw public key in hexadecimal, then exits before TLS setup. The owner configuration needs that 64-character value, not the displayed fingerprint. Never share the private key or passphrase.

TLS authenticates the relay against the configured CA and server name. The client signs an authentication challenge using its identity key. The relay registers or verifies address/key associations persistently; a different key for an existing address is rejected. This is local first-registration trust, not DNS/domain ownership verification. The terminal banner's `ADDRESS PIN: NOT IMPLEMENTED` does not mean the relay lacks its persistent registry.

In personal mode the configured owner address and key must both match. A different authenticated identity is a native user, not an owner. The reserved owner address cannot be used with a different key.

TLS protects transport, not native end-to-end message confidentiality: the relay can read payloads. Keep CA private keys private, verify server names, and never bypass certificate validation. See [TLS setup](../INSTALLATION.md#setting-up-tls) and [security model](../architecture/security-model.md).
