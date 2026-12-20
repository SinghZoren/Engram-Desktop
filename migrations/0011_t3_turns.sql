-- Public requests refer to Engram proposals. Only Core knows T3's thread and run IDs.
CREATE TABLE t3_turns(
    proposal TEXT PRIMARY KEY REFERENCES coding_sessions,
    model TEXT NOT NULL,
    new_repo TEXT,
    follow_up TEXT REFERENCES t3_turns,
    thread TEXT,
    run TEXT,
    status TEXT,
    reply TEXT,
    checked INTEGER,
    CHECK(new_repo IS NULL OR follow_up IS NULL)
) STRICT;
CREATE INDEX t3_pending ON t3_turns(status,checked);
CREATE INDEX t3_history ON t3_turns(follow_up);
