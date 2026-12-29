CREATE TABLE IF NOT EXISTS visits(
 id INTEGER PRIMARY KEY AUTOINCREMENT, owner INTEGER NOT NULL REFERENCES users(id),
 day TEXT NOT NULL, slot INTEGER, number INTEGER NOT NULL,
 stage TEXT NOT NULL CHECK(stage IN ('booked','waiting','called','done','cancelled')),
 joined TEXT, called TEXT, finished TEXT, UNIQUE(day,number)
) STRICT;
CREATE INDEX IF NOT EXISTS visit_list ON visits(day,stage,slot);
CREATE TABLE IF NOT EXISTS visit_items(
 visit INTEGER NOT NULL REFERENCES visits(id), parcel INTEGER NOT NULL REFERENCES parcels(id) ON DELETE CASCADE,
 PRIMARY KEY(visit,parcel)
) STRICT;
CREATE INDEX IF NOT EXISTS by_parcel ON visit_items(parcel);
CREATE TRIGGER IF NOT EXISTS trim_visit AFTER DELETE ON visit_items BEGIN
 UPDATE visits SET stage='done',finished=strftime('%Y-%m-%dT%H:%M:%f+08:00','now','+8 hours')
 WHERE id=old.visit AND stage IN ('called','waiting','booked')
 AND NOT EXISTS(SELECT 1 FROM visit_items WHERE visit=old.visit);
END;
CREATE TRIGGER IF NOT EXISTS visit_change AFTER UPDATE OF status,recipient_id ON parcels
 WHEN new.status!='stored' OR new.recipient_id!=old.recipient_id BEGIN
 DELETE FROM visit_items WHERE parcel=new.id;
END;
CREATE TRIGGER IF NOT EXISTS visit_block AFTER INSERT ON incidents BEGIN
 DELETE FROM visit_items WHERE parcel=new.parcel_id;
END;
CREATE TRIGGER IF NOT EXISTS visit_disable AFTER UPDATE OF enabled ON users WHEN new.enabled=0 BEGIN
 UPDATE visits SET stage='cancelled' WHERE owner=new.id AND stage IN ('called','waiting','booked');
END;

CREATE TABLE IF NOT EXISTS rack_map(
 code TEXT PRIMARY KEY, position INTEGER NOT NULL UNIQUE CHECK(position BETWEEN 0 AND 35),
 size TEXT NOT NULL CHECK(size IN ('S','M','L'))
) STRICT;
CREATE TABLE IF NOT EXISTS layout_version (key INTEGER PRIMARY KEY, rev INTEGER NOT NULL) STRICT;
WITH RECURSIVE slots(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM slots WHERE i<29)
INSERT INTO rack_map SELECT char(65+i/6)||printf('%02d',1+i%6),i,
 CASE WHEN i<12 THEN 'S' WHEN i<24 THEN 'M' ELSE 'L' END FROM slots
 WHERE NOT EXISTS(SELECT 1 FROM layout_version);
INSERT OR IGNORE INTO layout_version VALUES (1,1);
CREATE TABLE IF NOT EXISTS stock_checks(
 id INTEGER PRIMARY KEY, rack TEXT NOT NULL, operator TEXT NOT NULL,
 checked_at TEXT NOT NULL, report TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS conversations(
 id INTEGER PRIMARY KEY AUTOINCREMENT, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 thread TEXT NOT NULL, message TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS personal_chat ON conversations(user,id);
