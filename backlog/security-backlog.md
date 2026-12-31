# UCS Security Backlog

Deferred security work. These items must be reviewed before production deployment.

## Identity and trust

- [ ] DNS-based domain ownership verification.
- [ ] Protection against first-use address squatting.
- [ ] Identity key rotation and revocation.
- [ ] Lost identity recovery.
- [ ] Client-side peer identity pinning.

## Storage security

- [ ] Ancestor-directory and symlink race hardening.
- [ ] Protection against database replacement and rollback.
- [ ] Database backup and recovery procedures.
- [ ] Complete schema definition validation.
- [ ] Power-loss and crash-durability testing.
- [ ] Abandoned temporary identity file cleanup.

## Cryptographic security

- [ ] Native end-to-end encryption.
- [ ] Post-quantum identity authentication evaluation.
- [ ] Private key memory protection.
- [ ] Secure unattended identity unlocking.
- [ ] Argon2id benchmarking on low-resource hardware.

## Relay security

- [ ] Authentication and registration rate limiting.
- [ ] Malformed packet and authentication replay integration tests.
- [ ] Graceful connection draining.
- [ ] Resource exhaustion and denial-of-service testing.
- [ ] Independent security audit.

## Plugin security

- [ ] Stronger plugin process isolation.
- [ ] Account ownership and event provenance validation.
- [ ] Network egress restrictions.
- [ ] Plugin storage quotas.
- [ ] Plugin package signature verification.
- [ ] Credential storage and session revocation review.

## Deployment restrictions

Until the relevant security requirements are satisfied:

- Keep the development relay loopback-only.
- Use isolated test accounts and credentials.
- Do not describe native messaging as end-to-end encrypted.
- Do not treat first-use registration as proof of domain ownership.