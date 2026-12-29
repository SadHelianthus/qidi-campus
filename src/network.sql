CREATE TABLE IF NOT EXISTS sites (
 id INTEGER PRIMARY KEY, campus TEXT NOT NULL, name TEXT NOT NULL, capacity INTEGER NOT NULL CHECK(capacity BETWEEN 1 AND 5000),
 UNIQUE(campus,name)
) STRICT;
INSERT OR IGNORE INTO sites VALUES(1,'东区','校园驿站',540);
CREATE TABLE IF NOT EXISTS staff(
 user INTEGER PRIMARY KEY REFERENCES users(id), site INTEGER NOT NULL REFERENCES sites(id),
 duty TEXT NOT NULL CHECK(duty IN ('manager','courier','driver'))
) STRICT;
CREATE TABLE IF NOT EXISTS manifests(
 id INTEGER PRIMARY KEY, site INTEGER NOT NULL REFERENCES sites(id), sender INTEGER NOT NULL REFERENCES users(id),
 items TEXT NOT NULL, stage TEXT NOT NULL DEFAULT 'sent', at TEXT NOT NULL, result TEXT NOT NULL DEFAULT ''
) STRICT;
CREATE TABLE IF NOT EXISTS jobs(
 id INTEGER PRIMARY KEY, parcel INTEGER NOT NULL REFERENCES parcels(id), site INTEGER NOT NULL REFERENCES sites(id),
 dest INTEGER REFERENCES sites(id), kind TEXT NOT NULL CHECK(kind IN ('transfer','locker','delivery')),
 address TEXT NOT NULL DEFAULT '', stage TEXT NOT NULL,
 driver INTEGER REFERENCES users(id), door INTEGER, token TEXT NOT NULL DEFAULT '', at TEXT NOT NULL,
 finished TEXT
) STRICT;
CREATE UNIQUE INDEX IF NOT EXISTS one_job ON jobs(parcel) WHERE finished IS NULL;
CREATE UNIQUE INDEX IF NOT EXISTS one_box ON jobs(site,door) WHERE finished IS NULL;
CREATE TABLE IF NOT EXISTS tickets(
 id INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES users(id), site INTEGER NOT NULL REFERENCES sites(id),
 kind TEXT NOT NULL, body TEXT NOT NULL, stage TEXT NOT NULL, reply TEXT NOT NULL DEFAULT '',
 rating INTEGER, at TEXT NOT NULL, updated TEXT NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS milestones(
 id INTEGER PRIMARY KEY, parcel INTEGER NOT NULL REFERENCES parcels(id) ON DELETE CASCADE,
 title TEXT NOT NULL, detail TEXT NOT NULL, at TEXT NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS trace_parcel ON milestones(parcel,id);
CREATE INDEX IF NOT EXISTS by_site ON parcels(site_id,status);
CREATE TRIGGER IF NOT EXISTS trace_entry AFTER INSERT ON parcels BEGIN
 INSERT INTO milestones(parcel,title,detail,at) VALUES(new.id,CASE WHEN new.status='stored' THEN '入库' ELSE '预登记' END,new.shelf,coalesce(new.received_at,strftime('%Y-%m-%dT%H:%M:%f+08:00','now','+8 hours')));
END;
CREATE TRIGGER IF NOT EXISTS trace_status AFTER UPDATE OF status ON parcels WHEN new.status!=old.status BEGIN
 INSERT INTO milestones(parcel,title,detail,at) VALUES(new.id,
 CASE new.status WHEN 'picked' THEN '已签收' WHEN 'stored' THEN '入库' ELSE '异常出库' END,new.shelf,coalesce(new.picked_at,new.closed_at,new.received_at));
END;
CREATE TRIGGER IF NOT EXISTS trace_move AFTER UPDATE OF shelf ON parcels WHEN new.status=old.status AND new.shelf!=old.shelf BEGIN
 INSERT INTO milestones(parcel,title,detail,at) VALUES(new.id,'库位变动',old.shelf||' → '||new.shelf,strftime('%Y-%m-%dT%H:%M:%f+08:00','now','+8 hours'));
END;
CREATE TRIGGER IF NOT EXISTS trace_issue AFTER INSERT ON incidents BEGIN
 INSERT INTO milestones(parcel,title,detail,at) VALUES(new.parcel_id,'异常登记',new.kind,new.created_at);
END;
CREATE TRIGGER IF NOT EXISTS trace_resolved AFTER UPDATE ON incidents BEGIN
 INSERT INTO milestones(parcel,title,detail,at) VALUES(new.parcel_id,CASE WHEN new.stage='resolved' THEN '异常结案' ELSE '异常处理中' END,new.outcome,new.updated_at);
END;
