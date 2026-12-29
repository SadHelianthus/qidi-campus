CREATE TABLE IF NOT EXISTS staff_limits(
 employee INTEGER NOT NULL REFERENCES staff(user) ON DELETE CASCADE,
 permission TEXT NOT NULL, PRIMARY KEY(employee,permission)
) STRICT;
CREATE TABLE IF NOT EXISTS shifts(
 id INTEGER PRIMARY KEY, employee INTEGER NOT NULL REFERENCES staff(user),
 site INTEGER NOT NULL REFERENCES sites(id),day TEXT NOT NULL,start INTEGER NOT NULL,end INTEGER NOT NULL,
 CHECK(start>=0 AND start<end AND end<=1440)
) STRICT;
CREATE INDEX IF NOT EXISTS shifts_site_day ON shifts(site,day,employee);
CREATE TABLE IF NOT EXISTS muted(
 owner INTEGER NOT NULL REFERENCES users(id),kind TEXT NOT NULL,PRIMARY KEY(owner,kind)
) STRICT;
CREATE TABLE IF NOT EXISTS sent_alerts(
 owner INTEGER NOT NULL REFERENCES users(id),kind TEXT NOT NULL,object INTEGER NOT NULL,day TEXT NOT NULL,
 PRIMARY KEY(owner,kind,object,day)
) STRICT;
CREATE TABLE IF NOT EXISTS employee_events(
 id INTEGER PRIMARY KEY,employee INTEGER NOT NULL,site INTEGER NOT NULL,day TEXT NOT NULL,kind TEXT NOT NULL,amount INTEGER NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS employee_by_day ON employee_events(site,day,employee);
CREATE TRIGGER IF NOT EXISTS team_intake AFTER UPDATE OF stage ON manifests WHEN NEW.stage='receive' BEGIN
 INSERT INTO employee_events(employee,site,day,kind,amount) SELECT id,new.site,date('now','+8 hours'),'intake',json_array_length(new.items) FROM acting_user;
 INSERT INTO employee_events(employee,site,day,kind,amount) VALUES(new.sender,new.site,date('now','+8 hours'),'handoff',json_array_length(new.items));
END;
CREATE TRIGGER IF NOT EXISTS team_pickup AFTER UPDATE OF status ON parcels WHEN NEW.status='picked' BEGIN
 INSERT INTO employee_events(employee,site,day,kind,amount) SELECT id,new.site_id,date('now','+8 hours'),'pickup',1 FROM acting_user;
END;
CREATE TRIGGER IF NOT EXISTS team_ticket AFTER UPDATE OF stage ON tickets WHEN NEW.stage='done' BEGIN
 INSERT INTO employee_events(employee,site,day,kind,amount) SELECT id,new.site,date('now','+8 hours'),'ticket',1 FROM acting_user;
END;
CREATE INDEX IF NOT EXISTS jobs_site_stage ON jobs(site,kind,stage,id);
CREATE INDEX IF NOT EXISTS jobs_dest ON jobs(dest,finished);
CREATE INDEX IF NOT EXISTS stored_by_site ON parcels(site_id,received_at) WHERE status='stored';
CREATE INDEX IF NOT EXISTS jobs_history_parcel ON jobs(parcel,id DESC);
-- Ticket updates can come from either the service desk or an incident trigger.
CREATE TRIGGER IF NOT EXISTS skip_optional_message BEFORE INSERT ON messages
WHEN (NEW.kind='notice' AND NEW.target_id<0 AND EXISTS(SELECT 1 FROM muted WHERE owner=NEW.user_id AND kind='ticket'))
  OR (NEW.kind='parcel' AND NEW.title IN ('已分配配送员','配送员已接单','配送已送达','配送员重新出发')
      AND EXISTS(SELECT 1 FROM muted WHERE owner=NEW.user_id AND kind='delivery'))
BEGIN SELECT RAISE(IGNORE); END;
CREATE INDEX IF NOT EXISTS employee_work ON employee_events(employee,day,kind);
CREATE INDEX IF NOT EXISTS jobs_driver_dates ON jobs(driver,finished,stage);
CREATE TABLE IF NOT EXISTS alert_station(
  message INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
  site INTEGER NOT NULL REFERENCES sites(id)
) STRICT;
