<h1 align="center">Engram</h1>

<p align="center">
  Give each assistant an inbox. Follow a task from the first assignment to the final review.
</p>

<p align="center">
  <a href="#run-engram">Get started</a> ·
  <a href="docs/personal-agents.md">Connect an assistant</a> ·
  <a href="docs/providers.md">Run a local model</a> ·
  <a href="docs/development.md">Contribute</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/welcome-dark.png">
  <img alt="Engram's native desktop showing the assistant catalog" src="docs/welcome.png" width="100%">
</picture>

Engram is a local-first desktop app built in Rust with [GPUI](https://gpui.rs/). Assign work to an assistant, ask a second one to review the result, and keep the whole exchange on your machine. A separate background process owns SQLite and keeps the queue running when you close the window.

**Developer preview** · Windows x64 tested locally · Linux and macOS targeted in CI · [MIT](LICENSE)

## Run Engram

With the [platform prerequisites](docs/install.md) and [rustup](https://rustup.rs/) installed, run these commands from the repository root.

```sh
cargo build --locked
cargo run --locked -p engram-desktop
```

For an optimized portable build, use `cargo build --locked --release`. Keep the five executables in `target/release` together. Open **engram-desktop.exe** on Windows or **engram-desktop** on macOS and Linux. Stop Core in Settings before replacing binaries.

### Try a handoff without an account

1. Select **Try demo**. This opens a separate workspace with four simulated workers.
2. Use **New task** to assign a short brief to Atlas. Under **Send the result for review**, choose Nova.
3. Open the task to see progress. Follow **Open handoff** to see what Nova received. **Team activity** shows the exchange.
4. Choose **Exit demo** to return to your own workspace.

![A completed handoff in the two-client test, with the first result and the review side by side](docs/task-detail.png)

[Task list](docs/overview.png) · [Running task](docs/running-task.png) · [Agent inbox](docs/inbox.png) · [More example workflows](examples/workflows.md)

## Choose how work gets done

| You want to use | Where to start | How it runs |
| --- | --- | --- |
| An existing personal assistant | [Personal agents](docs/personal-agents.md) | A compatible client checks its own inbox over MCP. Manual handoff lets you copy a task and record a reply. |
| Ollama, LM Studio, OpenClaw or a custom server | [API workers](docs/providers.md) | Engram calls the local OpenAI-compatible endpoint after approval. The server can use remote services. |
| An OpenAI or Anthropic model | [Developer credentials](docs/providers.md) | A separately billed worker uses an API key from the OS credential store. Each invocation requires approval. |

The personal agent catalog includes ChatGPT Dot, Claude Duet, Grok Bot and Meta Muse. Access depends on the provider and your account. Muse currently supports manual handoff. Cloud MCP clients need a reachable [HTTPS gateway](docs/gateway.md). Engram cannot wake a consumer assistant. The two-client integration test uses simulated clients. Live consumer accounts and remote OAuth remain unverified.

## Work from the keyboard

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| Search pages, tasks, agents and memory | Ctrl K | ⌘ K |
| Create a task | Ctrl N | ⌘ N |
| Toggle the sidebar | Ctrl B | ⌘ B |
| Open a workspace section | Ctrl 1–9 | ⌘ 1–9 |
| Close the inspector | Esc | Esc |

The CLI works while Core is running. With the build folder on your PATH, try `engram status`, `engram tasks list` or `engram memory search Friday`. For headless use, start `engram-daemon` directly. The desktop and CLI connect over an authenticated named pipe or Unix socket.

## Project guide

- [Installation and local data](docs/install.md) · [Security](SECURITY.md) · [Architecture](docs/architecture.md)
- [Gateway setup](docs/gateway.md) · [Legacy stdio tools](docs/mcp.md) · [Benchmarks](docs/measurements.md)
- [Development and tests](docs/development.md) · [Roadmap](docs/roadmap.md) · [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md)
