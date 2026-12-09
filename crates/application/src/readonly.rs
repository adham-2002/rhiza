use serde::{Deserialize, Serialize};
use spidergit_domain::{CheckoutStatus, IpcError, IpcErrorCode, TrustState};
use spidergit_git::{
    CancelToken, RegisteredTarget, TargetRegistry, inspect_checkout_detail, inspect_checkout_status,
};
use spidergit_storage::{Catalog, StorageError};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpProjectItem {
    pub id: String,
    pub display_name: String,
    pub staged: Option<u32>,
    pub unstaged: Option<u32>,
    pub untracked_entries: Option<u32>,
    pub conflicts: Option<u32>,
    pub observed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpDetailResult {
    pub checkout_id: String,
    pub section: String,
    pub items: Vec<String>,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct McpScanItemResult {
    pub checkout_id: String,
    pub ok: bool,
    pub status: Option<CheckoutStatus>,
    pub error: Option<String>,
}

/// Read-only MCP query facade. Opens SQLite read-only, validates explicit workspace opt-in grants,
/// never exposes absolute paths, notes, or credentials, and never writes to the database.
pub struct ReadOnlyMcpService {
    db_path: PathBuf,
    allowed_workspaces: HashSet<String>,
}

impl ReadOnlyMcpService {
    pub fn new(db_path: PathBuf, allowed_workspaces: HashSet<String>) -> Self {
        Self {
            db_path,
            allowed_workspaces,
        }
    }

    fn open_ro(&self) -> Result<Catalog, IpcError> {
        Catalog::open_readonly(&self.db_path).map_err(|err| match err {
            StorageError::UninitializedSchema => IpcError::new(
                IpcErrorCode::Missing,
                "SpiderGit catalog is not initialized. Open SpiderGit desktop and register a root first.",
                false,
            ),
            StorageError::FutureSchema { .. } => IpcError::new(
                IpcErrorCode::Corrupt,
                "Catalog schema is newer than this MCP reader version.",
                false,
            ),
            _ => IpcError::new(
                IpcErrorCode::Unavailable,
                "SpiderGit catalog is unavailable.",
                true,
            ),
        })
    }

    fn ensure_workspace_allowed(&self, workspace_id: &str) -> Result<(), IpcError> {
        if !self.allowed_workspaces.contains(workspace_id) {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                "Workspace access is not granted for MCP.",
                false,
            ));
        }
        Ok(())
    }

    pub fn list_projects(
        &self,
        workspace_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<McpProjectItem>, IpcError> {
        if !(1..=50).contains(&limit) {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "limit must be between 1 and 50.",
                false,
            ));
        }
        if let Some(ws) = workspace_id {
            self.ensure_workspace_allowed(ws)?;
        }
        if self.allowed_workspaces.is_empty() {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                "No workspaces are enabled for MCP access.",
                false,
            ));
        }

        let catalog = self.open_ro()?;
        let mut stmt = catalog
            .connection()
            .prepare(
                "SELECT li.id, li.display_path, r.workspace_id, o.status_json, o.scanned_at
                 FROM local_item li
                 JOIN root r ON r.id = li.root_id
                 LEFT JOIN observation o ON o.local_item_id = li.id
                 WHERE r.enabled = 1 AND li.detached_at IS NULL AND li.kind = 'checkout'
                 ORDER BY li.id ASC",
            )
            .map_err(|_| IpcError::new(IpcErrorCode::Unavailable, "Query failed.", true))?;

        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(|_| IpcError::new(IpcErrorCode::Unavailable, "Query failed.", true))?;

        let mut results = Vec::new();
        for row in rows.flatten() {
            if !self.allowed_workspaces.contains(&row.2) {
                continue;
            }
            if let Some(filter_ws) = workspace_id
                && row.2 != filter_ws
            {
                continue;
            }
            let display_name = Path::new(&row.1)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "checkout".to_string());
            let status: Option<CheckoutStatus> =
                row.3.as_deref().and_then(|j| serde_json::from_str(j).ok());
            results.push(McpProjectItem {
                id: row.0,
                display_name,
                staged: status.as_ref().map(|s| s.staged),
                unstaged: status.as_ref().map(|s| s.unstaged),
                untracked_entries: status.as_ref().map(|s| s.untracked_entries),
                conflicts: status.as_ref().map(|s| s.conflicts),
                observed_at: row.4,
            });
            if results.len() >= limit as usize {
                break;
            }
        }
        Ok(results)
    }

    fn resolve_allowed_checkout(&self, checkout_id: &str) -> Result<TargetRegistry, IpcError> {
        let catalog = self.open_ro()?;
        let row: Option<(String, String, String, String)> = catalog
            .connection()
            .query_row(
                "SELECT r.workspace_id, r.display_path, li.display_path, li.trust
                 FROM local_item li
                 JOIN root r ON r.id = li.root_id
                 WHERE li.id = ?1 AND r.enabled = 1 AND li.detached_at IS NULL AND li.kind = 'checkout'",
                [checkout_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .ok();

        let Some((ws_id, root_path, checkout_path, trust_str)) = row else {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                "Checkout is not accessible.",
                false,
            ));
        };
        if !self.allowed_workspaces.contains(&ws_id) {
            return Err(IpcError::new(
                IpcErrorCode::Denied,
                "Checkout is not accessible.",
                false,
            ));
        }
        let trust = match trust_str.as_str() {
            "trusted" => TrustState::Trusted,
            "quarantined" => TrustState::Quarantined,
            _ => TrustState::Untrusted,
        };
        let mut reg = TargetRegistry::default();
        reg.register(RegisteredTarget {
            id: checkout_id.to_string(),
            root_canonical: PathBuf::from(root_path),
            checkout_path: PathBuf::from(checkout_path),
            trust,
            common_git_dir_key: None,
        });
        Ok(reg)
    }

    pub fn get_status(&self, checkout_id: &str) -> Result<CheckoutStatus, IpcError> {
        let reg = self.resolve_allowed_checkout(checkout_id)?;
        inspect_checkout_status(&reg, checkout_id, &CancelToken::new())
            .map_err(|e| e.to_ipc_error())
    }

    pub fn get_detail(
        &self,
        checkout_id: &str,
        section: &str,
        limit: u32,
    ) -> Result<McpDetailResult, IpcError> {
        if !(1..=20).contains(&limit) {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "limit must be between 1 and 20.",
                false,
            ));
        }
        let reg = self.resolve_allowed_checkout(checkout_id)?;
        let detail = inspect_checkout_detail(&reg, checkout_id, limit, &CancelToken::new())
            .map_err(|e| e.to_ipc_error())?;

        match section {
            "changes" => {
                let total = detail.changed_files.len();
                let items = detail
                    .changed_files
                    .into_iter()
                    .take(limit as usize)
                    .map(|f| f.path)
                    .collect();
                Ok(McpDetailResult {
                    checkout_id: checkout_id.to_string(),
                    section: "changes".to_string(),
                    items,
                    truncated: total > limit as usize,
                })
            }
            "history" => {
                let items = detail
                    .commits
                    .into_iter()
                    .map(|c| format!("{} {}", c.short_oid, c.subject))
                    .collect();
                Ok(McpDetailResult {
                    checkout_id: checkout_id.to_string(),
                    section: "history".to_string(),
                    items,
                    truncated: detail.commits_truncated,
                })
            }
            _ => Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "section must be 'changes' or 'history'.",
                false,
            )),
        }
    }

    pub fn scan_now(&self, workspace_id: &str) -> Result<Vec<McpScanItemResult>, IpcError> {
        self.ensure_workspace_allowed(workspace_id)?;
        let projects = self.list_projects(Some(workspace_id), 27)?;
        let mut results = Vec::with_capacity(projects.len());
        for p in projects {
            match self.get_status(&p.id) {
                Ok(status) => results.push(McpScanItemResult {
                    checkout_id: p.id,
                    ok: true,
                    status: Some(status),
                    error: None,
                }),
                Err(err) => results.push(McpScanItemResult {
                    checkout_id: p.id,
                    ok: false,
                    status: None,
                    error: Some(err.safe_message),
                }),
            }
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spidergit_domain::LocalItemKind;

    #[test]
    fn mcp_readonly_enforces_workspace_grants_and_omits_absolute_paths() {
        let db = std::env::temp_dir().join(format!(
            "spidergit-mcp-ro-{}.sqlite",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let catalog = Catalog::open(&db).expect("open db");
        let ws_allowed = catalog.create_workspace("Allowed", None).expect("ws1");
        let ws_denied = catalog.create_workspace("Private", None).expect("ws2");
        let root1 = catalog
            .register_root(&ws_allowed, "c:/work", "C:\\Work", "v1", 3)
            .expect("r1");
        let root2 = catalog
            .register_root(&ws_denied, "c:/secret", "C:\\Secret", "v1", 3)
            .expect("r2");

        catalog
            .upsert_local_item(
                &root1,
                None,
                "C:\\Work\\public-app",
                "c:/work/public-app",
                None,
                LocalItemKind::Checkout,
                TrustState::Trusted,
                1,
            )
            .expect("item1");
        let secret_id = catalog
            .upsert_local_item(
                &root2,
                None,
                "C:\\Secret\\private-app",
                "c:/secret/private-app",
                None,
                LocalItemKind::Checkout,
                TrustState::Trusted,
                1,
            )
            .expect("item2");
        drop(catalog);

        let mut allowed = HashSet::new();
        allowed.insert(ws_allowed.clone());
        let svc = ReadOnlyMcpService::new(db.clone(), allowed);

        // Allowed workspace returns display_name only (no absolute path).
        let list = svc.list_projects(Some(&ws_allowed), 20).expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].display_name, "public-app");

        // Denied workspace & checkout fail closed without revealing metadata.
        assert_eq!(
            svc.list_projects(Some(&ws_denied), 20).unwrap_err().code,
            IpcErrorCode::Denied
        );
        assert_eq!(
            svc.get_status(&secret_id).unwrap_err().code,
            IpcErrorCode::Denied
        );

        let _ = std::fs::remove_file(&db);
    }
}
