<div align="center">

# ucs

universal communication system.

a lightweight, self-hosted communication system built with privacy, simplicity and extensibility in mind.

![Rust](https://img.shields.io/badge/built_with-rust-orange?style=flat-square)
![Linux](https://img.shields.io/badge/platform-linux-blue?style=flat-square)
![Status](https://img.shields.io/badge/status-in_development-yellow?style=flat-square)

</div>

## what is ucs?

communication is kinda fragmented right now. there is whatsapp, instagram, telegram, discord and a bunch of other platforms, each with its own app, account and ecosystem.

i wanted to explore the idea of having a single communication system where i don't necessarily have to depend on a particular app or a centralized service.

so i'm building ucs, a self-hosted communication system with its own native protocol and a plugin architecture for connecting to other messaging platforms.

the idea is to let users run their own relay, manage their own identities and communicate through whichever client they prefer.

## what works right now?

for now, ucs has a working relay server and a terminal client. you can connect two clients, request a conversation and exchange messages in real time.

instead of phone numbers or randomly generated usernames, ucs uses domain-style addresses like `alice.com` and `bob.com`. actual domain ownership verification is something i still need to work on.

the native transport uses TLS 1.3 with hybrid post-quantum key exchange using X25519 and ML-KEM-768.

there is also a working plugin runtime with an echo plugin for testing the communication between the host and external plugins.

## how it works

```text
                 ┌─────────────┐
                 │  UCS Relay  │
                 └──────┬──────┘
                        │
           ┌────────────┴────────────┐
           │                         │
    ┌──────┴──────┐           ┌──────┴──────┐
    │ UCS Client  │           │ UCS Client  │
    │  alice.com  │           │   bob.com   │
    └─────────────┘           └─────────────┘
```

clients communicate through a relay instead of connecting directly to each other.

you can host your own relay and connect your clients to it. the eventual goal is to keep the relay lightweight enough to run on something like a raspberry pi without needing a whole server setup just for messaging.

## running locally

ucs is written in rust using tokio, rustls and aws-lc-rs.

for now, i'm developing and testing it on linux using wsl.

if you want to try out the native 1v1 communication, follow the [installation guide](docs/INSTALLATION.md). it covers building the project, setting up certificates, running the relay and connecting clients.

## plugins

another part of ucs is its plugin system.

instead of building every messaging integration into the core itself, each platform can have its own independent plugin.

plugins communicate with the host using gRPC and protobuf over unix domain sockets. they don't necessarily have to be written in rust either.

the goal is to support platforms like whatsapp, instagram and telegram while keeping account credentials and sessions on infrastructure that you control.

these integrations aren't ready yet. for now there is an echo plugin that i use to develop and test the runtime.

## running locally

ucs is written in rust using tokio, rustls and aws-lc-rs.

for now, i'm developing and testing it on linux using wsl.

you can build the entire workspace using:

```sh
cargo build --workspace
```

running the relay and clients requires some initial TLS certificate configuration. i'll keep the detailed setup and usage instructions in separate documentation.

## a note on security

privacy and security are a big part of why i'm building this.

ucs currently has encrypted transport, hybrid post-quantum key exchange and ed25519-based identity infrastructure.

that being said, transport encryption isn't the same as end-to-end encryption. the relay can still read native messages, and there is still work to be done around authentication, identity storage and address ownership.

i don't want to call something secure just because it uses a few cryptographic algorithms.

for now, treat ucs as an experimental project rather than something to use for sensitive conversations.

## what's next?

there are quite a few things i want to work on:

- native end-to-end encryption
- persistent identity and address ownership
- whatsapp and instagram plugins
- a unified messaging interface
- a proper terminal UI
- desktop and mobile clients
- lightweight self-hosted deployments

i don't want ucs to become another messaging platform that everyone has to switch to. i'd rather make something that works alongside the platforms people already use.

ideally, you should be able to run your own instance, connect your accounts and access everything from a single client without depending on someone else's infrastructure.

## status

still in early development. the native 1v1 communication works, but a lot of the larger idea is still being figured out.

things will probably change quite a bit as i work on the protocol, security and plugin architecture.

for now, i'm just building something that i would actually want to use myself. baaki dekhte hain.

a little experiment by [PriyanshuPz](https://github.com/PriyanshuPz) under **P8labs**.