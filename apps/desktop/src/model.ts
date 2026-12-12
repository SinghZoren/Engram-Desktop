import { invoke } from "@tauri-apps/api/core";
import type { Command } from "./commands";
import { createContext, useContext } from "react";
export type Workspace = "local" | "demo";
export const pages = [
  "Overview",
  "Agent Inbox",
  "Tasks",
  "Team Collaboration",
  "Memory",
  "Automations",
  "Approvals",
  "Personal Agents",
  "API Workers",
  "Connections",
  "Settings",
] as const;
export type Page = (typeof pages)[number];
export type Modal =
  | "New task"
  | "Add agent"
  | "Connect assistant"
  | "Connection details"
  | "Local model"
  | "Revoke access"
  | "Task details"
  | "Agent details"
  | "Add memory"
  | "Memory details"
  | "New automation"
  | "Post message"
  | "Search"
  | "Activity"
  | "Workspace"
  | "Stop Core"
  | "Review request";
export type Agent = {
  id: string;
  name: string;
  provider: string;
  description: string;
  model: string;
  enabled: number;
  capabilities: string;
  runtime?: string;
  port?: number;
};
export type Task = {
  id: string;
  title: string;
  agent: string;
  description: string;
  status: string;
  progress: number;
  priority: number;
  created: number;
  updated: number;
  attempts: number;
  report: string | null;
  parent: string | null;
  detail: string;
  automation: string | null;
};
export type Activity = {
  id: number;
  task: string;
  title: string;
  agent: string;
  time: number;
  kind: string;
  payload: string;
};
export type Memory = {
  id: string;
  content: string;
  source: string;
  kind: string;
  private: number;
  provenance: string;
  updated: number;
};
export type Revision = {
  id: number;
  previous: string;
  time: number;
  editor: string;
};
export type Approval = {
  id: string;
  requester: string;
  risk: string;
  summary: string;
  resource: string;
  action: string;
  status: string;
  created: number;
  decided: number;
};
export type Connection = {
  agent: string;
  platform: string;
  mode: string;
  scopes: string;
  declared: string;
  created: number;
  authenticated: number | null;
  active: number | null;
  revoked: number | null;
  observed: string | null;
  checked: number | null;
  inspected: number | null;
};
export type Data = {
  connections?: Connection[];
  revision: string;
  version: string;
  uptime: number;
  agents: Agent[];
  tasks: Task[];
  events: Activity[];
  approvals: Approval[];
  memory: Memory[];
  messages: {
    id: number;
    sender: string;
    delivered?: number | null;
    acknowledged?: number | null;
    failed?: number | null;
    recipient: string;
    task: string | null;
    time: number;
    content: string;
    kind: string;
  }[];
  automations: {
    id: string;
    title: string;
    agent: string;
    enabled: number;
    trigger: string;
    minutes: number;
    next_run: number;
    last_run: number;
  }[];
  audit: {
    id: number;
    origin: string;
    action: string;
    resource: string;
    time: number;
    outcome: string;
  }[];
};
export type UI = {
  ws: Workspace;
  d: Data;
  go: (p: Page) => void;
  open: (m: Modal, id?: string) => void;
  close: () => void;
  change: (w: Workspace) => void;
  run: (command: Command, message?: string) => Promise<boolean>;
  busy: boolean;
  issue: string;
  light: boolean;
  toggleTheme: () => void;
  shutdown: () => void;
};
export const Context = createContext<UI>(null!);
export const useUI = () => useContext(Context);
export const providers: Record<string, string> = {
  mock: "Simulated",
  openai: "OpenAI API",
  anthropic: "Anthropic API",
  external: "External profile",
};
export const eligible = (a: Agent) =>
  Boolean(
    a.enabled &&
    (a.capabilities.includes("invoke") ||
      ["pickup", "manual"].includes(a.capabilities)),
  );
export const method = (a: Agent) =>
  a.runtime ||
  (a.capabilities === "pickup"
    ? "Inbox pickup"
    : a.capabilities === "manual"
      ? "Manual handoff"
      : providers[a.provider]);
export const call = <T = unknown>(workspace: Workspace, request: Command) =>
  invoke<T>("rpc", { workspace, request });
export const when = (time: number) =>
  time
    ? new Date(time).toLocaleString(undefined, {
        month: "short",
        day: "numeric",
        hour: "numeric",
        minute: "2-digit",
      })
    : "—";
export function ago(time: number) {
  const m = Math.floor((Date.now() - time) / 60000);
  return m < 1
    ? "Just now"
    : m < 60
      ? m + "m ago"
      : m < 1440
        ? Math.floor(m / 60) + "h ago"
        : Math.floor(m / 1440) + "d ago";
}
export const nice = (s: string) =>
  s.replaceAll("_", " ").replace(/^./, (c) => c.toUpperCase());
export const person = (d: Data, id: string) =>
  d.agents.find((a) => a.id === id)?.name ??
  (id === "user" ? "You" : id === "mcp" ? "MCP" : id);
export const pending = (d: Data) =>
  d.approvals.filter((a) => a.status === "pending");
export const active = (d: Data) =>
  d.tasks.filter((t) => t.status === "running");
export const queued = (d: Data) =>
  d.tasks.filter((t) =>
    ["queued", "blocked", "waiting_for_approval"].includes(t.status),
  );
