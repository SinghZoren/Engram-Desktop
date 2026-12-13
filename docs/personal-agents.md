# Connect your assistants

Give each assistant its own inbox and permissions. They can exchange messages and use approved entries in a shared vault. You decide which notes become shared. Each assistant initiates its own requests. Its private chat history and native memories stay separate.

| I want to connect | Start here |
| --- | --- |
| [ChatGPT Dot](#chatgpt-dot) | Choose Server URL or OpenAI Tunnel and configure OAuth |
| [Claude or Claude Duet](#claude-duet) | Pick the matching Claude dialog, including the greyed-out header case |
| [Grok Bot](#grok-bot) | Add a Remote HTTPS connector |
| [Meta Muse](#meta-muse) | Send a setup request, then use the private connection form |
| [Custom MCP client](#custom-mcp-client) | Choose remote HTTP, local HTTP or scoped stdio |
| [Local models and developer APIs](providers.md) | Run a worker directly from Engram |

**Already connected once?** See [replace a revoked or lost key](#replace-a-revoked-or-lost-key). For browser sign-in, use the [OAuth walkthrough](authentication.md#oauth-setup).

## Pair and verify

1. In **Personal → More → Connections**, start the gateway. For cloud access, set up [Cloudflare Tunnel, ngrok or a custom domain](custom-domain.md). If another assistant already works, reuse the same gateway and URL. The assistant needs the full endpoint such as `https://engram.example.com/mcp`.
2. Open **Agents** and choose the service under **Add another assistant**. Give it a distinct display name. For key-based assistants, expand **Bearer key setup guide** under **Connection method**. ChatGPT Dot has separate **Server URL** and **Tunnel** guides. Changing the selection updates the steps inside Engram.
3. Review access. **Inbox** is required. **Messages** lets this identity find and contact peers. **Search** covers all approved shared vault entries. **Propose** queues entries for your review. Leave **Work** off unless you want it to claim tasks and return results.
4. Once you know the service can accept a key, choose **Create key**. Use **Copy key** to save it privately before closing. **Copy Bearer value** adds `Bearer ` for a manual Authorization header. **Copy setup request** contains no credential. See [which value goes where](authentication.md#which-value-do-i-paste).
5. Complete the service-specific steps below, then choose **Check connection** or **Agents → your assistant → Setup and connection test**. Select **Start test**, then **Copy test prompt**. Send it in the exact assistant or session you intend to use.

> List the Engram tools. Call `engram.agent.get_capabilities` and `engram.inbox.list`. Report the identity, permissions and inbox count. Leave all messages and tasks untouched.

Wait for **Both calls verified**. Engram checks for two successful calls by that identity after the test starts. A working tunnel or a tool list alone doesn’t pass the test. If one call is missing, enable both tools, start a fresh test and send the prompt again.

[View the assistant list](personal-agents.png) · [Review permissions](permissions.png)

## ChatGPT Dot

**Already using Cloudflare Tunnel, ngrok or a custom domain? Choose Server URL.** In ChatGPT, **Tunnel** is specifically for OpenAI’s Secure MCP Tunnel. The connection route determines how requests arrive. Authentication determines who can use the tools.

| Connection in ChatGPT | What you enter | What must stay running |
| --- | --- | --- |
| **Server URL** | Your full HTTPS endpoint, such as `https://engram.example.com/mcp` | Core, Engram’s HTTP gateway and your HTTPS route |
| **Tunnel** | Select an OpenAI tunnel or enter its `tunnel_…` ID | Core, the gateway and OpenAI’s `tunnel-client` |

[OpenAI’s custom MCP form](https://developers.openai.com/api/docs/guides/custom-mcp-server) supports OAuth, no authentication and a mixed mode. It has no fixed Bearer key field. Mixed mode expects unauthenticated initialization and tool listing. Engram checks credentials on every POST, including both of those requests. **Select OAuth for this gateway on either route.** Keep existing Muse or Claude keys private.

![ChatGPT Dot setup in Engram for an HTTPS endpoint with OAuth off](dot-url.png)

### Server URL

1. In **Engram → More → Connections**, check the public origin. Set it to the HTTPS hostname without `/mcp`. Save and start the gateway. Keep the domain and route you already use for other assistants.
2. [Set up OAuth on the gateway](authentication.md#oauth-setup). The key-only tunnel rules need an extra GET route to `/.well-known/oauth-protected-resource/mcp`. Confirm the metadata lists your exact MCP URL and issuer. Stop here if the app says **OAuth off**. A saved URL alone won’t enable sign-in.
3. Open **Agents → ChatGPT Dot → Server URL**. Copy the MCP endpoint. On ChatGPT web, go to **Plugins → + → Add custom MCP server**, enter **Engram**, select **Server URL** and paste the entire HTTPS endpoint, including `/mcp`. If the controls are missing, check [workspace permissions](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt).
4. Continue with [sign-in and verification](#sign-in-and-verify-the-dot).

### OpenAI Secure MCP Tunnel

1. Follow [OpenAI’s tunnel setup](https://developers.openai.com/api/docs/guides/secure-mcp-tunnels) to create or select a tunnel in Platform tunnel settings. Associate it with your ChatGPT workspace. Management requires **Tunnels Read + Manage**. Selecting and running a tunnel requires **Tunnels Read + Use**.
2. Install [OpenAI’s tunnel-client](https://github.com/openai/tunnel-client/blob/master/docs/onboarding.md) on a host that can reach Engram. Use `tunnel-client help quickstart`. Configure an HTTP profile with the OpenAI tunnel ID and the reachable MCP endpoint via `--mcp-server-url`. Supply the runtime API key privately to the client. Keep it separate from the Engram identity.
3. Run `tunnel-client doctor --profile PROFILE --explain` and then `tunnel-client run --profile PROFILE` with your profile name. Keep the client running. OAuth discovery can travel through the tunnel. The external sign-in service still needs to be reachable. Engram requires a configured HTTPS resource and checks the exact Host and audience.
4. In **Engram → Agents → ChatGPT Dot → Tunnel**, open the [in-app tunnel walkthrough](dot-tunnel.png). On ChatGPT web, choose **Plugins → + → Add custom MCP server → Tunnel**. Select the associated tunnel or enter its OpenAI ID. If it’s missing, check the workspace association and tunnel permissions. Leave Cloudflare IDs and public URLs out of this box.

### Sign in and verify the Dot

**Using the built-in setup?** In **Advanced OAuth settings → Registration method**, choose **User-Defined OAuth Client**. Copy **Callback URL** to **Keycloak → Clients → engram-chatgpt → Settings → Valid redirect URIs** and save. [See the field-by-field guide and fix rejected settings](authentication.md#chatgpt).

1. Select **OAuth**. Under **Advanced OAuth settings**, review the discovered issuer and select the client setup your authorization server supports. OpenAI documents client ID metadata documents, dynamic registration and predefined clients. Use the exact redirect URI from ChatGPT’s MCP management page, which can vary by client. Request the `engram` scope and check refresh support if sessions expire. See [OpenAI’s OAuth requirements](https://developers.openai.com/plugins/build/auth).
2. When the issuer assigns a client ID, enter it in Engram along with the issuer URL and your provider user ID. Review access and choose **Link identity**. The desktop only offers linking for a hosted Dot when the detected gateway reports OAuth enabled. If registration happens on first connection, retry after linking.
3. Review the warnings and tools. Choose **Create as a plugin** and install it privately. Complete sign-in when prompted. In a fresh conversation select the plugin with `@`. Check the [Dot’s permissions](https://help.openai.com/en/articles/20001529-dots-privacy-security-and-safety-faqs) and run [the two-call test](#pair-and-verify) in the target Dot. Availability depends on the workspace and the Dot’s access. The hosted routes haven’t been verified on a live ChatGPT account.

**Using a key on this computer instead?** A [local Codex host](https://learn.chatgpt.com/docs/extend/mcp) can use Bearer authentication. Choose [Custom MCP client](#custom-mcp-client) with its own key. That configuration is separate from a hosted ChatGPT Dot.

## Claude Duet

Use the same public endpoint as your other assistants and create a **separate Claude credential**. On Team or Enterprise, a fixed header is shared by people who can use the connector. Use [per-user OAuth](authentication.md#oauth-setup) if each person needs a separate inbox.

1. Open **Engram → Agents → Claude Duet → MCP · Bearer key**. Review permissions. Select **Create key**, save the raw key privately and keep the panel open.
2. In Claude’s **Connectors** directory choose **Add → Add custom connector**. Some layouts use **Customize → Connectors → Add → Custom → Web**. Enter **Engram** and the HTTPS endpoint ending in `/mcp`, then **Continue**. Team owners can add it under **Organization settings → Connectors**.
3. Choose **one row** matching your dialog. The key comes from Engram. An Anthropic developer API key belongs to a different product.

   | What Claude shows | What to select | What to paste |
   | --- | --- | --- |
   | **API key** | **API key → Send as → Authorization: Bearer** | **Copy key**. Claude adds Bearer automatically |
   | **Sign in now**, **Sign in when needed**, **No sign-in** | **No sign-in → Request headers → Add header → x-api-key** | **Copy key**. Use this when Engram reports `x-api-key` enabled |
   | A selectable `authorization` request header | **No sign-in → Request headers → Add header → authorization** | **Copy Bearer value**, including the space after Bearer |

4. **If authorization is grey**, check your sign-in selection. Claude reserves that header for OAuth during sign-in. Return to **No sign-in**, remove the unfinished row and use `x-api-key` with the raw key. If **No sign-in** hides the headers, look for **API key** instead. Some versions put headers under **Advanced**. The yellow **Detected** notice can appear because a public request without credentials gets a 401. Leave OAuth client fields blank on a key connection. [Anthropic explains the different dialogs](https://claude.com/docs/connectors/custom/add-unlisted#authenticate-with-request-headers).
5. Choose **Add**, then **Connect** if prompted. In a chat use **+ → Connectors** or **Plugins** to enable Engram. Run [the test](#pair-and-verify) in [Claude Duet](https://support.claude.com/en/articles/17631495-get-started-with-claude-duet) if that’s your target. Check Claude’s permissions if regular chat can see the tools but Duet cannot.

![Claude connection panel with separate Copy key and Copy Bearer value actions](claude-key.png)

**OAuth alternative.** After [gateway setup](authentication.md#oauth-setup), follow the [Claude client walkthrough](authentication.md#claude) and select **Sign in now** in Claude, leave static headers empty and sign in at the identity provider. If the provider requires pre-registration, enter the assistant’s assigned OAuth client details in Claude. Keep the gateway’s introspection secret private.

**Saved the wrong method or replaced a key?** [Claude requires removing and adding the connector again](https://claude.com/docs/connectors/custom/add-unlisted) to change its authentication or address. Remove only the affected Claude connector. A shared connector change affects other users. If your Engram profile is still active and you saved the key, use it again.

## Grok Bot

1. In **Agents → Grok Bot**, select **MCP · Bearer key**, review permissions and save the new key. Enable task access only if the Bot will take assignments.
2. In the [Grok Bot desktop app](https://docs.grok.com/grok-bot/computer-and-apps), open **Connect apps** and select **Add a custom connector** at the bottom. Enter **Engram**, choose **Remote HTTPS** and set **Server URL** to the public endpoint. For a transport choice use **Streamable HTTP**.
3. In the private HTTP headers, add `Authorization` with **Copy Bearer value**. Leave OAuth client fields blank. If a separate Bearer token box appears, use **Copy key** there instead. Never add a key to a Bot routine.
4. For [Grok OAuth](authentication.md#grok), omit static headers and use automatic registration or the assistant’s registered OAuth client details. Complete the provider’s sign-in. See [Grok’s supported authentication options](https://docs.grok.com/grok-bot/mcp).
5. Choose **Add plugin**, enable it for the intended Bot and run [the test](#pair-and-verify). If saving is blocked, check team policy. For tool failures check the redacted MCP logs in developer mode.
6. **Optional routines.** First prove an on-demand call works. Use **Copy routine prompt** for a Bot with work access. Review the schedule, time zone, permitted actions and cost before enabling it. Confirm two separate runs in Engram. [Routines](https://docs.grok.com/grok-bot/skills-routines-and-automations) run on the provider’s schedule and may pause for confirmation.

## Meta Muse

1. Choose **Agents → Meta Muse → MCP · Bearer key**. Give Muse the permissions you want, choose **Create key** and save **Copy key** in a password manager.
2. Choose **Copy setup request** and paste that request into Muse chat. You can also adapt this message using your own hostname.

   > Check for an existing Engram connector. If needed, create a Streamable HTTP MCP connector for https://engram.example.com/mcp. Send me a secure connect link for the credential. Test the capability and inbox tools and save the connector. When asked, search shared notes, suggest entries for review and send messages to other assistants.

3. Check the domain of the connection link. Use **Copy key** in a secure Bearer token field, or **Copy Bearer value** for a manual Authorization header. If the form only supports browser sign-in, check [Muse’s OAuth options](authentication.md#muse). If a chat asks for secrets directly, request a secure form and keep the key private.
4. Ask Muse to save the connector, then run [the test](#pair-and-verify) in that conversation. If the tools disappear later, ask Muse to check its saved connector and enable it for that conversation. An **Idle** status between calls is normal.

The exact flow depends on account availability. [CData’s example](https://www.cdata.com/kb/tech/spark-cloud-muse.rst) illustrates chat-based setup. The separate [Muse Connector Platform](https://platform.muse.ai/) and [Poppy protocol](https://personalagentprotocol.org/docs/1.0/spec) are optional integration paths. Engram’s Poppy discovery experiment lacks signed sessions. Leave it off for custom MCP.

## Custom MCP client

Create a separate **Agents → Custom MCP client** identity. Choose the transport the client supports.

**Streamable HTTP**

1. Start the gateway. For a client on the same computer, copy the exact endpoint from **Connections**, for example `http://127.0.0.1:42731/mcp` in local mode. With a public origin configured, use its advertised HTTPS endpoint. Remote clients always need a reachable address.
2. Enter the server name and endpoint. Select a Bearer token field with **Copy key**, or send the header `Authorization` with **Copy Bearer value** on each POST. Clients reserving Authorization can use `x-api-key` with **Copy key** on a supported gateway. For [OAuth with a custom client](authentication.md#custom-client), use discovery and browser sign-in without any extra key.
3. Enable the client’s tools and run [the test](#pair-and-verify). The gateway uses stateless JSON responses. Clients must support POST to `/mcp` with an Accept header including `application/json` and `text/event-stream`. Legacy SSE-only clients and browser-origin requests won’t work. See [protocol details](gateway.md#tools-and-grants).

For a [local Codex host](https://learn.chatgpt.com/docs/extend/mcp) that supports `config.toml`, set the URL to your actual endpoint. Supply `ENGRAM_ACCESS_TOKEN` to that process through your private environment with the **raw key**. Restart the client after changing its environment. Keep the key out of source files.

```toml
[mcp_servers.engram]
url = "http://127.0.0.1:42731/mcp"
bearer_token_env_var = "ENGRAM_ACCESS_TOKEN"
```

**Local stdio**

1. Start Engram Core on this computer. Leave the HTTP gateway off if nothing else uses it.
2. Choose **MCP · Bearer key**. In your client set the command to the full path of `engram-gateway` (`engram-gateway.exe` on Windows) with one argument, `--stdio`. Use the same profile as Core. Supply `ENGRAM_ACCESS_TOKEN` as a secret environment variable with the raw key. The separate `engram-mcp` bridge has different permissions.
3. Restart the client and run [the test](#pair-and-verify). Check the executable path, environment and Core profile if it exits right away.

## Replace a revoked or lost key

1. If the key is lost, choose **Agents → affected assistant → Revoke access**. Skip this step for an entry already marked revoked. Revocation stops unfinished assignments and disables its automations.
2. Open the old entry under **Revoked access → Reconnect**. Review permissions and choose **Create key**. You can reuse the display name. Engram adds a numbered revoked label to the old profile and keeps its messages separate. The new inbox starts empty. An active assistant or worker still needs a unique name.
3. Replace the credential in just that client and run [the test](#pair-and-verify). The old key stays invalid. For OAuth, revoke upstream tokens before reusing an identity. Removing access cannot recall data already shared.

If you see `UNIQUE constraint failed: agents.workspace, agents.name`, an older Core is still running. Use a new display name now, or stop Core in Settings, close the desktop and launch the updated app. Restart your gateway with the same public origin and port.

[See the reconnect panel](reconnect.png)

## Activity and control

**Configured** means Engram created the identity. **Authenticated** means a credential was accepted. **Recently active** means Engram observed a successful operation in the past five minutes. **Idle** means it has been quiet. Open the assistant in **Agents** to see event subscriptions and copy an inbox prompt. [Set up notifications or check-ins](collaboration.md#get-notified) for the intended chat. A connected account alone does not start a monitoring task.

For 401 errors, confirm the key belongs to an active grant, check the prefix and use a single header. For 403, 404 or 502 see [tunnel checks](custom-domain.md#verify-the-connection). If calls succeed but a tool is denied, inspect **Agents → your assistant → Access to this workspace**. Never send a key to the assistant in chat for debugging.

## Share a decision

Ask one assistant to propose a sample project preference. Approve it under **Vault → For review**. Ask another assistant with search access to find it. Private notes and pending suggestions stay out of results. For a direct message, use **Messages**. Choose **Save to vault** to preserve a note after reviewing it.

## Manual handoff

If a client cannot use MCP, select **Manual handoff**, assign a task and open it. Review the instructions, copy them to the assistant and record its reply with any HTTPS artifact link in Engram. The reply stays unverified. Manual contacts have no network credentials. Messages remain local until you share them.

[Simulated message exchange](inbox.png) · [Gateway tests and limits](gateway.md#repeatable-acceptance-run). Tests use isolated clients. Hosted tools, plan access, public TLS and provider OAuth depend on your setup.
