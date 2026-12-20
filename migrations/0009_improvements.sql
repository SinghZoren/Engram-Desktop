-- Only a local owner can read a session folder or create a restore point.
CREATE TABLE coding_points(
 id TEXT PRIMARY KEY, proposal TEXT NOT NULL REFERENCES coding_sessions,
 label TEXT NOT NULL, folder TEXT NOT NULL UNIQUE, digest TEXT NOT NULL,
 created INTEGER NOT NULL, initial INTEGER NOT NULL CHECK(initial IN (0,1))
) STRICT;
CREATE UNIQUE INDEX coding_baseline ON coding_points(proposal) WHERE initial=1;
CREATE TABLE coding_restores(
 id INTEGER PRIMARY KEY, proposal TEXT NOT NULL REFERENCES coding_sessions,
 point TEXT NOT NULL REFERENCES coding_points, folder TEXT NOT NULL UNIQUE, created INTEGER NOT NULL
) STRICT;
CREATE INDEX current_copy ON coding_restores(proposal,id);
CREATE TABLE coding_reviews(
 request TEXT PRIMARY KEY REFERENCES coding_sessions, parent TEXT NOT NULL REFERENCES coding_sessions,
 digest TEXT, verdict TEXT CHECK(verdict IN ('passed','failed','blocked')), decided INTEGER,
 CHECK(parent!=request)
) STRICT;
CREATE INDEX reviews_by_session ON coding_reviews(parent);
CREATE TABLE backlog(
 id TEXT PRIMARY KEY, project TEXT NOT NULL, kind TEXT NOT NULL CHECK(kind IN ('bug','feature')),
 title TEXT NOT NULL, body TEXT NOT NULL, priority TEXT NOT NULL CHECK(priority IN ('high','normal','low')),
 state TEXT NOT NULL CHECK(state IN ('open','doing','done')), origin TEXT NOT NULL,
 author TEXT NOT NULL, editor TEXT NOT NULL, created INTEGER NOT NULL, updated INTEGER NOT NULL,
 version INTEGER NOT NULL CHECK(version>0), seq INTEGER NOT NULL REFERENCES group_entries
) STRICT;
CREATE INDEX backlog_entry ON backlog(seq);
CREATE TABLE backlog_sessions(proposal TEXT PRIMARY KEY REFERENCES coding_sessions,item TEXT NOT NULL REFERENCES backlog) STRICT;
CREATE INDEX backlog_link ON backlog_sessions(item);
CREATE VIEW shared_sessions AS
 SELECT c.proposal,c.title,c.project,c.name,c.tool,c.outcome AS state,c.review,c.deadline,c.approved,c.updated,c.result,
 r.parent AS review_of,r.digest AS tested_hash,r.verdict,b.item AS backlog
 FROM coding_requests c LEFT JOIN coding_reviews r ON r.request=c.proposal LEFT JOIN backlog_sessions b ON b.proposal=c.proposal;
-- Retain the outcome on the day it happened even when a session subsequently closes.
CREATE TABLE session_activity(
 id INTEGER PRIMARY KEY, proposal TEXT NOT NULL REFERENCES coding_sessions,
 state TEXT NOT NULL, time INTEGER NOT NULL
) STRICT;
INSERT INTO session_activity(proposal,state,time) SELECT proposal,state,updated FROM coding_sessions WHERE state IN ('opened','declined','failed','closed','interrupted');
CREATE TRIGGER session_events AFTER UPDATE OF state ON coding_sessions
 WHEN NEW.state IN ('opened','declined','failed','closed','interrupted') BEGIN
 INSERT INTO session_activity(proposal,state,time) VALUES(NEW.proposal,NEW.state,NEW.updated);
END;
CREATE INDEX session_activity_day ON session_activity(time);

-- A reopened bug must not disappear from the day it was fixed.
CREATE TABLE backlog_completions(
 seq INTEGER PRIMARY KEY REFERENCES group_entries, item TEXT NOT NULL REFERENCES backlog,
 title TEXT NOT NULL, kind TEXT NOT NULL, project TEXT NOT NULL, updated INTEGER NOT NULL
) STRICT;
CREATE INDEX completions_day ON backlog_completions(updated);
CREATE INDEX group_day ON group_entries(time);
CREATE INDEX task_results_day ON events(time) WHERE kind IN ('completed','failed','cancelled');
