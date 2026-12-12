# Legacy shared stdio bridge

For personal assistants, prefer the [scoped gateway](gateway.md). It supports Streamable HTTP and scoped stdio. This document covers the original nine-tool shared bridge.

ENGRAM uses the [official Rust MCP SDK](https://docs.rs/rmcp/) over stdio. This legacy executable accepts only stdio. The server executable is a client of the existing Core.

1. Stop a normal Core before switching modes. Run `engram-daemon --mcp` in a terminal, or `engram daemon start --mcp` with both binaries together. Leave it running.
2. Add the absolute path to `engram-mcp` (Windows uses `engram-mcp.exe`) as a stdio server in a trusted client. The working directory is irrelevant. If using a custom ENGRAM_HOME, set the same absolute path in the client's environment.
3. Restart the client and request `workspace.get_context`, then `agents.list`. Add a simulated worker in Personal if the list is empty. Use its ID for `tasks.create`. Review the pending task in the desktop.
4. To revoke access, stop Core and restart without `--mcp`. Credentials rotate on every start.

A common client configuration follows. Replace the executable path. Consult the client for its exact configuration format.

```json
{
  "mcpServers": {
    "engram": {
      "command": "/absolute/path/to/engram-mcp",
      "args": []
    }
  }
}
```

| Tool | Arguments | Scope |
| --- | --- | --- |
| agents.list | none | Personal profiles and capabilities |
| tasks.list | none | Recent bridge-created tasks |
| tasks.create | title, agent, optional description and key | Always gated. A stable key deduplicates resubmission. |
| tasks.get | id | Own task and timeline |
| tasks.update | id | Cancel an unfinished own task where permitted |
| memory.search | query, optional source | Verified shared entries only. Empty query lists recent entries. |
| memory.propose | content | Shared observation awaiting review |
| messages.post | to, content, optional task | Internal note to an enabled worker. Does not start execution. |
| workspace.get_context | none | Allowed workspace and role description |

Results use structured content with a data field or a tool error. This release has **one shared MCP identity**. Every client launched this way can see the same bridge tasks. Only connect mutually trusted clients. A process with full file access under your OS account could also read owner state. Use OS isolation for untrusted software.

`node scripts/check-headless.mjs` exercises a JSON-RPC stdio handshake and every tool against a fresh test daemon. Third-party client products and consumer assistant integrations have not been certified.
