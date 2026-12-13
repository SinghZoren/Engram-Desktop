# Security

This developer preview has not been independently audited. Use synthetic or low-sensitivity data while evaluating it. Report vulnerabilities privately through the repository's Security tab if private reports are enabled. Otherwise ask a maintainer for a private channel before disclosing details. Never include real credentials or personal records in a public issue. Include an affected version, platform, impact and a minimal synthetic reproduction.

## Local trust boundary

The signed IPC protocol uses HMAC-SHA256, fresh nonces on both sides, direction-separated proofs and a session rotated at every daemon launch. It authenticates local frames without encrypting them. Windows uses a random named pipe rejecting remote clients. Unix uses a socket in a private directory. Requests have size and handshake limits. The session files are ephemeral authentication material. Keep the data directory private and never copy it to a public or shared location.

The OS account is trusted. A program running with the same file access can read local state, including owner session material. A separate MCP role limits the bridge's supported operations, but it is not an OS sandbox for an untrusted application. Legacy engram-mcp clients share one role. The separate gateway verifies individual identities for each operation. Both listeners are opt-in. There is no remote management listener.

SQLite records and revision history are plaintext. Use OS disk encryption and protect backups. Memory deletion removes the live record, associated revisions and stored approval summaries. It cannot guarantee forensic erasure of prior database pages, backups or past exports.

## Permissions and external data

Only the owner can approve tasks, verify proposals, configure providers and enable startup. Paid calls require explicit approval per attempt. API keys are held in the OS keyring. Never paste secrets into task descriptions, notes or memories. Audit records include operation names, decisions and IDs. Logs avoid provider response bodies and credentials. The native GPUI view displays untrusted values as text. It never executes HTML or follows links from assistant messages. Agents with messaging permission can send notes to other assistants in this workspace. Engram exposes no filesystem, terminal or deployment tools to them.

Do not run development builds with untrusted local web servers. The native desktop embeds its interface assets and uses typed commands to communicate with Core. Obtain the five executables from a trusted source and keep their directory protected against replacement.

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
