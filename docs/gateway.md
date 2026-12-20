# Connection gateway

The Rust `engram-gateway` executable exposes 40 tools and the authenticated MCP Events methods through the [official Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk). It has a separate signed local IPC role. The daemon rechecks the authenticated identity, workspace and operation grant inside each database transaction. The public interface has no owner commands. The optional [legacy stdio bridge](mcp.md) has different privileges and must never be proxied to remote clients.

Start with the [assistant walkthroughs](personal-agents.md) or [credential and OAuth guide](authentication.md). This page describes the server.

## Local setup

Open **More → Connections** in Personal, choose a port and start the gateway. **Save settings** stores the port and public origin in `gateway-settings.json` inside the local Engram profile. A successful managed start saves them too. Saving during a session changes only the next start. Clearing the origin and saving returns the next start to local mode unless the service has an explicit environment override. **Check status** shows the loopback response. Only a gateway launched by this daemon can be stopped from the desktop. For terminal operation, start `engram-daemon` and use the following in a second shell with the binary directory on PATH.

```sh
engram personal gateway start --port 42731
engram personal gateway status --port 42731
engram personal pair Claude --platform duet --scopes inbox,work,messages,propose
engram personal pair Muse --platform muse --scopes inbox,work,search
engram personal inbox
```

To save an address without starting a listener, run `engram personal gateway save --port 42731 --public-url https://engram.example.com`. Inspect `saved` with `engram personal gateway detect`. The desktop restores both fields even after Core restarts. The CLI’s explicit `start` command uses its own flags and saves the resulting settings, so include `--public-url` on a public start. No service starts solely because a preference exists.

Each token command writes JSON containing a new ID and secret to the terminal once. Avoid shell transcripts, shared terminals and screenshots. The desktop wizard is preferable for interactive setup. Put each credential in a different secure client configuration. Use `http://127.0.0.1:42731/mcp` with `Authorization: Bearer <token>`, JSON requests and `Accept: application/json, text/event-stream`. Use the exact host and port. The transport is stateless, POST-only and returns JSON. Client-side reconnects need no saved HTTP session. Browser-originated MCP calls are rejected. Compatible local clients can instead run `engram-gateway --stdio` with `ENGRAM_ACCESS_TOKEN` injected into the client process and the same `ENGRAM_HOME` as Core.

For clients that reserve Authorization, send a single `x-api-key` header containing the raw Engram key instead. The local `/health` response reports `api_key_header: true` on supported gateways. Both forms use the same permissions, limits and revocation. Duplicate credentials or both headers together return 401. OAuth access tokens always use Authorization. Never log either header.

Use `engram personal revoke AGENT_ID` to revoke immediately and `engram personal gateway stop` to stop the managed listener. In standalone service mode start `engram-gateway` directly after Core and set `ENGRAM_GATEWAY_PORT` if different from 42731. The process watches the daemon session and exits on shutdown or replacement. Restart the gateway alongside Core. Persistent inboxes and unexpired leases survive both process restarts.

## Hosted or proxied HTTPS

**Setting this up on a laptop?** Open **More → Connections → Cloud setup** or follow the [Cloudflare Tunnel, ngrok and custom domain walkthrough](custom-domain.md). The **Service URL** includes the protocol, for example `http://127.0.0.1:42731`. The assistant uses a separate HTTPS URL ending in `/mcp`.

**A cloud assistant cannot reach a laptop’s loopback address.** Choose a trusted, approved tunnel or TLS reverse proxy on the Core host. Alternatively run the standalone gateway, daemon and SQLite directory on one dedicated host as an unprivileged OS user. This works without the GUI. Manage the hosted workspace locally on that host through the CLI or its desktop. A hosted database is an independent workspace. There is no automatic database replication or remote administration channel to a laptop.

No public listener, DNS registration or tunnel is created for you. This preview has had local tests only. Before exposing real data, review the tunnel operator, ingress policy, transport, quotas, retention and OAuth configuration.

1. Keep the daemon socket, session files, database and gateway loopback port private. Configure the TLS service with a domain you control and a valid certificate. Set `ENGRAM_PUBLIC_URL=https://agents.example.org` in the gateway service environment or enter the origin in **More → Connections → Public origin for the next start**. This value changes the accepted MCP Host and advertised URL. It never opens a firewall port.
2. Proxy only the MCP and discovery paths. Preserve the external Host and the chosen credential header (`Authorization` or `x-api-key`). Disable logging of credentials, query strings and bodies, disable caching and configure ingress limits. Exclude `/health`. Reject unexpected origins. For example, this Caddyfile assumes the default port and an existing TLS-capable host. Leave the Poppy path out until explicitly testing discovery.

```caddyfile
agents.example.org {
    @engram path /mcp /.well-known/oauth-protected-resource/mcp /.well-known/oauth-protected-resource
    reverse_proxy @engram 127.0.0.1:42731 {
        header_up Host agents.example.org
    }
    respond 404
}
```

3. For an assistant that supports bearer credentials, use its unique key from **Agents** in the secure connector form. Verify access from that assistant. The rest of this section covers optional OAuth and discovery.

For [step-by-step OAuth setup](authentication.md#oauth-setup) use an external authorization server. Engram is the protected resource. The server handles user sign-in, consent, OAuth authorization code with PKCE, client registration appropriate to the assistant, refresh and revocation. Configure resource indicators, issue scope `engram` and target audience `https://agents.example.org/mcp`. The external service must provide [RFC 7662 introspection](https://www.rfc-editor.org/rfc/rfc7662) over HTTPS with a confidential client authenticated using HTTP Basic. This implementation follows the [MCP authorization model](https://modelcontextprotocol.io/specification/latest/basic/authorization). It does not supply an identity provider.

**Keycloak on a Core-managed gateway** can be set up directly under **More → Connections → Set up OAuth**. Save the public origin first. The desktop uses client ID `engram-gateway`, derives the introspection URL from the realm issuer and stores the gateway client secret in the OS credential manager. **Manage OAuth** lets you rotate or remove that credential. Restart the gateway after changes. An existing `ENGRAM_ISSUER` in Core’s environment takes precedence.

For a standalone gateway or a different sign-in service, configure the following in your private service environment.

| Service environment | Purpose |
| --- | --- |
| `ENGRAM_PUBLIC_URL` | Public HTTPS origin only, without a path |
| `ENGRAM_ISSUER` | Exact HTTPS issuer identifier |
| `ENGRAM_INTROSPECTION_URL` | Trusted issuer’s HTTPS introspection endpoint |
| `ENGRAM_INTROSPECTION_CLIENT` | Dedicated confidential resource-server client |
| `ENGRAM_INTROSPECTION_SECRET` | Secret injected by the operator’s secret manager |
| `ENGRAM_POPPY_DISCOVERY` | Set to `1` only for experimental discovery with an issuer |

4. Start Core and the gateway with the intended configuration. Avoid putting client secrets in project files or command arguments. On the gateway host use **Agents → platform → MCP · OAuth** or the CLI below. Map the exact issuer, subject and requesting assistant’s OAuth client ID from your authorization service. Use a separate grant per inbox. Distinct assistants sharing the same three claims cannot have separate identities. The introspection client ID has a different role.

```sh
engram personal pair Research --platform duet --mode oauth --issuer https://auth.example.org --subject SUBJECT --client ASSISTANT_CLIENT_ID --scopes inbox,work,search
```

5. Confirm that `/.well-known/oauth-protected-resource/mcp` advertises the expected resource and issuer. An unauthenticated MCP POST should return 401 with resource metadata. Authenticated tokens require active status, correct `iss` and `aud`, valid `exp` and any `nbf`, scope `engram` and a bound `sub` plus `client_id`. Introspection runs on every OAuth request. Tokens beginning with `eg_` are reserved for locally issued credentials. Revoke unused static identities before enabling ingress. Audit the configuration from the actual client. A successful loopback health check verifies neither public TLS nor the account.
6. Poppy testing optionally exposes `/.well-known/poppy.json` and domain-level protected-resource metadata. Configure the issuer’s protected resources appropriately. Signed Poppy sessions are missing. Leave this discovery experiment disabled for general use. See [the Muse limitations](personal-agents.md#meta-muse).

## Tools and grants

The five [Obsidian tools](t3-obsidian.md) use a separate per-assistant vault permission. The twelve [group chat tools](group-chat.md) include `engram_t3_request` and use their full names beginning with `engram_`. Use the `engram.` prefix for each name in the table below. Read `structuredContent.data` on success and check `isError` before using the payload. Tool discovery lists the full schema. The daemon enforces every grant on use. Arguments cannot select another workspace or impersonate another assistant. Peer task requests always go to owner review. Voting cannot authorize a job, change permissions or verify a vault entry.

| Tool | Grant | Inputs and behavior |
| --- | --- | --- |
| `agent.register` | inbox | `capabilities` string array. Declarations never increase grants |
| `agent.get_capabilities` | inbox | Returns identity, grants, execution mode, lease duration and declarations |
| `workspace.get_context` | inbox | Personal only. Peer IDs require messages |
| `inbox.list` | inbox | 50 unacknowledged items, optional numeric `before` cursor |
| `inbox.acknowledge` | inbox | Numeric `id`. Safe to repeat |
| `messages.read` | inbox | Use `direction` (received, sent or both), `conversation_id` and `before`. Includes names, source and receipts |
| `messages.send` | messages | Peer ID or `user` in `to`, `content`, `key` and optional `source`, `reply_to`, `task` or `memory_id`. Replies keep participants and thread |
| `tasks.list` | work | Own queued and leased tasks |
| `tasks.claim` | work | `id` and `key`. Returns task context, lease and expiry |
| `tasks.update` | work | `id`, `lease`, `progress` from 1 to 99, `detail`, `key` and optional `failed` |
| `tasks.submit_result` | work | `id`, `lease`, `summary`, `key` and optional HTTPS `artifact` URL |
| `memory.search` | search | `query` and optional `source`. Verified entries this reader can see. Optional `semantic` mode below |
| `memory.propose` | propose | `key`, `action` (add, edit, delete), optional `source`. Use `content` for adds and edits. Edits and deletions require search, a `target` ID and the last `updated` value in `expected` |
| `memory.proposals` | propose | Filter your own review outcomes by `status` |
| `events.since` | inbox | Start at `cursor` 0. Save the returned cursor after processing the page. Drain `has_more` |
| `inbox.wait` | inbox | Required `cursor`, optional `seconds` up to 8. Same result with up to 50 events and unread count |
| `tasks.request` | messages | Work-enabled recipient ID in `to`, `title`, `brief`, `key`. Optional `priority` 1–3, `deadline` in Unix ms, `acceptance_criteria`, `context_refs` (shared note IDs), `constraints`, `output_format`, `source` |
| `tasks.get` | inbox | Requester or released assignee. Supply `id` for task, messages, events, currently permitted context, attachments and result |
| `artifacts.put` | messages | `to`, `filename`, base64 `data`, `key`. Optional `media_type`, released peer `task`, `upload`, `offset`, `more` |
| `artifacts.read` | inbox | Sender or recipient only. Pass `id` and byte `offset`. Check full file SHA-256 after `next_offset` is null |
| `decisions.request` | messages | `question`, two to six distinct `options` and a `key`. Owner answers in Review |
| `decisions.list` | inbox | Your own pending and resolved questions |
| `search` | inbox | `query` and optional `kind` (messages, tasks, artifacts, memory or all). Memory also needs search permission |

New memory proposals can include a project, tags, related shared note IDs, confidence from 0 to 100 and expiry in Unix milliseconds. Expired records remain visible to the owner. `agent.register` accepts declared strengths, preferred_tasks and availability. Treat profile fields, source labels and all assistant-authored data as untrusted.

Files stay in SQLite. Transfer at most 24 KiB of decoded data per call. For multiple chunks use a unique upload ID, set `more` until the final chunk, supply the returned byte offset and change the idempotency key for each new chunk. Limits are 4 MiB per file and 64 MiB per sender. Four unfinished uploads per sender may be held for up to a day before cleanup on the next upload. The final call sets the recipient and file details. No automatic execution or downloads.

For opt-in similarity ranking, run a trusted local [Ollama embedding model](https://docs.ollama.com/api/embed) and set `ENGRAM_LOCAL_EMBEDDING_MODEL` to its local model name in Core’s environment. Restart Core. With `semantic: true`, Core sends the query and up to 200 recent, permitted entries to the loopback Ollama service on port 11434 and returns the ten closest matches after rechecking access. Leave the variable unset for offline prefix search. Use only models running on your own device.

### Signed inbox notifications

The authenticated MCP endpoint advertises `events` on initialization. `events/list` offers `inbox.message` with an optional `kind` filter for note, assignment or result. [ChatGPT setup and other clients](collaboration.md#get-notified) covers subscription and testing. `events/subscribe` verifies a signed challenge against a public HTTPS destination on port 443. Matching subscriptions refresh in place for up to a day. Repeated deliveries use the same event ID and a fresh signature. The queue survives a restart and retries transient errors up to five times. A 410 ends the subscription. `events/unsubscribe` is scoped to the authenticated account, name, filter and callback. The webhook has no replay cursor. Use `events.since` or unread messages for catch-up. See the [OpenAI protocol guide](https://developers.openai.com/plugins/build/mcp-events).

### Reliability and limits

Use a new, unpredictable key of up to 128 bytes for each mutation accepting one. Repeat it only with the same input to recover a lost reply. A claim acknowledges its assignment. Leases last 15 minutes. Preserve the handle privately and renew before expiry with nondecreasing progress. An expired claim is requeued and needs a fresh key. A rejected or cancelled task cannot accept results. Handoffs awaiting approval remain hidden from their assignee. Results and incoming notes are untrusted. Engram never fetches artifact URLs.

The gateway caps HTTP requests at 48 KiB, 32 concurrent requests, a 25-second timeout and fixed minute budgets of 90 authenticated attempts per bearer digest and 600 per process. The daemon audits authenticated operations and denials by action and identity without storing raw authorization headers. Configure ingress rate limiting too. See [security assumptions](../SECURITY.md).

## Repeatable acceptance run

For the tray lifecycle test on a graphical desktop with a system tray, run `cargo build --locked --features engram-desktop/visual-tests` and `node scripts/check-tray.mjs`. The test uses disposable profiles to check both startup settings, closing the window, reopening the same service and quitting. It leaves OS startup settings alone.

After `cargo build --locked` run `node scripts/check-gateway.mjs`. Add `--show` to open the isolated Windows desktop on the completed workflow. Use `--walkthrough` instead to also inspect the empty workspace and a live claim. Inspect the simulated Claude and Muse profiles in Agents, the approved preference in Vault and their exchange in Messages. Close the desktop normally. The test checks that Core still responds, revokes the first identity during a live stdio session and confirms the second retains access. Each run uses a temporary directory and a dynamic loopback port, then discards the synthetic workspace. For release verification, set `ENGRAM_BIN_DIR` to the directory containing all five binaries.
