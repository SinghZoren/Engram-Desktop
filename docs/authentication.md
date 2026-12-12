# Connect an assistant to Engram

**Already have Engram and Cloudflare Tunnel?** Keep your hostname. You can use a separate key for each assistant that accepts one. For ChatGPT’s hosted plugin, you need one additional service to handle browser sign-in. Start at [OAuth setup](#oauth-setup).

| Assistant | Simplest way to connect | If you want browser sign-in |
| --- | --- | --- |
| ChatGPT Dot | [Server URL + OAuth](personal-agents.md#chatgpt-dot) | [ChatGPT setup](#chatgpt) |
| Claude Duet | [API key or x-api-key](personal-agents.md#claude-duet) | [Claude setup](#claude) |
| Grok Bot | [Authorization header](personal-agents.md#grok-bot) | [Grok setup](#grok) |
| Meta Muse | [Keep your working key](personal-agents.md#meta-muse) | [Check the secure form](#muse) |
| Custom MCP client | [Bearer key or local stdio](personal-agents.md#custom-mcp-client) | [HTTP client setup](#custom-client) |

Local model servers and API workers use [their own credentials](providers.md). They can skip this guide.

## Which value do I paste?

In **Agents**, choose the assistant, check its permissions and select **Create key**. Save **Copy key** in a password manager before leaving the panel. Give the connector the HTTPS endpoint ending in `/mcp` and **one** credential.

| Field in the client | Button in Engram | Example of the value |
| --- | --- | --- |
| Bearer token or API key sent as Bearer | **Copy key** | `eg_…` |
| Request header named `authorization` | **Copy Bearer value** | `Bearer eg_…` |
| Request header named `x-api-key` | **Copy key** | `eg_…` |
| OAuth or Sign in now | Neither | Follow the sign-in link after configuring OAuth |

The examples are placeholders. Never enter the header name in the value box. Send only one authentication header. An `x-api-key` header here carries an **Engram** key, unrelated to any developer account. It works when **Connections** reports `x-api-key` support. Older gateways accept only the Authorization form. Keep keys out of chats, URLs, shell history, screenshots and logs. Clear sensitive clipboard history.

[Claude’s greyed-out authorization option](personal-agents.md#claude-duet) can be confusing. A bare request to Engram deliberately returns 401, so a sign-in suggestion can appear even when OAuth is off. **No sign-in** skips the browser flow. The private header still authenticates the request.

## OAuth in plain language

Cloudflare delivers requests to Engram. A sign-in service such as **Keycloak** opens a browser page where you log in. The assistant receives a short-lived pass to use Engram. Engram checks that pass with Keycloak on every request, finds the linked assistant, then enforces the permissions you chose in **Agents**. Your vault stays on your computer. An assistant can receive the data you let it read.

For one person connecting ChatGPT, you need **one regular user** in Keycloak and **two clients**. A client is a saved entry under **Keycloak → Clients**.

| Entry | What it does | Where its secret goes |
| --- | --- | --- |
| `engram-gateway` | Lets Engram check passes | **Engram → More → Connections → Set up OAuth → Save** |
| `engram-chatgpt` | Lets ChatGPT ask you to sign in | Only ChatGPT’s secure OAuth form, if using a confidential client |

You can use the same regular user for more assistants. Only create another assistant client if you choose OAuth for it. Existing Engram keys keep working. No Engram account is required.

## OAuth setup

**Do these five steps once per gateway.** The desktop walkthrough assumes a Core-managed gateway and [Keycloak](https://www.keycloak.org/securing-apps/mcp-authz-server). For a different service, see [other sign-in services](#other-sign-in-services). Example addresses below use `engram.example.com`. Substitute your own hostname everywhere.

In **Engram → More → Connections**, enter `https://engram.example.com` in **Public origin** and choose **Save settings** if needed. Open **Set up OAuth**. Leave the app open and use a browser for the first four steps.

![Engram’s five-step sign-in setup](oauth-setup.png)

### 1. Sign-in

1. **In your browser**, open your Keycloak admin console. Starting from scratch? One hosted option is [Cloud-IAM](https://console.cloud-iam.com/). Create an account there, choose **+ Create deployment**, review the region, cost and plan, then open the deployment’s Keycloak admin console. Follow [Cloud-IAM’s setup guide](https://documentation.cloud-iam.com/get-started/complete-tutorial.html) for the admin credentials. The host handles your logins and token checks. Self-hosting Keycloak is also possible.
2. **In the Keycloak admin console**, choose the realm assigned to you or create one called `engram`. A realm groups users and apps. Keep `master` for administration. Stay in the same realm for the entire setup.
3. Open **Users → Add user**, enter a username and create the user. Under **Credentials → Set password**, choose a unique password. If it’s temporary, change it on first sign-in. Use this regular user when connecting the assistant. Keep the administrator account separate.
4. Open **Users → your user → Details** and keep the **ID** for later. Then open **Realm settings → Endpoints → OpenID Endpoint Configuration**. In the page of JSON, look for `issuer`, for example `https://login.example.org/realms/engram`. Keep this tab open. [Keycloak administration guide](https://www.keycloak.org/docs/latest/server_admin/index.html)

### 2. Gateway

1. **In Keycloak**, open **Clients → Create client**. Choose **OpenID Connect** and enter exactly `engram-gateway` as the **Client ID**.
2. Turn **Client authentication** on. Turn off **Standard flow**, **Direct access grants** and **Implicit flow**. This client only checks tokens. Leave service account roles off. Save.
3. Open **Clients → engram-gateway → Credentials**. Keep the **Client secret** available for step 5. Only paste it in Engram’s masked field. Leave the assistant’s OAuth form empty for now. [How Keycloak checks tokens](https://www.keycloak.org/securing-apps/oidc-layers)

### 3. Access

**In Keycloak → Client scopes → Create client scope**, enter `engram`. Select **OpenID Connect**, set **Type** to **None** and turn **Include in token scope** on. Save. You will assign this only to the assistant clients you trust.

Under **Client scopes → engram → Mappers**, choose **Configure a new mapper → Audience**. Save the first row below, then choose **Add mapper → By configuration → Audience** for the second. On each mapper enable **Add to access token** and **Add to token introspection** where shown.

| Name | Field | Value |
| --- | --- | --- |
| MCP | Included Custom Audience | `https://engram.example.com/mcp` including the path |
| Gateway | Included Client Audience | Select `engram-gateway` |

These entries identify the [server the pass is for](https://www.keycloak.org/securing-apps/mcp-authz-server) and the [client allowed to check it](https://www.keycloak.org/docs/26.6.4/upgrading/index.html). If your public hostname changes, update the first entry and your assistants’ URLs.

### 4. Tunnel

**In the [Cloudflare dashboard](https://dash.cloudflare.com/)**, open **Networking → Tunnels → your existing tunnel → Routes**. Keep your `^/mcp$` route. Add a second **Published application** route on the same hostname, above the 404 fallback. This lets assistants discover where to sign in.

| Field | Enter |
| --- | --- |
| Hostname | `engram.example.com` |
| Path | `^/\.well-known/oauth-protected-resource/mcp$` |
| Service URL | `http://127.0.0.1:42731` or the exact **Service URL** shown by Engram |
| HTTP Host Header | `engram.example.com` |

Keep `/health` private. If you already have a [route for the whole hostname](custom-domain.md#cloudflare-tunnel), narrow it to these two paths. For ngrok, use the [OAuth policy](engram-ngrok-oauth.json). For a [custom proxy](gateway.md#hosted-or-proxied-https), allow `GET /.well-known/oauth-protected-resource/mcp` and `POST /mcp`.

### 5. Save

1. **In Engram → More → Connections → Set up OAuth → Save**, paste the **issuer** from step 1 or the OpenID configuration page URL. Paste the **engram-gateway client secret** from step 2 in the masked box. Choose **Save sign-in settings**. Engram stores the issuer in the local profile and the secret in your system credential manager.
2. When a brief interruption is OK, choose **Stop gateway** if running, then **Start gateway**. Look for **OAuth enabled**. This means the gateway loaded the settings. You still need to connect and test your assistant.
3. **In a browser**, open `https://engram.example.com/.well-known/oauth-protected-resource/mcp`. You should see `resource` with your full `/mcp` URL and `authorization_servers` with your Keycloak issuer. A 404 usually means the discovery route is missing or the gateway still has OAuth off.

![Where to paste the issuer and gateway secret](oauth-save.png)

## Connect one assistant

Start with the assistant you actually need. The instructions below use **pre-registered clients** so you know exactly which ID to put in Engram. If the assistant only supports automatic registration, check that your service supports its method, then use the client ID it actually assigns. Skip creating a duplicate client. The suggested names below have no effect until registered.

### ChatGPT

1. **ChatGPT web → Plugins → + → Add custom MCP server**. Name it **Engram**. Choose **Server URL** and enter `https://engram.example.com/mcp` for Cloudflare Tunnel, ngrok or your own domain. **Tunnel** takes an [OpenAI Secure MCP Tunnel](personal-agents.md#openai-secure-mcp-tunnel) ID. [ChatGPT’s server options](https://developers.openai.com/api/docs/guides/custom-mcp-server) require **OAuth** for this protected gateway.
2. **In ChatGPT**, select **OAuth → Advanced OAuth settings → Client registration → Registration method → User-Defined OAuth Client**. Click the copy icon beside **Callback URL**. The field may only show part of it. Leave this form open.
3. **In Keycloak**, select your realm and go to **Clients → engram-chatgpt**. If missing, create an **OpenID Connect** client with this name. Enable **Client authentication** and **Standard flow**. Under **Settings → Access settings → Valid redirect URIs**, add the copied Callback URL as its own entry and click **Save**. Under **Advanced** set PKCE to **S256**. Under **Client scopes**, add `engram` as **Default**.
4. **In Engram → Agents → ChatGPT Dot**, [link your regular Keycloak user](#register-and-link) to the client ID `engram-chatgpt`. Keep an existing link if the IDs match. The client represents the app. Your regular user is the person who signs in.
5. **Back in ChatGPT**, use the fields below, review access and choose **Create as a plugin**. Install it and sign in as the linked user when prompted. Select Engram with `@` and [verify access in the intended Dot](personal-agents.md#sign-in-and-verify-the-dot).

| In ChatGPT | What to enter |
| --- | --- |
| OAuth client ID | `engram-chatgpt` or the exact client ID you linked in Engram |
| OAuth client secret | The **Client secret** value under **Keycloak → Clients → engram-chatgpt → Credentials**. The `engram-gateway` secret stays in Engram. |
| Token endpoint auth method | Leave `client_secret_post` selected if your issuer supports it. |
| Default scopes | Keep `engram` checked. Leave **Base scopes** blank for this setup. |
| OAuth endpoints and OpenID Connect | Keep the discovered values if they match your realm and resource. **Resource** must match the public URL including `/mcp`. |

#### ChatGPT connection errors

**Keycloak says “Invalid parameter: redirect_uri”.** Copy **Callback URL** from the current ChatGPT connection again. In the same realm, open **Clients → engram-chatgpt → Settings → Access settings → Valid redirect URIs**. Add the full value and save. Start **Connect** again in ChatGPT. Leave **Web origins**, the gateway client and Cloudflare alone. [Keycloak matches the address exactly](https://www.keycloak.org/docs/latest/server_admin/), including case and trailing slashes. Use no wildcard. [OpenAI may issue a different callback per connection](https://developers.openai.com/plugins/build/auth).

**ChatGPT says “Some app settings were rejected”.** Check **Registration method** first. [Dynamic Client Registration (DCR)](https://developers.openai.com/api/docs/guides/custom-mcp-server) requests a new ID and won’t reuse `engram-chatgpt`. A discovered Registration URL does not guarantee [Keycloak permits automatic registration](https://www.keycloak.org/securing-apps/client-registration). Keep anonymous registration restricted. The CIMD warning does not block **User-Defined OAuth Client**.

If the error persists with your own client selected, try once without a custom icon. Check **Keycloak → Events** for an error at the same time if event logging is enabled. Share only the error name and which screen it appeared on. Never send a secret, token or sign-in URL.

### Claude

For a personal connection, [Claude’s key instructions](personal-agents.md#claude-duet) are simpler. For separate sign-ins, use these steps.

1. **Claude → Connectors → Add → Add custom connector**. Choose **Web** if prompted. Enter **Engram** and your HTTPS MCP address. Choose **Sign in now** and leave request headers empty.
2. Under **OAuth client**, select **Your own OAuth client**. Anthropic [documents this callback](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp) for a pre-registered web connector, `https://claude.ai/api/mcp/auth_callback`. Follow Claude’s current registration screen if it specifies a different one.
3. [Register and link](#register-and-link) `engram-claude`. Give Claude its own ID and, if configured, its client secret. Choose **Add → Connect**, complete sign-in, enable Engram in the target chat and run the test. [Claude’s authentication options](https://claude.com/docs/connectors/custom/add-unlisted)

### Grok

1. In [Grok Bot desktop](https://docs.grok.com/grok-bot/computer-and-apps) open **Connect apps → Add a custom connector**. Choose **Remote HTTPS**, enter the full MCP address and leave custom authentication headers blank.
2. Check the [OAuth options](https://docs.grok.com/grok-bot/mcp). For manual registration use the exact redirect URI Grok provides, then [register and link](#register-and-link) `engram-grok`. Enter its own ID and secret in Grok’s OAuth fields. For automatic registration use the client ID your service assigned.
3. Choose **Add plugin**, sign in and check the tools in that Bot. If you have no supported registration path, use [a dedicated private header](personal-agents.md#grok-bot).

### Muse

**If Muse already works with a key, leave it connected.** For OAuth, ask Muse for a secure setup link and the redirect URI for a custom MCP connector. Share the server URL and intended tools only. Check which registration methods the secure form supports. We have no verified universal Muse callback.

If the form accepts a registered client, [register and link](#register-and-link) `engram-muse` using its exact redirect URI. Put its own details only in the secure form, check the sign-in domain and approve access. For automatic registration, link the assigned ID and retry. If neither option is available, use [the secure key flow](personal-agents.md#meta-muse).

### Custom client

Choose **Streamable HTTP**, your public MCP endpoint and **OAuth**. For manual registration, [register and link](#register-and-link) `engram-custom` using the exact callback in your client’s documentation. A desktop client that cannot protect a secret should use a public client and PKCE. For automatic registration, link the assigned ID. For local stdio use [a key](personal-agents.md#custom-mcp-client).

### Register and link

1. **In Keycloak → Clients → Create client**, choose **OpenID Connect**. Enter the suggested assistant ID above. Enable **Standard flow**. Disable **Implicit flow** and **Direct access grants**. Turn **Client authentication** on if the assistant supports a confidential client with a secret. Leave it off for a public PKCE client. Put the assistant’s exact callback under **Valid redirect URIs**. Avoid wildcards. Save. Under **Advanced**, set the PKCE code challenge method to **S256**.
2. **In Keycloak → Clients → that assistant → Client scopes → Add client scope**, select `engram` and add it as **Default** for that client. If a secret is required, get it from **this assistant’s Credentials** tab. The gateway secret belongs only in Engram.
3. **In Engram → Agents → your assistant**, choose **MCP · OAuth** where shown. Check these fields, review permissions and click **Link identity**.

   | Field | Where to get it |
   | --- | --- |
   | Issuer | Automatically filled from the running gateway where available. Check against the `issuer` from step 1 of setup. |
   | User ID | **Keycloak → Users → your regular user → ID** with standard subject mapping. A custom mapping requires the actual `sub` for this client. |
   | Assistant client ID | **Keycloak → Clients → your assistant → Client ID**. Check the exact value, including case. |

4. **Back in the assistant**, finish sign-in and approve access. In Engram choose **Agents → your assistant → Setup and connection test → Start test → Copy test prompt**. Send the prompt to the assistant. Wait for **Both calls verified**. [What the test checks](personal-agents.md#pair-and-verify)

## If something fails

| What you see | Check first |
| --- | --- |
| OAuth off | Save the public origin and sign-in settings. Restart the gateway. Linking an identity alone cannot turn OAuth on. |
| Could not load the gateway secret | Unlock the same OS account’s credential store. Open **Manage OAuth** and save the gateway secret again. |
| Discovery gives 404 | Check step 4 on the public host. Use the exact discovery path including the final `/mcp`. |
| Invalid redirect URI | [Fix the ChatGPT callback](#chatgpt-connection-errors) or copy the exact callback from the assistant’s configuration into its Keycloak client. |
| Signed in but getting 401 | Verify the linked user and assistant ID, the `engram` client scope and both audience mappers. Confirm the gateway has its own secret. [Token checks](gateway.md#hosted-or-proxied-https) |
| Need to switch realms | **Connections → Manage OAuth → Remove settings**, confirm, then restart the gateway. This removes the local gateway credential. Revoke old grants at the sign-in service separately. |

Revoke a compromised connection in Engram **and** invalidate its tokens at the issuer before reusing the same identity. A still-valid token could match a replacement link. Keep tokens and secrets out of chats, logs, repository files and screenshots.

## Other sign-in services

The built-in form assumes Keycloak’s standard realm and introspection URLs. For another service use the [service environment settings](gateway.md#hosted-or-proxied-https). Supply the exact issuer and HTTPS introspection endpoint, a confidential gateway client ID and its secret through a secure service manager. Restart Core and its managed gateway after changes. A standalone gateway uses its own environment.

The service must support [MCP authorization](https://modelcontextprotocol.io/specification/latest/basic/authorization), authorization code with PKCE S256, appropriate client registration and [token introspection](https://www.rfc-editor.org/rfc/rfc7662) with HTTP Basic. Engram checks the token on every request, including signed tokens. It requires active status, matching issuer and audience, a valid lifetime, scope `engram`, a subject and the requesting client ID. Check compatibility before signing up.

These steps describe the configuration. Remote sign-in still depends on your provider version, workspace and plan. Live provider accounts have not been tested end to end.
