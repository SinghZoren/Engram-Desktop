# Personal assistants

An existing assistant calls Engram as a tool. Engram owns an inbox for that assistant, keeps a history of shared work and can pass one result to the next assignee. The assistant decides when it runs. **API Workers** separately creates workers for direct calls to models and local servers. A developer key never signs in to a personal assistant.

![Personal assistant setup and two simulated connections](personal-agents.jpg)

## What has been verified

Two independently authenticated, simulated clients exercised the actual Rust gateway and SQLite task engine over Streamable HTTP on Windows. The test also used scoped stdio, restarted Core, opened the native UI and checked revocation. No live assistant account, hosted endpoint, authorization server, paid provider or live model was used. None of the four accounts' entitlements could be determined from this installation.

The table summarizes the provider documentation reviewed in December 2026. **Available, untested** denotes a documented route requiring an account test. **Restricted** requires permission, a supported plan, or review. **Unsupported** means no verified route in this implementation. **Verified** in the desktop records an actual successful operation for that credential. It cannot identify the product using a shared credential or certify provider support.

| Question | ChatGPT Dot | Claude Duet | Grok Bot | Meta Muse |
| --- | --- | --- | --- | --- |
| Custom tools | Restricted workspace MCP plugin | Custom remote MCP connector | Custom remote MCP server | Restricted connector program |
| Plan to check | Business, Enterprise or Edu with the right workspace role. Plus alone has no documented full custom MCP creation path | Pro, Max, Ultra or enabled Team in a supported billing region. Enterprise access by private beta | X Subscription Premium, Super or Ultra. Check legacy entitlements separately | Connector approval required. No verified self-service tier for this integration |
| Existing assistant access | Dots share plugin permissions, subject to policy | Duet inherits Claude connectors, with possible restrictions | Bot supports MCP tools directly | Only approved integrations. Engram is experimental |
| Engram can invoke it remotely | Unsupported | Unsupported | Unsupported | Unsupported |
| Retrieve tasks | Conditional on plugin tool access, untested | Available, untested in Duet | Available, untested in Bot | Manual only here |
| Scheduled checks | No verified unattended path here | No verified unattended connector run here | Routine available, untested with Engram | Unsupported here |
| Return results | Conditional on allowed writes and approvals | Conditional on connector permissions and approvals | Available, untested with write permissions | Manual only here |
| Authentication path used by this design | MCP OAuth | OAuth or a private bearer header | OAuth or a private bearer header | Poppy uses signed sessions and OAuth for account access. Only discovery implemented |

## Before connecting

1. Use **Personal**. **Demo studio** is isolated. Start locally with **Connections → Start gateway**. For a cloud assistant arrange a [trusted HTTPS endpoint](gateway.md) first. A browser on your PC reaching localhost proves nothing about cloud access.
2. In **Personal Agents**, pick the platform and a distinct name. Start with inbox and task permissions. Grant messaging, shared memory search or memory proposals only when needed. An OAuth binding needs the issuer, subject and client ID from the configured authorization service. A client that dynamically registers might need to authorize first, then retry after binding. Never paste an assistant password, browser cookie or model API key into the wizard.
3. In the provider, add the endpoint ending in `/mcp`. Then open the assistant in Engram, choose **Test connection** and use the supplied instructions in the intended assistant. Confirm discovery in the client. The test waits for fresh `engram.agent.get_capabilities` and `engram.inbox.list` calls. A cached tool list can predate this test.
4. Ask the assistant to call `engram.agent.register` with its actual supported operations. Registration records a declaration only. Assign a synthetic task with **New task**. Ask the assistant to list, claim and return its result. Confirm the result and sender in **Agent Inbox**. Record which actions required a human click.
5. Only after that succeeds, assign a second assistant under **Hand off result to**. The owner authorizes sharing the predecessor report by selecting the recipient. A queued task remains there until picked up. Use **Team Collaboration** to inspect handoffs, dependencies and approval requests.

## ChatGPT Dot

On ChatGPT web use **Plugins → + → Add custom MCP server**, enter the HTTPS URL, choose OAuth and review the requested tools. Choose **Create as a plugin**. A Business owner or admin can create and publish. Enterprise and Edu can delegate creation by role. Ask your administrator about policy or use **Manual handoff** if the controls are missing. Test within the target Dot. Other ChatGPT surfaces can share that same plugin connection, so this identity proves possession of the grant only. Confirm any requested writes in the provider.

See [OpenAI’s workspace and plugin instructions](https://help.openai.com/en/articles/12584461-connecting-custom-mcp-servers-in-chatgpt) and [Dot permissions and memory](https://help.openai.com/en/articles/20001529-dots-privacy-security-and-safety-faqs).

## Claude Duet

In Claude, open **Customize → Connectors → Add → Custom → Web**, supply the remote MCP URL and choose how to authenticate. Enable the connector in the intended session.

- **Personal account**. In Engram select the bearer option and generate a token. In Claude choose the API key option and send it as a Bearer credential, or use the fixed Authorization request header if your dialog offers it. Use the token generated by Engram, never a model provider key.
- **Shared connector**. Use OAuth for per-user identities. A fixed header on Team or Enterprise is shared with other connector users. Avoid combining a fixed Authorization header and OAuth.

Check [Anthropic’s request header options](https://claude.com/docs/connectors/custom/add-unlisted#authenticate-with-request-headers). An organization administrator may have to add or allow it. Run the capability check and task in Duet itself. Success in Claude Code, a standard chat or an API call is insufficient evidence of Duet access. If Duet cannot see the tools or approve writes, keep the manual path. No recurring Duet check has been validated.

See [Claude connector configuration](https://support.claude.com/en/articles/11176164-use-connectors-to-extend-claude-s-capabilities) and [Duet access and eligibility](https://support.claude.com/en/articles/17631495-get-started-with-claude-duet).

## Grok Bot

Add a custom MCP service to Grok Bot, select Streamable HTTP and enter the HTTPS endpoint. Choose OAuth or use the connector’s private header configuration for `Authorization: Bearer <one-time-displayed-token>`. Never put the token in a conversation or routine. Check the Bot’s tool list and complete one synthetic assignment. For a scheduled check, copy the instructions under **Connection details → Grok Bot routine instructions** into Bot. Review the frequency, time zone, allowed actions and usage limits before enabling it. Verify two separate runs from the audit trail. Provider permissions may pause a run.

See [Bot MCP transports and authentication](https://docs.grok.com/grok-bot/mcp), [routines](https://docs.grok.com/grok-bot/skills-routines-and-automations) and [plan eligibility](https://docs.x.ai/x-subscription/grok-bot). Developer model or coding-agent APIs are separate products.

## Meta Muse

Use **Personal Agents → Meta Muse → Manual handoff**. The [Muse Connector Platform](https://platform.muse.ai/) requires review. The [Poppy introduction](https://muse.ai/blog/poppy-personal-agent-protocol) and [protocol specification](https://personalagentprotocol.org/docs/1.0/spec) describe discovery, signed per-request sessions and account authorization. Engram can serve experimental discovery metadata. Signed session validation, applicable provider identity checks, submission, approval and a real account test remain outstanding. A public manifest alone grants no access.

## Manual handoff

Create a manual inbox, assign a task and open its details. Review the structured handoff before copying it. It contains the task ID, title, description and any predecessor report. Paste it into the assistant, then enter the reply and optional HTTPS artifact reference in Engram. Recording the reply triggers the normal review chain. Replies remain unverified. Manual contacts have no network credentials. Internal notes to a manual contact stay here until you share them.

## Activity and control

Configured means a local identity exists. Authenticated means a credential was accepted. Recently active means a successful operation was observed within five minutes. Disconnected means that no recent activity was seen, including during long quiet periods. These are observations of a stateless interface. Externally managed identifies manual contacts. The desktop updates on Core revisions while it is open. Closing it leaves the daemon, scheduler and separately running gateway available.

**Revoke access** immediately blocks further calls, cancels unfinished assignments and disables that connection’s automations. History stays in SQLite. Revoke the grant in the upstream provider and authorization server as well. Remove a compromised bearer credential from every client. Previously shared material cannot be recalled.

![Inbox records from the two-client acceptance run](inbox.jpg)
