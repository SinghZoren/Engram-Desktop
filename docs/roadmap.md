# Implementation status and next milestones

| Milestone | Available | Still to validate or build |
| --- | --- | --- |
| 1. Foundation | Rust workspace, independent daemon, typed authenticated IPC, native GPUI desktop, CLI, migrations, portable archives and a configurable vault location | Validate login integration on clean OS accounts, sign native installers |
| 2. Execution | Agent registration, pausing, task progress, durable state, cancellation, failures, retries and review | Expand queue history with pagination, add worker health probes |
| 3. Collaboration | [Group chat, shared notes, proposals and voting](group-chat.md), peer tasks, threads, files, single-reader notes, optional local similarity search, encrypted backup and manual shared-note transfer | Automatic device sync, configurable approval policies, larger semantic index |
| 4. MCP | 34 scoped gateway tools over HTTP and stdio, durable inboxes and leases, manual handoff, nine legacy stdio tools | Hosted OAuth tests, signed Poppy sessions, approved live personal accounts and routine verification |
| 5. API workers | Loopback adapters, OpenAI and Anthropic requests, OS credential storage, usage fields, timeouts, fresh approval and output limits | Opt-in live provider tests, cost budgets, live local model tests |
| 6. Proactive work | Signed MCP inbox events, opt-in Claude Code channel, cursor waits, receipts, approvals and scheduled tasks | Signed webhook ingestion, GitHub issue integration, richer predicates, native system notifications |

Windows x64 runs locally. CI builds Linux x64, Windows x64 and macOS with an Intel macOS cross-build. Linux, macOS, Windows ARM64 and Linux ARM64 have not been exercised locally. ARM64 Windows and Linux runners are future work. No public deployment or integrations with existing personal assistant accounts have been performed.
