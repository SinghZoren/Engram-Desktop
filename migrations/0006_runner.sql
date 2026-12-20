-- Phase 1 uses a private external agent with a runner capability. It has no
-- connection, runtime URL, general-purpose assignment or automatic dispatch.
CREATE TABLE runner_control (
 singleton INTEGER PRIMARY KEY CHECK(singleton=1),
 enabled INTEGER NOT NULL DEFAULT 0 CHECK(enabled IN(0,1)),
 executable TEXT NOT NULL DEFAULT '', binary_hash TEXT NOT NULL DEFAULT ''
) STRICT;
INSERT INTO runner_control(singleton) VALUES(1);

CREATE TABLE runner_plans (
 task TEXT PRIMARY KEY REFERENCES tasks, repo TEXT NOT NULL UNIQUE,
 base_sha TEXT NOT NULL, spec TEXT NOT NULL CHECK(json_valid(spec)),
 spec_hash TEXT NOT NULL, tier TEXT NOT NULL CHECK(tier IN ('A','B','C')),
 created INTEGER NOT NULL
) STRICT;
CREATE TABLE runner_approvals (
 id TEXT PRIMARY KEY, task TEXT NOT NULL UNIQUE REFERENCES runner_plans,
 repo TEXT NOT NULL, base_sha TEXT NOT NULL, spec_hash TEXT NOT NULL,
 approved_by TEXT NOT NULL CHECK(approved_by='owner'),
 approved_at INTEGER NOT NULL, expires_at INTEGER NOT NULL CHECK(expires_at=approved_at+86400000),
 used_at INTEGER, void_reason TEXT
) STRICT;
CREATE TABLE job_runs (
 id TEXT PRIMARY KEY, task TEXT NOT NULL UNIQUE REFERENCES runner_plans,
 approval TEXT NOT NULL UNIQUE REFERENCES runner_approvals,
 state TEXT NOT NULL CHECK(state IN ('queued','running','succeeded','failed','quarantined','cancelled','expired')),
 attempts INTEGER NOT NULL DEFAULT 0 CHECK(attempts BETWEEN 0 AND 1),
 worktree TEXT NOT NULL UNIQUE, branch TEXT NOT NULL UNIQUE,
 queued_at INTEGER NOT NULL, started_at INTEGER, finished_at INTEGER, exit_code INTEGER,
 log TEXT NOT NULL DEFAULT '', stop_requested INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE runner_receipts (
 run TEXT PRIMARY KEY REFERENCES job_runs, created INTEGER NOT NULL,
 header TEXT NOT NULL, evidence TEXT NOT NULL CHECK(json_valid(evidence)),
 chain TEXT NOT NULL CHECK(json_valid(chain)), sha256 TEXT NOT NULL
) STRICT;

CREATE TRIGGER runner_plan_fixed BEFORE UPDATE ON runner_plans
BEGIN SELECT RAISE(ABORT,'Prepare a new job to change the plan'); END;
CREATE TRIGGER runner_agent_fixed BEFORE UPDATE OF capabilities,provider,runtime ON agents
WHEN OLD.capabilities='runner' OR NEW.capabilities='runner'
BEGIN SELECT RAISE(ABORT,'Runner identity cannot change'); END;
CREATE TRIGGER runner_run_insert BEFORE INSERT ON job_runs
WHEN NEW.state!='queued' OR NEW.attempts!=0 OR NOT EXISTS(
 SELECT 1 FROM runner_approvals g WHERE g.id=NEW.approval AND g.task=NEW.task
 AND g.used_at IS NULL AND g.void_reason IS NULL)
BEGIN SELECT RAISE(ABORT,'Invalid initial runner state'); END;
CREATE TRIGGER runner_run_fixed BEFORE UPDATE ON job_runs
WHEN OLD.state NOT IN ('queued','running') OR NEW.task!=OLD.task OR NEW.id!=OLD.id
 OR NEW.approval!=OLD.approval OR NEW.worktree!=OLD.worktree OR NEW.branch!=OLD.branch
 OR NEW.attempts<OLD.attempts OR NEW.stop_requested<OLD.stop_requested
 OR (OLD.state='running' AND NEW.state='queued')
BEGIN SELECT RAISE(ABORT,'Runner binding and completed runs are immutable'); END;
CREATE TRIGGER runner_receipt_fixed BEFORE UPDATE ON runner_receipts
BEGIN SELECT RAISE(ABORT,'Runner receipts are immutable'); END;
CREATE TRIGGER runner_approval_fixed BEFORE UPDATE ON runner_approvals
WHEN NEW.id!=OLD.id OR NEW.task!=OLD.task OR NEW.repo!=OLD.repo OR NEW.base_sha!=OLD.base_sha
 OR NEW.spec_hash!=OLD.spec_hash OR NEW.approved_at!=OLD.approved_at OR NEW.expires_at!=OLD.expires_at
 OR (OLD.used_at IS NOT NULL AND NEW.used_at IS NOT OLD.used_at) OR OLD.void_reason IS NOT NULL
BEGIN SELECT RAISE(ABORT,'Runner approval is immutable'); END;
CREATE TRIGGER runner_insert BEFORE INSERT ON tasks
WHEN EXISTS(SELECT 1 FROM agents WHERE id=NEW.agent AND capabilities='runner')
 AND (NEW.status!='waiting_for_approval' OR NEW.workspace!='local' OR NEW.origin!='user'
      OR NEW.gated!=1 OR NEW.parent IS NOT NULL OR NEW.automation IS NOT NULL OR NEW.followup IS NOT NULL)
BEGIN SELECT RAISE(ABORT,'Invalid runner task'); END;
CREATE TRIGGER runner_task_fixed BEFORE UPDATE ON tasks
WHEN (EXISTS(SELECT 1 FROM runner_plans WHERE task=OLD.id)
      OR EXISTS(SELECT 1 FROM agents WHERE id=NEW.agent AND capabilities='runner'))
 AND (NEW.agent!=OLD.agent OR NEW.description!=OLD.description OR NEW.title!=OLD.title
     OR NEW.origin!=OLD.origin OR NEW.workspace!=OLD.workspace OR NEW.gated!=1
     OR NEW.parent IS NOT NULL OR NEW.automation IS NOT NULL OR NEW.followup IS NOT NULL
     OR (OLD.status='failed' AND NEW.status!='failed'))
BEGIN SELECT RAISE(ABORT,'Prepare a new runner job'); END;

CREATE TRIGGER runner_dispatch BEFORE UPDATE OF status ON tasks
WHEN NEW.status='running' AND (EXISTS(SELECT 1 FROM runner_plans WHERE task=NEW.id)
 OR EXISTS(SELECT 1 FROM agents WHERE id=NEW.agent AND capabilities='runner'))
 AND NOT EXISTS(
  SELECT 1 FROM runner_plans p JOIN runner_approvals g ON g.task=p.task
  JOIN job_runs r ON r.approval=g.id AND r.task=p.task JOIN runner_control c ON c.singleton=1
  WHERE p.task=NEW.id AND c.enabled=1 AND r.state='queued' AND r.stop_requested=0
    AND OLD.status='queued' AND OLD.attempts=0 AND NEW.attempts=1 AND r.attempts=0
    AND NEW.started IS NOT NULL AND NEW.started>=g.approved_at AND NEW.started<g.expires_at
    AND g.used_at IS NULL AND g.void_reason IS NULL
    AND g.approved_at<=CAST(unixepoch('subsec')*1000 AS INTEGER)
    AND g.expires_at>CAST(unixepoch('subsec')*1000 AS INTEGER)
    AND p.base_sha=g.base_sha AND p.spec_hash=g.spec_hash AND p.repo=g.repo
    AND json_extract(p.spec,'$.prompt')=NEW.description AND json_extract(p.spec,'$.repo')=g.repo
 )
BEGIN SELECT RAISE(ABORT,'Runner needs a fresh matching owner approval'); END;
CREATE TRIGGER runner_consume AFTER UPDATE OF status ON tasks
WHEN NEW.status='running' AND EXISTS(SELECT 1 FROM runner_plans WHERE task=NEW.id)
BEGIN
 UPDATE runner_approvals SET used_at=NEW.started WHERE task=NEW.id;
 UPDATE job_runs SET state='running',started_at=NEW.started,attempts=1 WHERE task=NEW.id;
END;
CREATE TRIGGER runner_run_guard BEFORE UPDATE OF state ON job_runs
WHEN NEW.state='running' AND NOT EXISTS(
 SELECT 1 FROM tasks t JOIN runner_approvals g ON t.id=g.task
 WHERE t.id=NEW.task AND t.status='running' AND g.id=NEW.approval AND g.used_at IS NOT NULL)
BEGIN SELECT RAISE(ABORT,'Runner approval not consumed'); END;
