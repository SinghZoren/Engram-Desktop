-- Personal workspace only. The room has no foreign keys to private conversations.
CREATE TABLE group_entries(
 seq INTEGER PRIMARY KEY AUTOINCREMENT, actor TEXT NOT NULL, kind TEXT NOT NULL,
 project TEXT NOT NULL, subject TEXT NOT NULL, body TEXT NOT NULL, origin TEXT NOT NULL,
 time INTEGER NOT NULL, reply_to INTEGER REFERENCES group_entries
) STRICT;
CREATE INDEX group_project ON group_entries(project,seq);
CREATE INDEX group_subject ON group_entries(subject,seq);
ALTER TABLE messages ADD COLUMN group_seq INTEGER REFERENCES group_entries;
CREATE UNIQUE INDEX group_delivery ON messages(group_seq,recipient) WHERE group_seq IS NOT NULL;
-- Stop queued copies as soon as a participant loses access. Keep the shared
-- original and all existing receipts for the owner.
CREATE TRIGGER group_access_removed AFTER UPDATE OF scopes ON connections
 WHEN instr(','||OLD.scopes||',',',messages,')>0 AND instr(','||NEW.scopes||',',',messages,')=0 BEGIN
 UPDATE messages SET failed=CAST(unixepoch('subsec')*1000 AS INTEGER)
 WHERE recipient=NEW.agent AND group_seq IS NOT NULL AND acknowledged IS NULL AND failed IS NULL;
END;
CREATE TABLE group_outbox(
 request TEXT PRIMARY KEY, digest TEXT NOT NULL, seq INTEGER NOT NULL UNIQUE REFERENCES group_entries
) STRICT;
CREATE VIEW group_chat AS
 SELECT e.*,coalesce(a.name,CASE e.actor WHEN 'user' THEN 'Owner' ELSE 'Engram' END) AS name,
 substr(parent.body,1,160) AS quoted,
 coalesce(sender.name,CASE parent.actor WHEN 'user' THEN 'Owner' ELSE 'Engram' END) AS quoted_name,
 (SELECT count(*) FROM messages WHERE group_seq=e.seq) AS recipients,
 (SELECT count(*) FROM messages WHERE group_seq=e.seq AND delivered IS NOT NULL) AS picked_up,
 (SELECT count(*) FROM messages WHERE group_seq=e.seq AND acknowledged IS NOT NULL) AS acknowledged,
 (SELECT count(*) FROM messages WHERE group_seq=e.seq AND failed IS NOT NULL) AS failed
 FROM group_entries e LEFT JOIN agents a ON a.id=e.actor LEFT JOIN group_entries parent ON e.reply_to=parent.seq
 LEFT JOIN agents sender ON sender.id=parent.actor;
CREATE TABLE live_notes(
 id TEXT PRIMARY KEY, project TEXT NOT NULL, author TEXT NOT NULL, editor TEXT NOT NULL,
 body TEXT NOT NULL, version INTEGER NOT NULL, updated INTEGER NOT NULL, origin TEXT NOT NULL,
 promoted TEXT, seq INTEGER NOT NULL REFERENCES group_entries
) STRICT;
CREATE TABLE proposals(
 id TEXT PRIMARY KEY, project TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL,
 proposer TEXT NOT NULL, origin TEXT NOT NULL CHECK(origin IN ('internal','outside')),
 created INTEGER NOT NULL, seq INTEGER NOT NULL REFERENCES group_entries
) STRICT;
CREATE TABLE plans(
 proposal TEXT NOT NULL REFERENCES proposals, revision INTEGER NOT NULL CHECK(revision>0),
 author TEXT NOT NULL, body TEXT NOT NULL, origin TEXT NOT NULL, kind TEXT NOT NULL,
 policy TEXT NOT NULL CHECK(json_valid(policy)), tier TEXT NOT NULL CHECK(tier IN ('A','B','C')),
 hash TEXT NOT NULL UNIQUE, created INTEGER NOT NULL, PRIMARY KEY(proposal,revision)
) STRICT;
CREATE TABLE votes(
 proposal TEXT NOT NULL REFERENCES proposals, revision INTEGER NOT NULL CHECK(revision>=0),
 voter TEXT NOT NULL, choice TEXT NOT NULL CHECK(choice IN ('yes','no')), reason TEXT NOT NULL,
 time INTEGER NOT NULL, PRIMARY KEY(proposal,revision,voter)
) STRICT;
CREATE TABLE room_bindings(
 plan_hash TEXT PRIMARY KEY REFERENCES plans(hash), task TEXT NOT NULL UNIQUE REFERENCES runner_plans
) STRICT;
CREATE TRIGGER immutable_plan BEFORE UPDATE ON plans BEGIN SELECT RAISE(ABORT,'Submit a new revision'); END;
CREATE TRIGGER immutable_vote BEFORE UPDATE ON votes BEGIN SELECT RAISE(ABORT,'Vote is final'); END;
CREATE TRIGGER distinct_voter BEFORE INSERT ON votes
 WHEN NEW.voter=(SELECT proposer FROM proposals WHERE id=NEW.proposal)
 BEGIN SELECT RAISE(ABORT,'Proposers cannot vote'); END;
-- Compute expiry at read time, including after the app has been closed overnight.
CREATE VIEW room_reviews AS
 WITH rounds AS (
 SELECT id AS proposal,0 AS revision,created FROM proposals
 UNION ALL SELECT proposal,revision,created FROM plans
 ), tally AS (
 SELECT r.proposal,r.revision,r.created+86400000 AS deadline,
 count(CASE WHEN v.choice='yes' AND v.voter!='user' THEN 1 END) AS yes_count,
 count(CASE WHEN v.choice='no' AND v.voter!='user' THEN 1 END) AS no_count
 FROM rounds r LEFT JOIN votes v ON v.proposal=r.proposal AND v.revision=r.revision
 GROUP BY r.proposal,r.revision
 )
 SELECT *, CASE WHEN no_count>0 THEN 'declined' WHEN yes_count>=2 THEN 'passed'
 WHEN deadline<=CAST(unixepoch('subsec')*1000 AS INTEGER) THEN 'expired' ELSE 'open' END AS status FROM tally;
CREATE VIEW room_current AS
 SELECT p.*,coalesce((SELECT max(revision) FROM plans WHERE proposal=p.id),0) AS revision
 FROM proposals p;
CREATE VIEW room_ready AS
 SELECT l.hash,l.body,p.id AS proposal,p.project,b.task FROM room_current p
 JOIN plans l ON l.proposal=p.id AND l.revision=p.revision
 JOIN room_reviews r ON r.proposal=p.id AND r.revision=p.revision
 LEFT JOIN room_bindings b ON b.plan_hash=l.hash
 WHERE l.kind='report' AND r.status IN ('open','passed');
CREATE TRIGGER room_approval_guard BEFORE INSERT ON runner_approvals
 WHEN EXISTS(SELECT 1 FROM room_bindings WHERE task=NEW.task) AND NOT EXISTS(
 SELECT 1 FROM room_ready r JOIN runner_plans p ON p.task=r.task
 WHERE r.task=NEW.task AND r.hash=json_extract(p.spec,'$.plan_hash'))
 BEGIN SELECT RAISE(ABORT,'This plan is no longer current'); END;
-- Broadcast invalidations only to paired, active messaging identities.
CREATE TRIGGER group_change AFTER INSERT ON group_entries BEGIN
 INSERT INTO changes(agent,kind,resource,actor,time)
 SELECT c.agent,'group.'||NEW.kind,CAST(NEW.seq AS TEXT),NEW.actor,NEW.time FROM connections c
 JOIN agents a ON a.id=c.agent WHERE c.workspace='local' AND c.agent!=NEW.actor
 AND c.revoked IS NULL AND c.mode!='manual' AND a.enabled=1 AND (c.expires IS NULL OR c.expires>NEW.time)
 AND instr(','||c.scopes||',',',messages,')>0;
 -- One shared post, one pickup per eligible inbox. No messages to workers
 -- with automatic model invocation, or back to the author.
 INSERT INTO messages(workspace,sender,recipient,content,time,kind,source,group_seq)
 SELECT 'local',NEW.actor,c.agent,NEW.body,NEW.time,'note','group · '||NEW.origin,NEW.seq
 FROM connections c JOIN agents a ON a.id=c.agent
 WHERE NEW.kind='post' AND c.workspace='local' AND c.agent!=NEW.actor AND c.revoked IS NULL
 AND c.mode!='manual' AND a.enabled=1 AND (c.expires IS NULL OR c.expires>NEW.time)
 AND instr(','||c.scopes||',',',messages,')>0;
END;
CREATE TRIGGER group_result AFTER INSERT ON runner_receipts BEGIN
 INSERT INTO group_entries(actor,kind,project,subject,body,origin,time)
 SELECT 'system','result',p.project,p.id,'Report '||j.state||' · '||p.title,'internal',NEW.created
 FROM job_runs j JOIN room_bindings b ON b.task=j.task JOIN plans l ON l.hash=b.plan_hash
 JOIN proposals p ON p.id=l.proposal WHERE j.id=NEW.run;
 UPDATE proposals SET seq=last_insert_rowid() WHERE id IN (
 SELECT l.proposal FROM plans l JOIN room_bindings b ON b.plan_hash=l.hash JOIN job_runs j ON j.task=b.task WHERE j.id=NEW.run);
END;
-- Only owner-requested group assignments have a group_seq. A completed
-- worker's reply is a post, never another worker invocation.
CREATE TRIGGER group_worker_result AFTER INSERT ON messages
 WHEN NEW.kind='result' AND NEW.recipient='user' AND NEW.reply_to IS NOT NULL BEGIN
 INSERT INTO group_entries(actor,kind,project,subject,body,origin,time,reply_to)
 SELECT NEW.sender,'post',g.project,'',NEW.content,'outside',NEW.time,g.seq
 FROM messages m JOIN group_entries g ON m.group_seq=g.seq
 WHERE m.id=NEW.reply_to AND m.kind='assignment' AND m.task=NEW.task
 AND m.recipient=NEW.sender AND m.sender='user' AND g.actor='user';
END;
