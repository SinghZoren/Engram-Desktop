import {
  Activity,
  ArrowRight,
  Bot,
  CircleCheck,
  Clock3,
  Orbit,
  PenTool,
  ScanLine,
  ShieldCheck,
  SquareCheckBig,
  Workflow,
  Zap,
  type LucideIcon,
} from "lucide-react";
import {
  active,
  ago,
  nice,
  pending,
  person,
  queued,
  useUI,
  when,
  type Task,
  method,
} from "./model";
import { useState, type ReactNode } from "react";
import { Button } from "./components/ui/button";
import { Catalog, Roster } from "./Connections";
import { Logo } from "./catalog";
export function Mark() {
  return (
    <svg
      viewBox="0 0 36 34"
      className="mark"
      fill="currentColor"
      aria-hidden="true"
    >
      <path d="m0 10 19-10 17 9-7 4-10-5-12 6zm0 9 19-10 17 9-7 4-10-5-12 6zm0 9 19-10 17 9-7 4-10-5-12 6z" />
    </svg>
  );
}
const symbols = [Orbit, PenTool, ScanLine, Workflow, Bot, Zap];
export function Avatar({ id }: { id: string }) {
  const { d } = useUI(),
    n =
      Math.max(
        0,
        d.agents.findIndex((a) => a.id === id),
      ) % 6;
  const c = d.connections?.find((c) => c.agent === id);
  if (c) return <Logo id={c.platform} />;
  const Icon = symbols[n];
  return (
    <span className={"avatar color" + n}>
      <Icon />
    </span>
  );
}
export function Status({ state }: { state: string }) {
  return (
    <span className={"tag " + state}>
      <i />
      {state === "waiting_for_approval" ? "Needs approval" : nice(state)}
    </span>
  );
}
export function Empty({
  icon: Icon,
  title,
  body,
  children,
}: {
  icon: LucideIcon;
  title: string;
  body: string;
  children?: ReactNode;
}) {
  return (
    <div className="empty">
      <Icon />
      <strong>{title}</strong>
      <p>{body}</p>
      {children}
    </div>
  );
}
export function Timeline({
  limit = 50,
  agent,
}: {
  limit?: number;
  agent?: string;
}) {
  const { d, open } = useUI();
  const events = d.events
    .filter((e) => e.kind !== "progress" && (!agent || e.agent === agent))
    .sort((a, b) => b.time - a.time)
    .slice(0, limit);
  return events.length ? (
    <div className="timeline">
      {events.map((e) => {
        const Icon =
          e.kind === "completed"
            ? CircleCheck
            : e.kind === "waiting_for_approval"
              ? ShieldCheck
              : e.kind === "running"
                ? Zap
                : Clock3;
        return (
          <button key={e.id} onClick={() => open("Task details", e.task)}>
            <span className={"event-symbol " + e.kind}>
              <Icon />
            </span>
            <div>
              <strong>{person(d, e.agent)}</strong>{" "}
              {e.kind === "waiting_for_approval"
                ? "needs approval"
                : e.kind === "running"
                  ? "started"
                  : e.kind === "completed"
                    ? "completed"
                    : nice(e.kind).toLowerCase()}
              <p>{e.title}</p>
            </div>
            <time title={when(e.time)}>{ago(e.time)}</time>
          </button>
        );
      })}
    </div>
  ) : (
    <Empty
      icon={Activity}
      title="No activity yet"
      body="Agent updates and task events will appear here."
    />
  );
}
export function TaskTable({ tasks }: { tasks: Task[] }) {
  const { d, open } = useUI();
  if (!tasks.length)
    return (
      <Empty
        icon={SquareCheckBig}
        title="No tasks to show"
        body="Create a task to track its progress and results."
      />
    );
  return (
    <div className="task-table">
      <div className="task-row labels">
        <span>Task</span>
        <span>Assigned to</span>
        <span>Status</span>
        <span>Priority</span>
        <span>Updated</span>
      </div>
      {tasks.map((t) => (
        <button
          key={t.id}
          className="task-row"
          onClick={() => open("Task details", t.id)}
        >
          <strong>{t.title}</strong>
          <span className="row">
            <Avatar id={t.agent} />
            {person(d, t.agent)}
          </span>
          <Status state={t.status} />
          <span className={"priority p" + t.priority}>
            <i />
            <i />
            <i />
            {["", "Low", "Normal", "High"][t.priority]}
          </span>
          <time title={when(t.updated)}>{ago(t.updated)}</time>
        </button>
      ))}
    </div>
  );
}

export function Overview() {
  const { go, open, d, ws } = useUI();
  const [filter, set] = useState("Recent");
  if (!d.agents.length && ws === "local") return <Catalog welcome />;
  const tabs: Record<string, Task[]> = {
    Recent: d.tasks,
    Running: active(d),
    Waiting: queued(d),
    Completed: d.tasks.filter((t) => t.status === "completed"),
  };
  const workers = d.agents.filter(
    (a) => !d.connections?.some((c) => c.agent === a.id),
  );
  const approvals = pending(d);
  return (
    <>
      {approvals.length > 0 && (
        <button
          className="directory-row callout"
          onClick={() => go("Approvals")}
        >
          <ShieldCheck />
          <strong>{approvals.length} awaiting review</strong>
          <span>{approvals[0].summary}</span>
          <ArrowRight />
        </button>
      )}
      <div className="row between work-tabs">
        <div className="row">
          {Object.keys(tabs).map((k) => (
            <button key={k} aria-pressed={filter === k} onClick={() => set(k)}>
              {k}
              {k !== "Recent" && <span>{tabs[k].length}</span>}
            </button>
          ))}
        </div>
        <button className="link" onClick={() => go("Tasks")}>
          All tasks
          <ArrowRight />
        </button>
      </div>
      <div className="panel">
        <TaskTable tasks={tabs[filter].slice(0, 5)} />
      </div>
      <div className="home-grid">
        <section>
          <div className="section-label">
            <h2>Team</h2>
            <button
              className="link"
              onClick={() =>
                ws === "local" ? open("Connect assistant") : open("Add agent")
              }
            >
              {ws === "local" ? "Connect assistant" : "Add agent"}
              <ArrowRight />
            </button>
          </div>
          <Roster />
          {workers.map((a) => (
            <button
              key={a.id}
              className="contact"
              onClick={() => open("Agent details", a.id)}
            >
              <Avatar id={a.id} />
              <div>
                <strong>{a.name}</strong>
                <p>
                  {method(a)} {a.model}
                </p>
              </div>
              <span className="connection-state">
                {!a.enabled
                  ? "Paused"
                  : active(d).some((t) => t.agent === a.id)
                    ? "Running"
                    : a.provider === "mock"
                      ? "Ready"
                      : "Configured"}
              </span>
            </button>
          ))}
          {!workers.length && !d.connections?.some((c) => !c.revoked) && (
            <Button variant="outline" onClick={() => go("Personal Agents")}>
              Manage assistants
            </Button>
          )}
        </section>
        <section>
          <div className="section-label">
            <h2>Activity</h2>
            <button className="link" onClick={() => open("Activity")}>
              View all
              <ArrowRight />
            </button>
          </div>
          <Timeline limit={5} />
        </section>
      </div>
    </>
  );
}
