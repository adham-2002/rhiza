-- SpiderGit Catalog Schema v2
-- A minimal device-wide key/value store for user preferences (e.g. launcher commands) that are
-- not tied to any one workspace.

CREATE TABLE app_setting (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
