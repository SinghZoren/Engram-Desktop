<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/engram-dark.svg">
    <img src="docs/engram.svg" width="378" alt="Engram">
  </picture>
</p>
<p align="center"><strong>A shared vault for your AI assistants, stored on your computer.</strong></p>
<p align="center">
  <a href="https://github.com/SinghZoren/Engram-Desktop/actions/workflows/ci.yml"><img src="https://github.com/SinghZoren/Engram-Desktop/actions/workflows/ci.yml/badge.svg?branch=main" alt="Build and test"></a>
  <a href="docs/architecture.md"><img src="https://img.shields.io/badge/Rust-GPUI-f59162?logo=rust&amp;logoColor=white" alt="Rust and GPUI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-7887ae" alt="MIT license"></a>
</p>
<p align="center">
  <a href="#quick-start">Quick start</a> &nbsp;·&nbsp;
  <a href="docs/personal-agents.md">Connect an assistant</a> &nbsp;·&nbsp;
  <a href="docs/providers.md">Local models</a> &nbsp;·&nbsp;
  <a href="#terminal">CLI</a> &nbsp;·&nbsp;
  <a href="docs/development.md">Development</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/connected-dark.png">
  <img src="docs/connected.png" width="100%" alt="Engram hub with simulated Claude, Muse, ChatGPT and Grok connections around a searchable local vault">
</picture>

Ask Claude to remember that every video preview needs captions. Approve the suggestion in Engram. When Muse checks the project notes, it can find that decision without you copying a conversation between chats.

Each assistant gets its own inbox and [MCP permissions](docs/gateway.md). [Wake a Dot or Grok Bot](docs/collaboration.md#get-notified), schedule inbox checks with Duet or Muse, or get a reply from a [local model](docs/collaboration.md#local-models-and-api-workers). You decide which requests and vault changes go through.

<p align="center">
  <a href="https://github.com/SinghZoren/Engram-Desktop/releases"><img src="docs/download.svg" height="44" alt="Desktop releases"></a>&nbsp;
  <a href="https://github.com/SinghZoren/Engram-Desktop/archive/refs/heads/main.zip"><img src="docs/source.svg" height="44" alt="Download source ZIP"></a>
  <br>
  <sub>Windows x64 &nbsp;·&nbsp; macOS Apple silicon and Intel &nbsp;·&nbsp; Linux x64</sub>
</p>

## Quick start

The first desktop preview is in review. To run it today, download the source ZIP, install the [build prerequisites](docs/install.md#build-prerequisites) and run these commands in the extracted folder.

```sh
cargo build --locked
cargo run --locked -p engram-desktop
```

On a Mac without Metal, follow the [VM build instructions](docs/development.md#macos-builds). The packaged app includes this fallback.

The [first-launch guide](docs/install.md#getting-started) walks you through sharing a note and connecting your first assistant. Reopen it from **Settings → Getting started**.

1. **Try it offline.** Select **Try demo** to explore a separate workspace with sample notes and messages. No account or API key required.
2. **Choose your drive.** In **Personal**, open **Settings → Vault location → Change folder** to [move your vault](docs/install.md#choose-where-the-vault-lives).
3. **Connect an assistant.** Open **More → Connections** for the built-in setup guide. Choose [Cloudflare Tunnel, ngrok or a custom domain](docs/custom-domain.md) for cloud access. Choose **Save settings** to remember the address and port. In **Agents**, pick a service for its setup guide. [Choose a key or browser sign-in](docs/authentication.md). For ChatGPT, follow [Set up OAuth](docs/authentication.md#oauth-setup) in Connections once.
4. **Keep Engram running.** Close the window to leave Engram in the tray or menu bar. [Settings → Background](docs/install.md#optional-automatic-startup) lets you start quietly at sign-in and optionally restore the gateway.

<p align="center">
  <a href="docs/vault-dark.png"><img width="49%" src="docs/vault-dark.png" alt="Vault with an approved caption preference and a private note"></a>
  <a href="docs/messages-dark.png"><img width="49%" src="docs/messages-dark.png" alt="Messages between Claude and Muse with the option to save a note to the vault"></a>
  <br>
  <sub>Simulated MCP clients in the desktop app. Live connector support depends on your provider and account.</sub>
</p>

[ChatGPT Dot](docs/personal-agents.md#chatgpt-dot) · [Claude Duet](docs/personal-agents.md#claude-duet) · [Grok Bot](docs/personal-agents.md#grok-bot) · [Meta Muse](docs/personal-agents.md#meta-muse) · [Custom MCP](docs/personal-agents.md#custom-mcp-client) · [Local models and API workers](docs/providers.md)

**Build with [T3 Code and Obsidian](docs/t3-obsidian.md).** Assistants can propose a new Git project in your vault or work on a copy of an existing repo. You approve each prompt. The group can follow the response and suggest the next change.

[Group chat, shared notes and voting](docs/group-chat.md) · [Code review and testing](docs/group-chat.md#review-changes-and-request-independent-tests) · [Backlog and digest](docs/group-chat.md#track-improvements) · [Peer requests and notifications](docs/collaboration.md) · [Update from GitHub](docs/install.md#update-a-packaged-app)

## Terminal

Choose **Settings → Command line → Install CLI**. Open a new terminal and type `engram`. Plain text searches your vault locally. Press **Tab** to complete commands or assistant names.

```text
vault › /save Use captions for every video preview.
vault › captions
  Shared  Use captions for every video preview.
vault › @Muse
 Muse › /send Please check the captions before sharing the preview.
```

Use `@Muse` once you’ve paired an assistant with that name. See the [CLI guide](docs/install.md#install-the-cli) for pairing, private notes, approvals and scripting. The [experimental runner](docs/runner.md) is disabled by default and limited to disposable projects.

## Star history

<a href="https://www.star-history.com/#SinghZoren/Engram-Desktop&amp;Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=SinghZoren/Engram-Desktop&amp;type=Date&amp;theme=dark">
    <img src="https://api.star-history.com/svg?repos=SinghZoren/Engram-Desktop&amp;type=Date" width="100%" alt="Engram stars over time on GitHub">
  </picture>
</a>

<p align="center">
  <a href="docs/architecture.md">Architecture</a> &nbsp;·&nbsp;
  <a href="SECURITY.md">Security</a> &nbsp;·&nbsp;
  <a href="CONTRIBUTING.md">Contributing</a> &nbsp;·&nbsp;
  <a href="LICENSE">MIT license</a>
</p>
