# Troubleshooting

Start by reproducing the issue in the foreground as your normal Linux user. Read the full error chain. Do not use sudo to run UCS or disable TLS/sandboxing as a workaround.

| Symptom | Check or fix |
|---|---|
| Connection refused | Start relay first; match port/address |
| Address already in use | Stop old relay or choose another loopback port and update client argument |
| TLS failure | CA, relay certificate validity, matching key and server name; use `openssl verify` from installation guide |
| Identity public key mismatch | Unlock original identity for that address; do not delete registry or regenerate keys blindly |
| Address already connected | Close duplicate client |
| Recipient offline | Both native clients must connect to the same relay |
| Owner authorization required | Check owner address and 64 hex digits from original key; inspect relay role |
| Storage already exists | Do not initialize again; public DB and personal initialization require separate fresh directories |
| Cannot unlock relay storage | Correct passphrase, matching key and directory; restore backup if needed |
| Invalid file permissions | Check exact owner, mode and link count; correct only trusted files |
| No plugins listed | Check personal mode, package root, directory ID, approval version and enabled flag |
| Invalid plugin approval configuration | Check TOML syntax and allowed capability names |
| Sandbox unavailable / verification failed | Install Bubblewrap and ensure user namespaces work |
| Resource backend unavailable | Check systemd user manager and systemd-run scope |
| Plugin startup timed out / failed | Verify entrypoint executable and architecture, manifest, sandbox, and health; test Echo via dev-host |
| Account recovery incomplete | Plugin may have lost session state; Echo cannot restore accounts lost from memory |
| Unsupported personal operation | Not yet implemented; standard terminal also lacks personal commands |

Useful local diagnostics:

```bash
rustc --version
cargo --version
protoc --version
ss -ltn | grep ':7443'
systemctl --user status
systemd-run --user --scope /bin/true
systemctl --user list-units 'ucs-plugin-*'
```

For permission issues use `stat -c '%a %U %h %n' PATH` (replace PATH). For an approval issue use `ls -l "$UCS_PLUGIN_APPROVALS_FILE"` after exporting the variable. Use the actual directory paths from your configuration rather than assuming defaults. Fix trusted files only; do not recursively chmod all UCS data.

Rebuild relay/client/plugins from the same checkout after protocol changes. Report the version, Linux/WSL environment, command used, sanitized logs and whether the independent Echo demo works. Remove passphrases, keys, instance tokens and message contents before sharing logs.
