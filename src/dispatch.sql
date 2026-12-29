-- Service details are optional for delivery tasks created before this upgrade.
CREATE TABLE IF NOT EXISTS delivery(
 job INTEGER PRIMARY KEY REFERENCES jobs(id) ON DELETE CASCADE,
 window TEXT NOT NULL DEFAULT '尽快送达',
 building TEXT NOT NULL DEFAULT '',
 reason TEXT NOT NULL DEFAULT '',
 rating INTEGER CHECK(rating BETWEEN 1 AND 5)
) STRICT;
CREATE TABLE IF NOT EXISTS ticket_links(
 ticket INTEGER PRIMARY KEY REFERENCES tickets(id) ON DELETE CASCADE,
 parcel INTEGER NOT NULL REFERENCES parcels(id) ON DELETE CASCADE,
 incident INTEGER UNIQUE REFERENCES incidents(id)
) STRICT;
CREATE INDEX IF NOT EXISTS by_ticket_parcel ON ticket_links(parcel);
CREATE INDEX IF NOT EXISTS jobs_site_kind ON jobs(site,kind,finished IS NOT NULL,id DESC);
CREATE INDEX IF NOT EXISTS jobs_target ON jobs(dest,kind) WHERE dest IS NOT NULL;
CREATE INDEX IF NOT EXISTS jobs_active ON jobs(site,kind,stage) WHERE finished IS NULL;
CREATE INDEX IF NOT EXISTS tickets_owner ON tickets(owner,updated DESC,id DESC);
CREATE INDEX IF NOT EXISTS tickets_open ON tickets(site,owner) WHERE stage!='done';
CREATE INDEX IF NOT EXISTS manifest_sender ON manifests(sender,id DESC);
CREATE INDEX IF NOT EXISTS manifest_sent ON manifests(site,sender) WHERE stage='sent';
-- A corrected recipient must not see a previous owner's complaint.
CREATE TRIGGER IF NOT EXISTS ticket_recipient_change AFTER UPDATE OF recipient_id ON parcels
WHEN new.recipient_id!=old.recipient_id BEGIN
 DELETE FROM ticket_links WHERE parcel=new.id;
END;
-- Case changes from both the original incident desk and the service desk flow
-- back to the owning ticket in the same transaction as the inventory change.
CREATE TRIGGER IF NOT EXISTS ticket_case_updated AFTER UPDATE OF stage ON incidents
WHEN new.stage!=old.stage AND EXISTS(SELECT 1 FROM ticket_links WHERE incident=new.id) BEGIN
 UPDATE tickets SET updated=new.updated_at,
 stage=CASE new.stage WHEN 'resolved' THEN 'done' ELSE 'working' END,
 reply=reply||replace(substr(new.updated_at,6,11),'T',' ')||'  '||
 CASE new.stage WHEN 'resolved' THEN new.outcome||' · '||new.result ELSE '异常处理中 · '||new.progress END||char(10)
 WHERE id=(SELECT ticket FROM ticket_links WHERE incident=new.id);
 INSERT INTO messages(user_id,kind,target_id,title,body,created_at)
 SELECT t.owner,'notice',-t.id,CASE new.stage WHEN 'resolved' THEN '工单已办结' ELSE '工单进度更新' END,
 CASE new.stage WHEN 'resolved' THEN new.outcome||' · '||new.result ELSE new.progress END,new.updated_at
 FROM tickets t JOIN ticket_links l ON t.id=l.ticket WHERE l.incident=new.id;
END;
