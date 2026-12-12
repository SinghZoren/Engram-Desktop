# Use a key or sign in with OAuth

**Using ChatGPT Dot?** The [hosted plugin form](personal-agents.md#chatgpt-dot) needs OAuth with this gateway. Choose **Server URL** for existing HTTPS routes, including Cloudflare Tunnel. Choose **Tunnel** for an OpenAI Secure MCP Tunnel ID.

For a private assistant that accepts keys, choose **MCP · Bearer key**. Engram generates a different key for each inbox. If the assistant requires browser sign-in, or several people need separate identities, use [OAuth](#oauth-setup).

[ChatGPT Dot](personal-agents.md#chatgpt-dot) · [Claude](personal-agents.md#claude-duet) · [Grok Bot](personal-agents.md#grok-bot) · [Muse](personal-agents.md#meta-muse) · [Custom clients](personal-agents.md#custom-mcp-client)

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

There’s no Engram account. An external service you configure signs you in. The assistant asks that service for permission to access your Engram URL. If you agree, it gets a time-limited token. On each request the gateway asks the service whether the token is valid, then looks up the matching Engram inbox and checks its permissions. A separate pairing is needed for each user and client combination.

**OAuth off** means the running gateway has no configured issuer. Picking **MCP · OAuth** only saves an identity mapping. A tunnel provides an HTTPS address and cannot supply an OAuth issuer by itself. Existing private keys keep working when OAuth is enabled.

## OAuth setup

These steps are for whoever operates the gateway. If a required feature is missing from your identity service, use a supported key connection while you choose a compatible provider.

1. **Register a protected resource.** Use a stable URL such as `https://engram.example.com/mcp` as the resource and audience, including the path. Allow the `engram` scope. Use a server that supports [MCP authorization](https://modelcontextprotocol.io/specification/latest/basic/authorization), the authorization code flow with PKCE S256, and [token introspection](https://www.rfc-editor.org/rfc/rfc7662) authenticated with HTTP Basic. The gateway relies on introspection even for signed tokens.
2. **Register the assistant.** Use its supported registration method and exact callback. For example, Anthropic [documents](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp) `https://claude.ai/api/mcp/auth_callback` for a pre-registered Claude client. Give the assistant its own client details only in the provider’s secure fields. With automatic registration, find the assigned client ID in the issuer’s console after registration. Enable refresh at the issuer if required by the client.
3. **Register a separate gateway client.** Allow it to introspect tokens for this resource. Supply the following values privately to the gateway process. A managed gateway inherits Core’s environment at launch. A standalone gateway can use its own service configuration. Stop and restart the affected processes after changing the environment. Keep secrets out of project files and command arguments.

   | Gateway setting | Value from your provider or tunnel |
   | --- | --- |
   | `ENGRAM_PUBLIC_URL` | `https://engram.example.com` without a path |
   | `ENGRAM_ISSUER` | Exact HTTPS issuer, matching `iss` |
   | `ENGRAM_INTROSPECTION_URL` | HTTPS token introspection endpoint |
   | `ENGRAM_INTROSPECTION_CLIENT` | Gateway’s confidential client ID |
   | `ENGRAM_INTROSPECTION_SECRET` | Gateway’s confidential client secret from your secret manager |

4. **Allow discovery through the tunnel.** The [key-only examples](custom-domain.md) intentionally exclude it. Keep POST `/mcp` and allow GET `/.well-known/oauth-protected-resource/mcp` on the same host. With Cloudflare Tunnel add a matching published route for `^/\.well-known/oauth-protected-resource/mcp$` to the same service before the 404 fallback. With ngrok use the [OAuth policy](engram-ngrok-oauth.json) in place of `engram-ngrok.json`. A custom proxy can use [the gateway example](gateway.md#hosted-or-proxied-https). Preserve Host and Authorization. Keep `/health` private. The issuer must serve its own discovery document.
5. **Check discovery without secrets.** Open `https://engram.example.com/.well-known/oauth-protected-resource/mcp` using your hostname. Confirm `resource` equals the full MCP URL and `authorization_servers` lists your issuer. A POST to `/mcp` without credentials should return 401 with a `resource_metadata` link. If it only returns a Bearer realm, check the running gateway’s environment. A 404 at the discovery URL often means a key-only path filter is still active.
6. **Link the identity.** Choose **Agents → your service → MCP · OAuth**. Use the issuer’s records for the three fields below. Grant the minimum permissions, then choose **Link identity**. If the client tried to connect before the mapping existed, retry it after this step.

   | Engram field | Value |
   | --- | --- |
   | Issuer URL | Exact `iss` including any tenant path and trailing slash |
   | User ID | `sub` for the user and this client. A display name or email may differ |
   | Assistant’s OAuth client ID | `client_id` assigned to Claude, ChatGPT or the client you’re connecting. Keep the gateway’s introspection ID separate |

7. **Sign in and test.** Choose OAuth in the assistant, remove static credential headers, sign in through the provider and approve access. Run [the two-call test](personal-agents.md#pair-and-verify). If it still returns 401, check the issuer’s introspection result privately. Engram requires `active: true`, matching `iss`, `sub` and `client_id`, the resource in `aud`, a future `exp`, a valid `nbf` if present and `engram` in the space-separated `scope`. Access tokens beginning with `eg_` are reserved for Engram’s local keys. See the [gateway reference](gateway.md#hosted-or-proxied-https).

**Revoking an identity** blocks it in Engram. Also invalidate its grants and tokens at the issuer before linking that same identity again. A still-active token with matching claims can access a new mapping. Remote sign-in depends on provider support and has not been verified against live accounts.
