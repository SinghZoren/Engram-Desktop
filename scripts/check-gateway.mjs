// Two independent external MCP clients, an isolated desktop workspace and a real daemon.
import { spawn, execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { createInterface } from "node:readline";
import { once } from "node:events";
import { createServer } from "node:net";
import assert from "node:assert/strict";

const listener = createServer();
listener.listen(0, "127.0.0.1");
await once(listener, "listening");
const port = listener.address().port;
listener.close();
await once(listener, "close");
const dir = mkdtempSync(join(tmpdir(), "engram-inbox-"));
const env = {
  ...process.env,
  ENGRAM_HOME: dir,
  ENGRAM_GATEWAY_PORT: String(port),
};
for (const name of [
  "ENGRAM_PUBLIC_URL",
  "ENGRAM_ISSUER",
  "ENGRAM_INTROSPECTION_URL",
  "ENGRAM_INTROSPECTION_CLIENT",
  "ENGRAM_INTROSPECTION_SECRET",
  "ENGRAM_POPPY_DISCOVERY",
])
  delete env[name];
const exe = (name) =>
  resolve(
    env.ENGRAM_BIN_DIR || "target/debug",
    name + (process.platform === "win32" ? ".exe" : ""),
  );
const cli = (...args) =>
  JSON.parse(
    execFileSync(exe("engram"), args, { env, stdio: "pipe", timeout: 10000 }),
  );
const base = "http://127.0.0.1:" + port;
let core, gateway, desktop, pipe;
const run = (name) => spawn(exe(name), [], { env, stdio: "inherit" });
async function ready(test) {
  for (let i = 0; i < 100; i++) {
    await sleep(60);
    try {
      if (await test()) return;
    } catch {}
  }
  throw Error("Service unavailable");
}
const renderTest = process.argv.includes("--render-test");
const walkthrough = renderTest || process.argv.includes("--walkthrough");
async function inspectDesktop(stage) {
  console.log(stage + (renderTest ? "" : " Close the ENGRAM window to continue."));
  desktop = renderTest
    ? spawn(exe("engram-desktop"), ["--render-test"], { env, stdio: "inherit" })
    : spawn(exe("engram-desktop"), ["--exit-on-close"], { env, stdio: "inherit" });
  const [code] = await once(desktop, "exit");
  assert.equal(code, 0);
  assert.equal(cli("status").protocol, 1);
  console.log("Daemon survived GUI exit.");
}
async function boot() {
  core = run("engram-daemon");
  await ready(() => cli("status").protocol === 1);
  gateway = run("engram-gateway");
  await ready(
    async () =>
      (await (await fetch(base + "/health")).json()).endpoint === base + "/mcp",
  );
}
async function stop(child) {
  if (!child || child.exitCode != null || child.signalCode != null) return;
  const done = once(child, "exit");
  child.kill();
  await done;
}
const version = "2025-11-25";
function client({ id, token }, keyHeader = false) {
  let seq = 0;
  const request = (payload, extra = {}) =>
    fetch(base + "/mcp", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Accept: "application/json, text/event-stream",
        "MCP-Protocol-Version": version,
        ...(keyHeader ? { "x-api-key": token } : { Authorization: "Bearer " + token }),
        ...extra,
      },
      body: JSON.stringify(payload),
      signal: AbortSignal.timeout(5000),
    });
  async function rpc(method, params, notify = false) {
    const payload = { jsonrpc: "2.0", method, params };
    if (!notify) payload.id = ++seq;
    const res = await request(payload);
    const text = await res.text();
    assert(res.ok, method + " " + res.status + " " + text.slice(0, 150));
    if (notify) return;
    const msg = JSON.parse(text);
    if (msg.error) throw Error(JSON.stringify(msg.error));
    assert.equal(msg.id, seq);
    return msg.result;
  }
  async function call(op, args = {}, deny = false) {
    const result = await rpc("tools/call", {
      name: op.startsWith("engram_") ? op : "engram." + op,
      arguments: args,
    });
    assert.equal(
      !!result.isError,
      deny,
      op +
        " " +
        (result.isError
          ? JSON.stringify(result.content)
          : "unexpected permission"),
    );
    return result.structuredContent?.data;
  }
  async function connect() {
    const info = await rpc("initialize", {
      protocolVersion: version,
      clientInfo: { name: "simulated-external", version: "1" },
      capabilities: {},
    });
    assert.deepEqual(info.capabilities.events, {});
    await rpc("notifications/initialized", {}, true);
    const catalog=await rpc("events/list",{});
    assert.equal(catalog.events[0].name,"inbox.message");
    const { tools } = await rpc("tools/list", {});
    assert.equal(tools.length, 40);
    for (const tool of ["gc_post","gc_read","notes_write","proposals_create","votes_cast","plans_submit","jobs_status","sessions_request","t3_request","backlog_list","backlog_write","digest_read","obsidian_list","obsidian_search","obsidian_read","obsidian_write","obsidian_manage"])
      assert(tools.some(t => t.name === "engram_" + tool));
    assert.equal(tools.find(t => t.name === "engram.events.since").annotations.readOnlyHint, true);
    assert.notEqual(tools.find(t => t.name === "engram.messages.send").annotations?.readOnlyHint, true);
    assert.equal(
      (
        await call("agent.register", {
          capabilities: ["inbox", "work", "search", "propose", "messages"],
        })
      ).agent,
      id,
    );
    const capabilities = await call("agent.get_capabilities");
    assert.equal(capabilities.agent, id);
    assert.equal(capabilities.server_tool_count, 40);
    assert.deepEqual(capabilities.available_events, ["inbox.message"]);
  }
  return { request, connect, call, rpc };
}
try {
  await boot();
  await stop(gateway);
  const manage = (action) =>
    cli("personal", "gateway", action, "--port", String(port));
  const preferences = { port, public_url: "https://agents.example.org" };
  const save = (origin) => cli("personal", "gateway", "save", "--port", String(port), "--public-url", origin);
  assert.equal(manage("detect").saved, null);
  assert.deepEqual(save("https://Agents.example.org/").saved, preferences);
  assert.equal(manage("detect").health, null);
  for (const origin of ["https://agents.example.org/mcp", "http://example.org", "https://a@agents.example.org", "https://example.org/?secret=test"]) {
    assert.throws(() => save(origin));
    assert.deepEqual(manage("detect").saved, preferences);
  }
  assert.equal(save("").saved.public_url, "");
  assert.equal(manage("start").health.service, "engram-gateway");
  assert.equal(manage("detect").health.tool_count, 40);
  assert.deepEqual(manage("detect").health.events, ["inbox.message"]);
  assert.deepEqual(save(preferences.public_url).saved, preferences);
  assert.equal(manage("status").health.endpoint, base + "/mcp");
  assert.equal(manage("status").managed, true);
  assert.equal(manage("stop").health, null);
  assert.throws(() =>
    cli(
      "personal",
      "gateway",
      "start",
      "--port",
      String(port),
      "--public-url",
      "http://insecure.example",
    ),
  );
  assert.equal(
    cli(
      "personal",
      "gateway",
      "start",
      "--port",
      String(port),
      "--public-url",
      "https://agents.example.org",
    ).health.endpoint,
    "https://agents.example.org/mcp",
  );
  assert.equal((await fetch(base + "/mcp", { method: "POST" })).status, 403);
  assert.equal(manage("stop").health, null);
  await stop(core);
  const cleanRestart = { ...env };
  delete cleanRestart.ENGRAM_GATEWAY_PORT;
  core = spawn(exe("engram-daemon"), [], { env: cleanRestart, stdio: "inherit" });
  await ready(() => cli("status").protocol === 1);
  const restored = cli("personal", "gateway", "detect");
  assert.equal(restored.port, port);
  assert.deepEqual(restored.saved, preferences);
  assert.equal(restored.health, null);
  assert.equal(restored.managed, false);
  assert.equal(manage("resume").health.endpoint, "https://agents.example.org/mcp");
  assert.equal(manage("resume").managed, true);
  assert.equal(manage("stop").managed, false);
  console.log("Gateway settings survived Core restart without starting a listener.");
  gateway = run("engram-gateway");
  await ready(async () => (await fetch(base + "/health")).ok);
  // Exercise OAuth resource metadata and gated experimental discovery in isolation.
  await stop(gateway);
  gateway = spawn(exe("engram-gateway"), [], {
    env: {
      ...env,
      ENGRAM_PUBLIC_URL: "https://gateway.example.org",
      ENGRAM_ISSUER: "https://auth.example.org",
      ENGRAM_INTROSPECTION_URL: "https://auth.example.org/introspect",
      ENGRAM_INTROSPECTION_CLIENT: "test",
      ENGRAM_INTROSPECTION_SECRET: "dummy",
      ENGRAM_POPPY_DISCOVERY: "1",
    },
    stdio: "inherit",
  });
  await ready(async () => (await (await fetch(base + "/health")).json()).oauth);
  assert.equal((await (await fetch(base + "/health")).json()).oauth_issuer, "https://auth.example.org");
  const resource = await (
    await fetch(base + "/.well-known/oauth-protected-resource/mcp")
  ).json();
  assert.equal(resource.resource, "https://gateway.example.org/mcp");
  assert.deepEqual(resource.authorization_servers, [
    "https://auth.example.org",
  ]);
  const discovery = await (
    await fetch(base + "/.well-known/poppy.json")
  ).json();
  assert.equal(discovery.apis[0].url, resource.resource);
  await stop(gateway);
  gateway = run("engram-gateway");
  await ready(async () => (await fetch(base + "/health")).ok);
  assert.equal((await fetch(base + "/.well-known/poppy.json")).status, 404);
  if (walkthrough)
    await inspectDesktop("Inspect the empty workspace and connector setup.");
  const pair = (name, platform, scopes) =>
    cli("personal", "pair", name, "--platform", platform, "--scopes", scopes);
  const a = pair("Claude", "duet", "inbox,work,messages,propose"),
    b = pair("Muse", "muse", "inbox,work,search");
  const state = () => cli("personal", "inbox");
  assert(state().connections.every((c) => !c.authenticated && !c.active));
  let first = client(a),
    second = client(b);
  assert.equal((await client({ token: "eg_invalid" }).request({})).status, 401);
  assert.equal((await (await fetch(base + "/health")).json()).api_key_header, true);
  const alt = client(a, true);
  await alt.connect();
  assert.equal((await first.request({}, { "x-api-key": b.token })).status, 401);
  assert.equal((await client({ token: "Bearer " + a.token }, true).request({})).status, 401);
  assert.equal((await client({ token: "eg_invalid" }, true).request({})).status, 401);
  await alt.call("memory.search", { query: "" }, true);
  assert.equal(
    (await first.request({}, { Origin: "https://example.org" })).status,
    403,
  );
  await Promise.all([first.connect(), second.connect()]);
  assert(
    (await first.call("workspace.get_context")).peers.some(
      (p) => p.id === b.id,
    ),
  );
  await first.call("memory.search", { query: "" }, true);
  await second.call(
    "messages.send",
    { to: a.id, content: "restricted", key: "deny" },
    true,
  );
  console.log(
    "Two MCP clients authenticated. All 40 tools discovered. Scope escalation rejected.",
  );
  cli("memory", "add", "Launch window is October. Send the preview to the design team first.");
  cli("memory", "add", "Private launch notes", "--private");
  const id = cli(
    "tasks",
    "create",
    "Prepare a launch brief",
    "--agent",
    a.id,
    "--then",
    b.id,
  ).id;
  assert.equal((await second.call("tasks.list")).length, 0);
  await second.call("tasks.claim", { id, key: "claim" }, true);
  const item = (await first.call("inbox.list")).find((m) => m.task === id);
  assert(item);
  await second.call("inbox.acknowledge", { id: item.id }, true);
  await first.call("inbox.acknowledge", { id: item.id });
  const claim = await first.call("tasks.claim", { id, key: "claim" });
  assert.deepEqual(
    await first.call("tasks.claim", { id, key: "claim" }),
    claim,
  );
  await first.call("tasks.claim", { id, key: "another" }, true);
  await first.call("tasks.update", {
    id,
    lease: claim.lease,
    progress: 50,
    detail: "Gathering launch dates",
    key: "progress",
  });
  if (walkthrough) await inspectDesktop("Inspect Claude at 50% before restart.");
  const note = {
    to: b.id,
    content: "Can you check the October launch window against the project notes?",
    key: "send",
  };
  await first.call("messages.send", note);
  await first.call("messages.send", note);
  await first.call(
    "messages.send",
    { ...note, content: "Duplicate key" },
    true,
  );
  const suggestion = "Use captions for every video preview.";
  const { proposal } = await first.call("memory.propose", {
    content: suggestion, kind: "preference", key: "captions",
  });
  const searchCaptions = () => second.call("memory.search", { query: "captions" });
  assert.deepEqual(await searchCaptions(), []);
  const review = cli("approvals").find((item) => item.resource === proposal);
  cli("decide", review.id, "--approve");
  const [approved] = await searchCaptions();
  assert.equal(approved.content, suggestion);
  assert.equal(approved.source, a.id);
  assert.deepEqual(await second.call("memory.search", {query:"Private"}), []);
  await first.call("memory.propose", {
    content: "Move the launch to the first Tuesday in October.",
    key: "proposal",
  });
  await stop(gateway);
  await stop(core);
  await boot();
  first = client(a);
  second = client(b);
  await Promise.all([first.connect(), second.connect()]);
  assert.equal((await searchCaptions())[0].content, suggestion);
  assert.equal((await first.call("tasks.list"))[0].status, "running");
  const result = {
    id,
    lease: claim.lease,
    summary: "Launch brief ready for review.",
    artifact: "https://example.org/brief",
    key: "result",
  };
  await second.call("tasks.submit_result", result, true);
  await first.call(
    "tasks.submit_result",
    { ...result, artifact: "file:///private" },
    true,
  );
  await first.call("tasks.submit_result", result);
  await first.call("tasks.submit_result", result);
  const pending = await second.call("inbox.list");
  assert.equal(pending.filter((m) => m.kind === "note").length, 1);
  assert(
    pending.some(
      (m) => m.kind === "handoff" && m.content.includes(result.summary),
    ),
  );
  const follow = pending.find((m) => m.kind === "assignment").task;
  for (const m of pending) await second.call("inbox.acknowledge", { id: m.id });
  assert.equal((await second.call("inbox.list")).length, 0);
  assert.equal((await second.call("messages.read")).length, pending.length);
  const shared = await second.call("memory.search", { query: "launch" });
  assert.equal(shared.length, 1);
  assert.equal(shared[0].content, "Launch window is October. Send the preview to the design team first.");
  const next = await second.call("tasks.claim", { id: follow, key: "review" });
  assert.equal(next.task.previous_artifact, result.artifact);
  await second.call("tasks.submit_result", {
    id: follow,
    lease: next.lease,
    summary: "October confirmed against shared memory.",
    key: "final",
  });
  assert.equal(
    cli("tasks", "list").filter((t) => t.status === "completed").length,
    2,
  );
  assert.equal(state().messages.filter((m) => m.kind === "result").length, 2);
  assert(
    state().connections.every(
      (c) =>
        c.authenticated &&
        c.active &&
        c.checked &&
        c.inspected &&
        c.observed.includes("tools.list"),
    ),
  );
  assert(!JSON.stringify(state()).includes(a.token));
  console.log(
    "Lease and message recovered after restart. Results, acknowledgments, handoff, review and shared memory passed.",
  );
  const ownerNote = "Please check the captions on the preview before sharing it.";
  const transcript = execFileSync(exe("engram"), ["shell"], {
    env, encoding: "utf8", timeout: 12000,
    input: `@Muse\n/send ${ownerNote}\n/inbox\n/exit\n`,
  });
  assert.match(transcript, /Note queued/);
  assert(transcript.includes(ownerNote));
  assert.equal((await second.call("inbox.list"))[0].content, ownerNote);
  assert(!(await first.call("inbox.list")).some((item) => item.content === ownerNote));
  let linked;
  {
    const reviewers = [];
    for (const [name, platform] of [["ChatGPT", "dots"], ["Grok", "grok"]]) {
      const assistant = client(pair(name, platform, "inbox,search,messages,propose"));
      await assistant.connect();
      await assistant.call("memory.search", { query: "preview" });
      reviewers.push(assistant);
    }
    await second.call("engram_gc_read", {}, true);
    await first.call("engram_obsidian_list",{},true);
    const vault=join(dir,"Obsidian");
    mkdirSync(join(vault,".obsidian"),{recursive:true});
    cli("integrations","obsidian.connect","--path",vault);
    const grant=(id,level)=>cli("integrations","obsidian.access","--agent",id,"--level",level);
    grant(a.id,"write");
    grant(b.id,"read");
    const mkdir={action:"mkdir",path:"Projects/Engram",key:"folder"};
    await first.call("engram_obsidian_manage",mkdir);
    assert.equal((await second.call("engram_obsidian_list")).items[0].path,"Projects");
    const notePath="Projects/Engram/Next.md";
    const write={mode:"create",path:notePath,content:"# Next steps\n[[Release]]",key:"draft"};
    await second.call("engram_obsidian_write",write,true);
    const made=await first.call("engram_obsidian_write",write);
    assert.deepEqual(await first.call("engram_obsidian_write",write),made);
    const original=await second.call("engram_obsidian_read",{path:notePath});
    assert.equal(original.hash,made.hash);
    assert.equal((await second.call("engram_obsidian_search",{query:"Release"})).total,1);
    const editNote={...write,mode:"append",expected:made.hash,content:"\n- [ ] Verify",key:"append"};
    const updated=await first.call("engram_obsidian_write",editNote);
    assert.equal(readFileSync(join(vault,updated.previous),"utf8"),original.content);
    await first.call("engram_obsidian_write",{...editNote,key:"stale"},true);
    for(const path of ["../escape.md","/absolute.md","C:/outside.md","folder\\escape.md",".obsidian/config.md","config.md:evil.md","CON.md"]){
      await first.call("engram_obsidian_write",{...write,path,key:"bad-path"},true);
    }
    const moved=await first.call("engram_obsidian_manage",{action:"move",path:notePath,to:"Projects/Ready.md",expected:updated.hash,key:"rename"});
    const trashed=await first.call("engram_obsidian_manage",{action:"trash",path:moved.path,expected:moved.hash,key:"archive"});
    assert(readFileSync(join(vault,trashed.backup),"utf8").endsWith("Verify"));
    await first.call("engram_obsidian_write",{...write,path:"Projects/Map.canvas",content:'{"nodes":[],"edges":[]}',key:"canvas"});
    await first.call("engram_obsidian_write",{...write,path:"Projects/Readme.md",key:"readme"});
    grant(b.id,"off");
    await second.call("engram_obsidian_list",{},true);
    console.log("Obsidian access, notes, search, linking, Canvas, history, conflicts, move, trash and path restrictions verified.");
    const shared = {project:"Preview",origin:"internal"};
    const msg = { ...shared, body:"Which screenshots still need captions?", key:"room-post" };
    const posted = await first.call("engram_gc_post",msg);
    assert.deepEqual(await first.call("engram_gc_post",msg),posted);
    await reviewers[0].call("engram_gc_post",{...shared,reply_to:posted.seq,body:"Only the settings screen. The other five are ready.",key:"reply"});
    const note = await reviewers[1].call("engram_notes_write",{...shared,body:"Review the captions on the settings screen.",key:"new-note"});
    const edit = {id:note.id,version:1,body:"Five of six screenshots are ready. Check the settings caption before publishing.",origin:"internal",key:"edit-note"};
    await first.call("engram_notes_write",edit);
    await reviewers[0].call("engram_notes_write",edit,true);
    const idea = await first.call("engram_proposals_create",{...shared,title:"Include a short setup checklist",body:"Put the three setup steps below the first screenshot.",key:"idea"});
    const ballot = {proposal:idea.id,revision:0,choice:"yes",key:"vote-idea"};
    await first.call("engram_votes_cast",ballot,true);
    for (const member of reviewers) await member.call("engram_votes_cast",ballot);
    const revision = await first.call("engram_plans_submit",{proposal:idea.id,revision:0,kind:"report",body:"Summarize the README in three steps.",origin:"internal",key:"submit-report"});
    assert.equal(revision.revision,1);
    await reviewers[0].call("engram_votes_cast",{...ballot,revision:1,plan_hash:revision.hash,key:"review-plan"});
    const history = await reviewers[1].call("engram_gc_read",{project:shared.project});
    assert.equal(history.notes[0].version,2);
    assert.equal(history.proposals[0].yes_count,1);
    assert.equal((await first.call("engram_jobs_status",{proposal:idea.id})).state,"unprepared");
    assert(!JSON.stringify(history).includes(ownerNote));
    const issue={project:"Desktop",kind:"bug",priority:"high",state:"open",origin:"internal",title:"Keep drafts when switching rooms",body:"Return to the original conversation and check that the unsent message is still there.",key:"backlog-draft"};
    await second.call("engram_backlog_write",issue,true);
    await second.call("engram_digest_read",{},true);
    const item=await first.call("engram_backlog_write",issue);
    assert.deepEqual(await first.call("engram_backlog_write",issue),item);
    linked=item.id;
    const current=await reviewers[0].call("engram_backlog_list",{state:"open"});
    assert.equal(current.items[0].id,linked);
    const active={...issue,id:linked,version:1,state:"doing",key:"working"};
    await reviewers[0].call("engram_backlog_write",active);
    await reviewers[1].call("engram_backlog_write",active,true);
    await reviewers[1].call("engram_backlog_write",{...issue,priority:"normal",kind:"feature",title:"Jump to the first unread reply",body:"Scroll to the first new message when you reopen a conversation.",key:"unread"});
    await first.call("engram_backlog_write",{...issue,priority:"low",state:"done",title:"Fix the cropped app icon",body:"Check the new icon at both menu bar sizes.",key:"icon"});
    const digest=await reviewers[1].call("engram_digest_read",{days_ago:0});
    assert.equal(digest.done[0].title,"Fix the cropped app icon");
    assert(!JSON.stringify(digest).includes(ownerNote));
    assert(!digest.pending_now.some(i=>i.name==="Owner review"));
    console.log("Backlog sharing, stale edits, access restrictions and daily digest verified.");
    console.log("Group chat, replies, shared note revisions, proposal voting and owner-only report staging passed.");
  }
  if (walkthrough || process.argv.includes("--show"))
    await inspectDesktop("Inspect the completed handoff and inbox.");
  if (renderTest) {
    const room = await first.call("engram_gc_read");
    const post = room.entries.find(item => item.actor === "user" && item.kind === "post");
    assert.equal(post.body, "What should we include in the setup checklist?");
    assert.equal(post.recipients, 3);
    assert.equal(room.notes[0].body, "Check that the assistant can read its own inbox.");
    assert.equal(room.proposals[0].title, "Add a connection test");
    assert(room.proposals[1].ballots.some(v => v.voter === "user" && v.choice === "yes"));
    assert.equal(room.proposals[1].yes_count, 1);
    const inbox = await first.call("inbox.list");
    assert.equal(inbox.filter(item => item.group_seq === post.seq).length, 1);
    const after = await first.call("engram_gc_read");
    assert.equal(after.entries.find(item => item.seq === post.seq).picked_up, 1);
    console.log("Desktop keyboard send, group receipts, shared note, proposal and advisory vote verified over MCP.");
  }
  const coding = {backlog:linked,tool:"codex",title:"Add a test",project:"Engram",body:"Cover the offline case.",origin:"internal",key:"coding-request"};
  await second.call("engram_sessions_request",coding,true);
  await first.call("engram_sessions_request",{...coding,tool:"shell"},true);
  const asked = await first.call("engram_sessions_request",coding);
  assert.equal(asked.state,"requested");
  assert.deepEqual(await first.call("engram_sessions_request",coding),asked);
  const requestState = await first.call("engram_jobs_status",{proposal:asked.proposal});
  assert.equal(requestState.state,"requested");
  assert.equal(requestState.backlog,linked);
  assert.equal((await first.call("engram_backlog_list",{state:"doing"})).items[0].session,asked.proposal);
  await first.call("engram_sessions_request",{...coding,tool:"claude",backlog:undefined,review_of:asked.proposal,key:"premature-review"},true);
  assert(!("spec" in requestState));
  const turn = {...coding, backlog:undefined, model:"test-model", key:"t3-turn"};
  await second.call("engram_t3_request",turn,true);
  await first.call("engram_t3_request",{...turn, model:"--invalid"},true);
  await first.call("engram_t3_request",{...turn, new_repo:"../bad"},true);
  const t3 = await first.call("engram_t3_request",turn);
  assert(t3.requires_owner);
  assert.deepEqual(await first.call("engram_t3_request",turn),t3);
  const detail=await first.call("engram_jobs_status",{proposal:t3.proposal});
  assert.equal(detail.t3.model,"test-model");
  assert.equal(detail.t3.root,t3.proposal);
  assert.equal(detail.state,"requested");
  assert(!("thread" in detail.t3));
  console.log("Coding requests verified. Unprivileged and unsupported requests rejected. No coding tool opened.");
  const peer = pair("Researcher", "custom", "inbox,work,search,messages,propose");
  const other = client(peer);
  await other.connect();
  const eventArgs = {name:"inbox.message",arguments:{kind:"note"},delivery:{mode:"webhook",url:"https://127.0.0.1/blocked",secret:"whsec_"+Buffer.alloc(32).toString("base64")}};
  await assert.rejects(other.rpc("events/subscribe", eventArgs), /-32015/);
  await other.rpc("events/unsubscribe", {...eventArgs,delivery:{mode:"webhook",url:"https://example.org/callback"}});
  const feed = await other.call("events.since");
  const wait = other.call("inbox.wait", {cursor:feed.cursor, seconds:3});
  await sleep(100);
  const post = {to:peer.id,content:"Check the source",source:"email · forwarded",key:"origin"};
  const sent = await first.call("messages.send",post);
  assert.deepEqual(await first.call("messages.send",post),sent);
  const arrival = await wait;
  assert.equal(arrival.unread,1);
  assert.equal(arrival.events[0].kind,"inbox");
  assert.deepEqual((await other.call("events.since",{cursor:arrival.cursor})).events,[]);
  const [mail] = await other.call("inbox.list");
  assert.equal(mail.sender_name,"Claude");
  assert.equal(mail.source,post.source);
  const reply = {to:a.id, reply_to:sent.id, content:"Yes", key:"answer"};
  await other.call("messages.send",{...reply,to:b.id},true);
  await other.call("messages.send",reply);
  const thread = await first.call("messages.read",{conversation_id:sent.id});
  assert.equal(thread.length,2);
  assert.equal(thread[0].reply_to,mail.id);
  assert.equal(thread[1].receipt,"delivered");
  assert.deepEqual(await second.call("messages.read",{conversation_id:sent.id}),[]);
  await other.call("inbox.acknowledge",{id:mail.id});
  assert.equal((await first.call("messages.read",{conversation_id:sent.id}))[1].receipt,"acknowledged");
  const brief = {to:peer.id,title:"Review launch",brief:"Check the release checklist",priority:3,deadline:Date.now()+600000,acceptance_criteria:["Two findings"],constraints:"Use only the supplied source",output_format:"Markdown",key:"peer-task"};
  const requested = await first.call("tasks.request",brief);
  assert.equal(requested.status,"waiting_for_approval");
  assert.deepEqual(await first.call("tasks.request",brief),requested);
  await first.call("tasks.request",{...brief,title:"Changed"},true);
  await other.call("tasks.get",{id:requested.id},true);
  await other.call("tasks.claim",{id:requested.id,key:"early"},true);
  assert.equal((await other.call("inbox.list")).length,0);
  const reviewOf = (resource) => cli("approvals").find(x=>x.resource===resource && x.status==="pending").id;
  cli("decide",reviewOf(requested.id),"--approve");
  const lease = await other.call("tasks.claim",{id:requested.id,key:"claim"});
  await second.call("tasks.get",{id:requested.id},true);
  const bundle = await first.call("tasks.get",{id:requested.id});
  assert.equal(bundle.task.owner_name,"Researcher");
  assert.equal(bundle.task.status,"running");
  assert.deepEqual(bundle.task.brief_data.acceptance_criteria, brief.acceptance_criteria);
  const attachment = {to:a.id, task:requested.id, filename:"preview.md",data:"AAEC",key:"first_chunk",more:true};
  const chunk = await other.call("artifacts.put",attachment);
  assert.equal(chunk.offset,3);
  const file = await other.call("artifacts.put",{...attachment,more:false,data:"AwQ=",offset:chunk.offset,key:"second_chunk"});
  assert.equal(file.size,5);
  assert.equal((await first.call("artifacts.read",{id:file.id})).data,"AAECAwQ=");
  await second.call("artifacts.read",{id:file.id},true);
  assert.equal((await first.call("search",{query:"preview"})).artifacts[0].sha256,file.sha256);
  await other.call("tasks.submit_result",{id:requested.id,lease:lease.lease,summary:"Two findings",key:"result"});
  assert.equal((await first.call("tasks.get",{id:requested.id})).task.status,"completed");
  assert.equal((await first.call("inbox.list")).filter(x=>x.task===requested.id && x.kind==="result").length,1);
  const proposalArgs = {content:"Confidential zebra",source:"Project email",tags:["draft"],confidence:80,project:"Docs",key:"suggest"};
  const suggestionId=(await other.call("memory.propose",proposalArgs)).proposal;
  assert.equal((await other.call("memory.proposals",{status:"pending"}))[0].proposal,suggestionId);
  cli("decide",reviewOf(suggestionId),"--approve","--audience",peer.id);
  const [only] = await other.call("memory.search",{query:"zebra"});
  assert.equal(only.provenance,proposalArgs.source);
  assert.equal((await other.call("memory.proposals"))[0].status,"approved");
  assert.deepEqual(await second.call("memory.search",{query:"zebra"}),[]);
  assert.deepEqual((await second.call("search",{query:"zebra"})).memory,[]);
  const edit = {target:only.id,expected:only.updated,action:"edit",content:"Corrected zebra",key:"correct"};
  const update = await other.call("memory.propose",edit);
  cli("decide",reviewOf(update.proposal),"--approve");
  const [updated] = await other.call("memory.search",{query:"zebra"});
  assert.equal(updated.content,edit.content);
  await other.call("memory.propose",{...edit,key:"stale"},true);
  await other.call("memory.propose",{action:"delete",target:only.id,expected:updated.updated,key:"delete"});
  cli("decide",reviewOf(only.id),"--approve");
  assert.deepEqual(await other.call("memory.search",{query:"zebra"}),[]);
  const question = await other.call("decisions.request",{question:"Which format?",options:["PDF","Markdown"],key:"choice"});
  cli("answer",question.id,"2");
  assert.equal((await other.call("decisions.list"))[0].answer,"Markdown");
  const rotated=cli("personal","rotate",peer.id,"--days","7");
  assert.equal((await other.request({})).status,401);
  assert.equal((await client(rotated).call("agent.get_capabilities")).agent,peer.id);
  cli("personal","revoke",peer.id);
  assert((await first.call("events.since")).events.some(e=>e.kind==="peer.revoked" && e.actor===peer.id));
  console.log("Event discovery, waiting, scoped threads, peer tasks, attachments, proposals, questions and key rotation passed.");
  pipe = spawn(exe("engram-gateway"), ["--stdio", "--claude-channel"], {
    env: { ...env, ENGRAM_ACCESS_TOKEN: a.token },
    stdio: ["pipe", "pipe", "inherit"],
  });
  const lines = createInterface({ input: pipe.stdout })[Symbol.asyncIterator]();
  const send = (method, params, id) =>
    pipe.stdin.write(
      JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n",
    );
  async function receive(id) {
    let timer;
    try {
      const timeout = new Promise((_, reject) => {
        timer = setTimeout(() => reject(Error("Stdio timeout")), 5000);
      });
      for (;;) {
        const line = await Promise.race([lines.next(), timeout]);
        if (line.done) throw Error("Stdio closed");
        const item = JSON.parse(line.value);
        if (item.id === id) return item.result;
      }
    } finally {
      clearTimeout(timer);
    }
  }
  send(
    "initialize",
    {
      protocolVersion: version,
      clientInfo: { name: "test", version: "1" },
      capabilities: {},
    },
    1,
  );
  const initialized = await receive(1);
  assert.deepEqual(initialized.capabilities.experimental["claude/channel"],{});
  send("notifications/initialized", {});
  const notice = JSON.parse((await lines.next()).value);
  assert.equal(notice.method,"notifications/claude/channel");
  assert(!JSON.stringify(notice).includes("Two findings"));
  const capabilities = { name: "engram.agent.get_capabilities", arguments: {} };
  send("tools/call", capabilities, 2);
  assert.equal((await receive(2)).structuredContent.data.agent, a.id);
  cli("personal", "revoke", a.id);
  send("tools/call", capabilities, 3);
  assert.equal((await receive(3)).isError, true);
  console.log("Scoped stdio and revocation within an open session passed.");
  assert.equal((await first.request({})).status, 401);
  assert.equal((await second.call("agent.get_capabilities")).agent, b.id);
  assert.equal((await alt.request({})).status, 401);
  assert.throws(() => pair("Muse", "muse", "inbox"), /name is already in use/);
  const replacement = pair("Claude", "duet", "inbox");
  assert.notEqual(replacement.id, a.id);
  const fresh = client(replacement, true);
  await fresh.connect();
  assert.equal((await first.request({})).status, 401);
  assert.equal((await alt.request({})).status, 401);
  assert.equal((await fresh.call("inbox.list")).length, 0);
  assert(state().connections.find((c) => c.agent === a.id).revoked);
  cli("personal", "revoke", replacement.id);
  const again = pair("  CLAUDE  ", "duet", "inbox");
  await client(again).connect();
  assert.equal((await fresh.request({})).status, 401);
  assert.equal((await second.call("agent.get_capabilities")).agent, b.id);
  const names = cli("agents", "list");
  for (const [id, name] of [[a.id, "Claude (revoked 1)"], [replacement.id, "Claude (revoked 2)"]]) {
    const archived = names.find((agent) => agent.id === id);
    assert.equal(archived.enabled, 0);
    assert.equal(archived.name, name);
  }
  const oauth = (name) => cli("personal", "pair", name, "--mode", "oauth",
    "--issuer", "https://auth.example.org", "--subject", "user", "--client", "app");
  const longName = "猫".repeat(20);
  const original = oauth(longName);
  assert.throws(() => oauth("Same grant"), /already connected/);
  cli("personal", "revoke", original.id);
  assert.notEqual(oauth(longName).id, original.id);
  assert(Buffer.byteLength(cli("agents","list").find((x) => x.id === original.id).name) <= 60);
  console.log("Key headers, revocation, name reuse, OAuth binding and isolated replacement inboxes passed.");
} finally {
  await stop(pipe);
  await stop(desktop);
  await stop(gateway);
  await stop(core);
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
}
