-- An interactive tool is opened only through local owner IPC. No background
-- worker or gateway can consume an approval or supply a checkout path.
CREATE TABLE coding_sessions(
 proposal TEXT PRIMARY KEY REFERENCES proposals, tool TEXT NOT NULL CHECK(tool IN ('claude','codex','antigravity')),
 state TEXT NOT NULL CHECK(state IN ('requested','prepared','opening','opened','declined','failed','closed','interrupted')),
 spec TEXT CHECK(spec IS NULL OR json_valid(spec)), digest TEXT, approved INTEGER, updated INTEGER NOT NULL,
 result TEXT NOT NULL DEFAULT '', error TEXT NOT NULL DEFAULT '',
 CHECK(state NOT IN ('opening','opened','closed') OR (approved IS NOT NULL AND digest IS NOT NULL AND spec IS NOT NULL))
) STRICT;
CREATE TRIGGER coding_once BEFORE UPDATE ON coding_sessions
 WHEN OLD.tool!=NEW.tool OR OLD.proposal!=NEW.proposal OR NOT (
 (OLD.state IN ('requested','prepared') AND NEW.state IN ('prepared','declined')) OR
 (OLD.state='prepared' AND NEW.state='opening' AND OLD.digest=NEW.digest AND OLD.spec=NEW.spec) OR
 (OLD.state='opening' AND NEW.state IN ('opened','failed','interrupted')) OR
 (OLD.state IN ('opened','interrupted') AND NEW.state='closed'))
 BEGIN SELECT RAISE(ABORT,'Request already handled. Request a fresh coding session.'); END;
CREATE TRIGGER coding_no_plan BEFORE INSERT ON plans WHEN EXISTS(SELECT 1 FROM coding_sessions WHERE proposal=NEW.proposal)
 BEGIN SELECT RAISE(ABORT,'A coding request has a fixed prompt. Submit a new request for changes.'); END;
CREATE VIEW coding_requests AS SELECT c.*,p.title,p.body,p.project,p.proposer,p.origin,p.created,
 r.status AS review,r.deadline,coalesce(a.name,'Owner') AS name,
 CASE WHEN c.state IN ('requested','prepared') AND r.deadline<=CAST(unixepoch('subsec')*1000 AS INTEGER) THEN 'expired'
 WHEN c.state IN ('requested','prepared') AND r.status='declined' THEN 'declined'
 ELSE c.state END AS outcome
 FROM coding_sessions c JOIN proposals p ON p.id=c.proposal JOIN room_reviews r ON r.proposal=p.id AND r.revision=0
 LEFT JOIN agents a ON a.id=p.proposer;
