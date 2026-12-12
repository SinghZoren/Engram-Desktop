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
