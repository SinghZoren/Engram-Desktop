-- Invoked workers do not get MCP credentials. Owners decide which can be addressed by peers.
ALTER TABLE agents ADD COLUMN worker_inbox TEXT NOT NULL DEFAULT 'off'
 CHECK(worker_inbox IN ('off','review','auto'));
CREATE INDEX worker_requests ON tasks(agent,created);
CREATE TRIGGER worker_receipt AFTER UPDATE OF status ON tasks
 WHEN NEW.status IN ('running','completed','failed','cancelled','queued')
 AND NOT EXISTS(SELECT 1 FROM connections WHERE agent=NEW.agent)
 AND EXISTS(SELECT 1 FROM messages WHERE task=NEW.id AND kind='assignment')
BEGIN
 UPDATE messages SET
   delivered=CASE NEW.status WHEN 'running' THEN NEW.updated WHEN 'queued' THEN NULL ELSE delivered END,
   acknowledged=CASE WHEN NEW.status='completed' THEN NEW.updated END,
   failed=CASE WHEN NEW.status IN ('failed','cancelled') THEN NEW.updated END
 WHERE task=NEW.id AND kind='assignment';
 INSERT INTO messages(workspace,sender,recipient,task,kind,content,time,reply_to,thread,source)
 SELECT NEW.workspace,NEW.agent,NEW.origin,NEW.id,'result',json_extract(NEW.report,'$.summary'),
 NEW.updated,m.id,coalesce(m.thread,m.id),'Worker response'
 FROM messages m WHERE m.task=NEW.id AND m.kind='assignment' AND NEW.status='completed'
 AND (NEW.origin='user' OR EXISTS(SELECT 1 FROM connections WHERE agent=NEW.origin AND revoked IS NULL));
END;
