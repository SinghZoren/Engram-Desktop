# Implementation status and next milestones

| Milestone | Available | Still to validate or build |
| --- | --- | --- |
| 1. Foundation | Rust workspace, independent daemon, typed authenticated IPC, native GPUI desktop, CLI, migrations, portable Windows build | Run platform CI, validate login integration on clean OS accounts, sign native installers |
| 2. Execution | Agent registration, pausing, task progress, durable state, cancellation, failures, retries and review | Expand queue history with pagination, add worker health probes |
| 3. Collaboration | Handoffs, internal discussions, task references, FTS5 memory, revisions, review and workspace isolation | User-created workspaces, team policies, artifact storage, semantic indexing and proposed edits to existing records |
| 4. MCP | 13 scoped gateway tools over HTTP and stdio, durable inboxes and leases, manual handoff, nine legacy stdio tools | Hosted OAuth tests, signed Poppy sessions, approved live personal accounts and routine verification |
| 5. API workers | Loopback adapters, OpenAI and Anthropic requests, OS credential storage, usage fields, timeouts, fresh approval and output limits | Opt-in live provider tests, cost budgets, encrypted backup guidance, live local model tests |
| 6. Proactive work | Durable interval, manual and task-completed triggers, approvals and in-app notifications | Signed webhook ingestion, GitHub issue integration, richer predicates, native system notifications |

Windows x64 runs locally. The CI matrix targets Linux x64, Windows x64 and macOS with an Intel macOS cross-build. Linux, macOS, Windows ARM64 and Linux ARM64 have not been exercised locally. ARM64 Windows and Linux runners are future work. No public deployment or integrations with existing personal assistant accounts have been performed.
