# Give a cloud assistant access to Engram

Open **Personal → More → Connections**. Under **Cloud setup**, choose **one** route below. The gateway runs on your computer. Leave the computer awake and online with the vault drive connected. No router port forwarding is needed for the tunnel options.

| Choose a route | When to use it |
| --- | --- |
| [Cloudflare Tunnel](#cloudflare-tunnel) | You have a domain on Cloudflare and want a stable address. |
| [ngrok](#ngrok) | You want to try a free assigned hostname without changing DNS. |
| [Custom domain](#custom-domain) | You manage your own HTTPS proxy or want to attach a domain to another tunnel service. |

Choose **Save settings** to remember the port and public origin on this computer. **Start gateway** saves the fields on success too. Saved settings survive a restart while the listener stays off until you start it. To change a running gateway, save the new values and restart the gateway.

**Connecting ChatGPT Dot?** All three routes on this page use **Server URL** in ChatGPT. Its **Tunnel** option requires an OpenAI Secure MCP Tunnel ID. [Set up OAuth and discovery](personal-agents.md#chatgpt-dot) before testing a hosted Dot.

**Which URL goes where?** Replace `engram.example.com` with your public hostname. Use the actual port from Engram.

| Field | Example |
| --- | --- |
| Tunnel **Service URL** | `http://127.0.0.1:42731` |
| Engram **Public origin for the next start** | `https://engram.example.com` |
| Assistant **Streamable HTTP MCP URL** | `https://engram.example.com/mcp` |

![Engram Connections with a copyable Service URL and the Cloudflare Tunnel guide](gateway.png)

The examples use a **Bearer key**. If a client requires OAuth, follow the [OAuth and discovery instructions](authentication.md#oauth-setup). The single-path rules below block OAuth discovery. Tunnel operators that terminate HTTPS can see requests and credentials in transit. Keep request capture off and test with sample notes.

## Cloudflare Tunnel

1. In the [Cloudflare dashboard](https://dash.cloudflare.com/), open **Networking → Tunnels → Create Tunnel**. Choose your operating system. Run the private install command on the **same computer as Engram**. Wait for **Healthy**. Keep the tunnel token private.
2. Open **Routes → Add route → Published application**. Pick an unused hostname on a domain you manage in Cloudflare, then enter these values.

   | Field | Value |
   | --- | --- |
   | Hostname | `engram.example.com` |
   | Path | `^/mcp$` for the exact [MCP path](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/local-management/configuration-file/) |
   | Service URL | **`http://127.0.0.1:42731`** · use **Copy** in Engram |
   | Additional application settings → HTTP → [HTTP Host Header](https://developers.cloudflare.com/tunnel/reference/origin-parameters/) | `engram.example.com` |

   **“Invalid service URL format”** means the full URL field needs a protocol. Include `http://` for the local hop. If the dashboard has a separate protocol picker, choose **HTTP** and enter `127.0.0.1:42731` in the address box. Leave `/mcp` out of the Service URL. Cloudflare [preserves the request path](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/get-started/create-remote-tunnel/).

3. Save the route. The [dashboard creates the DNS record](https://developers.cloudflare.com/tunnel/concepts/routing/). Keep unmatched paths on the 404 fallback. Avoid any second route forwarding the whole hostname.
4. In Engram, enter `https://engram.example.com` as the public origin. Click **Start gateway**, then [verify the connection](#verify-the-connection). If it is already running, stop and restart the gateway to apply the new origin.

## ngrok

1. [Install ngrok](https://ngrok.com/download), authenticate the agent on the computer running Engram and copy the [assigned dev domain](https://ngrok.com/docs/pricing-limits/free-plan-limits) from **Domains**. The ngrok authtoken is only for ngrok.
2. Choose **ngrok** in Engram. Enter the assigned domain with `https://` in **Public origin for the next start**. Start or restart the gateway.
3. Choose **Copy policy**. Save the text as `engram-ngrok.json` in a new folder. You can also [download the policy](engram-ngrok.json). It [rejects other requests](https://ngrok.com/docs/gateway/traffic-policy/actions/custom-response) so only `POST /mcp` reaches Engram.
4. Choose **Copy command** in Engram, then paste it into a terminal in that folder. The [command](https://ngrok.com/docs/gateway/agent/cli) includes your port and public origin. If you use the example below, replace the sample hostname with your own.

   ```sh
   ngrok http http://127.0.0.1:42731 --url https://sample.ngrok-free.app --inspect=false --traffic-policy-file engram-ngrok.json
   ```

5. Keep the terminal open and [verify the connection](#verify-the-connection). Local inspection is off. Check the provider’s [traffic retention settings](https://ngrok.com/docs/gateway/security-dev-productivity/what-data-ngrok-can-see) too.

## Custom domain

1. Add an unused hostname such as `engram.example.com` to your tunnel or HTTPS proxy. Check custom hostname support and pricing with that provider.
2. In the DNS service that manages your domain, create the record your provider gives you. For a CNAME, use `engram` for the name and the supplied target hostname for the value. Leave out the protocol, port and path. Wait for DNS verification and a valid certificate.
3. On the computer running Engram, forward `/mcp` to the copied **Service URL**. Preserve the path, public Host and the selected credential header (`Authorization` or `x-api-key`). Keep `/health`, local IPC and the database private. See the [reverse proxy example](gateway.md#hosted-or-proxied-https).
4. Set **Public origin for the next start** to `https://engram.example.com` and start or restart the gateway. DNS alone cannot route traffic to a laptop’s loopback address.

## Verify the connection

**Check status** tests the local service only. In a second terminal, replace the hostname and run these checks without credentials. On Windows use `curl.exe` in place of `curl`.

```sh
curl -i -X POST https://engram.example.com/mcp
curl -i https://engram.example.com/health
```

| Result | Meaning |
| --- | --- |
| POST returns 401 and `WWW-Authenticate: Bearer realm="engram"` | The Bearer gateway is asking for a key. This is the expected first response. |
| Public health check returns 404 | The tunnel is filtering other paths. If you receive Engram JSON, stop the route and fix the path filter. |
| POST returns 403 | Check the public Host and restart the gateway after changing its origin. Browser Origin headers are rejected. |
| POST returns 404 | Check the exact path `/mcp` without a trailing slash. Opening a link in a browser sends a GET instead of a POST. |
| Offline or 502 | Check that Core, the gateway and the tunnel are running on the same machine and using the same port. |

In **Agents**, choose an assistant and grant only the permissions it needs. For clients that accept keys, create a **separate key for each assistant**. They can share the same public MCP URL. Check [which value goes in the client’s credential field](authentication.md#which-value-do-i-paste). If Claude blocks `authorization`, see [the Claude steps](personal-agents.md#claude-duet). Keep keys out of chats, screenshots and URLs.

Use **Setup and connection test → Start test → Copy test prompt**. Send the prompt to that assistant and confirm fresh capability and inbox calls in Engram. See [assistant-specific instructions](personal-agents.md).

To disconnect, disable the published route or press **Ctrl+C** in the ngrok terminal, then choose **Stop gateway**. **Revoke access** invalidates an individual pairing.
