import dots from "@lobehub/icons-static-svg/icons/openai.svg";
import duet from "@lobehub/icons-static-svg/icons/claude-color.svg";
import grok from "@lobehub/icons-static-svg/icons/grokbot.svg";
import muse from "@lobehub/icons-static-svg/icons/muse-color.svg";
import ollama from "@lobehub/icons-static-svg/icons/ollama.svg";
import lmstudio from "@lobehub/icons-static-svg/icons/lmstudio.svg";
import openclaw from "@lobehub/icons-static-svg/icons/openclaw-color.svg";
import { Unplug } from "lucide-react";
import type { Connection } from "./model";
export const platforms: Record<
  string,
  { name: string; icon?: string; label: string; info: string; steps: string }
> = {
  dots: {
    name: "ChatGPT Dot",
    icon: dots,
    label: "Workspace plugin",
    info: "Requires custom MCP access in an eligible ChatGPT workspace. Plus alone doesn’t guarantee access.",
    steps:
      "On ChatGPT web, open Plugins → + → Add custom MCP server. Choose Create as a plugin, use your HTTPS endpoint and OAuth, then check that your Dot can use the plugin. Ask a workspace admin if creation is restricted.",
  },
  duet: {
    name: "Claude Duet",
    icon: duet,
    label: "Remote MCP",
    info: "Add a connector in Claude and check whether Duet can use it on your account.",
    steps:
      "In Claude, open Customize → Connectors → Add → Custom → Web. Add the public MCP URL, authorize the connector and enable it for this chat. Run the test in Duet itself. A successful Claude chat alone doesn’t verify Duet.",
  },
  grok: {
    name: "Grok Bot",
    icon: grok,
    label: "Remote MCP",
    info: "Attach a custom MCP service. A Grok Bot routine can check the inbox on a schedule.",
    steps:
      "In Grok Bot, add a custom MCP server using Streamable HTTP. Enter your HTTPS endpoint, authorize with OAuth or use the secure Authorization header setting. Test once before adding a routine.",
  },
  muse: {
    name: "Meta Muse",
    icon: muse,
    label: "Experimental",
    info: "Manual handoff is available. Live connectors need platform review and account testing.",
    steps:
      "Muse connector approval and signed Poppy sessions are still required. Discovery metadata alone cannot connect a Muse account. Copy a task from its details and record the reply here.",
  },
  custom: {
    name: "Custom MCP client",
    label: "Streamable HTTP",
    info: "Use your own MCP client on this device or a trusted HTTPS gateway.",
    steps:
      "Set the server URL to your /mcp endpoint and supply a bearer token through your client’s secure settings, or configure the OAuth issuer. Local clients can also use engram-gateway --stdio with ENGRAM_ACCESS_TOKEN.",
  },
};
export const runtimes: Record<
  string,
  { name: string; port: number; icon?: string; placeholder: string }
> = {
  ollama: {
    name: "Ollama",
    port: 11434,
    icon: ollama,
    placeholder: "e.g. llama3.2",
  },
  lmstudio: {
    name: "LM Studio",
    port: 1234,
    icon: lmstudio,
    placeholder: "Loaded model ID",
  },
  openclaw: {
    name: "OpenClaw",
    port: 18789,
    icon: openclaw,
    placeholder: "openclaw/main",
  },
  custom: {
    name: "Custom server",
    port: 8080,
    placeholder: "OpenAI-compatible model ID",
  },
};
export function Logo({ id }: { id: string }) {
  const src = platforms[id]?.icon ?? runtimes[id]?.icon;
  return (
    <span className={"logo " + id}>
      {src ? <img src={src} alt="" /> : <Unplug />}
    </span>
  );
}
export function health(c: Connection, now = Date.now()) {
  if (c.revoked) return "Revoked";
  if (c.mode === "manual") return "Externally managed";
  if (!c.authenticated) return "Configured";
  if (now - Math.max(c.active || 0, c.authenticated) > 300000)
    return "Disconnected";
  return c.active && now - c.active <= 300000
    ? "Recently active"
    : "Authenticated";
}
export const authName = (mode: string) =>
  mode === "manual"
    ? "Manual handoff"
    : mode === "oauth"
      ? "OAuth"
      : "Bearer token";
export const grants: Record<string, string> = {
  inbox: "Read and acknowledge its own inbox",
  work: "Claim assignments, report progress and submit results",
  messages: "List teammates and send messages",
  search: "Search approved shared memory",
  propose: "Propose memory for your review",
};
