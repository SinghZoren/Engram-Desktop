# ENGRAM

ENGRAM gives personal assistants separate inboxes in one local workspace. An authorized MCP client can pick up an assignment, propose knowledge and hand its result to the next assistant. Manual handoffs and directly invoked workers share the same task history. A single Rust daemon owns SQLite and keeps working when the desktop closes.

**0.1 developer preview** · MIT · Windows x64 exercised locally. Linux and macOS builds are configured in CI and await validation. The local simulator requires no API key, account, server or subscription.

![Two simulated MCP clients and the completed review on Windows](docs/overview.jpg)

## Connect an assistant

Choose **Personal Agents** for [ChatGPT Dots, Claude Duet, Grok Bot and Meta Muse](docs/personal-agents.md). Start with manual handoff or configure the [MCP gateway](docs/gateway.md) for a compatible client. A cloud assistant needs a reachable HTTPS service. A model API key creates an independent worker under **API Workers**.

The gateway and workflow have been tested with two simulated clients. Live consumer accounts, remote OAuth and public TLS remain untested. Muse support is limited to manual handoff and experimental service discovery. Engram cannot wake a consumer assistant. A connected assistant must check its inbox, on request or through a supported provider routine.

![Assistant and local runtime setup](docs/welcome.jpg)

## Run from source

Install the [platform prerequisites](docs/install.md), Rust 1.90 with Cargo, Node 24 and pnpm 10.28.2. From the repository root run

```sh
pnpm install --frozen-lockfile
pnpm dev
```

For an offline-capable build with embedded assets run `pnpm build`, then launch `target/debug/engram-desktop` (append `.exe` on Windows). Keep `engram-daemon` alongside it. For an optimized build use `pnpm release`. Each build also produces the CLI, gateway and legacy MCP stdio server. Stop any older Core before replacing the binaries.

## Try it

1. Choose **Try demo**. Demo studio contains four simulated workers, example records and two live mock jobs. Its database rows are isolated from Personal. The demo retains edits across launches.
2. Choose **New task**, enter a title and select a reviewer under **Hand off result to**. Add `[retry]` to the description to exercise a single retry.
3. Open the task to inspect its result, events and next task. Check **Team Collaboration** for the handoff and **Approvals** for review requests.
4. Choose **Exit demo**. Personal starts empty. Use **API Workers → Add worker → Simulated** to create a worker there.

[Inbox and acknowledgments](docs/inbox.jpg) · [Result and event history](docs/task-detail.jpg) · [More workflows](examples/workflows.md)

## Run the two-client demo

After `pnpm build`, run `node tests/gateway.mjs --show`. It uses an isolated temporary workspace, an ephemeral loopback port and two simulated MCP clients. Inspect the handoff in **Agent Inbox**. Close the window to finish the daemon lifetime and revocation checks. Omit `--show` for headless operation.

## Use Core without a window

Build with `cargo build -p engram-daemon -p engram-cli -p engram-mcp -p engram-gateway`. Run the daemon in one terminal and use the CLI in another. The commands below assume the build directory is on PATH.

```sh
engram daemon start
```

```sh
engram status
engram agents add Atlas
engram agents list
engram tasks create "Outline the weekly review" --agent AGENT_ID --key review-001
engram tasks list
engram tasks get TASK_ID
engram memory add "Publish the review on Friday" --private
engram memory search Friday
engram approvals
engram daemon stop
```

Substitute the IDs returned as JSON. The desktop and CLI use one authenticated local protocol. The daemon listens on a Windows named pipe or Unix socket. There is no HTTP management port.

## Scope

- **Workers** include a deterministic simulator, OpenAI Responses, Anthropic Messages and [local endpoints](docs/providers.md) for Ollama, LM Studio, OpenClaw or a custom OpenAI-compatible server. API workers require credentials, model selection and separate approval on every invocation. Provider tests use local fixtures only.
- **Personal Agents** use scoped MCP pickup or manual handoff. The optional [legacy stdio bridge](docs/mcp.md) retains its original shared role. Existing external profiles stay inert.
- **Memory** supports full-text search, source filtering, review, private entries, revisions and gated deletion. Notes and handoffs remain data. Provider calls receive only explicit task context.
- **Automation** supports durable intervals, completion events and manual triggers. Simulated work produces structured test results. No file, shell, deployment, external messaging, payment or public webhook tools are installed.

See [Installation](docs/install.md), [Architecture](docs/architecture.md), [Development](docs/development.md), [Providers](docs/providers.md), [Measurements](docs/measurements.md), [Roadmap](docs/roadmap.md) and [Security](SECURITY.md). Contributions follow [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md).
