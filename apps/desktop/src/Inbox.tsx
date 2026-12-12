import { useState } from "react";
import { ArrowRight, Inbox, MessagesSquare, ShieldCheck } from "lucide-react";
import { nice, person, useUI, when, pending, type Data } from "./model";
import { Avatar, Empty, Timeline } from "./Overview";
import { Button } from "./components/ui/button";

function delivery(m: Data["messages"][number], d: Data) {
  const recipient = d.connections?.find((c) => c.agent === m.recipient);
  if (m.failed) return "Failed";
  if (m.kind === "result") return "Received";
  if (m.acknowledged) return "Acknowledged";
  if (m.delivered) return "Delivered";
  if (recipient?.mode === "manual") return "Manual";
  if (!recipient) return "Internal";
  if (
    m.kind === "handoff" &&
    d.tasks.some((t) => t.id === m.task && t.status === "waiting_for_approval")
  )
    return "Held";
  return "Pending";
}
export function InboxPage({ team = false }: { team?: boolean }) {
  const { d, open, go } = useUI();
  const [agent, choose] = useState(""),
    [filter, set] = useState("All");
  const tabs = team
    ? ["All", "Conversations", "Handoffs", "Activity", "Approvals"]
    : ["All", "Pending", "Sent", "Results", "Acknowledged", "Failed"];
  const messages = d.messages.filter(
    (m) =>
      (!agent || m.sender === agent || m.recipient === agent) &&
      (filter === "All" ||
        (filter === "Sent" && m.kind === "note") ||
        (filter === "Results" && m.kind === "result") ||
        (filter === "Pending" &&
          ["Pending", "Delivered", "Held", "Manual"].includes(
            delivery(m, d),
          )) ||
        (filter === "Handoffs" && m.kind === "handoff") ||
        (filter === "Conversations" && m.kind === "note") ||
        filter === delivery(m, d)),
  );
  const approvals = pending(d).filter(
    (a) =>
      !agent ||
      a.requester === agent ||
      d.tasks.some((t) => t.id === a.resource && t.agent === agent),
  );
  return (
    <>
      <div className="row between work-tabs wrap">
        <div className="row">
          {tabs.map((k) => (
            <button key={k} aria-pressed={filter === k} onClick={() => set(k)}>
              {k}
            </button>
          ))}
        </div>
        <select
          aria-label="Filter by agent"
          value={agent}
          onChange={(e) => choose(e.target.value)}
        >
          <option value="">All agents</option>
          {d.agents.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
            </option>
          ))}
        </select>
      </div>
      {filter === "Approvals" ? (
        approvals.length ? (
          approvals.map((a) => (
            <button
              className="directory-row"
              key={a.id}
              onClick={() => open("Review request", a.id)}
            >
              <ShieldCheck />
              <strong>{a.summary}</strong>
              <ArrowRight />
            </button>
          ))
        ) : (
          <p>No pending approvals.</p>
        )
      ) : filter === "Activity" ? (
        <Timeline agent={agent} />
      ) : messages.length ? (
        <div className="thread">
          {messages.map((m) => {
            const t = d.tasks.find((t) => t.id === m.task);
            const status = delivery(m, d);
            const assignment = m.kind === "assignment";
            const actor = assignment ? m.recipient : m.sender;
            return (
              <div key={m.id} className="entry">
                <div>
                  {actor === "user" ? (
                    <span className="self-avatar">You</span>
                  ) : (
                    <Avatar id={actor} />
                  )}
                </div>
                <div>
                  <div className="row flex-wrap">
                    {assignment ? (
                      <>
                        <strong>{person(d, m.recipient)}</strong>
                        <span className="muted">assigned a task</span>
                      </>
                    ) : (
                      <>
                        <strong>{person(d, m.sender)}</strong>
                        <ArrowRight />
                        <strong>{person(d, m.recipient)}</strong>
                        <span className="muted">{nice(m.kind)}</span>
                      </>
                    )}
                    <span
                      className={"delivery " + status.toLowerCase()}
                      title={when(
                        m.acknowledged || m.failed || m.delivered || 0,
                      )}
                    >
                      {status}
                    </span>
                    <time className="ml-auto">{when(m.time)}</time>
                  </div>
                  <div className="copy">
                    {m.kind === "handoff"
                      ? JSON.parse(m.content).summary
                      : m.content}
                  </div>
                  {m.task && (
                    <div className="row wrap">
                      <button
                        className="link"
                        onClick={() => open("Task details", m.task!)}
                      >
                        {assignment && status === "Manual"
                          ? "Prepare handoff"
                          : t
                            ? "Task · " + t.title
                            : "Open task"}
                        <ArrowRight />
                      </button>
                      {t?.parent && (
                        <button
                          className="link"
                          onClick={() => open("Task details", t.parent!)}
                        >
                          View dependency
                          <ArrowRight />
                        </button>
                      )}
                    </div>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      ) : (
        <Empty
          icon={team ? MessagesSquare : Inbox}
          title={filter === "All" ? "No messages yet" : "No matching messages"}
          body={
            team
              ? "Post a note or select a reviewer when assigning a task."
              : "Assignments, deliveries and replies appear here as your assistants work."
          }
        >
          <Button
            variant="outline"
            onClick={() =>
              d.agents.length ? open("New task") : go("Personal Agents")
            }
          >
            {d.agents.length ? "Create task" : "Personal Agents"}
          </Button>
        </Empty>
      )}
    </>
  );
}
