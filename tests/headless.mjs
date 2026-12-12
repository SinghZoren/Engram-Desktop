import { spawn, execFileSync } from "node:child_process";
import {
  mkdtempSync,
  readFileSync,
  renameSync,
  writeFileSync,
  existsSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as sleep } from "node:timers/promises";
import assert from "node:assert/strict";
const dir = mkdtempSync(join(tmpdir(), "engram-"));
const env = { ...process.env, ENGRAM_HOME: dir };
const exe = (name) =>
  resolve(
    process.env.ENGRAM_BIN_DIR || "target/debug",
    name + (process.platform === "win32" ? ".exe" : ""),
  );
const cli = (...args) =>
  JSON.parse(execFileSync(exe("engram"), args, { env, stdio: "pipe" }));
const start = async () => {
  const server = spawn(exe("engram-daemon"), ["--mcp"], {
    env,
    stdio: "inherit",
  });
  for (let i = 0; i < 100; i++) {
    await sleep(30);
    try {
      if (cli("status").protocol === 1) return server;
    } catch {}
  }
  server.kill();
  throw Error("Core did not start");
};
let core, mcp;
try {
  if (process.platform === "win32") {
    // PowerShell must receive EOF while the automatically started Core stays up.
    try {
      const output = execFileSync("powershell.exe", [
        "-NoProfile", "-NonInteractive", "-Command",
        '$lines = @("/status", "/exit") | & $env:ENGRAM_TEST_CLI; $lines',
      ], {
        env: { ...env, ENGRAM_TEST_CLI: exe("engram") },
        encoding: "utf8", timeout: 15000, windowsHide: true,
      });
      assert.match(output, /Core online/);
      assert.equal(cli("status").protocol, 1);
    } finally {
      if (existsSync(join(dir, "session.json"))) cli("daemon", "stop");
    }
    for (let i = 0; i < 100 && existsSync(join(dir, "session.json")); i++)
      await sleep(30);
  }
  core = await start();
  const session = join(dir, "session.json");
  const saved = readFileSync(session);
  writeFileSync(
    session,
    JSON.stringify({ ...JSON.parse(saved), secret: "wrong" }),
  );
  assert.throws(() => cli("status"));
  writeFileSync(session, saved);
  assert.throws(() =>
    execFileSync(exe("engram-daemon"), [], {
      env,
      stdio: "pipe",
      timeout: 3000,
    }),
  );
  const a = cli("agents", "add", "Research").id;
  const b = cli("agents", "add", "Editing").id;
  assert.equal(cli("agents", "list").length, 2);
  cli("memory", "add", "Hidden", "--private");
  cli("memory", "add", "Shared record");
  const id = cli("tasks", "create", "Demo", "--agent", a, "--then", b).id;
  mcp = spawn(exe("engram-mcp"), [], {
    env,
    stdio: ["pipe", "pipe", "inherit"],
  });
  const lines = createInterface({ input: mcp.stdout })[Symbol.asyncIterator]();
  let seq = 0;
  async function rpc(method, params, notify = false) {
    const data = { jsonrpc: "2.0", method, params };
    if (!notify) data.id = ++seq;
    mcp.stdin.write(JSON.stringify(data) + "\n");
    if (notify) return;
    for (;;) {
      let timer;
      const line = await Promise.race([
        lines.next(),
        new Promise((_, reject) => {
          timer = setTimeout(() => reject(Error("MCP timeout")), 4000);
        }),
      ]).finally(() => clearTimeout(timer));
      if (line.done) throw Error("MCP closed");
      const msg = JSON.parse(line.value);
      if (msg.id === seq) {
        assert.ok(msg.result, JSON.stringify(msg));
        return msg.result;
      }
    }
  }
  const tool = (name, args = {}) =>
    rpc("tools/call", { name, arguments: args });
  await rpc("initialize", {
    protocolVersion: "2025-11-25",
    capabilities: {},
    clientInfo: { name: "engram-tests", version: "1" },
  });
  await rpc("notifications/initialized", {}, true);
  const list = await rpc("tools/list", {});
  assert.equal(list.tools.length, 9);
  assert.equal((await tool("agents.list")).structuredContent.data.length, 2);
  assert.equal(
    (await tool("workspace.get_context")).structuredContent.data.workspace,
    "local",
  );
  assert.equal((await tool("tasks.get", { id })).isError, true);
  assert.equal(
    (await tool("memory.search", { query: "" })).structuredContent.data.length,
    1,
  );
  await tool("memory.propose", { content: "Remember this" });
  const draft = (await tool("tasks.create", { agent: a, title: "Review me" }))
    .structuredContent.data.id;
  assert.equal((await tool("tasks.list")).structuredContent.data.length, 1);
  assert.equal(
    (await tool("tasks.get", { id: draft })).structuredContent.data.task.status,
    "waiting_for_approval",
  );
  await tool("messages.post", {
    to: b,
    task: draft,
    content: "Ready for review",
  });
  await tool("tasks.update", { id: draft });
  assert.equal(cli("tasks", "get", draft).task.status, "cancelled");
  assert.equal(
    cli("approvals").filter((x) => x.status === "pending").length,
    1,
  );
  mcp.stdin.end();
  for (
    let i = 0;
    i < 60 &&
    cli("tasks", "list").filter((t) => t.status === "completed").length < 2;
    i++
  )
    await sleep(180);
  assert.equal(
    cli("tasks", "list").filter((t) => t.status === "completed").length,
    2,
  );
  cli("daemon", "stop");
  for (let i = 0; core.exitCode === null && i < 50; i++) await sleep(30);
  const relocate = () => execFileSync(exe("engram-daemon"), ["--move-vault", dir], {env, stdio: "pipe", timeout: 6000});
  relocate();
  const vault = join(dir, "Engram Vault");
  assert(existsSync(join(vault, "engram.sqlite")));
  assert(existsSync(join(dir, "engram.sqlite")));
  assert.throws(relocate, /already exists/);
  renameSync(vault, vault + ".offline");
  assert.throws(() => execFileSync(exe("engram-daemon"), [], {env, stdio:"pipe", timeout:3000}), /Reconnect the drive/);
  assert(!existsSync(vault));
  renameSync(vault + ".offline", vault);
  core = await start();
  cli("memory", "add", "After moving");
  cli("daemon", "stop");
  for (let i = 0; core.exitCode === null && i < 50; i++) await sleep(30);
  core = await start();
  assert.equal(cli("memory", "search", "After").length, 1);
  assert.equal(cli("tasks", "get", id).task.status, "completed");
  assert.equal(cli("memory", "search", "Hidden").length, 1);
  const pending = cli("approvals").find((a) => a.status === "pending");
  const sessionOutput = execFileSync(exe("engram"), [], {
    env, encoding: "utf8", timeout: 12000,
    input: [
      "/save Pinecone spec", "/private Pinecone secret", "Pinecone",
      "/agents", "@Research", "/ask Summarize the project", "/tasks",
      "/connect Unattended", "/review", "/approve " + pending.id, "/exit",
    ].join("\n") + "\n",
  });
  assert.match(sessionOutput, /Private +Pinecone secret/);
  assert.match(sessionOutput, /Shared +Pinecone spec/);
  assert.match(sessionOutput, /Task queued/);
  assert.match(sessionOutput, /Summarize the project/);
  assert.match(sessionOutput, /requires a private terminal/);
  assert.match(sessionOutput, /needs an interactive terminal/);
  assert.equal(cli("approvals").find((a) => a.id === pending.id).status, "pending");
  assert.equal(cli("agents", "list").length, 2);
  cli("daemon", "stop");
  console.log(
    "Headless integration passed · CLI, authenticated IPC, single writer, all nine MCP tools, handoff, vault move, missing drive, restart",
  );
} finally {
  if (mcp && mcp.exitCode === null) mcp.kill();
  if (core && core.exitCode === null) core.kill();
  await sleep(150);
  if (existsSync(dir))
    rmSync(dir, { recursive: true, force: true, maxRetries: 4 });
}
