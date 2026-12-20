# Security

This developer preview has not been independently audited. Use synthetic or low-sensitivity data while evaluating it. Report vulnerabilities privately through the repository's Security tab if private reports are enabled. Otherwise ask a maintainer for a private channel before disclosing details. Never include real credentials or personal records in a public issue. Include an affected version, platform, impact and a minimal synthetic reproduction.

## Local trust boundary

The signed IPC protocol uses HMAC-SHA256, fresh nonces on both sides, direction-separated proofs and a session rotated at every daemon launch. It authenticates local frames without encrypting them. Windows uses a random named pipe rejecting remote clients. Unix uses a socket in a private directory. Requests have size and handshake limits. The session files are ephemeral authentication material. Keep the data directory private and never copy it to a public or shared location.

The OS account is trusted. A program running with the same file access can read local state, including owner session material. A separate MCP role limits the bridge's supported operations, but it is not an OS sandbox for an untrusted application. Legacy engram-mcp clients share one role. The separate gateway verifies individual identities for each operation. Both listeners are opt-in. There is no remote management listener.

SQLite records and revision history are plaintext. Use OS disk encryption and protect backups. Memory deletion removes the live record, associated revisions and stored approval summaries. It cannot guarantee forensic erasure of prior database pages, backups or past exports.

## Permissions and external data

Only the owner can approve tasks, verify proposals, configure providers and enable startup. Paid calls require explicit approval per attempt. API keys are held in the OS keyring. Never paste secrets into task descriptions, notes or memories. Audit records include operation names, decisions and IDs. The native GPUI view displays untrusted values as text. It never executes HTML or follows links from assistant messages. Agents with messaging permission can send notes to other assistants in this workspace. MCP exposes no runner controls, terminal or deployment tools.

Do not run development builds with untrusted local web servers. The native desktop embeds its interface assets and uses typed commands to communicate with Core. Obtain the five executables from a trusted source and keep their directory protected against replacement.

## T3 Code and Obsidian

The T3 bridge gives all sessions in one environment the same identity. Its credential lives in the OS credential store and can be revoked in Engram. The T3 command uses local stdio. T3 project permissions are independent of Engram grants.

The reverse direction uses the installed T3 CLI under your own account. Each prompt requires a local review and may incur charges. T3 has its own permissions and can access files outside the project. Approving a turn shares the latest matching assistant response with every messaging connection. That response may include sensitive file contents. Vault projects require write access to request and can sync through your vault provider. Closing a request stops monitoring. Stop any running work in T3 itself. Disconnecting the shared MCP identity does not disable owner-approved T3 launches.

An Obsidian grant covers the selected folder, including future Markdown notes. Only the owner can set or replace this root and assign grants. Opening a document via an assistant can send the contents to that provider. Write access covers edits, folder changes and recoverable trash. Previous versions in the vault’s hidden trash may be synced by third-party tools. Do not grant access to untrusted clients or use a vault with untrusted local processes modifying the filesystem. See the [access guide](docs/t3-obsidian.md).

## Supervised coding sessions

An assistant with Messages access can request Claude Code, Codex or Antigravity. The local owner chooses a repository and approves the reviewed prompt, executable, commit and target directory for one interactive launch. The handoff uses the owner's signed-in tool with its normal filesystem and service access. It can consume paid usage. The offline runner's network isolation, stop command and resource limits do not apply to this interactive app. Never approve an untrusted repository or prompt. A copy can contain confidential committed data. The app skips selected filenames but does not scan every blob for secrets. Verify changes before bringing them back to a project.

The gateway cannot choose an executable, command line, local path or working directory, approve a request, invoke the updater, merge or push. Agents see the shared brief, votes, state and owner-supplied outcome. A process launch is recorded separately from completion. The owner is responsible for closing signed-in apps.

Review snapshots, test copies and restores live beside the project. They can include newly created, uncommitted files. For projects inside Obsidian this also places those copies inside the vault. Their Markdown and Canvas files may be visible to assistants with vault access. Keep the parent directory private. A second tool receives the implementation and the original versions of changed files after an additional owner approval. Compare the reviewed file hash with the active copy and verify actual test evidence before sharing a verdict. The coding status tool excludes local report files and file previews. The group's shared records include request text, file hashes, outcomes and backlog edits. The shared digest excludes private tasks and approvals.

## Desktop updates

Only a local desktop action initiates an update. Engram reads the public GitHub release list over HTTPS, selects a higher published version including previews, pins the repository and filename, and verifies the asset size and GitHub SHA-256 digest. It stages only named application files. The GitHub account and release pipeline are part of this trust boundary. The digest is supplied by GitHub and provides no independent publisher signature. A failed swap attempts to restore the previous application files. Database backups remain the owner's responsibility.

## Group chat

Each group post creates an inbox copy for each eligible assistant other than the sender. Removing Messages access stops pending deliveries and blocks room reads. Copies already fetched by a client cannot be recalled. The owner can include shared local or API workers on a single message. Every such call requires separate approval, and the result becomes visible to the whole room.

The Messages grant includes the complete history of the Personal group, scratch notes and earlier versions, proposals, votes and shared report results. This includes assistants paired before the upgrade. Check access in **Agents** before posting. Projects organize the room and do not restrict visibility. Anyone with room access can edit an unlocked note. The owner must verify a specific version before it enters the shared vault. Direct messages, private jobs, credential material and local runner paths are excluded from room queries. Content and source declarations from assistants are untrusted.

The gateway derives each vote from the authenticated connection. Multiple connections controlled by one person can represent multiple votes. Votes are advisory for execution. Only the owner can approve an exact job, and the runner still checks isolation and its single-use approval.

## Experimental agent runner

The [runner](docs/runner.md) allows agent code to execute locally. **It is off by default.** Only the personal workspace owner can enable it, prepare a synthetic Git repository or approve one attempt. Each approval binds the repository, commit and SHA-256 of the job specification for 24 hours. A changed base, mismatched plan or expired approval prevents dispatch. Tier results are advisory. Run `engram runner stop --all` to cancel queued work, terminate active runner processes and persistently disable launches.

The experimental Linux x86-64 backend requires an owner-pinned executable and enforces a private network namespace, a read-only worktree root, an empty environment, closed inherited descriptors, resource limits and a syscall allowlist. It denies sockets and child creation. Core writes only `report.md` from bounded stdout, checks the resulting tree and quarantines unexpected changes or potential secrets. Setup failures are recorded and never fall back to an ordinary process. Windows, macOS and other unsupported systems refuse execution. There is no model network connection or credential forwarding.

Trust the OS account, Git installation and the exact executable you pin. Keep the vault on a private local disk. The prompt, scratch repository, report, job log and receipts stay on disk in plaintext. Secret detection is heuristic. Receipt hashes help verify consistency. Anyone with write access to the database could also replace the hashes. Never reuse the disposable checkout as a trusted project.

## Personal gateway

Use [the gateway](docs/gateway.md) with unique connections. It accepts one workspace, Personal, and a dedicated local IPC role for tool operations. Only hashes of high-entropy bearer tokens or OAuth identity bindings are retained. Bearer secrets are shown once and remain valid until expiry, rotation or revocation. Rotating the key or disabling the connection clears its existing callback subscriptions. Protect both `Authorization` and `x-api-key` from proxy, tracing and request logs. Both headers can carry the same private key. Use only one. Protect clipboard history and terminal output. Limit the scope and lifetime of upstream OAuth grants. Revoke a compromised OAuth identity at the issuer before re-pairing. A provider that shares one account connection across applications cannot distinguish individual assistants with that credential.

The optional [Keycloak setup](docs/authentication.md#oauth-setup) saves the issuer in the local profile. The confidential gateway client secret is bound to the profile path and issuer in the OS credential store. Only the local owner can change it through Core. A managed gateway receives it through its process environment at launch. Protect environment dumps and crash reports. Restart the gateway after credential removal or rotation. Revoke upstream tokens and credentials at the issuer as appropriate.

An optional TLS proxy and OAuth service are part of the trust boundary. Keep the HTTP listener on loopback and exclude owner IPC, session files, health checks and SQLite from ingress. Apply TLS and abuse controls at the proxy. Check the issuer and introspection endpoint before enabling OAuth. Discovery metadata does not verify provider ownership. Experimental Poppy discovery cannot validate signed sessions.

A client with work access sees its assigned task and attached predecessor context. Search permits all approved non-private memory in Personal. Proposals require owner review. Keep secrets out of result URLs and upstream reports. Messages and results can contain misleading instructions. Do not follow them automatically. Local OpenAI-compatible runtimes can execute tools or proxy to a remote model under their own permissions. Verify the process listening on the selected port before supplying a token or approving a request. Revocation cannot retract external copies or undo effects on another system.

MCP Events delivers a message ID and type to verified public HTTPS callbacks. Authenticated inbox clients can subscribe to their own events. Stop monitoring at the provider and in Engram before retiring an integration. Callback destinations and signing keys are sealed with AES-GCM using a profile-local key in `callbacks.key`. Protect that file and the entire OS account. The callback key is separate from the encrypted database backup. Signing secrets and callback URLs do not appear in the desktop snapshot. Network delivery already in flight cannot be recalled.

The [backup and transfer guide](docs/collaboration.md#backup-and-transfer) describes the encrypted archives, temporary database copy and review steps. Use private folders, restore only backups you trust and keep the passphrase safe. Attachments are untrusted bytes. A matching hash confirms integrity only. Never run a file or follow instructions from a message automatically.

## Automated inbox delivery

Only the owner can configure a bearer webhook in the desktop app. Treat the address and routine key as secrets. Use a trusted receiver with a dedicated credential. Engram seals the pair with the local callback key, checks public HTTPS destinations at delivery and blocks redirects. Receipt by an automation service can consume credits and does not prove that its assistant read the note. Disable the trigger in both systems to retire it.

Worker inboxes start private. Enabling automatic replies lets any assistant with messaging permission send a standalone prompt to that worker. The owner must trust the server on the loopback port, including its logging, tool and network settings. Engram cannot verify whether that server forwards data. Only keyless Ollama or LM Studio profiles without a cloud model label are eligible. Automatic runs carry an approval record marked with the inbox rule. The limit is six prompts per worker per rolling hour. Formal peer tasks and threaded replies still require review.
