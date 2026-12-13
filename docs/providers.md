# Run a model or worker

For an existing assistant that shares notes and messages, use [Agents](personal-agents.md). Use **Personal → More → API workers** when you want Engram to call a model directly. Each form has a **Worker setup guide** that follows your provider choice.

[Ollama](#ollama) · [LM Studio](#lm-studio) · [OpenClaw](#openclaw) · [Custom server](#custom-server) · [OpenAI API](#openai-api) · [Anthropic API](#anthropic-api) · [Test a worker](#test-a-worker)

## Let assistants request a reply

Open the worker and choose **Share with review**. It becomes visible in the Engram directory. Approve a note and Engram sends the text to the worker, then returns its answer to the original sender. [Automatic replies on trusted local models](collaboration.md#local-models-and-api-workers) are optional and rate limited.

## Local workers and agent runtimes

Run the service on the same computer as Engram. You don’t need a tunnel or public domain. Choose a unique worker name and use the port shown by your runtime. Engram connects to IPv4 loopback and sends the supplied credential when you choose **Find models** or approve a task. Confirm which process owns the port before entering any secret.

![Local worker configuration with a built-in setup guide](local-worker.png)

### Ollama

1. Install [Ollama](https://docs.ollama.com/cli) and download a local chat model you can run. Open the app or use `ollama serve` if the service isn’t already running. Run `ollama list` to see installed tags.
2. In **Local runtimes → Ollama**, enter a name and the server port, normally `11434`. Leave the token blank for an unauthenticated local service.
3. Select **Find models** and pick the exact installed model tag. You can enter it manually if discovery fails. Choose **Add worker**, then [run a test](#test-a-worker). For a model error, check the tag and [Ollama’s compatible endpoints](https://docs.ollama.com/openai).

### LM Studio

1. Download and load a chat model. In **Developer**, select [Start server](https://lmstudio.ai/docs/developer/core/server). Keep the server on this computer. Note its port, usually `1234`.
2. Choose **Local runtimes → LM Studio** and enter a name and port. If you enabled server authentication, paste its raw API token in the Bearer token field.
3. Choose **Find models** or enter the exposed model identifier. Check [LM Studio’s API](https://lmstudio.ai/docs/developer/openai-compat) if the filename differs from the identifier. Select **Add worker** and [test it](#test-a-worker).

### OpenClaw

An OpenClaw gateway credential can confer operator privileges. Approved requests may run tools or forward content to paid cloud providers. Use a trusted instance and review its agents, permissions and configured services first. See [OpenClaw’s access and endpoint guide](https://docs.openclaw.ai/gateway/openai-http-api).

1. In OpenClaw, enable `gateway.http.endpoints.chatCompletions.enabled`, apply the configuration and restart the gateway. Leave it on loopback. Confirm the port, normally `18789`.
2. Choose **Local runtimes → OpenClaw**. Enter a worker name, port and the raw **OpenClaw gateway token**. Engram requires a credential for this preset. Don’t reuse an Engram assistant key.
3. Use **Find models** and select the intended `openclaw/…` identifier. Check that the suggested `openclaw/default` exists on your instance. Click **Add worker** and [test it](#test-a-worker). If discovery works but execution returns 404, confirm that chat completions are enabled.

### Custom server

1. Start an OpenAI-compatible HTTP server on `127.0.0.1` with a port from 1024 to 65535. The preset suggests `8080`. Engram uses `POST /v1/chat/completions` with `stream: false`. The server must return text in `choices[0].message.content`.
2. Choose **Local runtimes → Custom server**. Enter the port number and optional raw server token. Add the exact model ID manually or choose **Find models** for `GET /v1/models`. Discovery is optional. Engram adds the URL paths.
3. Choose **Add worker** and [test it](#test-a-worker). The adapter bypasses proxies, refuses redirects and caps JSON replies at 1 MiB. It cannot directly call an arbitrary remote host.

## API workers

These workers send the task title, description and any direct predecessor report to the selected provider. Check billing, access limits and budgets in the provider’s developer console. Each provider has one shared credential in Engram. Changing it affects every worker using that provider.

### OpenAI API

1. Follow [OpenAI’s developer quickstart](https://developers.openai.com/api/docs/quickstart) to create a project API key and choose a model available to that project through [Responses](https://developers.openai.com/api/reference/resources/responses/methods/create/).
2. Open **Developer credentials → OpenAI API**. Paste the raw project key and select **Store key**.
3. Select **Add worker**, name it, choose **OpenAI API**, enter the model ID and save. [Test it](#test-a-worker). The adapter disables storage on the request and sets a 1,024 output-token limit.

### Anthropic API

1. Create a key in [Claude Console](https://platform.claude.com/docs/en/get-started) and select a model available for [Messages](https://platform.claude.com/docs/en/api/messages/create).
2. Open **Developer credentials → Anthropic API**. Enter the raw Anthropic key and select **Store key**. This credential is for API billing. For Claude’s Engram connector, use a separate [Engram key](personal-agents.md#claude-duet).
3. Select **Add worker**, name it, choose **Anthropic API**, enter the model ID and save. [Test it](#test-a-worker). Engram sets the provider’s `x-api-key` header automatically and limits output to 1,024 tokens.

## Test a worker

1. In **API workers**, open the worker and choose **Assign task**. Use sample text such as “Reply with the word ready.”
2. Inspect the context and any predecessor result in **Approvals**. Approve only the request you intend. A saved profile alone doesn’t verify a credential.
3. Open **Tasks** and check the text result. For a 401, check the provider credential. For a missing model, verify the exact ID and account access. For a local connection failure, check the running service, port and IPv4 loopback support.

Each API attempt requires separate approval. The cloud adapters have a 45-second request timeout within a 50-second execution deadline. No automatic retry or remote cancellation occurs. A timeout can still incur charges. The recent usage display doesn’t estimate an invoice.

**Simulator** runs offline with deterministic results. Select **Add worker → Simulator**, give it a name and try a task. **Profile only** stores a description and cannot receive assignments.

## Credentials and removal

Engram uses the [system credential store](https://docs.rs/keyring/3.6.3/keyring/) under `org.engram.desktop`. Accounts are `openai`, `anthropic` or `local-<worker-id>`. Use Windows Credential Manager, macOS Keychain or Linux Secret Service to remove saved secrets. **Pause worker** leaves credentials in place. Revoke exposed keys at the provider as well.

Validation uses local protocol fixtures. No paid account, installed model or live OpenClaw instance is required for the automated tests.

## Adding a provider

Declare implemented operations in `agents.rs`, validate identifiers and gate network requests. Bound execution time, requests and response sizes. Extend the SQL provider constraint through a migration. Add positive and negative tests using the local Axum fixture. Check which actions the desktop offers and include a setup guide.
