-- SpiderGit Catalog Schema v1
-- Organization metadata is strictly independent of disposable Git/provider caches.

CREATE TABLE workspace (
  id TEXT PRIMARY KEY,
  label TEXT NOT NULL,
  identity_ref TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE root (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  canonical_path TEXT NOT NULL,
  display_path TEXT NOT NULL,
  filesystem_key TEXT NOT NULL,
  depth INTEGER NOT NULL DEFAULT 3 CHECK (depth >= 0),
  exclusions_json TEXT NOT NULL DEFAULT '[]',
  enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  unavailable INTEGER NOT NULL DEFAULT 0 CHECK (unavailable IN (0, 1)),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_root_active_canonical_path
  ON root(canonical_path)
  WHERE enabled = 1;
CREATE INDEX idx_root_workspace ON root(workspace_id);

CREATE TABLE project (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  archived_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE INDEX idx_project_workspace ON project(workspace_id);

CREATE TABLE repository (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  project_id TEXT REFERENCES project(id) ON DELETE SET NULL,
  label TEXT NOT NULL,
  archived_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE INDEX idx_repository_workspace ON repository(workspace_id);
CREATE INDEX idx_repository_project ON repository(project_id);

CREATE TABLE local_item (
  id TEXT PRIMARY KEY,
  root_id TEXT NOT NULL REFERENCES root(id) ON DELETE CASCADE,
  project_id TEXT REFERENCES project(id) ON DELETE SET NULL,
  repo_id TEXT REFERENCES repository(id) ON DELETE SET NULL,
  display_path TEXT NOT NULL,
  volume_file_id TEXT,
  canonical_key TEXT NOT NULL,
  common_git_dir_key TEXT,
  kind TEXT NOT NULL CHECK (kind IN ('checkout', 'bare_repo', 'plain_folder')),
  trust TEXT NOT NULL DEFAULT 'untrusted' CHECK (trust IN ('untrusted', 'trusted', 'quarantined')),
  last_seen_generation INTEGER NOT NULL DEFAULT 0,
  missing_since TEXT,
  detached_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE UNIQUE INDEX idx_local_item_active_canonical_key
  ON local_item(canonical_key)
  WHERE detached_at IS NULL;
CREATE INDEX idx_local_item_root ON local_item(root_id);
CREATE INDEX idx_local_item_repo ON local_item(repo_id);
CREATE INDEX idx_local_item_common_git_dir ON local_item(common_git_dir_key);

CREATE TABLE account (
  id TEXT PRIMARY KEY,
  provider TEXT NOT NULL CHECK (provider IN ('github', 'gitlab', 'other')),
  instance_key TEXT NOT NULL,
  principal_id TEXT NOT NULL,
  label TEXT NOT NULL,
  credential_ref TEXT NOT NULL,
  last_success_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE (provider, instance_key, principal_id)
);

CREATE TABLE endpoint (
  id TEXT PRIMARY KEY,
  provider TEXT NOT NULL CHECK (provider IN ('github', 'gitlab', 'other')),
  instance_key TEXT NOT NULL,
  external_id TEXT NOT NULL,
  namespace_path TEXT NOT NULL,
  clone_keys_json TEXT NOT NULL DEFAULT '[]',
  repo_id TEXT REFERENCES repository(id) ON DELETE SET NULL,
  visibility TEXT NOT NULL DEFAULT 'unknown',
  archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE (provider, instance_key, external_id)
);

CREATE INDEX idx_endpoint_repo ON endpoint(repo_id);
CREATE INDEX idx_endpoint_lookup ON endpoint(provider, instance_key, namespace_path);

CREATE TABLE endpoint_access (
  account_id TEXT NOT NULL REFERENCES account(id) ON DELETE CASCADE,
  endpoint_id TEXT NOT NULL REFERENCES endpoint(id) ON DELETE CASCADE,
  permissions_json TEXT NOT NULL DEFAULT '{}',
  generation INTEGER NOT NULL DEFAULT 0,
  observed_at TEXT NOT NULL,
  PRIMARY KEY (account_id, endpoint_id)
);

CREATE TABLE remote_link (
  id TEXT PRIMARY KEY,
  local_item_id TEXT NOT NULL REFERENCES local_item(id) ON DELETE CASCADE,
  remote_name TEXT NOT NULL,
  direction TEXT NOT NULL CHECK (direction IN ('fetch', 'push')),
  ordinal INTEGER NOT NULL DEFAULT 0,
  normalized_key TEXT NOT NULL,
  endpoint_id TEXT REFERENCES endpoint(id) ON DELETE SET NULL,
  resolution TEXT NOT NULL DEFAULT 'unresolved',
  provenance TEXT NOT NULL DEFAULT 'discovered',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE (local_item_id, remote_name, direction, ordinal)
);

CREATE INDEX idx_remote_link_endpoint ON remote_link(endpoint_id);
CREATE INDEX idx_remote_link_key ON remote_link(normalized_key);

CREATE TABLE collection (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  normalized_label TEXT NOT NULL,
  created_at TEXT NOT NULL,
  UNIQUE (workspace_id, normalized_label)
);

CREATE TABLE tag (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  normalized_label TEXT NOT NULL,
  created_at TEXT NOT NULL,
  UNIQUE (workspace_id, normalized_label)
);

CREATE TABLE collection_project (
  collection_id TEXT NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  project_id TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  PRIMARY KEY (collection_id, project_id)
);

CREATE TABLE collection_repository (
  collection_id TEXT NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  repository_id TEXT NOT NULL REFERENCES repository(id) ON DELETE CASCADE,
  PRIMARY KEY (collection_id, repository_id)
);

CREATE TABLE collection_local_item (
  collection_id TEXT NOT NULL REFERENCES collection(id) ON DELETE CASCADE,
  local_item_id TEXT NOT NULL REFERENCES local_item(id) ON DELETE CASCADE,
  PRIMARY KEY (collection_id, local_item_id)
);

CREATE TABLE tag_project (
  tag_id TEXT NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
  project_id TEXT NOT NULL REFERENCES project(id) ON DELETE CASCADE,
  PRIMARY KEY (tag_id, project_id)
);

CREATE TABLE tag_repository (
  tag_id TEXT NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
  repository_id TEXT NOT NULL REFERENCES repository(id) ON DELETE CASCADE,
  PRIMARY KEY (tag_id, repository_id)
);

CREATE TABLE tag_local_item (
  tag_id TEXT NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
  local_item_id TEXT NOT NULL REFERENCES local_item(id) ON DELETE CASCADE,
  PRIMARY KEY (tag_id, local_item_id)
);

CREATE INDEX idx_tag_repo_by_repo ON tag_repository(repository_id);
CREATE INDEX idx_tag_item_by_item ON tag_local_item(local_item_id);

CREATE TABLE annotation (
  target_kind TEXT NOT NULL CHECK (target_kind IN ('project', 'repository', 'local_item', 'endpoint')),
  target_id TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT '',
  pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1)),
  revision INTEGER NOT NULL DEFAULT 1,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (target_kind, target_id)
);

CREATE TABLE saved_view (
  id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES workspace(id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  schema_version INTEGER NOT NULL DEFAULT 1,
  filter_json TEXT NOT NULL DEFAULT '{}',
  sort_json TEXT NOT NULL DEFAULT '{}',
  columns_json TEXT NOT NULL DEFAULT '[]',
  updated_at TEXT NOT NULL
);

-- Disposable observation cache: latest successful snapshot stored separately from attempt errors.
CREATE TABLE observation (
  local_item_id TEXT PRIMARY KEY REFERENCES local_item(id) ON DELETE CASCADE,
  schema_version INTEGER NOT NULL,
  generation INTEGER NOT NULL,
  scanned_at TEXT NOT NULL,
  elapsed_ms INTEGER NOT NULL DEFAULT 0,
  status_json TEXT NOT NULL,
  last_attempt_at TEXT NOT NULL,
  last_error_code TEXT,
  last_error_message TEXT
);

CREATE TABLE batch (
  id TEXT PRIMARY KEY,
  operation TEXT NOT NULL,
  actor TEXT NOT NULL,
  target_ids_json TEXT NOT NULL,
  review_digest TEXT NOT NULL,
  state TEXT NOT NULL,
  started_at TEXT NOT NULL,
  finished_at TEXT
);

CREATE TABLE action (
  id TEXT PRIMARY KEY,
  parent_id TEXT REFERENCES batch(id) ON DELETE SET NULL,
  actor TEXT NOT NULL,
  operation TEXT NOT NULL,
  target_ids_json TEXT NOT NULL,
  review_digest TEXT NOT NULL,
  state TEXT NOT NULL,
  started_at TEXT NOT NULL,
  finished_at TEXT,
  sanitized_args_json TEXT NOT NULL DEFAULT '[]',
  error_code TEXT,
  exit_code INTEGER,
  redacted_summary TEXT
);

CREATE INDEX idx_action_started_desc ON action(started_at DESC);
