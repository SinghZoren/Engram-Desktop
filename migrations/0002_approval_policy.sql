-- Approval policy must be independent of human-readable task descriptions.
ALTER TABLE tasks ADD COLUMN gated INTEGER NOT NULL DEFAULT 0 CHECK(gated IN (0,1));
UPDATE tasks SET gated=1 WHERE origin='mcp' OR detail='Waiting for dependency and approval'
 OR agent IN (SELECT id FROM agents WHERE provider IN ('openai','anthropic'))
 OR EXISTS (SELECT 1 FROM approvals WHERE resource=tasks.id AND action='run');
CREATE TRIGGER paid_dispatch BEFORE UPDATE OF status ON tasks
WHEN NEW.status='running' AND NEW.agent IN (SELECT id FROM agents WHERE provider IN ('openai','anthropic'))
 AND (SELECT count(*) FROM approvals WHERE action='run' AND status='approved' AND resource=NEW.id)<=OLD.attempts
BEGIN SELECT RAISE(ABORT,'Paid request needs a fresh approval'); END;
CREATE TRIGGER erase_memory_summary AFTER DELETE ON memory BEGIN
 UPDATE approvals SET summary='Record removed' WHERE resource=OLD.id AND workspace=OLD.workspace;
END;
