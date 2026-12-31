# installation

this guide covers setting up ucs locally and trying out native 1v1 communication using the relay and terminal client.

for now, ucs is being developed and tested on linux using wsl2. you don't need to set up any plugins or external messaging accounts to try it out.

## requirements

- linux or wsl2 (ubuntu recommended)
- rust and cargo
- git
- openssl
- cmake
- clang
- protobuf compiler

install the required system dependencies:

```sh
sudo apt update

sudo apt install -y \
    git \
    curl \
    build-essential \
    pkg-config \
    libssl-dev \
    libsqlite3-dev \
    cmake \
    clang \
    openssl \
    protobuf-compiler \
    bubblewrap
```

if you don't have rust installed:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

reload your shell:

```sh
source "$HOME/.cargo/env"
```

make sure you're using the stable toolchain:

```sh
rustup update stable
rustup default stable
```

## building from source

open the cloned ucs repository in your terminal.

build the workspace:

```sh
cargo build --workspace
```

the first build might take a while, especially when compiling the cryptographic dependencies.

if you only want to build the relay and terminal client:

```sh
cargo build -p ucs-relay -p ucs-terminal
```

## setting up tls

ucs uses TLS 1.3 with hybrid post-quantum key exchange for native communication. there is no plaintext fallback.

for local development, we need a certificate authority and a signed relay certificate.

you only need to do this once. if you already have valid certificates from a previous setup, you can skip this section. Do not overwrite existing CA or relay keys.

### 1. create a certificate directory

from the repository root:

```sh
mkdir -p .ucs-dev/tls
chmod 700 .ucs-dev .ucs-dev/tls

cd .ucs-dev/tls
umask 077
```

### 2. generate a local certificate authority

generate the ca private key:

```sh
openssl genpkey \
    -algorithm EC \
    -pkeyopt ec_paramgen_curve:P-256 \
    -out ca.key
```

generate the ca certificate:

```sh
openssl req -x509 -new \
    -key ca.key \
    -sha256 \
    -days 3650 \
    -subj "/CN=UCS Development CA" \
    -addext "basicConstraints=critical,CA:TRUE,pathlen:0" \
    -addext "keyUsage=critical,keyCertSign,cRLSign" \
    -out ca.crt
```

### 3. generate the relay certificate

generate the relay private key:

```sh
openssl genpkey \
    -algorithm EC \
    -pkeyopt ec_paramgen_curve:P-256 \
    -out relay.key
```

create a certificate signing request:

```sh
openssl req -new \
    -key relay.key \
    -subj "/CN=localhost" \
    -out relay.csr
```

create the certificate extensions:

```sh
cat > relay.ext <<'EOF'
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature
extendedKeyUsage=serverAuth
subjectAltName=DNS:localhost,IP:127.0.0.1,IP:::1
subjectKeyIdentifier=hash
authorityKeyIdentifier=keyid,issuer
EOF
```

sign the relay certificate using the local ca:

```sh
openssl x509 -req \
    -in relay.csr \
    -CA ca.crt \
    -CAkey ca.key \
    -CAcreateserial \
    -out relay.crt \
    -days 365 \
    -sha256 \
    -extfile relay.ext
```

return to the repository root:

```sh
cd ../..
```

### 4. verify the certificate

```sh
openssl verify \
    -CAfile .ucs-dev/tls/ca.crt \
    -purpose sslserver \
    -verify_hostname localhost \
    .ucs-dev/tls/relay.crt
```

you should see:

```text
.ucs-dev/tls/relay.crt: OK
```

your certificate directory should look something like this:

```text
.ucs-dev/
└── tls/
    ├── ca.crt
    ├── ca.key
    ├── ca.srl
    ├── relay.crt
    ├── relay.key
    ├── relay.csr
    └── relay.ext
```

the relay uses `relay.crt` and `relay.key`, while clients use `ca.crt` to verify the relay.

don't share or commit your private keys. make sure `.ucs-dev/` is excluded from git.

## running ucs

for a local demonstration, you will need three terminals — one for the relay and two for the clients.

Make sure all three terminals are opened in the repository root. Use a separate public data directory as shown below; personal storage initialization refuses an existing database.

### terminal 1 — relay

```sh
UCS_MODE=public \
UCS_RELAY_DATA_DIR="$PWD/.ucs-dev/public-relay" \
UCS_BIND=127.0.0.1:7443 \
UCS_TLS_CERT="$PWD/.ucs-dev/tls/relay.crt" \
UCS_TLS_KEY="$PWD/.ucs-dev/tls/relay.key" \
cargo run -p ucs-relay
```

the relay should now be listening on `127.0.0.1:7443`.

keep this terminal running.

### terminal 2 — alice

```sh
UCS_TLS_CA="$PWD/.ucs-dev/tls/ca.crt" \
UCS_TLS_SERVER_NAME=localhost \
cargo run -p ucs-terminal -- alice.com
```

### terminal 3 — bob

```sh
UCS_TLS_CA="$PWD/.ucs-dev/tls/ca.crt" \
UCS_TLS_SERVER_NAME=localhost \
cargo run -p ucs-terminal -- bob.com
```

On first launch, each client asks you to create and confirm an identity passphrase (at least 12 bytes). On later launches, unlock the same identity. Keep both identity files and passphrases.

Both clients should now be online and connected to the same relay.

`alice.com` and `bob.com` are example ucs addresses. you don't need to own these domains to try out the current local implementation.

## starting a conversation

from alice's terminal, send a connection request:

```text
/connect bob.com
```

bob should receive an incoming connection request.

from bob's terminal:

```text
/requests
```

use `/accept` with the request identifier shown by the client. you can use `/help` to check the exact command syntax.

once the request is accepted, both clients can start exchanging messages.

just type some text and press enter.

for example, alice sends:

```text
hello bob
```

bob receives the message and can reply:

```text
hello alice
```

that's pretty much it. you now have two ucs clients communicating through your own relay.

both clients need to remain online for the conversation to work. offline message delivery is not implemented yet.

## available commands

| command | description |
| --- | --- |
| `/connect <address>` | request a conversation |
| `/accept` | accept an incoming request |
| `/reject` | reject an incoming request |
| `/requests` | view pending requests |
| `/disconnect` | close the current conversation |
| `/status` | view the current connection status |
| `/ping` | check the connection to the relay |
| `/help` | show available commands and their syntax |
| `/quit` | exit the client |

anything that isn't a command is treated as a message when a conversation is active.

## configuration

### relay

| environment variable | description |
| --- | --- |
| `UCS_BIND` | relay listening address, defaults to `127.0.0.1:7443` |
| `UCS_MODE` | relay mode, use `public` for native communication |
| `UCS_TLS_CERT` | path to the relay certificate |
| `UCS_TLS_KEY` | path to the relay private key |
| `UCS_RELAY_DATA_DIR` | absolute path to the relay database directory |

### client

| environment variable | description |
| --- | --- |
| `UCS_TLS_CA` | path to the trusted ca certificate |
| `UCS_TLS_SERVER_NAME` | expected identity of the relay certificate |

the client also accepts the relay address as an optional second argument.

```sh
cargo run -p ucs-terminal -- alice.com 127.0.0.1:7443
```

the TLS environment variables still need to be set.

## running without cargo

if you don't want to use `cargo run` every time, you can build the release binaries:

```sh
cargo build --release -p ucs-relay -p ucs-terminal
```

the binaries will be available inside:

```text
target/release/
├── ucs-relay
└── ucs-terminal
```

start the relay:

```sh
UCS_MODE=public \
UCS_RELAY_DATA_DIR="$PWD/.ucs-dev/public-relay" \
UCS_TLS_CERT="$PWD/.ucs-dev/tls/relay.crt" \
UCS_TLS_KEY="$PWD/.ucs-dev/tls/relay.key" \
./target/release/ucs-relay
```

start a client:

```sh
UCS_TLS_CA="$PWD/.ucs-dev/tls/ca.crt" \
UCS_TLS_SERVER_NAME=localhost \
./target/release/ucs-terminal alice.com
```

## stopping ucs

use `/quit` inside each client to disconnect.

to stop the relay, press `ctrl+c` in the relay terminal.

you don't need to regenerate the certificates when starting everything again.

## troubleshooting

### connection refused

make sure the relay is running and the client is connecting to the correct address and port.

### certificate verification failed

make sure the client is using the same ca that was used to sign the relay certificate.

also check that `UCS_TLS_SERVER_NAME` is set to `localhost` when using the certificates generated in this guide.

### address already connected

another client is already connected using the same ucs address.

disconnect that client or use a different address.

### recipient is offline

the recipient needs to be connected to the same relay before you can send a connection request.

### unsupported protocol version

make sure the relay and both clients are built from the same version of the source code.

rebuild everything if you've recently updated the protocol.

```sh
cargo build --workspace
```

### address already in use

another process is probably listening on port `7443`.

stop the existing relay or use a different loopback port and update the client connection address accordingly.

### protobuf compiler not found

install the protobuf compiler:

```sh
sudo apt install protobuf-compiler
```

### aws-lc build errors

make sure the required native build tools are installed:

```sh
sudo apt install build-essential cmake clang pkg-config
```

## development

if you're making changes to ucs, you can run the usual workspace checks:

```sh
cargo fmt --all
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## current limitations

ucs is still experimental. a few things to keep in mind:

- both clients need to be online.
- only one active native conversation per client is supported.
- the relay is currently restricted to local development.
- transport encryption is implemented, but native end-to-end encryption isn't ready yet.
- the relay registers address/key pairs persistently, but DNS ownership is not verified.
- external messaging integrations are not available yet.

for now, this setup is meant for development and demonstrating the native communication protocol. don't expose the relay publicly or use it for sensitive conversations yet.

---

[back to readme](../README.md)

For the personal relay, continue with [personal setup](guides/personal-relay.md). For plugin testing, see [Echo](guides/plugins.md).
