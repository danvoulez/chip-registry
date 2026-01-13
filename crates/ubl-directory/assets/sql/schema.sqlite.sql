-- directory SQLite schema
CREATE TABLE IF NOT EXISTS subjects (
  did TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  display_name TEXT,
  jwks TEXT,
  claims TEXT,
  metadata TEXT,
  cid TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS aliases (
  namespace TEXT NOT NULL,
  name TEXT NOT NULL,
  did TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  created_by TEXT,
  receipt_json TEXT NOT NULL,
  PRIMARY KEY(namespace, name)
);
CREATE TABLE IF NOT EXISTS alias_history (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  namespace TEXT NOT NULL,
  name TEXT NOT NULL,
  did TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  created_by TEXT,
  receipt_json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS links (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  from_did TEXT NOT NULL,
  rel TEXT NOT NULL,
  to_did TEXT NOT NULL,
  data TEXT,
  cid TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  created_by TEXT,
  receipt_json TEXT NOT NULL
);
