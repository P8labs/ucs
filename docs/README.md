# UCS documentation

Read [getting started](guides/getting-started.md) first. These guides describe the 0.1.0 source snapshot, not a production release.

| Guide | Purpose |
|---|---|
| [Installation](INSTALLATION.md) | Linux dependencies, build, TLS and first chat |
| [Public relay](guides/public-relay.md) | Run native messaging |
| [Personal relay](guides/personal-relay.md) | Owner setup and private integrations |
| [Identity and security](guides/identity-and-security.md) | Keys, passwords and address registration |
| [Storage](guides/storage.md) | Initialization, data locations and backups |
| [Plugins](guides/plugins.md) | Package, approve, run and test Echo |
| [Accounts](guides/accounts.md) | Account lifecycle and current API limitations |
| [Troubleshooting](guides/troubleshooting.md) | Diagnose startup, authentication and sandbox failures |
| [Configuration](reference/configuration.md) | Environment variables |
| [CLI](reference/cli.md) | Executables and commands |
| [Filesystem](reference/filesystem.md) | Paths and permissions |
| [Architecture](architecture/overview.md) | Components and data flow |
| [Plugin runtime](architecture/plugin-runtime.md) | Discovery, sandbox and recovery |
| [Security model](architecture/security-model.md) | Guarantees and limitations |
| [Security backlog](../backlog/security-backlog.md) | Existing development notes |
| [Synchronization](../backlog/synchronization.md) | Existing design notes |
| [Plugin API](../specs/plugin-api.md) | Existing protocol specification |

Commands assume Bash on Linux/WSL2, a normal user account and a shell opened at the repository root unless noted. Examples use `.ucs-dev` for local test data. Never commit secrets. Examples are source-reviewed, not executed end to end by the documentation author.
