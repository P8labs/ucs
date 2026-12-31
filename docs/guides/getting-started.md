# Getting started

UCS has three programs. The **relay** accepts connections and routes native messages. The **terminal** is the interactive native client. The **development host** runs one plugin directly for testing, independently of the relay.

An identity is your UCS address plus a signing key. A plugin account is a separate platform account managed by a personal relay. Creating a UCS identity does not create an external account.

| Goal | Start with |
|---|---|
| Chat between two local terminals | [Installation](../INSTALLATION.md) |
| Run your own personal relay | [Personal relay](personal-relay.md) |
| See an Echo message come back | [Plugins / development host](plugins.md#try-echo-with-the-development-host) |
| Understand paths and options | [Configuration](../reference/configuration.md) |

Public mode means native UCS communication without personal operations, not public internet access. Personal mode adds owner-only account/plugin operations; other authenticated clients can still use native messaging. Both currently bind only to loopback.

Use Linux or WSL2. For plugins, you also need Bubblewrap and systemd user scopes. Start with the native chat tutorial; it needs no plugins. Stop the public relay before starting the personal relay on the same port.
