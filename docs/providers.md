# Provider connections

For an existing assistant, use [Agents](personal-agents.md). For direct workers, select **More → API workers → Add worker**. Simulated workers are deterministic and free. External profiles are descriptive only. They cannot be assigned work. No consumer session, browser cookie or personal assistant is imported.

## API workers

Use a new API worker only if you intend to send task context to the provider. Add a provider key in **More → API workers** and enter a model ID that the account can access in **Add worker**. Each provider uses a single credential under the service name `org.engram.desktop` and account `openai` or `anthropic`. Credentials use Windows Credential Manager, macOS Keychain or Linux Secret Service via [keyring](https://docs.rs/keyring/3.6.3/keyring/). Remove a saved key in the system credential manager. No API key is stored in a normal database row. Registering a profile does not contact the provider or prove that its key works.

- OpenAI uses [Responses](https://developers.openai.com/api/reference/resources/responses/methods/create/) with a bearer credential, instructions, structured task text, store disabled and max_output_tokens of 1024.
- Anthropic uses [Messages](https://platform.claude.com/docs/en/api/messages/create) with x-api-key, anthropic-version 2023-06-01, a system instruction, a user message and max_tokens of 1024.

Both workers use fixed HTTPS endpoints, no redirects and a 45-second request timeout within a 50-second execution deadline. The only transmitted user context is the task title, description and any direct predecessor report. A paid reviewer requires separate approval after the first result exists. View the request and predecessor in **Approvals** before deciding. Responses are plain text with reported token counts. No model tools are enabled. Usage totals cover the dashboard's recent task window and cannot estimate an invoice.

Each API attempt requires a fresh approval. There is no automatic retry or remote cancellation. A timeout can still incur charges. The output limit is not a currency budget. Configure provider-side budgets separately. No live credentials or paid calls were used during validation.

## Adding a provider

Declare only implemented operations in agents.rs. Validate identifiers, gate network access and cap requests, replies and execution time. Extend the SQL provider constraint via a migration. Add positive and negative wire tests using the local Axum fixture and verify that the UI excludes unavailable actions. Consumer account access requires a separately documented connector.

## Local workers and agent runtimes

Open **More → API workers**, choose a runtime and enter a unique worker name. Start the service separately. Select **Find models** to query the catalog or enter the model identifier manually. A saved worker is configured. Its first approved task tests actual inference. Local protocol fixtures passed. No installed model was invoked.

![Local worker form](local-worker.png)

| Preset | Default port | What to supply |
| --- | ---: | --- |
| [Ollama](https://docs.ollama.com/openai) | 11434 | Model tag installed on your server |
| [LM Studio](https://lmstudio.ai/docs/developer/openai-compat) | 1234 | Identifier exposed by the running local server |
| [OpenClaw](https://docs.openclaw.ai/gateway/openai-http-api) | 18789 | Enable gateway.http.endpoints.chatCompletions.enabled. Supply openclaw/main or openclaw/&lt;agent-id&gt; and an authorized gateway token |
| Custom | 8080 | Unprivileged port, exact model ID and optional bearer token |

The adapter targets IPv4 loopback. It uses GET /v1/models for discovery and POST /v1/chat/completions for execution. Discovery is optional. The adapter rejects redirects, bypasses proxies and limits replies to 1 MiB. The bearer token is sent to the specified port when you request discovery or approve execution. Trust the listening process first. Tokens are stored under org.engram.desktop with account local-&lt;worker-id&gt;. Remove them in the system credential manager. A paused worker retains its credential.

OpenClaw is an agent gateway. It may run tools or forward prompts to cloud providers. Model calls can incur charges even on loopback. Each dispatch requires explicit review. No model files are downloaded and no service settings are changed automatically.
