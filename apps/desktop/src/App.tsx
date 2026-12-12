import { useEffect, useState, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  LayoutDashboard,
  Inbox,
  Users,
  Unplug,
  Bot,
  SquareCheckBig,
  MessagesSquare,
  Layers3,
  Workflow,
  ShieldCheck,
  Settings,
  Plus,
  Search,
  PanelLeft,
  ChevronRight,
  ChevronsUpDown,
  Activity,
  Monitor,
  Bell,
  FlaskConical,
  ArrowLeft,
  LoaderCircle,
} from "lucide-react";
import {
  Context,
  pages,
  pending,
  call,
  type Workspace,
  type Data,
  type Page,
  type Modal,
} from "./model";
import { Button } from "./components/ui/button";
import { Overview, Mark } from "./Overview";
import { Section } from "./Section";
import { Forms } from "./Forms";
import type { Command } from "./commands";
const icons = [
  LayoutDashboard,
  Inbox,
  SquareCheckBig,
  MessagesSquare,
  Layers3,
  Workflow,
  ShieldCheck,
  Users,
  Bot,
  Unplug,
  Settings,
];
const actions: Partial<Record<Page, Modal>> = {
  Overview: "New task",
  "API Workers": "Add agent",
  "Personal Agents": "Connect assistant",
  "Agent Inbox": "Post message",
  Tasks: "New task",
  "Team Collaboration": "Post message",
  Memory: "Add memory",
  Automations: "New automation",
};
export default function App() {
  const [ws, setWs] = useState<Workspace>("local"),
    [page, setPage] = useState<Page>("Overview");
  const [data, setData] = useState<Data>(),
    [modal, setModal] = useState<{ type: Modal; id: string }>();
  const [offline, setOffline] = useState(""),
    [issue, setIssue] = useState(""),
    [toast, setToast] = useState(""),
    [busy, setBusy] = useState(false);
  const [mini, setMini] = useState(false),
    [light, setLight] = useState(localStorage.getItem("theme") === "light"),
    [attempt, setAttempt] = useState(0);
  const stopped = useRef(false);
  const close = () => {
    setIssue("");
    setModal(undefined);
  };
  const go = (p: Page) => {
    close();
    setPage(p);
    document.querySelector("main")?.scrollTo(0, 0);
  };
  const open = (type: Modal, id = "") => {
    setIssue("");
    setModal({ type, id });
  };
  const change = (w: Workspace) => {
    go("Overview");
    if (ws !== w) {
      setData(undefined);
      setWs(w);
    }
  };
  useEffect(() => {
    document.documentElement.dataset.theme = light ? "light" : "dark";
    localStorage.setItem("theme", light ? "light" : "dark");
  }, [light]);
  useEffect(() => {
    let alive = true;
    async function connect() {
      try {
        setOffline("");
        await invoke("start_core");
        if (!alive) return;
        if (ws === "demo") await call(ws, { op: "demo" });
        let snapshot = await call<Data>(ws, { op: "snapshot" });
        while (alive) {
          setData(snapshot);
          let revision = snapshot.revision;
          while (alive && revision === snapshot.revision)
            revision = await call<string>(ws, { op: "watch", revision });
          if (!alive) return;
          snapshot = await call<Data>(ws, { op: "snapshot" });
        }
      } catch (e) {
        if (alive) {
          setData(undefined);
          setOffline(stopped.current ? "Core stopped" : String(e));
        }
      }
    }
    void connect();
    return () => {
      alive = false;
    };
  }, [ws, attempt]);
  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(""), 3000);
    return () => clearTimeout(t);
  }, [toast]);
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (!data || !(e.ctrlKey || e.metaKey)) return;
      if (e.key.toLowerCase() === "k") {
        e.preventDefault();
        open("Search");
      }
      if (e.key.toLowerCase() === "n") {
        e.preventDefault();
        open("New task");
      }
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [data]);
  async function run(request: Command, message = "") {
    if (busy) return false;
    setBusy(true);
    setIssue("");
    try {
      await call(ws, request);
      close();
      if (message) setToast(message);
      return true;
    } catch (e) {
      setIssue(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  async function shutdown() {
    stopped.current = true;
    if (await run({ op: "shutdown" })) {
      setData(undefined);
      setOffline("Core stopped");
    } else stopped.current = false;
  }
  if (!data)
    return (
      <div className="connecting">
        <Mark />
        <h2>{offline ? "Core offline" : "Starting ENGRAM"}</h2>
        {offline ? (
          <>
            <p>{offline}</p>
            <Button
              onClick={() => {
                stopped.current = false;
                setAttempt((x) => x + 1);
              }}
            >
              Start Core
            </Button>
            {ws === "demo" && (
              <Button variant="outline" onClick={() => change("local")}>
                Return to Personal
              </Button>
            )}
          </>
        ) : (
          <LoaderCircle className="animate-spin" />
        )}
      </div>
    );
  const count = pending(data).length,
    action = actions[page];
  const unread = data.messages.filter(
    (m) =>
      m.recipient !== "user" &&
      !m.failed &&
      !m.acknowledged &&
      data.connections?.some(
        (c) => c.agent === m.recipient && c.mode !== "manual",
      ),
  ).length;
  const nav = (p: Page) => {
    const Icon = icons[pages.indexOf(p)];
    return (
      <button
        title={p}
        key={p}
        aria-current={page === p ? "page" : undefined}
        onClick={() => go(p)}
      >
        <Icon />
        <span>{p}</span>
        {p === "Agent Inbox" && unread > 0 && <b>{unread}</b>}
        {p === "Approvals" && count > 0 && <b>{count}</b>}
      </button>
    );
  };
  return (
    <Context.Provider
      value={{
        ws,
        d: data,
        go,
        open,
        close,
        change,
        run,
        busy,
        issue,
        light,
        toggleTheme: () => setLight((x) => !x),
        shutdown,
      }}
    >
      <div className={"shell " + (mini ? "mini" : "")}>
        <aside>
          <div className="brand">
            <Mark />
            <span>Engram</span>
          </div>
          <button
            className="workspace"
            title="Switch workspace"
            onClick={() => open("Workspace")}
          >
            <span className="workspace-icon">
              {ws === "local" ? <Monitor /> : <FlaskConical />}
            </span>
            <span>{ws === "local" ? "Personal" : "Demo studio"}</span>
            <ChevronsUpDown />
          </button>
          <nav>
            <small>Workspace</small>
            {pages.slice(0, 7).map(nav)}
            <small>Integrations</small>
            {pages.slice(7, 10).map(nav)}
          </nav>
          <nav className="mt-auto">{nav("Settings")}</nav>
          <button
            className="health"
            title="Core status"
            onClick={() => go("Settings")}
          >
            <span className="led" />
            <span>Core online</span>
            <Activity />
          </button>
        </aside>
        <div className="body">
          <header>
            <div className="row">
              <button
                className="icon"
                aria-label="Toggle sidebar"
                onClick={() => setMini(!mini)}
              >
                <PanelLeft />
              </button>
              <i />
              <span>{ws === "local" ? "Personal" : "Demo studio"}</span>
              <ChevronRight />
              <strong>{page}</strong>
            </div>
            <div className="row">
              <button className="searchbar" onClick={() => open("Search")}>
                <Search />
                Search<kbd>Ctrl K</kbd>
              </button>
              <button
                className="icon relative"
                aria-label="Notifications"
                onClick={() => open("Activity")}
              >
                <Bell />
                {count > 0 && <em />}
              </button>
            </div>
          </header>
          <main>
            <article>
              <div className="row between page-title">
                <div className="row">
                  <h1>
                    {page === "Overview" &&
                    ws === "local" &&
                    !data.agents.length
                      ? "Connect your first assistant"
                      : page}
                  </h1>
                  {ws === "demo" && (
                    <span className="tag amber">Demo mode</span>
                  )}
                </div>
                <div className="row">
                  {ws === "demo" ? (
                    <Button variant="outline" onClick={() => change("local")}>
                      <ArrowLeft />
                      Exit demo
                    </Button>
                  ) : (
                    page === "Overview" && (
                      <Button variant="outline" onClick={() => change("demo")}>
                        <FlaskConical />
                        Try demo
                      </Button>
                    )
                  )}
                  {action &&
                    !(ws === "demo" && page === "Personal Agents") &&
                    !(page === "Overview" && !data.agents.length) && (
                      <Button onClick={() => open(action)}>
                        <Plus />
                        {page === "API Workers" ? "Add worker" : action}
                      </Button>
                    )}
                </div>
              </div>
              {issue && !modal && (
                <div className="notice" role="alert">
                  {issue}
                </div>
              )}
              {page === "Overview" ? (
                <Overview />
              ) : (
                <Section key={page} page={page} />
              )}
            </article>
          </main>
        </div>
      </div>
      {modal && (
        <Forms key={modal.type + modal.id} title={modal.type} id={modal.id} />
      )}
      {toast && (
        <div className="toast" role="status">
          {toast}
        </div>
      )}
    </Context.Provider>
  );
}
