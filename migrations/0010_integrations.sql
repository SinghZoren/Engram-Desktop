-- A selected Obsidian directory is separate from Engram's SQLite vault.
CREATE TABLE obsidian_root(singleton INTEGER PRIMARY KEY CHECK(singleton=1), path TEXT NOT NULL) STRICT;
CREATE TABLE obsidian_access(agent TEXT PRIMARY KEY REFERENCES connections(agent), level TEXT NOT NULL CHECK(level IN ('read','write'))) STRICT;
CREATE TRIGGER obsidian_revoke AFTER UPDATE OF revoked ON connections WHEN NEW.revoked IS NOT NULL BEGIN
    DELETE FROM obsidian_access WHERE agent=NEW.agent;
END;
CREATE TABLE t3_connection(singleton INTEGER PRIMARY KEY CHECK(singleton=1), agent TEXT NOT NULL REFERENCES connections(agent)) STRICT;
