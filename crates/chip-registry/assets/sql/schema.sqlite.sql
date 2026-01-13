-- chip-registry SQLite schema
CREATE TABLE IF NOT EXISTS chips (
  did TEXT PRIMARY KEY,
  serial INTEGER NOT NULL,
  supply INTEGER NOT NULL,
  blueprint_cid TEXT NOT NULL,
  owner_did TEXT NOT NULL,
  jwk_pub TEXT NOT NULL,
  revoked INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS chip_receipts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  did TEXT NOT NULL,
  kind TEXT NOT NULL,
  receipt_json TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS chip_aliases (
  namespace TEXT NOT NULL,
  name TEXT NOT NULL,
  did TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  created_by TEXT,
  receipt_json TEXT,
  PRIMARY KEY (namespace, name)
);
