-- Keep initial receipt tied to the first location, even after several transfers.
CREATE INDEX IF NOT EXISTS job_history ON jobs(parcel,kind,stage,id);
CREATE INDEX IF NOT EXISTS job_station_stage ON jobs(site,kind,stage,finished);
CREATE INDEX IF NOT EXISTS job_transfers_in ON jobs(dest,kind,stage,finished);
CREATE INDEX IF NOT EXISTS ratings_station ON tickets(site,updated);
CREATE INDEX IF NOT EXISTS parcel_site_picked ON parcels(site_id,picked_at);
CREATE INDEX IF NOT EXISTS parcel_closed ON parcels(closed_at) WHERE closed_at IS NOT NULL;
CREATE VIEW IF NOT EXISTS station_flow AS
 SELECT p.id AS parcel,coalesce((SELECT site FROM jobs j WHERE j.parcel=p.id AND kind='transfer' AND stage='done' ORDER BY j.id LIMIT 1),p.site_id) AS site,
        p.received_at AS at,'received' AS kind FROM parcels p WHERE p.received_at IS NOT NULL
 UNION ALL SELECT parcel,dest,finished,'incoming' FROM jobs WHERE kind='transfer' AND stage='done'
 UNION ALL SELECT parcel,site,finished,'outgoing' FROM jobs WHERE kind='transfer' AND stage='done'
 UNION ALL SELECT id,site_id,picked_at,'picked' FROM parcels WHERE picked_at IS NOT NULL
 UNION ALL SELECT id,site_id,closed_at,'closed' FROM parcels WHERE closed_at IS NOT NULL AND received_at IS NOT NULL;

-- Preview, count and send all use the same eligibility rules. The caller applies
-- its Shanghai date and 72-hour cutoff, once per transaction.
CREATE INDEX IF NOT EXISTS reminder_history ON messages(target_id,user_id,created_at DESC)
 WHERE kind='parcel' AND title='超期取件提醒';
CREATE VIEW IF NOT EXISTS reminder_candidates AS
 SELECT p.id,p.tracking,p.site_id,p.shelf,p.received_at,p.recipient_id,u.name,u.username,
        (SELECT max(m.created_at) FROM messages m
         WHERE m.kind='parcel' AND m.target_id=p.id AND m.user_id=u.id
               AND m.title='超期取件提醒') AS last_sent
 FROM parcels p JOIN users u ON u.id=p.recipient_id
 WHERE p.status='stored' AND u.enabled AND u.role='student'
 AND NOT EXISTS(SELECT 1 FROM muted WHERE owner=u.id AND kind='late')
 AND NOT EXISTS(SELECT 1 FROM staff WHERE user=u.id)
 AND NOT EXISTS(SELECT 1 FROM jobs WHERE parcel=p.id AND finished IS NULL)
 AND NOT EXISTS(SELECT 1 FROM incidents WHERE parcel_id=p.id AND stage!='resolved');

-- Daily aggregates only. Keep recipients, parcels, addresses and codes out of the archive.
CREATE TABLE IF NOT EXISTS ops_daily (
    day TEXT NOT NULL,
    site INTEGER NOT NULL REFERENCES sites(id) ON DELETE CASCADE,
    received INTEGER NOT NULL,
    picked INTEGER NOT NULL,
    visits INTEGER NOT NULL,
    incoming INTEGER NOT NULL,
    outgoing INTEGER NOT NULL,
    closed INTEGER NOT NULL,
    outside INTEGER NOT NULL,
    captured TEXT NOT NULL,
    PRIMARY KEY(day,site)
);
