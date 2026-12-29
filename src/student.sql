-- No free text or account identifiers on the shared board.
CREATE TABLE IF NOT EXISTS lost_posts(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 owner INTEGER NOT NULL REFERENCES users(id),
 site INTEGER NOT NULL REFERENCES sites(id),
 kind TEXT NOT NULL CHECK(kind IN ('lost','found','mistaken')),
 category TEXT NOT NULL,
 created TEXT NOT NULL,
 status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open','resolved','withdrawn'))
) STRICT;
CREATE INDEX IF NOT EXISTS lost_board ON lost_posts(status,id);
CREATE TABLE IF NOT EXISTS lost_claims(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 post INTEGER NOT NULL REFERENCES lost_posts(id) ON DELETE CASCADE,
 claimant INTEGER NOT NULL REFERENCES users(id),
 evidence TEXT NOT NULL,
 created TEXT NOT NULL,
 approved INTEGER NOT NULL DEFAULT 0 CHECK(approved IN (0,1)),
 UNIQUE(post,claimant)
) STRICT;
CREATE UNIQUE INDEX IF NOT EXISTS accepted_claim ON lost_claims(post) WHERE approved=1;
