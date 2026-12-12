# Architecture

ENGRAM has a single data owner per user directory. Processes are peers of the same local daemon.

```text
GPUI desktop ──────┐
engram CLI ────────┼─ authenticated IPC v1 → engram-daemon → engram-core → SQLite WAL
MCP client → stdio → engram-mcp ─────┘                           │
                                                        worker adapters
```

## Boundaries

- **engram-protocol** defines the tagged commands, wire version, request framing, owner, gateway and legacy bridge credentials, endpoint discovery and vault location.
- **engram-daemon** locks the data directory, applies embedded migrations before publishing a session, runs Tokio with two runtime threads and accepts up to 48 concurrent local connections. It owns no WebView.
- **engram-core** consolidates the permission boundary, SQLx transactions, memory service, adapters, scheduler, approval policy, demo import and startup control. One SQLite connection serializes writes. Foreign keys, STRICT tables, WAL and a five-second busy timeout are enabled. Network invocation runs outside database transactions.
- **engram-cli** and **engram-desktop** use the owner protocol. The GPUI app runs IPC on a Tokio runtime. It loads a snapshot, waits for changes with `Watch`, and discards late replies after switching workspaces. Application data stays in Core. Closing the window cancels its snapshot watcher and releases the GPUI view. The tray uses native menu events. A second launch can only request a window over a local named pipe or a private Unix socket. Theme, close behavior and optional gateway startup preferences stay in the profile. A vault move takes the exclusive Core lock, checkpoints SQLite and verifies the destination before switching the profile’s location record.
- **engram-mcp** uses the official Rust SDK and the lower-privilege bridge session. It cannot escalate via tool parameters. See [the tool matrix](mcp.md).
- **engram-gateway** uses Axum and the official MCP SDK for the scoped [Streamable HTTP and stdio interface](gateway.md). A separate local session allows only gateway operations. SQLite binds a proof to one live connection. Tool requests never select a workspace. The owner can manage a sibling gateway process or use a standalone service. A TLS proxy can expose the tool interface. There is no HTTP management listener.

## Execution and recovery

A task starts queued, blocked by one predecessor, or waiting for review. The scheduler selects by priority then age with one active job per agent and three total. It commits running state and an attempt counter before invoking a worker. SQL triggers enforce state transitions and append an event with the same transaction. Progress and outcomes notify subscribers through Tokio watch. Idle dashboards wait for a revision change with a 25-second connection renewal. The scheduler sleeps until a change or the next deadline.

A completion transaction saves the result, releases dependent tasks, records handoff messages, creates an optional reviewer and evaluates completion rules. A reviewer receives only the previous report and its assigned brief. A review result includes the previous summary. A failed dependency remains blocked until its parent succeeds or the owner cancels it. Pausing a worker stops fresh dispatch, leaving active invocations to finish. A running mock can be cancelled.

Creation keys are unique per workspace and origin. Reusing a key returns the original ID. Restart marks interrupted direct work failed for manual review and resumes queued work. Mock failures get one automatic retry. API calls never auto-retry. SQLite requires an additional approved request for each paid attempt, including after dependency release. A remote provider can still process a request if the local connection dies. Exactly-once external effects are not guaranteed.

Manual, interval and task-completed triggers create durable tasks. Intervals coalesce missed ticks and rebase from processing time. Completion-triggered tasks cannot recursively trigger another automation. There is one unfinished run per automation, up to 32 configured rules and a 100-outstanding-task admission check per workspace. Disabled workers and busy automations skip their ticks. Rules stay local. The manual trigger is the synthetic event demonstration.

## Personal assignments

A personal assignment bypasses direct dispatch. A queued task creates an inbox message in the same transaction. A scoped claim creates a 15-minute renewable lease. The scheduler requeues expired leases and the startup sweep preserves valid claims. Terminal transitions remove leases. A submitted result creates a message and uses the same dependency and reviewer logic as a worker result. Manual replies take that path through an owner-only command. The receipts table binds mutation keys to the calling identity, argument digest and original reply.

## Memory and limits

A desktop edit must match the revision timestamp it opened. Updating a record advances that timestamp and creates a revision. FTS5 indexes changes via triggers and matches quoted token prefixes. The SQL scope and source predicate restrict results. The owner sees private and shared records. The bridge can see only approved shared entries. Proposals need an explicit decision and deletion requires a second action. A memory's kind is independent from review state. Memory search is explicit and no background embedding API is used. Future semantic retrieval must reuse the same authorization predicates.

Workspace snapshots cap tasks and messages at 120 each, events at 160, memory and approvals at 200 each, audit results at 50. Unfinished tasks are prioritized. CLI and legacy MCP task lists return up to 200 recent rows. Full task inspection by ID remains available. Signals are in-process and the database remains authoritative across restarts.

See [the security boundary](../SECURITY.md), [development guide](development.md) and [implementation status](roadmap.md).
