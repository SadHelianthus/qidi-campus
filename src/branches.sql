-- Each site has its own desk and layout. Keep the legacy parcel labels S<site>-<number>
-- intact: each branch rack owns a stable interval, independent of its position.
CREATE TABLE IF NOT EXISTS branch_hours (
 site INTEGER PRIMARY KEY REFERENCES sites(id),
 opens INTEGER NOT NULL DEFAULT 510 CHECK(opens>=0 AND opens%30=0),
 closes INTEGER NOT NULL DEFAULT 1200 CHECK(closes<=1440 AND closes%30=0 AND closes>opens),
 quota INTEGER NOT NULL DEFAULT 12 CHECK(quota BETWEEN 1 AND 200),
 rev INTEGER NOT NULL DEFAULT 1,
 layout_rev INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE TABLE IF NOT EXISTS branch_racks (
 site INTEGER NOT NULL REFERENCES sites(id),
 code TEXT NOT NULL, position INTEGER NOT NULL CHECK(position BETWEEN 0 AND 35),
 size TEXT NOT NULL CHECK(size IN ('S','M','L')),
 first_slot INTEGER NOT NULL CHECK(first_slot>=1),
 capacity INTEGER NOT NULL CHECK(capacity>0),
 PRIMARY KEY(site,code), UNIQUE(site,position), UNIQUE(site,first_slot)
) STRICT;
DROP TRIGGER IF EXISTS initialize_branch;
CREATE TRIGGER initialize_branch AFTER INSERT ON branch_hours WHEN new.site<>1 BEGIN
 INSERT INTO branch_racks(site,code,position,size,first_slot,capacity)
 WITH RECURSIVE
 slots(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM slots WHERE i<35),
 limits(total,n) AS (
    SELECT capacity,CASE WHEN capacity<3 THEN 1 ELSE min(36,max(3,(capacity+17)/18)) END
    FROM sites WHERE id=new.site
 )
 -- Split contiguous legacy numbers evenly. Even a three-slot branch can serve all sizes.
 SELECT new.site,char(65+i/6)||printf('%02d',1+i%6),i,
 CASE WHEN i=n-1 THEN 'L' WHEN 5*(2*i+1)<=4*n THEN 'S' WHEN 5*(2*i+1)<=8*n THEN 'M' ELSE 'L' END,
 i*total/n+1,(i+1)*total/n-i*total/n
 FROM slots,limits WHERE i<n;
END;
CREATE TRIGGER IF NOT EXISTS create_branch_hours AFTER INSERT ON sites BEGIN
 INSERT INTO branch_hours(site) VALUES(new.id);
END;
INSERT OR IGNORE INTO branch_hours(site) SELECT id FROM sites;
CREATE TABLE IF NOT EXISTS branch_checks (
 record INTEGER PRIMARY KEY REFERENCES stock_checks(id) ON DELETE CASCADE,
 site INTEGER NOT NULL REFERENCES sites(id)
) STRICT;
INSERT OR IGNORE INTO branch_checks SELECT id,1 FROM stock_checks;
CREATE INDEX IF NOT EXISTS checks_by_site ON branch_checks(site,record);

-- The old visits table has a unique day + number pair. Keep that internal key
-- for compatibility and expose a separate daily ticket sequence per site.
CREATE TABLE IF NOT EXISTS visit_sites (
 visit INTEGER PRIMARY KEY REFERENCES visits(id) ON DELETE CASCADE,
 site INTEGER NOT NULL REFERENCES sites(id),
 day TEXT NOT NULL, number INTEGER NOT NULL,
 UNIQUE(site,day,number)
) STRICT;
INSERT OR IGNORE INTO visit_sites SELECT id,1,day,number FROM visits;
CREATE INDEX IF NOT EXISTS site_picks ON parcels(site_id,picked_at) WHERE picked_at IS NOT NULL;
CREATE INDEX IF NOT EXISTS occupied_shelves ON parcels(site_id,shelf) WHERE status='stored';

CREATE VIEW IF NOT EXISTS inventory_bins AS
 SELECT p.site_id AS site,p.id AS parcel,substr(p.shelf,1,3) AS rack,cast(substr(p.shelf,5) AS INTEGER) AS slot
 FROM parcels p WHERE p.site_id=1 AND p.status='stored'
 UNION ALL
 SELECT p.site_id,p.id,b.code,CAST(substr(p.shelf,instr(p.shelf,'-')+1) AS INTEGER)-b.first_slot+1
 FROM parcels p JOIN branch_racks b ON b.site=p.site_id AND
 CAST(substr(p.shelf,instr(p.shelf,'-')+1) AS INTEGER) BETWEEN b.first_slot AND b.first_slot+b.capacity-1
 WHERE p.site_id!=1 AND p.status='stored';

-- Keep names, phone numbers and credentials out of the parcel text index.
-- User records are matched separately so profile corrections take effect immediately.
CREATE VIRTUAL TABLE IF NOT EXISTS parcel_terms USING fts5(
 label, tokenize='trigram case_sensitive 1'
);
CREATE TRIGGER IF NOT EXISTS index_parcel_insert AFTER INSERT ON parcels BEGIN
 INSERT INTO parcel_terms(rowid,label)
 VALUES(new.id, lower(replace(replace(new.tracking||char(10)||new.shelf||char(10)||new.carrier,' ',''),'-','')));
END;
CREATE TRIGGER IF NOT EXISTS index_parcel_change AFTER UPDATE OF tracking,shelf,carrier ON parcels
 WHEN new.tracking!=old.tracking OR new.shelf!=old.shelf OR new.carrier!=old.carrier BEGIN
 UPDATE parcel_terms SET label=lower(replace(replace(new.tracking||char(10)||new.shelf||char(10)||new.carrier,' ',''),'-',''))
 WHERE rowid=new.id;
END;
CREATE TRIGGER IF NOT EXISTS index_parcel_delete AFTER DELETE ON parcels BEGIN
 DELETE FROM parcel_terms WHERE rowid=old.id;
END;
-- Migration and triggers run in one transaction. Subsequent startups skip indexed rows.
INSERT INTO parcel_terms(rowid,label)
 SELECT id,lower(replace(replace(tracking||char(10)||shelf||char(10)||carrier,' ',''),'-',''))
 FROM parcels WHERE id>coalesce((SELECT max(rowid) FROM parcel_terms),0);
CREATE INDEX IF NOT EXISTS status_by_receipt ON parcels(status,received_at);
CREATE INDEX IF NOT EXISTS student_by_receipt ON parcels(recipient_id,received_at);
