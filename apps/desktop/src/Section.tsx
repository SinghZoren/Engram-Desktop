import { useEffect, useState, type ReactNode } from "react";
import {
  Bot,
  MessagesSquare,
  Database,
  LockKeyhole,
  Play,
  ShieldCheck,
  Workflow,
  ArrowRight,
  Sun,
  Moon,
  Search,
  HardDrive,
  Power,
  KeyRound,
  Clock,
  Network,
} from "lucide-react";
import { Button } from "./components/ui/button";
import {
  active,
  call,
  eligible,
  nice,
  person,
  providers,
  useUI,
  when,
  type Page,
  type Memory,
} from "./model";
import { Avatar, Empty, Status, TaskTable } from "./Overview";
function Card({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="panel pad">
      <h2 className="mb-4">{title}</h2>
      {children}
    </section>
  );
}
function MemoryPage() {
  const { d, open, ws } = useUI();
  const [query, search] = useState(""),
    [source, setSource] = useState(""),
    [list, set] = useState(d.memory),
    [error, fail] = useState("");
  useEffect(() => {
    let live = true;
    const timer = setTimeout(() => {
      void call<Memory[]>(ws, { op: "search", query, source })
        .then((data) => {
          if (live) {
            set(data);
            fail("");
          }
        })
        .catch(() => {
          if (live) fail("Search failed. Try a shorter query.");
        });
    }, 120);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [query, source, d, ws]);
  return (
    <>
      <div className="filters row">
        <Search />
        <input
          type="search"
          placeholder="Search memory…"
          aria-label="Search memory"
          value={query}
          onChange={(e) => search(e.target.value)}
        />
        <select
          aria-label="Source"
          value={source}
          onChange={(e) => setSource(e.target.value)}
        >
          <option value="">All sources</option>
          {Array.from(new Set(d.memory.map((m) => m.source))).map((s) => (
            <option value={s} key={s}>
              {person(d, s)}
            </option>
          ))}
        </select>
      </div>
      {error ? (
        <p role="alert">{error}</p>
      ) : list.length ? (
        <div className="cards">
          {list.map((m) => (
            <button
              className="panel pad text-left"
              key={m.id}
              onClick={() => open("Memory details", m.id)}
            >
              <div className="row between">
                <span className="tag">{nice(m.kind)}</span>
                <span className="row muted">
                  {m.private ? (
                    <>
                      <LockKeyhole />
                      Private
                    </>
                  ) : (
                    <>
                      <Network />
                      Shared
                    </>
                  )}
                </span>
              </div>
              <div className="copy">{m.content}</div>
              <p>
                {person(d, m.source)} · {when(m.updated)}
              </p>
            </button>
          ))}
        </div>
      ) : (
        <Empty
          icon={Database}
          title="No matching memories"
          body="Add a fact, observation, preference or hypothesis. Only approved shared entries are visible through MCP."
        />
      )}
    </>
  );
}
function Settings() {
  const { d, ws, run, busy, light, toggleTheme, open } = useUI();
  const [startup, setStartup] = useState<boolean>();
  useEffect(() => {
    if (ws === "local")
      void call<boolean>(ws, { op: "startup", enabled: null })
        .then(setStartup)
        .catch(() => setStartup(undefined));
  }, [ws]);
  const usage = d.tasks.reduce((n, t) => {
    const report = t.report && JSON.parse(t.report);
    return n + (report?.input_tokens || 0) + (report?.output_tokens || 0);
  }, 0);
  return (
    <div className="stack">
      <Card title="General">
        <div className="setting">
          <div>
            <strong>Appearance</strong>
            <p>Saved on this device</p>
          </div>
          <Button variant="outline" onClick={toggleTheme}>
            {light ? <Moon /> : <Sun />}Use {light ? "dark" : "light"} mode
          </Button>
        </div>
      </Card>
      <Card title="Local service">
        <div className="setting">
          <div>
            <strong className="row">
              <i className="led" />
              Core v{d.version}
            </strong>
            <p>Starts with the dashboard and keeps running after it closes.</p>
          </div>
          <Button variant="outline" onClick={() => open("Stop Core")}>
            <Power />
            Stop Core
          </Button>
        </div>
        {ws === "local" && (
          <div className="setting mt-5">
            <div>
              <strong>Start Core at login</strong>
              <p>
                {startup === undefined
                  ? "Unavailable for this installation."
                  : "Runs for this user without opening the dashboard. MCP stays off."}
              </p>
            </div>
            <Button
              variant="outline"
              disabled={busy || startup === undefined}
              onClick={async () => {
                if (
                  await run(
                    { op: "startup", enabled: !startup },
                    "Login setting updated",
                  )
                )
                  setStartup(!startup);
              }}
            >
              {startup ? "Disable login startup" : "Enable login startup"}
            </Button>
          </div>
        )}
        <p className="row mt-4">
          <HardDrive /> SQLite · WAL · local user data directory
        </p>
        <p className="row mt-3">
          <Clock /> Uptime at last update · {Math.floor(d.uptime / 60)} min{" "}
          {d.uptime % 60} s · 3 worker slots
        </p>
      </Card>
      {ws === "local" && (
        <Card title="Provider credentials">
          <p>
            Keys are saved in the system credential store for this OS user. Each
            model request requires approval. A saved key replaces the existing
            key.
          </p>
          {["openai", "anthropic"].map((p) => (
            <form
              key={p}
              className="row mt-4"
              onSubmit={async (e) => {
                e.preventDefault();
                const form = e.currentTarget;
                const secret = String(new FormData(form).get("secret"));
                if (
                  await run(
                    { op: "credential", provider: p, secret },
                    "Key saved",
                  )
                )
                  form.reset();
              }}
            >
              <KeyRound />
              <strong className="min-w-32">{providers[p]}</strong>
              <input
                required
                aria-label={providers[p] + " key"}
                name="secret"
                type="password"
                autoComplete="off"
                placeholder="API key"
              />
              <Button variant="outline" disabled={busy}>
                Save key
              </Button>
            </form>
          ))}
          <p className="mt-4">
            Reported input and output usage across recent results · {usage}{" "}
            tokens
          </p>
        </Card>
      )}
      <Card title="Security & audit">
        <p>
          Owner access only. MCP is opt-in at daemon launch. The bridge can read
          shared memory and propose work. No shell or file tools are exposed.
        </p>
        {d.audit.slice(0, 8).map((a) => (
          <div key={a.id} className="setting mt-3">
            <span>
              {nice(a.action)} · {person(d, a.origin)}
            </span>
            <time>
              {a.outcome} · {when(a.time)}
            </time>
          </div>
        ))}
      </Card>
    </div>
  );
}
export function Section({ page }: { page: Page }) {
  const { d, go, open, run, busy } = useUI();
  const [filter, set] = useState("all");
  if (page === "Settings") return <Settings />;
  if (page === "Memory") return <MemoryPage />;
  if (page === "Tasks") {
    const states = [
      "all",
      "running",
      "queued",
      "blocked",
      "waiting_for_approval",
      "completed",
      "failed",
      "cancelled",
    ];
    return (
      <>
        <div className="tabs">
          {states.map((s) => (
            <button key={s} aria-pressed={filter === s} onClick={() => set(s)}>
              {s === "waiting_for_approval" ? "Needs approval" : nice(s)}
            </button>
          ))}
        </div>
        <section className="panel">
          <TaskTable
            tasks={d.tasks.filter(
              (t) => filter === "all" || t.status === filter,
            )}
          />
        </section>
      </>
    );
  }
  if (page === "Agents")
    return d.agents.length ? (
      <div className="cards">
        {d.agents.map((a) => (
          <button
            key={a.id}
            className="panel pad text-left"
            onClick={() => open("Agent details", a.id)}
          >
            <div className="row between">
              <div className="row profile">
                <Avatar id={a.id} />
                <div>
                  <h2>{a.name}</h2>
                  <p>
                    {providers[a.provider]} {a.model}
                  </p>
                </div>
              </div>
              <Status
                state={
                  !a.enabled
                    ? "paused"
                    : !eligible(a)
                      ? "profile"
                      : active(d).some((t) => t.agent === a.id)
                        ? "running"
                        : a.provider === "mock"
                          ? "ready"
                          : "configured"
                }
              />
            </div>
            <p className="my-5">{a.description || "No description"}</p>
            <div className="row flex-wrap">
              {a.capabilities ? (
                a.capabilities.split(",").map((c) => (
                  <span key={c} className="tag">
                    {c}
                  </span>
                ))
              ) : (
                <span className="tag">No actions</span>
              )}
            </div>
          </button>
        ))}
      </div>
    ) : (
      <Empty
        icon={Bot}
        title="No registered agents"
        body="Add a simulated worker to try local execution without an API key."
      >
        <Button variant="outline" onClick={() => open("Add agent")}>
          Register a worker
        </Button>
      </Empty>
    );
  if (page === "Communications")
    return d.messages.length ? (
      <div className="stack">
        {d.messages.map((m) => (
          <section className="panel pad" key={m.id}>
            <div className="row flex-wrap">
              <strong>{person(d, m.sender)}</strong>
              <ArrowRight />
              <strong>{person(d, m.recipient)}</strong>
              <span className="tag">{nice(m.kind)}</span>
              <time className="ml-auto">{when(m.time)}</time>
            </div>
            <div className="copy">
              {m.kind === "handoff" ? JSON.parse(m.content).summary : m.content}
            </div>
            {m.task && (
              <button
                className="link"
                onClick={() => open("Task details", m.task!)}
              >
                Open related task <ArrowRight />
              </button>
            )}
          </section>
        ))}
      </div>
    ) : (
      <Empty
        icon={MessagesSquare}
        title="No messages yet"
        body="Post an internal note or choose a reviewer when creating a task to see the handoff here."
      />
    );
  if (page === "Automations")
    return d.automations.length ? (
      <div className="stack">
        {d.automations.map((a) => (
          <Card title={a.title} key={a.id}>
            <div className="setting">
              <div>
                <strong>
                  {a.trigger === "interval"
                    ? "Every " + a.minutes + " min"
                    : a.trigger === "completed"
                      ? "On task completion"
                      : "Manual"}{" "}
                  · {person(d, a.agent)}
                </strong>
                <p>
                  Last run {when(a.last_run)} &nbsp; Next run {when(a.next_run)}
                </p>
              </div>
              <div className="row">
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={() =>
                    run({ op: "toggle", id: a.id, enabled: !a.enabled })
                  }
                >
                  {a.enabled ? "Disable" : "Enable"}
                </Button>
                <Button
                  disabled={
                    busy ||
                    !a.enabled ||
                    !d.agents.find((x) => x.id === a.agent)?.enabled ||
                    d.tasks.some(
                      (t) =>
                        t.automation === a.id &&
                        !["completed", "failed", "cancelled"].includes(
                          t.status,
                        ),
                    )
                  }
                  onClick={() =>
                    run({ op: "run", id: a.id }, "Trigger processed")
                  }
                >
                  <Play />
                  Run now
                </Button>
              </div>
            </div>
            {d.tasks
              .filter((t) => t.automation === a.id)
              .slice(0, 3)
              .map((t) => (
                <button
                  key={t.id}
                  className="row mt-3"
                  onClick={() => open("Task details", t.id)}
                >
                  <Status state={t.status} />
                  {when(t.created)}
                </button>
              ))}
          </Card>
        ))}
      </div>
    ) : (
      <Empty
        icon={Workflow}
        title="No automations"
        body="Create a schedule, respond to task completions or run a saved task manually."
      />
    );
  return d.approvals.length ? (
    <div className="stack">
      {d.approvals.map((a) => (
        <button
          className="panel pad text-left"
          key={a.id}
          onClick={() => open("Review request", a.id)}
        >
          <div className="setting">
            <div>
              <strong>{a.risk}</strong>
              <div className="copy">{a.summary}</div>
              <p>
                {person(d, a.requester)} · {when(a.decided || a.created)}
              </p>
            </div>
            <Status state={a.status} />
          </div>
        </button>
      ))}
    </div>
  ) : (
    <Empty
      icon={ShieldCheck}
      title="Nothing to review"
      body="Task requests, memory proposals and protected actions appear here."
    >
      <Button variant="outline" onClick={() => go("Overview")}>
        Back to overview
      </Button>
    </Empty>
  );
}
