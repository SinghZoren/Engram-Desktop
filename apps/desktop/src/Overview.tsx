import {
  Activity,
  ArrowRight,
  ArrowUpRight,
  Bot,
  Check,
  CheckCheck,
  CircleCheck,
  Clock3,
  Layers3,
  Orbit,
  PenTool,
  Plus,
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
  eligible,
  nice,
  pending,
  person,
  queued,
  useUI,
  when,
  type Agent,
  type Page,
  type Task,
} from "./model";
import { Button } from "./components/ui/button";
import type { ReactNode } from "react";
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
function Metric({
  name,
  value,
  icon: Icon,
  tone,
  page,
  caption,
}: {
  name: string;
  value: number;
  icon: LucideIcon;
  tone: string;
  page: Page;
  caption: string;
}) {
  const { go } = useUI();
  return (
    <button className="metric panel" onClick={() => go(page)}>
      <div className="row between">
        <span>{name}</span>
        <Icon className={tone} />
      </div>
      <div className="row">
        <strong>{value}</strong>
        <span>{value === 1 ? caption.replace("tasks", "task") : caption}</span>
      </div>
    </button>
  );
}
function Sphere() {
  return (
    <svg className="sphere" viewBox="-80 -80 160 160" aria-label="Engram Core">
      <defs>
        <radialGradient id="plasma">
          <stop offset="0%" stopColor="#ff8f59" stopOpacity="0.7" />
          <stop offset="100%" stopColor="#ea4c1d" stopOpacity=".08" />
        </radialGradient>
        <linearGradient id="filament" x2="1" y2="1">
          <stop stopColor="#ffba8b" />
          <stop offset=".5" stopColor="#ff7145" />
          <stop offset="1" stopColor="#f13a18" />
        </linearGradient>
      </defs>
      <circle r="58" fill="url(#plasma)" />
      {Array.from({ length: 36 }, (_, i) => (
        <ellipse
          key={i}
          rx="58"
          ry={20 + 8 * Math.sin(i * 0.35)}
          transform={"rotate(" + i * 5 + ")"}
          stroke="url(#filament)"
          strokeWidth=".78"
          opacity=".88"
          fill="none"
        />
      ))}
      <circle r="20" fill="#261914" stroke="#fe8952" strokeWidth=".8" />
      <g transform="translate(-11,-10) scale(.60)" fill="#ff895c">
        <path d="m0 10 19-10 17 9-7 4-10-5-12 6zm0 9 19-10 17 9-7 4-10-5-12 6zm0 9 19-10 17 9-7 4-10-5-12 6z" />
      </g>
    </svg>
  );
}
const coords = [
  [19, 24],
  [81, 24],
  [19, 76],
  [81, 76],
  [50, 10],
  [50, 90],
];
function Network() {
  const { d, go, open } = useUI();
  const nodes = d.agents.slice(0, 6);
  return (
    <section className="panel network">
      <div className="panel-head">
        <h2>Agent network</h2>
        <button
          className="icon"
          aria-label="View agents"
          onClick={() => go("Agents")}
        >
          <ArrowUpRight />
        </button>
      </div>
      <div className={"map " + (!nodes.length ? "vacant" : "")}>
        <div className="rings" />
        <svg
          className="wires"
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          {nodes.map((a, i) => {
            const [x, y] = coords[i];
            return (
              <path
                className={
                  active(d).some((t) => t.agent === a.id) ? "flow" : ""
                }
                key={a.id}
                d={"M50 50 Q" + x + " 50 " + x + " " + y}
                vectorEffect="non-scaling-stroke"
              />
            );
          })}
        </svg>
        <Sphere />
        {nodes.map((a: Agent, i) => (
          <button
            className="node"
            style={{ left: coords[i][0] + "%", top: coords[i][1] + "%" }}
            key={a.id}
            onClick={() => open("Agent details", a.id)}
          >
            <Avatar id={a.id} />
            <strong>{a.name}</strong>
            <i
              className={
                "led " +
                (!eligible(a)
                  ? "off"
                  : active(d).some((t) => t.agent === a.id)
                    ? "working"
                    : "")
              }
            />
          </button>
        ))}
        {!nodes.length && (
          <div className="first">
            <h2>Connect your first agent</h2>
            <p>Start with a simulated worker or an API provider.</p>
            <Button
              size="sm"
              variant="outline"
              onClick={() => open("Add agent")}
            >
              <Plus />
              Add agent
            </Button>
          </div>
        )}
      </div>
      {nodes.length > 0 && (
        <div className="map-foot row">
          <span className="row">
            <i className="led" />
            Enabled
          </span>
          <span className="row">
            <i className="led working" />
            Running
          </span>
          <button onClick={() => open("Add agent")}>
            <Plus /> Add agent
          </button>
        </div>
      )}
    </section>
  );
}
export function Timeline({ limit = 50 }: { limit?: number }) {
  const { d, open } = useUI();
  const events = d.events
    .filter((e) => e.kind !== "progress")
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
function Start() {
  const { d, open, go } = useUI();
  const steps: [string, string, boolean, () => void][] = [
    [
      "Add an agent",
      "Use a simulated worker for free.",
      d.agents.some(eligible),
      () => open("Add agent"),
    ],
    [
      "Assign a task",
      "Choose a worker and set a priority.",
      d.tasks.length > 0,
      () => open("New task"),
    ],
    [
      "Review the result",
      "Inspect events and handoffs.",
      d.tasks.some((t) => t.report),
      () => go("Tasks"),
    ],
  ];
  return (
    <section className="panel">
      <div className="panel-head">
        <h2>Getting started</h2>
        <span className="muted">{steps.filter((x) => x[2]).length} / 3</span>
      </div>
      <div className="steps">
        {steps.map(([name, text, done, act], i) => (
          <button
            key={name}
            onClick={act}
            disabled={done || (i > 0 && !steps[i - 1][2])}
          >
            <b>{done ? <Check /> : i + 1}</b>
            <span>
              <strong>{name}</strong>
              <p>{text}</p>
            </span>
            <ArrowRight />
          </button>
        ))}
      </div>
    </section>
  );
}
export function Overview() {
  const { d, open, go } = useUI();
  const done = d.tasks.filter((t) => t.status === "completed");
  return (
    <>
      <div className="metrics">
        <Metric
          name="Agents"
          value={d.agents.length}
          icon={Bot}
          tone="lilac"
          caption={d.agents.filter(eligible).length + " enabled"}
          page="Agents"
        />
        <Metric
          name="Running"
          value={active(d).length}
          icon={Activity}
          tone="accent"
          caption="tasks"
          page="Tasks"
        />
        <Metric
          name="Pending"
          value={queued(d).length}
          icon={Clock3}
          tone="gold"
          caption="tasks"
          page="Tasks"
        />
        <Metric
          name="Completed"
          value={done.length}
          icon={CheckCheck}
          tone="green"
          caption="recent tasks"
          page="Tasks"
        />
      </div>
      <div className="overview-grid">
        <Network />
        {!d.tasks.length ? (
          <Start />
        ) : (
          <section className="panel">
            <div className="panel-head">
              <h2>Recent activity</h2>
              <button className="link" onClick={() => open("Activity")}>
                View all <ArrowRight />
              </button>
            </div>
            <Timeline limit={4} />
          </section>
        )}
      </div>
      {!!pending(d).length && (
        <button className="attention" onClick={() => go("Approvals")}>
          <ShieldCheck />
          {pending(d).length}{" "}
          {pending(d).length === 1 ? "request needs" : "requests need"} your
          approval
          <ArrowRight />
        </button>
      )}
      <section className="panel">
        <div className="panel-head">
          <h2>Recent tasks</h2>
          <button className="link" onClick={() => go("Tasks")}>
            View all <ArrowRight />
          </button>
        </div>
        {d.tasks.length ? (
          <TaskTable tasks={d.tasks.slice(0, 6)} />
        ) : (
          <div className="blank-row row">
            <Layers3 />
            <span>Your task history will appear here.</span>
            <button className="link" onClick={() => open("New task")}>
              Create a task <ArrowRight />
            </button>
          </div>
        )}
      </section>
    </>
  );
}
