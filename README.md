<p align="center">
  <img src="docs/engram.svg" width="184" alt="">
</p>
<h1 align="center">Engram</h1>
<p align="center"><strong>One local vault for the assistants you already use.</strong></p>
<p align="center">
  <a href="https://github.com/SinghZoren/Engram-Desktop/releases"><b>Downloads</b></a> &nbsp;·&nbsp;
  <a href="docs/install.md">Installation</a> &nbsp;·&nbsp;
  <a href="docs/personal-agents.md">Connect an assistant</a> &nbsp;·&nbsp;
  <a href="docs/gateway.md">MCP tools</a> &nbsp;·&nbsp;
  <a href="docs/development.md">Development</a>
</p>
<p align="center">
  <a href="https://github.com/SinghZoren/Engram-Desktop/actions/workflows/ci.yml"><img src="https://github.com/SinghZoren/Engram-Desktop/actions/workflows/ci.yml/badge.svg?branch=main" alt="Build and test"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-e88153" alt="MIT license"></a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/welcome-dark.png">
  <img src="docs/welcome.png" width="100%" alt="Engram’s hub with shortcuts to ChatGPT Dot, Claude Duet, Grok Bot, Meta Muse, a custom MCP client and a local model">
</picture>

Tell Claude to remember that every video preview needs captions. Approve the note in Engram. Later, ask Muse to check the project’s video requirements. Both assistants can work from the same decision while you stay in their own chats.

Engram stores notes, messages and history in SQLite on your computer. Each assistant gets its own credentials and permissions through the [Model Context Protocol](docs/gateway.md). Only information explicitly shared with Engram enters the vault. Your assistants’ built-in memories stay separate.

## Get started

Choose a build from [GitHub Releases](https://github.com/SinghZoren/Engram-Desktop/releases) when a preview is published, or [build from source](#build-from-source). Extract the entire archive into a folder you plan to keep.

| Platform | Archive | Open |
| --- | --- | --- |
| Windows x64 | `Engram-Windows-x64.zip` | `engram-desktop.exe` |
| macOS · Apple silicon | `Engram-macOS-arm64.tar.gz` | `Engram.app` |
| macOS · Intel | `Engram-macOS-x64.tar.gz` | `Engram.app` |
| Linux x64 | `Engram-Linux-x64.tar.gz` | `engram-desktop` |

Preview builds have no publisher signature or Apple notarization. [Check the download and system requirements](docs/install.md).

- **Try it offline** with **Try demo**. Open **Messages**, choose **Save to vault** on a note, and review the entry before saving. The demo uses a separate workspace and needs no accounts.
- **Choose a drive** under **Settings → Vault location → Change folder** in Personal. Engram verifies the copy, remembers the new location and keeps the original as a backup.
- **Use the terminal** with **Settings → Install CLI**. Open a new terminal and run `engram status`.

## Connect your assistants

1. Open **More → Connections**. Start the gateway locally. Cloud assistants need a [reachable HTTPS endpoint](docs/gateway.md#hosted-or-proxied-https).
2. Choose an assistant on the hub. Review access to messages, shared search and proposed entries. Task access is optional.
3. Follow the [ChatGPT Dot](docs/personal-agents.md#chatgpt-dot), [Claude Duet](docs/personal-agents.md#claude-duet), [Grok Bot](docs/personal-agents.md#grok-bot) or [Meta Muse](docs/personal-agents.md#meta-muse) guide. Use the provider’s secure credential form. Keep tokens out of chat.
4. Open the assistant’s **Setup and connection test** to verify tool calls. Approve suggestions in **Vault → For review**. Private entries stay out of assistant searches.

[View the vault](docs/vault-dark.png) · [Read messages](docs/inbox.png) · [Inspect permissions](docs/permissions.png) · [Try a handoff](examples/workflows.md)

For **Ollama, LM Studio, OpenClaw** or your own OpenAI-compatible endpoint, use [More → API workers](docs/providers.md). Direct model calls require approval. The gateway tests use simulated clients. Live account access depends on each provider and remains unverified.

## Build from source

Install [Rust and the platform prerequisites](docs/install.md#build-prerequisites). From the repository root run

```sh
cargo build --locked
cargo run --locked -p engram-desktop
```

The desktop uses [GPUI](https://gpui.rs/). A separate Rust daemon keeps the vault available after the window closes. Choose **Settings → Stop Core** before upgrading.

[Architecture](docs/architecture.md) · [Security](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Roadmap](docs/roadmap.md) · [MIT license](LICENSE)
