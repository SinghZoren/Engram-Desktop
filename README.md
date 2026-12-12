# ENGRAM

ENGRAM coordinates local and API-backed workers from a native desktop or a terminal. Create a task, pass its result to a second agent and inspect each step. A single user-level Rust daemon owns the SQLite database and continues running when the dashboard closes.

**0.1 developer preview** · MIT · Windows x64 exercised locally. Linux and macOS builds are configured in CI and await validation. The local simulator requires no API key, account, server or subscription.

![ENGRAM on Windows with synthetic work in the isolated Demo studio](docs/overview.jpg)

## Run from source

Install the [platform prerequisites](docs/install.md), Rust 1.90 with Cargo, Node 24 and pnpm 10.28.2. From the repository root run

```sh
pnpm install --frozen-lockfile
pnpm dev
```

For an offline-capable build with embedded assets run `pnpm build`, then launch `target/debug/engram-desktop` (append `.exe` on Windows). Keep `engram-daemon` alongside it. For an optimized build use `pnpm release`. Each build also produces the CLI and MCP stdio server.

## Try it

1. Choose **Try demo**. Demo studio contains four simulated workers, example records and two live mock jobs. Its database rows are isolated from Personal. The demo retains edits across launches.
2. Choose **New task**, enter a title and select a reviewer under **Hand off result to**. Add `[retry]` to the description to exercise a single retry.
3. Open the task to inspect its result, events and next task. Check **Communications** for the handoff and **Approvals** for review requests.
4. Choose **Exit demo**. Personal starts empty. Use **Add agent → Simulated** to create a worker there.

[Running task](docs/running-task.jpg) · [Result and event history](docs/task-detail.jpg) · [More workflows](examples/workflows.md)

## Use Core without a window

Build with `cargo build -p engram-daemon -p engram-cli -p engram-mcp`. Run the daemon in one terminal and use the CLI in another. The commands below assume the build directory is on PATH.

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

- **Workers** include a deterministic simulator, OpenAI Responses and Anthropic Messages. API workers require credentials, model selection and separate approval on every invocation. Provider tests use local fixtures only.
- **External profiles** have no invocation capability. The opt-in [MCP server](docs/mcp.md) supports a scoped identity for compatible clients. ENGRAM cannot operate an existing Dot, Duet or Muse session.
- **Memory** supports full-text search, source filtering, review, private entries, revisions and gated deletion. Notes and handoffs remain data. Provider calls receive only explicit task context.
- **Automation** supports durable intervals, completion events and manual triggers. Simulated work produces structured test results. No file, shell, deployment, external messaging, payment or public webhook tools are installed.

See [Installation](docs/install.md), [Architecture](docs/architecture.md), [Development](docs/development.md), [Providers](docs/providers.md), [Measurements](docs/measurements.md), [Roadmap](docs/roadmap.md) and [Security](SECURITY.md). Contributions follow [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md).
