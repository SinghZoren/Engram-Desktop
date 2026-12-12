CREATE TABLE workspaces (
 id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, description TEXT NOT NULL,
 created INTEGER NOT NULL, updated INTEGER NOT NULL
) STRICT;
INSERT INTO workspaces VALUES
 ('local','Personal','Private local workspace',unixepoch()*1000,unixepoch()*1000),
 ('demo','Demo studio','Simulated examples only',unixepoch()*1000,unixepoch()*1000);
CREATE TABLE agents (
 id TEXT PRIMARY KEY, workspace TEXT NOT NULL REFERENCES workspaces,
 name TEXT NOT NULL COLLATE NOCASE, description TEXT NOT NULL, provider TEXT NOT NULL CHECK(provider IN ('mock','openai','anthropic','external')),
 model TEXT NOT NULL, capabilities TEXT NOT NULL, enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
 created INTEGER NOT NULL, UNIQUE(workspace,name), UNIQUE(workspace,id)
) STRICT;
CREATE TABLE automations (
 id TEXT PRIMARY KEY, workspace TEXT NOT NULL REFERENCES workspaces, title TEXT NOT NULL,
 agent TEXT NOT NULL, trigger TEXT NOT NULL CHECK(trigger IN ('interval','completed','manual')),
 minutes INTEGER NOT NULL, enabled INTEGER NOT NULL DEFAULT 1, last_run INTEGER, next_run INTEGER,
 FOREIGN KEY(workspace,agent) REFERENCES agents(workspace,id)
) STRICT;
CREATE TABLE tasks (
 id TEXT PRIMARY KEY, workspace TEXT NOT NULL REFERENCES workspaces,
 title TEXT NOT NULL, description TEXT NOT NULL, agent TEXT NOT NULL,
 priority INTEGER NOT NULL CHECK(priority BETWEEN 1 AND 3),
 status TEXT NOT NULL CHECK(status IN ('queued','running','blocked','waiting_for_approval','completed','failed','cancelled')),
 created INTEGER NOT NULL, updated INTEGER NOT NULL, started INTEGER, finished INTEGER,
 parent TEXT, followup TEXT, automation TEXT REFERENCES automations, origin TEXT NOT NULL, request_key TEXT NOT NULL,
 attempts INTEGER NOT NULL DEFAULT 0, progress INTEGER NOT NULL DEFAULT 0 CHECK(progress BETWEEN 0 AND 100),
 report TEXT, detail TEXT NOT NULL, UNIQUE(workspace,origin,request_key), UNIQUE(workspace,id),
 FOREIGN KEY(workspace,parent) REFERENCES tasks(workspace,id),
 FOREIGN KEY(workspace,agent) REFERENCES agents(workspace,id),
 FOREIGN KEY(workspace,followup) REFERENCES agents(workspace,id)
) STRICT;
CREATE INDEX dispatch ON tasks(status,priority DESC,created);
CREATE INDEX recent ON tasks(workspace,created DESC);
CREATE INDEX dependents ON tasks(parent);
CREATE TABLE events (
 id INTEGER PRIMARY KEY, task TEXT NOT NULL REFERENCES tasks, kind TEXT NOT NULL,
 time INTEGER NOT NULL, origin TEXT NOT NULL, payload TEXT NOT NULL CHECK(json_valid(payload))
) STRICT;
CREATE INDEX timeline ON events(task,id);
CREATE TRIGGER validate_state BEFORE UPDATE OF status ON tasks
WHEN OLD.status <> NEW.status AND NOT (
 (OLD.status='queued' AND NEW.status IN ('running','cancelled')) OR
 (OLD.status='running' AND NEW.status IN ('completed','failed','cancelled','queued')) OR
 (OLD.status='blocked' AND NEW.status IN ('queued','cancelled','waiting_for_approval')) OR
 (OLD.status='waiting_for_approval' AND NEW.status IN ('queued','blocked','cancelled')) OR
 (OLD.status='failed' AND NEW.status IN ('queued','waiting_for_approval'))
) BEGIN SELECT RAISE(ABORT,'Invalid task transition'); END;
CREATE TRIGGER task_insert AFTER INSERT ON tasks BEGIN
 INSERT INTO events(task,kind,time,origin,payload) VALUES(new.id,new.status,new.created,new.origin,json_object('detail',new.detail,'progress',new.progress));
END;
CREATE TRIGGER task_update AFTER UPDATE OF status,progress ON tasks BEGIN
 INSERT INTO events(task,kind,time,origin,payload) VALUES(new.id,
 CASE WHEN old.status=new.status THEN 'progress' ELSE new.status END,new.updated,
 CASE WHEN new.status IN ('running','completed','failed') THEN new.agent ELSE 'system' END,
 json_object('detail',new.detail,'progress',new.progress,'attempt',new.attempts));
END;
CREATE TABLE messages (
 id INTEGER PRIMARY KEY, workspace TEXT NOT NULL REFERENCES workspaces, sender TEXT NOT NULL, recipient TEXT NOT NULL,
 task TEXT, content TEXT NOT NULL, time INTEGER NOT NULL, kind TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1,
 FOREIGN KEY(workspace,task) REFERENCES tasks(workspace,id)
) STRICT;
CREATE INDEX inbox ON messages(workspace,id);
CREATE TABLE memory (
 id TEXT PRIMARY KEY, workspace TEXT NOT NULL REFERENCES workspaces, content TEXT NOT NULL,
 kind TEXT NOT NULL CHECK(kind IN ('fact','preference','observation','hypothesis')),
 source TEXT NOT NULL, provenance TEXT NOT NULL, verified INTEGER NOT NULL, private INTEGER NOT NULL,
 created INTEGER NOT NULL, updated INTEGER NOT NULL
) STRICT;
CREATE INDEX sources ON memory(workspace,source);
CREATE VIRTUAL TABLE memory_fts USING fts5(content, content='memory',content_rowid='rowid');
CREATE TRIGGER memory_add AFTER INSERT ON memory BEGIN
 INSERT INTO memory_fts(rowid,content) VALUES(new.rowid,new.content);
END;
CREATE TRIGGER memory_remove AFTER DELETE ON memory BEGIN
 INSERT INTO memory_fts(memory_fts,rowid,content) VALUES('delete',old.rowid,old.content);
END;
CREATE TRIGGER memory_edit AFTER UPDATE OF content ON memory BEGIN
 INSERT INTO memory_fts(memory_fts,rowid,content) VALUES('delete',old.rowid,old.content);
 INSERT INTO memory_fts(rowid,content) VALUES(new.rowid,new.content);
END;
CREATE TABLE revisions (
 id INTEGER PRIMARY KEY, memory TEXT NOT NULL REFERENCES memory ON DELETE CASCADE,
 previous TEXT NOT NULL, content TEXT NOT NULL, editor TEXT NOT NULL, time INTEGER NOT NULL
) STRICT;
CREATE TABLE approvals (
 id TEXT PRIMARY KEY,workspace TEXT NOT NULL REFERENCES workspaces,
 action TEXT NOT NULL CHECK(action IN ('run','verify','delete')),resource TEXT NOT NULL,
 requester TEXT NOT NULL, risk TEXT NOT NULL,summary TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'pending'
 CHECK(status IN ('pending','approved','rejected')),created INTEGER NOT NULL,decided INTEGER
) STRICT;
CREATE UNIQUE INDEX outstanding ON approvals(action,resource) WHERE status='pending';
CREATE TABLE audit (
 id INTEGER PRIMARY KEY, time INTEGER NOT NULL, origin TEXT NOT NULL, action TEXT NOT NULL,
 resource TEXT NOT NULL, outcome TEXT NOT NULL, metadata TEXT NOT NULL
) STRICT;
