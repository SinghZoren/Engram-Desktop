-- Keep the existing inbox, task and approval IDs intact on upgrade.
ALTER TABLE messages ADD COLUMN reply_to INTEGER REFERENCES messages(id);
ALTER TABLE messages ADD COLUMN thread INTEGER REFERENCES messages(id);
ALTER TABLE messages ADD COLUMN source TEXT NOT NULL DEFAULT 'unspecified';
ALTER TABLE messages ADD COLUMN memory_id TEXT REFERENCES memory(id) ON DELETE SET NULL;
CREATE INDEX conversation ON messages(thread,id);
CREATE INDEX sent ON messages(sender,id);
ALTER TABLE tasks ADD COLUMN brief_data TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(brief_data));
ALTER TABLE connections ADD COLUMN profile TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(profile));
ALTER TABLE connections ADD COLUMN expires INTEGER;
ALTER TABLE memory ADD COLUMN reader TEXT REFERENCES connections(agent);
ALTER TABLE memory ADD COLUMN metadata TEXT NOT NULL DEFAULT '{}' CHECK(json_valid(metadata));
-- Restricted entries also carry private=1. A missing reader can never widen access.
CREATE TABLE amendments(
 id TEXT PRIMARY KEY, target TEXT NOT NULL REFERENCES memory ON DELETE CASCADE,
 expected INTEGER NOT NULL, source TEXT NOT NULL, content TEXT NOT NULL, provenance TEXT NOT NULL
) STRICT;
CREATE TRIGGER remove_amendment BEFORE DELETE ON memory BEGIN
 UPDATE approvals SET summary='Record removed',
 status=CASE WHEN status='pending' THEN 'rejected' ELSE status END,
 decided=COALESCE(decided,CAST(unixepoch('subsec')*1000 AS INTEGER))
 WHERE resource IN (SELECT id FROM amendments WHERE target=OLD.id);
END;
CREATE TABLE questions(
 id TEXT PRIMARY KEY, requester TEXT NOT NULL REFERENCES connections,
 prompt TEXT NOT NULL, options TEXT NOT NULL CHECK(json_valid(options)), answer TEXT,
 created INTEGER NOT NULL, decided INTEGER
) STRICT;
CREATE TABLE uploads(
 sender TEXT NOT NULL REFERENCES connections, upload TEXT NOT NULL, data BLOB NOT NULL, updated INTEGER NOT NULL, PRIMARY KEY(sender,upload)
) STRICT;
CREATE TABLE artifacts(
 id TEXT PRIMARY KEY, sender TEXT NOT NULL REFERENCES connections, recipient TEXT NOT NULL REFERENCES connections,
 task TEXT REFERENCES tasks, filename TEXT NOT NULL, media_type TEXT NOT NULL, data BLOB NOT NULL,
 size INTEGER NOT NULL, sha256 TEXT NOT NULL, created INTEGER NOT NULL
) STRICT;
CREATE INDEX attachments ON artifacts(task);
CREATE INDEX artifact_sender ON artifacts(sender);
CREATE INDEX downloads ON artifacts(recipient);
-- Per-recipient invalidations, not a second copy of messages or vault content.
CREATE TABLE changes(
 cursor INTEGER PRIMARY KEY AUTOINCREMENT, agent TEXT NOT NULL REFERENCES connections,
 kind TEXT NOT NULL, resource TEXT NOT NULL, actor TEXT NOT NULL, time INTEGER NOT NULL
) STRICT;
CREATE INDEX changes_by_recipient ON changes(agent,cursor);
CREATE VIEW visible_messages AS
 SELECT m.*,coalesce(m.thread,m.id) AS conversation_id,
 coalesce(s.name,CASE m.sender WHEN 'user' THEN 'Owner' ELSE m.sender END) AS sender_name,
 coalesce(r.name,CASE m.recipient WHEN 'user' THEN 'Owner' ELSE m.recipient END) AS recipient_name,
 CASE WHEN m.failed IS NOT NULL THEN 'failed'
      WHEN m.kind IN ('assignment','handoff') AND t.status='completed' THEN 'done'
      WHEN m.kind IN ('assignment','handoff') AND t.status='running' THEN 'picked_up'
      WHEN m.acknowledged IS NOT NULL THEN 'acknowledged'
      WHEN m.delivered IS NOT NULL THEN 'delivered' ELSE 'waiting_for_pickup' END AS receipt
 FROM messages m LEFT JOIN agents s ON s.id=m.sender LEFT JOIN agents r ON r.id=m.recipient
 LEFT JOIN tasks t ON t.id=m.task
 WHERE m.kind!='handoff' OR t.status IN ('queued','running','completed');
INSERT INTO changes(agent,kind,resource,actor,time)
 SELECT recipient,'inbox',id,sender,time FROM visible_messages
 WHERE recipient IN (SELECT agent FROM connections) AND acknowledged IS NULL AND failed IS NULL ORDER BY id;
CREATE TRIGGER incoming AFTER INSERT ON messages WHEN NEW.kind!='handoff' BEGIN
 INSERT INTO changes(agent,kind,resource,actor,time)
 SELECT agent,'inbox',NEW.id,NEW.sender,NEW.time FROM connections WHERE agent=NEW.recipient AND revoked IS NULL;
END;
CREATE TRIGGER receipt_changed AFTER UPDATE OF delivered,acknowledged,failed ON messages
WHEN NEW.delivered IS NOT OLD.delivered OR NEW.acknowledged IS NOT OLD.acknowledged OR NEW.failed IS NOT OLD.failed BEGIN
 INSERT INTO changes(agent,kind,resource,actor,time)
 SELECT agent,CASE WHEN NEW.failed IS NOT NULL THEN 'failed' WHEN NEW.acknowledged IS NOT NULL THEN 'acknowledged'
 ELSE 'delivered' END,NEW.id,NEW.recipient,CAST(unixepoch('subsec')*1000 AS INTEGER)
 FROM connections WHERE agent=NEW.sender AND revoked IS NULL AND (NEW.delivered IS NOT NULL OR NEW.failed IS NOT NULL);
END;
CREATE TRIGGER task_changed AFTER INSERT ON events BEGIN
 INSERT INTO changes(agent,kind,resource,actor,time)
 SELECT c.agent,'task.'||NEW.kind,NEW.task,NEW.origin,NEW.time FROM tasks t JOIN connections c
 ON c.agent=t.origin OR (c.agent=t.agent AND NEW.kind NOT IN ('waiting_for_approval','blocked')
 AND NOT (NEW.kind='cancelled' AND t.started IS NULL AND NOT EXISTS(SELECT 1 FROM messages WHERE task=t.id AND kind='assignment')))
 WHERE t.id=NEW.task AND c.revoked IS NULL;
END;
CREATE TRIGGER decision_changed AFTER UPDATE OF status ON approvals WHEN NEW.status!=OLD.status BEGIN
 INSERT INTO changes(agent,kind,resource,actor,time)
 SELECT agent,'approval.'||NEW.status,NEW.resource,'user',NEW.decided FROM connections WHERE agent=NEW.requester AND revoked IS NULL;
END;
CREATE TRIGGER answer_changed AFTER UPDATE OF decided ON questions BEGIN
 INSERT INTO changes(agent,kind,resource,actor,time) VALUES(NEW.requester,'decision',NEW.id,'user',NEW.decided);
END;
CREATE TRIGGER peer_revoked AFTER UPDATE OF revoked ON connections WHEN NEW.revoked IS NOT NULL BEGIN
 INSERT INTO changes(agent,kind,resource,actor,time)
 SELECT agent,'peer.revoked',NEW.agent,NEW.agent,NEW.revoked FROM connections WHERE workspace=NEW.workspace AND revoked IS NULL
 AND instr(','||scopes||',',',messages,')>0;
END;
CREATE TRIGGER artifact_added AFTER INSERT ON artifacts BEGIN
 INSERT INTO changes(agent,kind,resource,actor,time) VALUES(NEW.recipient,'artifact',NEW.id,NEW.sender,NEW.created);
END;

-- Callback URL and signing keys are sealed together. Only status is projected to the desktop.
CREATE TABLE subscriptions (
 id TEXT PRIMARY KEY, agent TEXT NOT NULL REFERENCES connections, filter TEXT NOT NULL,
 destination BLOB NOT NULL, verified INTEGER NOT NULL, expires INTEGER NOT NULL,
 last_success INTEGER, last_failure INTEGER
) STRICT;
CREATE INDEX subscriptions_by_agent ON subscriptions(agent);
CREATE TABLE deliveries(
 id TEXT PRIMARY KEY, subscription TEXT NOT NULL REFERENCES subscriptions ON DELETE CASCADE,
 message INTEGER NOT NULL REFERENCES messages, created INTEGER NOT NULL, due INTEGER NOT NULL, attempts INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX due_callback ON deliveries(due);
CREATE TRIGGER enqueue_callback AFTER INSERT ON messages WHEN NEW.kind IN ('note','assignment','result') BEGIN
 INSERT INTO deliveries(id,subscription,message,created,due)
 SELECT 'evt_'||lower(hex(randomblob(16))),id,NEW.id,NEW.time,NEW.time FROM subscriptions
 WHERE agent=NEW.recipient AND expires>NEW.time AND filter IN ('',NEW.kind);
END;
CREATE TRIGGER requeue_assignment AFTER UPDATE OF time ON messages WHEN NEW.kind='assignment' BEGIN
 DELETE FROM deliveries WHERE message=NEW.id;
 INSERT INTO deliveries(id,subscription,message,created,due)
 SELECT 'evt_'||lower(hex(randomblob(16))),id,NEW.id,NEW.time,NEW.time FROM subscriptions
 WHERE agent=NEW.recipient AND expires>NEW.time AND filter IN ('','assignment');
END;
CREATE TRIGGER stop_callback AFTER UPDATE OF revoked,fingerprint ON connections BEGIN
 DELETE FROM subscriptions WHERE agent=NEW.agent;
END;
CREATE TRIGGER disable_callback AFTER UPDATE OF enabled ON agents WHEN NEW.enabled=0 BEGIN
 DELETE FROM subscriptions WHERE agent=NEW.id;
END;
CREATE TRIGGER cancel_delivery AFTER UPDATE OF failed,acknowledged ON messages
 WHEN NEW.failed IS NOT NULL OR NEW.acknowledged IS NOT NULL BEGIN
 DELETE FROM deliveries WHERE message=NEW.id;
END;

-- Shared note transfers use stable IDs and content fingerprints. Private entries never leave via sync.
ALTER TABLE memory ADD COLUMN sync_id TEXT;
CREATE UNIQUE INDEX portable_note ON memory(sync_id) WHERE sync_id IS NOT NULL;
CREATE TABLE imports (digest TEXT PRIMARY KEY) STRICT;
