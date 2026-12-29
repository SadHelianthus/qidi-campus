CREATE TABLE IF NOT EXISTS users (
    id INTEGER PRIMARY KEY,
    username TEXT NOT NULL UNIQUE COLLATE NOCASE,
    password_hash TEXT NOT NULL,
    name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'student')),
    phone TEXT NOT NULL,
    email TEXT NOT NULL,
    dorm TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1))
) STRICT;

CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at INTEGER NOT NULL
) STRICT;
CREATE INDEX IF NOT EXISTS sessions_users ON sessions(user_id);

CREATE TABLE IF NOT EXISTS parcels (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tracking TEXT NOT NULL UNIQUE COLLATE NOCASE,
    carrier TEXT NOT NULL,
    recipient_id INTEGER NOT NULL REFERENCES users(id),
    shelf TEXT NOT NULL,
    pickup_code TEXT UNIQUE CHECK (pickup_code IS NULL OR length(pickup_code) = 6),
    status TEXT NOT NULL CHECK (status IN ('pending', 'stored', 'picked','closed')),
    received_at TEXT,
    picked_at TEXT,
    closed_at TEXT,
    CHECK ((status = 'closed') = (closed_at IS NOT NULL)),
    CHECK (status='closed' OR ((status = 'pending') = (received_at IS NULL))),
    CHECK ((status = 'stored') = (pickup_code IS NOT NULL)),
    CHECK ((status = 'picked') = (picked_at IS NOT NULL)),
    CHECK (picked_at >= received_at)
) STRICT;
CREATE INDEX IF NOT EXISTS parcels_recipient ON parcels(recipient_id);
CREATE INDEX IF NOT EXISTS parcels_received ON parcels(received_at);
CREATE INDEX IF NOT EXISTS parcels_picked ON parcels(picked_at);
CREATE INDEX IF NOT EXISTS parcels_status ON parcels(status);

CREATE TABLE IF NOT EXISTS orders (
    id INTEGER PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    sender_id INTEGER NOT NULL REFERENCES users(id),
    recipient TEXT NOT NULL,
    phone TEXT NOT NULL,
    address TEXT NOT NULL,
    carrier TEXT NOT NULL,
    weight REAL NOT NULL CHECK (weight BETWEEN 0.01 AND 50),
    fee_cents INTEGER NOT NULL CHECK (fee_cents > 0),
    note TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'accepted', 'shipped', 'cancelled')),
    created_at TEXT NOT NULL,
    paid_at TEXT,
    refunded_at TEXT,
    CHECK (status <> 'shipped' OR paid_at IS NOT NULL),
    CHECK (refunded_at IS NULL OR (paid_at IS NOT NULL AND status = 'cancelled'))
) STRICT;
CREATE INDEX IF NOT EXISTS orders_sender ON orders(sender_id);
CREATE INDEX IF NOT EXISTS orders_created ON orders(created_at);
CREATE INDEX IF NOT EXISTS orders_paid ON orders(paid_at);

CREATE TABLE IF NOT EXISTS notices (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    category TEXT NOT NULL CHECK (category IN ('general', 'schedule', 'service')),
    created_at TEXT NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS messages (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('parcel','order','notice')),
    target_id INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    read INTEGER NOT NULL DEFAULT 0 CHECK (read IN (0, 1))
) STRICT;
CREATE INDEX IF NOT EXISTS messages_inbox ON messages(user_id, created_at DESC);
CREATE INDEX IF NOT EXISTS messages_target ON messages(kind, target_id);

CREATE TABLE IF NOT EXISTS station (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    demo INTEGER NOT NULL CHECK (demo IN (0, 1))
) STRICT;
