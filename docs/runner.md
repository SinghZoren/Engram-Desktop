# Review a disposable agent job

Engram can prepare a one-file Git repository, show you exactly what would run and record one decision for one attempt. It cannot target an existing checkout. Only the local owner can use these commands. MCP clients cannot enable the runner, approve a job or change the policy.

**Platform limits** — Windows and macOS can record a refusal and its receipt. Production execution is experimental on Linux x86-64 only. It requires an offline, self-contained static executable named `claude` that can operate with no login, runtime files, child processes or network. A normal cloud-backed Claude installation cannot complete a model call in this environment. Never add credentials, bind a home directory or relax the sandbox to make a run pass.

## Walk through an approval

Start Core and use a test profile with no sensitive data. Keep the task ID printed by `prepare`. Replace `TASK` below with that ID.

```sh
engram runner status
engram runner enable
engram runner prepare --prompt "Summarize the README in two sentences."
engram runner status TASK
```

Enabling without a binary pin lets you try the review and refusal path. On a compatible Linux test host, use `engram runner enable --claude /absolute/path/to/claude --sha256 SHA256` instead, **before** preparing the job. Supply the independently verified 64-digit hash for that file. Git must already be installed.

1. Review the prompt, repository path, commit, command, binary digest, limits and report path. `prepare` creates a local repository with one synthetic README. The plan is immutable. For a change, prepare a new job.
2. Run `engram runner approve TASK` only when ready. This command prints the commit and spec hash and **immediately submits approval**. The scheduler can start the job as soon as the approval is accepted. It expires after 24 hours and authorizes a single attempt.
3. Check `engram runner status TASK` for the current state and live log. Use `engram runner receipt TASK` after completion. A refusal is recorded as a failed run with a reason. A queued approval that expires before use receives an expired receipt.
4. Run `engram runner stop --all` to cancel queued runs, terminate active jobs and keep the runner off across restarts. Re-enable explicitly to review new work. Interrupted jobs are closed with receipts on restart and never retried automatically.

## What the job sees

Core checks the approved base, creates a local branch named `engram/job-<run-id>` and checks out that commit in a separate worktree. The child sees the README without the Git metadata. It receives the prompt as one argument to `claude -p`. It has no home, tokens or network. The limits are 30 seconds elapsed, 10 CPU seconds, 512 MiB of address space and 64 KiB per output stream. Isolation is mandatory even for owner approvals.

Core writes the report from successful stdout. No project test commands are authorized. The receipt includes the owner decision, expiration, result, logs, diagnostic output, diff, scan result, elapsed time, zero external spend and a SHA-256 chain from task to approval to run to diff. Treat all output as untrusted. Check the receipt before using any results. A quarantined result should be discarded. Nothing merges, pushes or publishes the branch.

Scratch files stay in `runner-scratch` beside the vault database. The status output shows the exact paths. Tier classification is a dry run. A prepared job records C because containment has yet to be established. Neither a tier nor a message can start a job.
