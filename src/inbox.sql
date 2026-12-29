-- Keep one revision per changed message, including deletions. A cursor is scoped
-- to a single account, so other people's messaging volumes aren't exposed.
CREATE TABLE IF NOT EXISTS inbox_revision(
 owner INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 message INTEGER NOT NULL, revision INTEGER NOT NULL,
 PRIMARY KEY(owner,message), UNIQUE(owner,revision)
) STRICT;
CREATE TRIGGER IF NOT EXISTS inbox_new AFTER INSERT ON messages BEGIN
 INSERT INTO inbox_revision VALUES(new.user_id,new.id,
 (SELECT coalesce(max(revision),1)+1 FROM inbox_revision WHERE owner=new.user_id))
 ON CONFLICT(owner,message) DO UPDATE SET revision=excluded.revision;
END;
CREATE TRIGGER IF NOT EXISTS inbox_change AFTER UPDATE ON messages BEGIN
 INSERT INTO inbox_revision VALUES(new.user_id,new.id,
 (SELECT coalesce(max(revision),1)+1 FROM inbox_revision WHERE owner=new.user_id))
 ON CONFLICT(owner,message) DO UPDATE SET revision=excluded.revision;
END;
CREATE TRIGGER IF NOT EXISTS inbox_remove AFTER DELETE ON messages
WHEN EXISTS(SELECT 1 FROM users WHERE id=old.user_id) BEGIN
 INSERT INTO inbox_revision VALUES(old.user_id,old.id,
 (SELECT coalesce(max(revision),1)+1 FROM inbox_revision WHERE owner=old.user_id))
 ON CONFLICT(owner,message) DO UPDATE SET revision=excluded.revision;
END;
