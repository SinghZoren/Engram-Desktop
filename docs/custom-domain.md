# Connect a cloud assistant to Engram on Windows

Use a tunnel to give your laptop a stable HTTPS address. Your laptop opens the connection out to the tunnel provider. Your vault stays on disk, and the tunnel forwards requests to Engram. You can leave router port forwarding off.

```text
Assistant → https://engram.example.com/mcp → tunnel → http://127.0.0.1:42731/mcp
```

Replace `engram.example.com` everywhere with **one** hostname. All your assistants can use this address. Give each assistant a separate credential. The laptop must be awake and online when an assistant calls Engram.

| Where | What to enter |
| --- | --- |
| Engram → Public origin for the next start | `https://engram.example.com` |
| Tunnel → local service | `http://127.0.0.1:42731` |
| Assistant → Streamable HTTP MCP URL | `https://engram.example.com/mcp` |

This walkthrough is for an assistant that accepts a **Bearer key**. If its connector requires OAuth, [configure OAuth and discovery](gateway.md#hosted-or-proxied-https) first. The example tunnel policy below blocks discovery. A tunnel alone cannot provide OAuth.

## 1. Choose your address

**Try it free first.** Sign in to [ngrok](https://dashboard.ngrok.com/), open **Domains** and copy your assigned [dev domain](https://ngrok.com/docs/pricing-limits/free-plan-limits). Use that hostname throughout this guide. It stays the same across restarts. Skip GoDaddy and go to step 2.

**Use your GoDaddy domain.** To keep DNS at GoDaddy and add only one record, ngrok requires its [Pay-as-you-go plan](https://ngrok.com/docs/gateway/domains/custom-domains). Check [current costs](https://ngrok.com/docs/pricing-limits) before upgrading. [Cloudflare Tunnel](#alternative-cloudflare-tunnel) is another option if you use Cloudflare DNS.

1. In ngrok, open **Domains → New Domain**. Add an unused subdomain such as `engram.example.com`. Copy the **CNAME target** generated for it.
2. In [GoDaddy Domain Portfolio](https://dcc.godaddy.com/), select the domain, then **DNS → Add New Record**. If the domain uses another provider’s nameservers, add the record at that provider instead.
3. Save this [CNAME record](https://www.godaddy.com/help/add-a-cname-record-19236). Leave your website, email and nameservers unchanged.

   | Type | Name | Value | TTL |
   | --- | --- | --- | --- |
   | CNAME | `engram` | The exact target from ngrok, with no `https://`, port or path | Default |

4. Check the CNAME in PowerShell with `Resolve-DnsName engram.example.com -Type CNAME`. It should show the target ngrok gave you. Check certificate status in ngrok before testing the public URL in step 4. If the name is already in use, choose a different subdomain. GoDaddy website forwarding and an A record pointing to your laptop won't create the tunnel.

## 2. Set the public origin in Engram

1. Open **Personal → More → Connections**. If the managed gateway is running, click **Stop gateway**.
2. Set **Loopback port** to `42731` and **Public origin for the next start** to `https://engram.example.com`. Leave off `/mcp`.
3. Click **Start gateway → Check status**. Confirm that the displayed endpoint ends in `/mcp` and uses your hostname. **Reachable** checks the local service only.

You can also start the gateway from PowerShell while Core is running.

```powershell
engram personal gateway start --port 42731 --public-url https://engram.example.com
```

## 3. Start the tunnel

1. On the **same laptop**, [install ngrok for Windows](https://ngrok.com/download/windows). Follow the dashboard’s one-time agent authentication instructions in a private terminal. The ngrok authtoken belongs to the tunnel client. Keep it out of Engram and assistant chats.
2. Open [engram-ngrok.json](engram-ngrok.json), click **Download raw file** on GitHub and save it as `engram-ngrok.json` in Downloads. If you already have the repo, use its `docs\engram-ngrok.json` file instead. This [traffic policy](https://ngrok.com/docs/gateway/traffic-policy/examples/block-unwanted-requests) allows only `POST /mcp` through to Engram. It [returns 404](https://ngrok.com/docs/gateway/traffic-policy/actions/custom-response) for everything else, including `/health`.
3. In PowerShell, replace the hostname and adjust the file path if needed. Run both lines and leave the terminal open.

```powershell
$publicHost = "engram.example.com"
ngrok http http://127.0.0.1:42731 --url "https://$publicHost" --inspect=false --traffic-policy-file "$env:USERPROFILE\Downloads\engram-ngrok.json"
```

The [agent flags](https://ngrok.com/docs/gateway/agent/cli) turn off local request inspection. Keep full request capture off in the provider dashboard too. The hostname is public. The [ngrok HTTPS service terminates TLS](https://ngrok.com/docs/gateway/security-dev-productivity/what-data-ngrok-can-see) and can read requests, credentials and replies in transit. Use sample data and minimal permissions for the first test.

## 4. Verify the route without sharing a secret

Open a **second PowerShell window**. Use your hostname again. These checks send no credentials.

```powershell
$publicHost = "engram.example.com"
curl.exe -i -X POST "https://$publicHost/mcp"
curl.exe -i "https://$publicHost/health"
```

| Expected response | What it tells you |
| --- | --- |
| `401 Unauthorized` with `WWW-Authenticate: Bearer realm="engram"` for the POST | You reached the bearer gateway and it requires a key. |
| `404` for the public health check | The tunnel is filtering other paths. If it returns Engram JSON, stop the tunnel and fix the rule. |

Opening the URL in a browser sends a GET. Use the POST above to test MCP. A 401 alone does not prove that an assistant can authenticate.

## 5. Connect Muse or another assistant

1. In **Agents**, select the assistant and **MCP · Bearer key**. Grant inbox access first. Add shared search, proposals and messaging only as needed. Save the key when Engram displays it.
2. Use **Copy setup request** for Muse, or enter the MCP URL in the assistant’s connector. For chat-driven setup, you can send this message after replacing the hostname.

   > Connect Engram at https://engram.example.com/mcp using Streamable HTTP. Ask me for the Bearer key through a secure form. Check your capabilities and inbox, then save the connector.

3. Use the raw key in a secure **Bearer token** field. If the client asks for an HTTP header instead, set **Authorization** to `Bearer <your Engram key>`. Never send the key in chat, a URL or a screenshot. If there is no secure credential option, pause and check the [assistant’s authentication options](personal-agents.md).
4. In Engram, open **Agents → your assistant → Setup and connection test → Start test**. Choose **Copy test prompt** and send it to that assistant. Look for both fresh capability and inbox calls. Repeat with a new identity for each assistant.

## If it stops working

- **403** · The gateway checks the exact public Host and rejects requests with a browser Origin header. Keep the original Host and Authorization headers. Restart the gateway after changing the public origin. To isolate the tunnel, run this on the laptop with the same `$publicHost`. Expect the same 401 challenge.

  ```powershell
  curl.exe -i -X POST "http://127.0.0.1:42731/mcp" -H "Host: $publicHost"
  ```

- **404 on POST** · Check the exact path `/mcp`, with no trailing slash, and the tunnel policy. A browser login page or challenge can block a remote MCP client.
- **401 with credentials** · Check the assistant’s individual key, the Bearer scheme and whether the connector actually sends the header. A provider API key cannot authenticate to Engram.
- **Offline or 502** · Keep the laptop awake and online with the vault drive connected. Check that Core, the gateway and the tunnel are running. After a Core restart, check the public origin and start the gateway again. For continuous access, run the stack on an always-on computer.
- **Disconnect** · Stop ngrok with **Ctrl+C**, then choose **Stop gateway** in Engram. Use **Revoke access** to invalidate a pairing. If retiring a custom domain, remove its GoDaddy record before releasing the hostname at ngrok.

## Alternative Cloudflare Tunnel

If Cloudflare already manages DNS for your domain, you can use [Cloudflare Tunnel](https://developers.cloudflare.com/tunnel/get-started/) with a [Free plan](https://developers.cloudflare.com/cloudflare-one/faq/cloudflare-tunnels-faq/). Your registrar can stay GoDaddy.

If GoDaddy currently provides DNS, Cloudflare’s [standard setup](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/) changes DNS management for the **whole domain**. First compare all website, mail and verification records and follow the [DNSSEC migration steps](https://developers.cloudflare.com/dns/dnssec/). Change [GoDaddy nameservers](https://www.godaddy.com/help/change-my-domain-nameservers-664) only if you intend to migrate DNS. A plain GoDaddy CNAME to a tunnel UUID will not work with this setup.

1. Complete step 2 above with your custom hostname. In Cloudflare, open **Networking → Tunnels → Create Tunnel**. Choose Windows and run the dashboard’s private installation command on the laptop. Wait for **Healthy**.
2. Choose **Routes → Add route → Published application**. Enter subdomain `engram`, your domain, [path expression](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/local-management/configuration-file/) `^/mcp$`, service type **HTTP** and address `127.0.0.1:42731`. Keep unmatched paths on the 404 fallback. Avoid a second route forwarding the entire hostname.
3. In **Additional application settings → HTTP**, set [HTTP Host Header](https://developers.cloudflare.com/tunnel/reference/origin-parameters/) to `engram.example.com` without a scheme or path. Save the [route and DNS mapping](https://developers.cloudflare.com/tunnel/concepts/routing/). Cloudflare handles public HTTPS and can process traffic at its edge.
4. Run steps 4 and 5. To take it offline, disable or remove the published route and stop the gateway.
