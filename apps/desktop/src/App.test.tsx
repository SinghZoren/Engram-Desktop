import { beforeEach, afterEach, expect, test, vi } from "vitest";
import {
  render,
  screen,
  cleanup,
  within,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import type { Command } from "./commands";
import type { Data } from "./model";
import App from "./App";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
let data: Data;
let received: Command[];
beforeEach(() => {
  data = {
    agents: [],
    tasks: [],
    memory: [],
    events: [],
    messages: [],
    automations: [],
    approvals: [],
    revision: "initial",
    uptime: 0,
    audit: [],
    version: "test",
  };
  received = [];
  Element.prototype.scrollTo = vi.fn();
  vi.mocked(invoke).mockImplementation(async (name, args) => {
    if (name === "start_core") return;
    const command = (args as { request: Command }).request;
    if (command.op === "snapshot") return data;
    if (command.op === "watch") return new Promise(() => {});
    received.push(command);
  });
});
afterEach(cleanup);
test("first run registers an explicitly simulated agent", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Add agent" }));
  const form = within(screen.getByRole("dialog"));
  await user.type(form.getByLabelText("Agent name"), "Scout");
  await user.click(form.getByRole("button", { name: "Add agent" }));
  await waitFor(() =>
    expect(received).toContainEqual({
      op: "register",
      provider: "mock",
      model: "",
      description: "",
      name: "Scout",
    }),
  );
});
test("new task excludes unsupported profiles and sends an approval gate", async () => {
  data.agents = ["mock", "external"].map((provider, i) => ({
    id: String(i),
    name: i ? "External" : "Atlas",
    provider,
    model: "",
    description: "",
    enabled: 1,
    capabilities: i ? "" : "invoke",
  }));
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "New task" }));
  const form = within(screen.getByRole("dialog"));
  expect(form.queryByText(/External/)).toBeNull();
  await user.type(form.getByLabelText("Task title"), "Check status");
  await user.click(form.getByRole("checkbox"));
  await user.click(form.getByRole("button", { name: "Create task" }));
  expect(received[0]).toMatchObject({
    op: "create",
    title: "Check status",
    priority: 2,
    agent: "0",
    approval: true,
    then: null,
  });
});
test("review can reject a memory proposal without executing its text", async () => {
  data.approvals = [
    {
      id: "request",
      resource: "x",
      action: "verify",
      status: "pending",
      summary: "<b>Untrusted</b>",
      requester: "mcp",
      risk: "Proposal",
      created: 1,
      decided: 0,
    },
  ];
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByText("Approvals"));
  await user.click(screen.getByText("<b>Untrusted</b>"));
  await user.click(screen.getByRole("button", { name: "Reject" }));
  expect(received[0]).toEqual({ op: "decide", id: "request", allow: false });
});

test("a Dot defaults to manual handoff, separate from developer credentials", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: /ChatGPT Dot/ }));
  const dialog = within(screen.getByRole("dialog"));
  expect(dialog.queryByPlaceholderText("API key")).toBeNull();
  await user.click(
    dialog.getByRole("button", { name: "Create handoff inbox" }),
  );
  expect(received).toContainEqual(
    expect.objectContaining({
      op: "pair",
      mode: "manual",
      platform: "dots",
      scopes: ["inbox", "work"],
    }),
  );
});
test("Grok Bot can pair with a scoped token without granting memory by default", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: /Grok Bot/ }));
  const dialog = within(screen.getByRole("dialog"));
  await user.selectOptions(dialog.getByRole("combobox"), "token");
  await user.click(dialog.getByRole("button", { name: "Generate token" }));
  expect(received).toContainEqual(
    expect.objectContaining({
      op: "pair",
      mode: "token",
      platform: "grok",
      scopes: ["inbox", "work"],
    }),
  );
});
test("Muse offers a manual handoff and explains connector approval", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: /Meta Muse/ }));
  const dialog = within(screen.getByRole("dialog"));
  expect(dialog.getAllByRole("option")).toHaveLength(1);
  expect(dialog.getByText(/signed Poppy sessions/)).toBeTruthy();
});
test("shared messages render as data and can be filtered by delivery", async () => {
  data.messages = [
    {
      id: 7,
      sender: "user",
      recipient: "test",
      task: null,
      kind: "note",
      content: "<b>Test note</b>",
      time: 3,
      failed: 4,
    },
    {
      id: 8,
      sender: "test",
      recipient: "user",
      task: null,
      kind: "result",
      content: "Example answer",
      time: 5,
    },
  ];
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByText("Agent Inbox"));
  expect(screen.getByText("Example answer")).toBeTruthy();
  await user.click(screen.getByRole("button", { name: "Failed" }));
  expect(screen.getByText("<b>Test note</b>")).toBeTruthy();
  expect(screen.queryByText("Example answer")).toBeNull();
});
test("the runtime selector opens the selected loopback adapter", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByText("Local model"));
  const form = within(screen.getByRole("dialog"));
  await user.click(form.getByRole("button", { name: "OpenClaw" }));
  expect(form.getByDisplayValue("18789")).toBeTruthy();
  expect(form.getByDisplayValue("openclaw/main")).toBeTruthy();
  expect(received).toEqual([]);
});

test("Duet supports a personal bearer credential and explains shared connector scope", async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole("button", { name: /Claude Duet/ }));
  const form = within(screen.getByRole("dialog"));
  expect(form.getByText(/share a fixed credential/)).toBeTruthy();
  await user.click(form.getByRole("button", { name: "Generate token" }));
  expect(received).toContainEqual(
    expect.objectContaining({
      op: "pair",
      platform: "duet",
      mode: "token",
      scopes: ["inbox", "work"],
    }),
  );
});
