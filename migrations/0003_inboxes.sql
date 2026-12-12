-- Existing external profiles keep their zero privileges. Only explicit pairing creates an inbox.
CREATE TABLE connections (
 agent TEXT PRIMARY KEY REFERENCES agents, workspace TEXT NOT NULL REFERENCES workspaces,
 platform TEXT NOT NULL CHECK (platform IN ('dots','duet','grok','muse','custom')),
 mode TEXT NOT NULL CHECK (mode IN ('manual','token','oauth')),
 fingerprint TEXT UNIQUE, scopes TEXT NOT NULL, declared TEXT NOT NULL DEFAULT '[]',
 authenticated INTEGER, active INTEGER, revoked INTEGER, created INTEGER NOT NULL,
 FOREIGN KEY(workspace,agent) REFERENCES agents(workspace,id)
) STRICT;
CREATE INDEX gateway_evidence ON audit(origin,outcome,action,time);
CREATE TABLE leases (
 task TEXT PRIMARY KEY REFERENCES tasks, agent TEXT NOT NULL REFERENCES connections,
 handle TEXT NOT NULL UNIQUE, expires INTEGER NOT NULL
) STRICT;
CREATE INDEX due_lease ON leases(expires);
CREATE TABLE receipts (
 agent TEXT NOT NULL REFERENCES connections, request TEXT NOT NULL, action TEXT NOT NULL, digest TEXT NOT NULL,
 reply TEXT NOT NULL, created INTEGER NOT NULL, PRIMARY KEY(agent,request)
) STRICT;
ALTER TABLE messages ADD COLUMN delivered INTEGER;
ALTER TABLE messages ADD COLUMN acknowledged INTEGER;
ALTER TABLE messages ADD COLUMN failed INTEGER;
CREATE INDEX recipient_queue ON messages(workspace,recipient,acknowledged,id);
CREATE UNIQUE INDEX one_assignment ON messages(task) WHERE kind='assignment';
ALTER TABLE tasks ADD COLUMN artifact TEXT;
ALTER TABLE agents ADD COLUMN runtime TEXT NOT NULL DEFAULT '';
ALTER TABLE agents ADD COLUMN port INTEGER;
ALTER TABLE agents ADD COLUMN uses_key INTEGER NOT NULL DEFAULT 0;
CREATE TRIGGER queue_personal AFTER INSERT ON tasks
WHEN NEW.status='queued' AND EXISTS(SELECT 1 FROM connections WHERE agent=NEW.agent)
BEGIN
 INSERT INTO messages(workspace,sender,recipient,task,content,time,kind)
 VALUES(NEW.workspace,NEW.origin,NEW.agent,NEW.id,NEW.title,NEW.created,'assignment');
END;
CREATE TRIGGER release_personal AFTER UPDATE OF status ON tasks
WHEN NEW.status='queued' AND EXISTS(SELECT 1 FROM connections WHERE agent=NEW.agent)
BEGIN
 INSERT INTO messages(workspace,sender,recipient,task,content,time,kind)
 VALUES(NEW.workspace,NEW.origin,NEW.agent,NEW.id,NEW.title,NEW.updated,'assignment')
 ON CONFLICT(task) WHERE kind='assignment' DO UPDATE SET delivered=NULL,acknowledged=NULL,failed=NULL,time=excluded.time;
END;
CREATE TRIGGER end_pickup AFTER UPDATE OF status ON tasks
WHEN NEW.status IN ('completed','failed','cancelled','queued')
BEGIN
 DELETE FROM leases WHERE task=NEW.id;
 UPDATE messages SET failed=NEW.updated WHERE task=NEW.id AND kind IN ('assignment','handoff') AND NEW.status IN ('cancelled','failed');
 UPDATE messages SET failed=NULL WHERE task=NEW.id AND kind='handoff' AND NEW.status='queued';
 UPDATE messages SET acknowledged=COALESCE(acknowledged,NEW.updated) WHERE task=NEW.id AND kind IN ('assignment','handoff') AND NEW.status='completed';
END;
CREATE TRIGGER limit_local_dispatch BEFORE UPDATE OF status ON tasks
WHEN NEW.status='running' AND NEW.agent IN (SELECT id FROM agents WHERE runtime!='')
 AND (SELECT count(*) FROM approvals WHERE action='run' AND status='approved' AND resource=NEW.id)<=OLD.attempts
BEGIN SELECT RAISE(ABORT,'Runtime approval required'); END;
