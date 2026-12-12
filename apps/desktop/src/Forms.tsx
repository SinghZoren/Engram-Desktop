import { Pair, Details, LocalForm, Manual } from "./Connections";
import { method } from "./model";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { ArrowRight, FlaskConical, Monitor, Trash2 } from "lucide-react";
import { Dialog } from "./components/ui/dialog";
import { Button } from "./components/ui/button";
import {
  call,
  eligible,
  nice,
  pages,
  pending,
  person,
  providers,
  useUI,
  when,
  type Activity,
  type Modal,
  type Revision,
  type Task,
} from "./model";
import { Avatar, Status, Timeline } from "./Overview";
function Field({ name, children }: { name: string; children: ReactNode }) {
  return (
    <label>
      {name}
      {children}
    </label>
  );
}
function TaskDetails({ id }: { id: string }) {
  const { d, ws, busy, run, open } = useUI();
  const [entry, set] = useState<{ task: Task; events: Activity[] }>(),
    [failed, fail] = useState(false);
  useEffect(() => {
    let live = true;
    call<{ task: Task; events: Activity[] }>(ws, { op: "get", id })
      .then((r) => {
        if (live) set(r);
      })
      .catch(() => {
        if (live) fail(true);
      });
    return () => {
      live = false;
    };
  }, [ws, d, id]);
  const t = d.tasks.find((t) => t.id === id) ?? entry?.task;
  if (!t) return <p>{failed ? "Task unavailable" : "Loading…"}</p>;
  const result = t.report ? JSON.parse(t.report) : null;
  const agent = d.agents.find((a) => a.id === t.agent);
  const child = d.tasks.find((x) => x.parent === id);
  const request = pending(d).find((a) => a.resource === id);
  return (
    <div className="stack">
      <div className="row between">
        <h2>{t.title}</h2>
        <Status state={t.status} />
      </div>
      <div className="row">
        <Avatar id={t.agent} />
        {agent?.name} · {["", "Low", "Normal", "High"][t.priority]} priority ·
        Attempt {t.attempts}
      </div>
      {t.description && <div className="text-block">{t.description}</div>}
      {t.parent && (
        <button
          className="link"
          onClick={() => open("Task details", t.parent!)}
        >
          View dependency <ArrowRight />
        </button>
      )}
      {child && (
        <button className="link" onClick={() => open("Task details", child.id)}>
          View next task <ArrowRight />
        </button>
      )}
      <div>
        <div className="row between">
          <p>{t.detail}</p>
          <strong>{t.progress}%</strong>
        </div>
        <progress value={t.progress} max={100} />
      </div>
      {agent?.capabilities === "manual" && t.status === "queued" && (
        <Manual task={t} />
      )}
      {agent?.capabilities === "pickup" && t.status === "queued" && (
        <p>
          Awaiting pickup. The assistant must check its inbox to claim this
          task.
        </p>
      )}
      {result && (
        <div className="well">
          {result.previous && (
            <>
              <strong>Previous result</strong>
              <p className="copy">{result.previous}</p>
            </>
          )}
          <strong>{result.simulated ? "Simulated result" : "Result"}</strong>
          <div className="copy">{result.summary}</div>
          {result.verified === false && (
            <p>
              {result.manual ? "Entered manually" : "Submitted by connection"} ·
              Unverified
            </p>
          )}
          {result.artifact && (
            <p className="copy">Artifact · {result.artifact}</p>
          )}
          {result.model && (
            <p>
              {result.model} · {result.input_tokens ?? "—"} input ·{" "}
              {result.output_tokens ?? "—"} output tokens
            </p>
          )}
        </div>
      )}
      <strong>Event history</strong>
      <div className="events">
        {entry?.events.map((e) => (
          <div className="setting" key={e.id}>
            <span>{JSON.parse(e.payload).detail}</span>
            <time>{new Date(e.time).toLocaleTimeString()}</time>
          </div>
        ))}
      </div>
      <div className="actions">
        <Button variant="outline" onClick={() => open("Post message", t.id)}>
          Add note
        </Button>
        {t.status === "failed" && (
          <Button
            disabled={busy || !agent?.enabled}
            onClick={() => run({ op: "retry", id }, "Retry requested")}
          >
            Retry
          </Button>
        )}
        {request && (
          <Button onClick={() => open("Review request", request.id)}>
            Review
          </Button>
        )}
        {(["queued", "blocked", "waiting_for_approval"].includes(t.status) ||
          (t.status === "running" &&
            (agent?.provider === "mock" ||
              agent?.capabilities === "pickup"))) && (
          <Button
            variant="destructive"
            disabled={busy}
            onClick={() => run({ op: "cancel", id }, "Task cancelled")}
          >
            Cancel task
          </Button>
        )}
      </div>
    </div>
  );
}
function Review({ id }: { id: string }) {
  const { ws, d, run, busy } = useUI();
  const a = d.approvals.find((x) => x.id === id)!;
  const [details, set] = useState<{ task: Task; parent?: Task }>();
  useEffect(() => {
    let live = true;
    async function load() {
      if (a.action !== "run") return;
      const { task } = await call<{ task: Task }>(ws, {
        op: "get",
        id: a.resource,
      });
      const parent = task.parent
        ? (await call<{ task: Task }>(ws, { op: "get", id: task.parent })).task
        : undefined;
      if (live) set({ task, parent });
    }
    void load().catch(() => {
      if (live) set(undefined);
    });
    return () => {
      live = false;
    };
  }, [ws, a.resource, a.action]);
  return (
    <div className="stack">
      <h2>{a.risk}</h2>
      <p>
        Requested by {person(d, a.requester)} · {when(a.created)}
      </p>
      <div className="well text-block">{a.summary}</div>
      {a.action === "run" && (
        <>
          {details ? (
            <>
              <p>{details.task.description || "No additional instructions."}</p>
              {details.parent?.report && (
                <details>
                  <summary>Previous result included in this task</summary>
                  <div className="copy">{details.parent.report}</div>
                </details>
              )}
            </>
          ) : (
            <p>Waiting for task context…</p>
          )}
          {a.risk.startsWith("Send") && (
            <div className="notice">
              Check the destination before sharing task details and previous
              results. Servers can use cloud models and tools.
            </div>
          )}
          {a.risk.startsWith("Paid") && (
            <div className="notice">
              Approving sends the title, description and any previous result to
              the API provider. Charges may apply.
            </div>
          )}
        </>
      )}
      {a.status === "pending" ? (
        <div className="actions">
          <Button
            variant="outline"
            disabled={busy}
            onClick={() =>
              run({ op: "decide", id, allow: false }, "Request rejected")
            }
          >
            Reject
          </Button>
          <Button
            disabled={busy || (a.action === "run" && !details)}
            onClick={() =>
              run({ op: "decide", id, allow: true }, "Request approved")
            }
          >
            {a.action === "delete" ? "Delete permanently" : "Approve"}
          </Button>
        </div>
      ) : (
        <Status state={a.status} />
      )}
    </div>
  );
}
function Search() {
  const { d, open, go } = useUI();
  const [q, set] = useState("");
  const match = (x: string) => x.toLowerCase().includes(q.toLowerCase());
  return (
    <>
      <input
        placeholder="Find a page, agent, task or memory"
        value={q}
        onChange={(e) => set(e.target.value)}
      />
      <div className="results">
        {pages.filter(match).map((p) => (
          <button key={p} onClick={() => go(p)}>
            {p}
            <ArrowRight />
          </button>
        ))}
        {d.agents
          .filter((a) => match(a.name))
          .map((a) => (
            <button key={a.id} onClick={() => open("Agent details", a.id)}>
              {a.name}
              <span>Agent</span>
            </button>
          ))}
        {d.tasks
          .filter((t) => match(t.title))
          .map((t) => (
            <button key={t.id} onClick={() => open("Task details", t.id)}>
              {t.title}
              <span>Task</span>
            </button>
          ))}
        {d.memory
          .filter((m) => match(m.content))
          .map((m) => (
            <button key={m.id} onClick={() => open("Memory details", m.id)}>
              {m.content.slice(0, 70)}
              <span>Memory</span>
            </button>
          ))}
      </div>
    </>
  );
}
function Content({ title, id }: { title: Modal; id: string }) {
  const { d, ws, busy, run, open, go, close, change, shutdown } = useUI();
  const workers = d.agents.filter(
    (a) =>
      eligible(a) ||
      (title === "Post message" && a.enabled && a.capabilities === "inbox"),
  );
  const [provider, setProvider] = useState("mock"),
    [worker, setWorker] = useState(
      workers.find((a) => a.id === id)?.id || workers[0]?.id || "",
    ),
    [trigger, setTrigger] = useState("manual");
  const [history, setHistory] = useState<Revision[]>([]);
  const [key] = useState(() => crypto.randomUUID());
  const m = d.memory.find((x) => x.id === id);
  const [expected] = useState(() => String(m?.updated));
  const selected = workers.find((a) => a.id === worker);
  const personal = d.connections?.find((c) => c.agent === worker);
  useEffect(() => {
    if (title === "Memory details")
      void call<Revision[]>(ws, { op: "history", id })
        .then(setHistory)
        .catch(() => setHistory([]));
  }, [id, ws, title]);
  if (title === "Connect assistant") return <Pair platform={id} />;
  if (title === "Local model") return <LocalForm id={id} />;
  if (
    title === "Connection details" ||
    title === "Revoke access" ||
    (title === "Agent details" && d.connections?.some((c) => c.agent === id))
  )
    return <Details id={id} revoke={title === "Revoke access"} />;
  if (title === "Search") return <Search />;
  if (title === "Review request") return <Review id={id} />;
  if (title === "Task details") return <TaskDetails id={id} />;
  if (title === "Stop Core")
    return (
      <>
        <p>
          Active work will be interrupted. Scheduled jobs will wait until Core
          starts again.
        </p>
        <div className="actions mt-6">
          <Button variant="outline" onClick={close}>
            Cancel
          </Button>
          <Button variant="destructive" onClick={shutdown}>
            Stop Core
          </Button>
        </div>
      </>
    );
  if (title === "Workspace")
    return (
      <div className="results">
        <button onClick={() => change("local")}>
          <Monitor />
          Personal workspace
          <ArrowRight />
        </button>
        <button onClick={() => change("demo")}>
          <FlaskConical />
          Demo studio · simulated data
          <ArrowRight />
        </button>
      </div>
    );
  if (title === "Activity")
    return (
      <>
        {pending(d).length > 0 && (
          <button className="attention" onClick={() => go("Approvals")}>
            Review pending requests <ArrowRight />
          </button>
        )}
        <Timeline />
      </>
    );
  if (title === "Agent details") {
    const a = d.agents.find((x) => x.id === id)!;
    return (
      <div className="stack">
        <div className="row profile">
          <Avatar id={id} />
          <div>
            <h2>{a.name}</h2>
            <p>
              {method(a)} {a.model}
            </p>
          </div>
        </div>
        <p>{a.description}</p>
        <div className="well">
          {a.capabilities
            ? "Capabilities · " + a.capabilities.split(",").join(", ")
            : "Profile only. No remote invocation or session access."}
        </div>
        <strong>Assigned tasks</strong>
        <div className="results">
          {d.tasks
            .filter((t) => t.agent === a.id)
            .map((t) => (
              <button key={t.id} onClick={() => open("Task details", t.id)}>
                {t.title}
                <Status state={t.status} />
              </button>
            ))}
        </div>
        <div className="actions">
          <Button
            variant="outline"
            disabled={busy}
            onClick={() =>
              run({ op: "set_agent", id, enabled: !a.enabled }, "Agent updated")
            }
          >
            {a.enabled ? "Pause agent" : "Enable agent"}
          </Button>
          {eligible(a) && (
            <Button onClick={() => open("New task", id)}>Assign task</Button>
          )}
        </div>
      </div>
    );
  }
  if (
    ["New task", "New automation", "Post message"].includes(title) &&
    !workers.length
  )
    return (
      <div className="stack">
        <p>Connect an assistant with task permissions or add a worker.</p>
        {ws === "local" && (
          <Button onClick={() => open("Connect assistant")}>
            Connect assistant
          </Button>
        )}
        <Button variant="outline" onClick={() => open("Add agent")}>
          Add agent
        </Button>
      </div>
    );
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    const get = (name: string) => String(form.get(name) ?? "").trim();
    const content = get("content"),
      description = get("description");
    if (title === "New task")
      void run(
        {
          op: "create",
          title: get("title"),
          description,
          agent: worker,
          priority: Number(get("priority")),
          then: get("then") || null,
          after: get("after") || null,
          approval: form.has("approval"),
          key,
        },
        "Task created",
      );
    if (title === "Add agent")
      void run(
        {
          op: "register",
          name: get("name"),
          provider,
          model: get("model"),
          description,
        },
        "Agent registered",
      );
    if (title === "Post message")
      void run(
        { op: "post", to: worker, task: get("task") || null, content },
        "Note posted",
      );
    if (title === "New automation")
      void run(
        {
          op: "automate",
          title: get("title"),
          agent: worker,
          trigger,
          minutes: Number(get("minutes") || 60),
        },
        "Automation created",
      );
    if (title === "Add memory")
      void run(
        {
          op: "remember",
          kind: get("kind"),
          content,
          private: form.has("private"),
          propose: form.has("propose"),
        },
        "Memory submitted",
      );
    if (title === "Memory details")
      void run(
        { op: "edit_revision", id, content, expected },
        "Memory updated",
      );
  };
  const assignment = (
    <Field name="Assign to">
      <select
        required
        value={worker}
        onChange={(e) => setWorker(e.target.value)}
      >
        {workers.map((a) => (
          <option key={a.id} value={a.id}>
            {a.name} · {method(a)}
          </option>
        ))}
      </select>
    </Field>
  );
  const description = (
    <Field name="Description">
      <textarea
        name="description"
        rows={3}
        maxLength={title === "Add agent" ? 500 : 8192}
        placeholder="Optional context"
      />
    </Field>
  );
  const taskTitle = (
    <Field name="Task title">
      <input
        name="title"
        required
        maxLength={180}
        placeholder="What needs to be done?"
      />
    </Field>
  );
  const label =
    title === "Memory details"
      ? "Save changes"
      : title === "New task"
        ? "Create task"
        : title === "New automation"
          ? "Create automation"
          : title;
  return (
    <form className="stack" onSubmit={submit}>
      {title === "Add agent" && (
        <>
          <Field name="Agent name">
            <input
              name="name"
              placeholder="e.g. Atlas"
              required
              maxLength={60}
            />
          </Field>
          <Field name="Provider">
            <select
              value={provider}
              onChange={(e) => setProvider(e.target.value)}
            >
              {Object.entries(providers)
                .filter(([p]) => ws === "local" || p === "mock")
                .map(([key, v]) => (
                  <option key={key} value={key}>
                    {v}
                  </option>
                ))}
            </select>
          </Field>
          {provider === "mock" ? (
            <p>
              Deterministic local worker for testing tasks, retries and
              handoffs. No API key needed.
            </p>
          ) : provider === "external" ? (
            <p>Profile only. No direct access to an existing assistant.</p>
          ) : (
            <>
              <Field name="Model ID">
                <input
                  name="model"
                  required
                  maxLength={100}
                  placeholder="Enter the provider’s model ID"
                />
              </Field>
              <p>
                Set your provider key in API Workers. Every API call requires
                approval and may incur charges.
              </p>
            </>
          )}
          {description}
        </>
      )}
      {title === "New task" && (
        <>
          {taskTitle}
          {description}
          <div className="twocol">
            {assignment}
            <Field name="Priority">
              <select name="priority" defaultValue="2">
                <option value="1">Low</option>
                <option value="2">Normal</option>
                <option value="3">High</option>
              </select>
            </Field>
          </div>
          {workers.length > 1 && (
            <Field name="Hand off result to">
              <select name="then" key={worker}>
                <option value="">No reviewer</option>
                {workers
                  .filter((a) => a.id !== worker)
                  .map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name}
                    </option>
                  ))}
              </select>
            </Field>
          )}
          {d.tasks.length > 0 && (
            <Field name="Depends on">
              <select name="after">
                <option value="">No dependency</option>
                {d.tasks
                  .filter((t) => t.status !== "cancelled")
                  .map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.title}
                    </option>
                  ))}
              </select>
            </Field>
          )}
          {personal && (
            <p>
              {personal.mode === "manual"
                ? "Open the task after creation to copy the handoff."
                : "The assistant needs to pick up this assignment. It will see the task and any previous result."}
            </p>
          )}
          {selected?.provider === "mock" || personal ? (
            <label className="row">
              <input type="checkbox" name="approval" />
              Require approval before running
            </label>
          ) : (
            <p>Each model request requires your approval.</p>
          )}
        </>
      )}
      {title === "New automation" && (
        <>
          {taskTitle}
          {assignment}
          <Field name="Trigger">
            <select
              value={trigger}
              onChange={(e) => setTrigger(e.target.value)}
            >
              <option value="manual">Manual</option>
              <option value="interval">Recurring schedule</option>
              <option value="completed">
                When a non-automation task finishes
              </option>
            </select>
          </Field>
          {trigger === "interval" && (
            <Field name="Every (minutes)">
              <input
                name="minutes"
                type="number"
                min="1"
                max="525600"
                defaultValue="60"
                required
              />
            </Field>
          )}
          <p>
            One unfinished run per automation. Approve model calls and assistant
            deliveries before release.
          </p>
        </>
      )}
      {title === "Post message" && (
        <>
          {assignment}
          <Field name="Related task">
            <select name="task" defaultValue={id}>
              <option value="">None</option>
              {d.tasks.map((t) => (
                <option key={t.id} value={t.id}>
                  {t.title}
                </option>
              ))}
            </select>
          </Field>
          <p>
            Notes are visible to the selected inbox. They do not start tasks.
          </p>
        </>
      )}
      {["Post message", "Add memory", "Memory details"].includes(title) && (
        <Field name={title === "Post message" ? "Message" : "Content"}>
          <textarea
            rows={4}
            required
            maxLength={4096}
            name="content"
            defaultValue={m?.content}
          />
        </Field>
      )}
      {title === "Add memory" && (
        <>
          <Field name="Type">
            <select name="kind">
              {["fact", "preference", "observation", "hypothesis"].map((k) => (
                <option key={k} value={k}>
                  {nice(k)}
                </option>
              ))}
            </select>
          </Field>
          <label className="row">
            <input name="private" type="checkbox" defaultChecked />
            Private to you
          </label>
          <label className="row">
            <input name="propose" type="checkbox" />
            Submit for review
          </label>
        </>
      )}
      {title === "Memory details" && m && (
        <>
          <p>
            {m.kind} · {m.private ? "Private" : "Shared"} · {m.provenance} ·{" "}
            {person(d, m.source)}
          </p>
          <strong>Revision history</strong>
          {history.length === 0 ? (
            <p>No earlier revisions.</p>
          ) : (
            history.map((r) => (
              <div key={r.id} className="well">
                {r.previous}
                <p>
                  {when(r.time)} · {r.editor}
                </p>
              </div>
            ))
          )}
        </>
      )}
      <div className="actions">
        {title === "Memory details" && (
          <Button
            type="button"
            variant="ghost"
            className="mr-auto"
            disabled={busy}
            onClick={() =>
              run({ op: "forget", id }, "Deletion sent to Approvals")
            }
          >
            <Trash2 />
            Request deletion
          </Button>
        )}
        <Button type="button" variant="outline" onClick={close}>
          Cancel
        </Button>
        <Button disabled={busy}>{label}</Button>
      </div>
    </form>
  );
}
export function Forms({ title, id }: { title: Modal; id: string }) {
  const { close, issue } = useUI();
  return (
    <Dialog
      title={title === "Add agent" ? "Add worker" : title}
      onClose={close}
    >
      <Content title={title} id={id} />
      {issue && (
        <div className="notice mt-4" role="alert">
          {issue}
        </div>
      )}
    </Dialog>
  );
}
