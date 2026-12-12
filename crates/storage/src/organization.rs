use crate::{Catalog, StorageError};
use rusqlite::params;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectRecord {
    pub id: String,
    pub workspace_id: String,
    pub label: String,
    pub archived_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedViewRecord {
    pub id: String,
    pub workspace_id: String,
    pub label: String,
    pub filter_json: String,
    pub sort_json: String,
}

impl Catalog {
    pub fn create_project(&self, workspace_id: &str, label: &str) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO project (id, workspace_id, label, created_at, updated_at)
             VALUES (?1, ?2, ?3, datetime('now'), datetime('now'))",
            params![id, workspace_id, label.trim()],
        )?;
        Ok(id)
    }

    pub fn rename_project(&self, project_id: &str, new_label: &str) -> Result<usize, StorageError> {
        Ok(self.conn.execute(
            "UPDATE project SET label = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![new_label.trim(), project_id],
        )?)
    }

    pub fn set_project_archived(
        &self,
        project_id: &str,
        archived: bool,
    ) -> Result<usize, StorageError> {
        if archived {
            Ok(self.conn.execute(
                "UPDATE project SET archived_at = datetime('now'), updated_at = datetime('now') WHERE id = ?1",
                [project_id],
            )?)
        } else {
            Ok(self.conn.execute(
                "UPDATE project SET archived_at = NULL, updated_at = datetime('now') WHERE id = ?1",
                [project_id],
            )?)
        }
    }

    pub fn list_projects(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<(ProjectRecord, u32)>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.workspace_id, p.label, p.archived_at,
                    (SELECT COUNT(*) FROM local_item li
                     JOIN root r ON r.id = li.root_id
                     WHERE li.project_id = p.id AND li.detached_at IS NULL AND r.enabled = 1)
             FROM project p
             WHERE p.workspace_id = ?1
             ORDER BY p.archived_at IS NOT NULL ASC, p.label ASC",
        )?;
        let rows = stmt
            .query_map([workspace_id], |row| {
                Ok((
                    ProjectRecord {
                        id: row.get(0)?,
                        workspace_id: row.get(1)?,
                        label: row.get(2)?,
                        archived_at: row.get(3)?,
                    },
                    row.get::<_, i64>(4)?.max(0) as u32,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Deleting a project unassigns its items via `ON DELETE SET NULL` and leaves all checkouts and notes intact.
    pub fn delete_project(&self, project_id: &str) -> Result<usize, StorageError> {
        Ok(self
            .conn
            .execute("DELETE FROM project WHERE id = ?1", [project_id])?)
    }

    pub fn assign_local_item_to_project(
        &mut self,
        local_item_id: &str,
        project_id: Option<&str>,
    ) -> Result<usize, StorageError> {
        let tx = self.conn.transaction()?;
        let affected = tx.execute(
            "UPDATE local_item SET project_id = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![project_id, local_item_id],
        )?;
        if affected > 0 {
            tx.execute(
                "UPDATE repository SET project_id = ?1, updated_at = datetime('now')
                 WHERE id = (SELECT repo_id FROM local_item WHERE id = ?2)",
                params![project_id, local_item_id],
            )?;
        }
        tx.commit()?;
        Ok(affected)
    }

    pub fn assign_repository_to_project(
        &self,
        repo_id: &str,
        project_id: Option<&str>,
    ) -> Result<usize, StorageError> {
        Ok(self.conn.execute(
            "UPDATE repository SET project_id = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![project_id, repo_id],
        )?)
    }

    pub fn list_project_repositories(&self, project_id: &str) -> Result<Vec<String>, StorageError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM repository WHERE project_id = ?1 ORDER BY label ASC")?;
        let rows = stmt
            .query_map([project_id], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Reversibly moves all repositories from `source_project_id` into `target_project_id` in one
    /// transaction and returns the moved repo IDs so the caller can undo without touching disk.
    pub fn merge_projects_transactional(
        &mut self,
        source_project_id: &str,
        target_project_id: &str,
    ) -> Result<Vec<String>, StorageError> {
        let tx = self.conn.transaction()?;
        let moved: Vec<String> = {
            let mut stmt = tx.prepare("SELECT id FROM repository WHERE project_id = ?1")?;
            let mapped = stmt.query_map([source_project_id], |row| row.get::<_, String>(0))?;
            mapped.collect::<Result<Vec<_>, _>>()?
        };
        tx.execute(
            "UPDATE repository SET project_id = ?1, updated_at = datetime('now') WHERE project_id = ?2",
            params![target_project_id, source_project_id],
        )?;
        tx.commit()?;
        Ok(moved)
    }

    pub fn create_collection(
        &self,
        workspace_id: &str,
        label: &str,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        let normalized = label.trim().to_lowercase();
        self.conn.execute(
            "INSERT INTO collection (id, workspace_id, label, normalized_label, created_at)
             VALUES (?1, ?2, ?3, ?4, datetime('now'))",
            params![id, workspace_id, label.trim(), normalized],
        )?;
        Ok(id)
    }

    pub fn add_repository_to_collection(
        &self,
        collection_id: &str,
        repo_id: &str,
    ) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO collection_repository (collection_id, repository_id) VALUES (?1, ?2)",
            params![collection_id, repo_id],
        )?;
        Ok(())
    }

    /// Deleting a collection leaves every repository, checkout and private note intact.
    pub fn delete_collection(&self, collection_id: &str) -> Result<usize, StorageError> {
        Ok(self
            .conn
            .execute("DELETE FROM collection WHERE id = ?1", [collection_id])?)
    }

    pub fn tag_repository(&self, tag_id: &str, repo_id: &str) -> Result<(), StorageError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO tag_repository (tag_id, repository_id) VALUES (?1, ?2)",
            params![tag_id, repo_id],
        )?;
        Ok(())
    }

    pub fn list_tags(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<spidergit_domain::TagSummary>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.workspace_id, t.label,
                    (SELECT COUNT(*) FROM tag_local_item tli
                     JOIN local_item li ON li.id = tli.local_item_id
                     JOIN root r ON r.id = li.root_id
                     WHERE tli.tag_id = t.id AND li.detached_at IS NULL AND r.enabled = 1)
             FROM tag t
             WHERE t.workspace_id = ?1
             ORDER BY t.label ASC",
        )?;
        let rows = stmt
            .query_map([workspace_id], |row| {
                Ok(spidergit_domain::TagSummary {
                    id: row.get(0)?,
                    workspace_id: row.get(1)?,
                    label: row.get(2)?,
                    item_count: row.get::<_, i64>(3)?.max(0) as u32,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn delete_tag(&self, tag_id: &str) -> Result<usize, StorageError> {
        Ok(self
            .conn
            .execute("DELETE FROM tag WHERE id = ?1", [tag_id])?)
    }

    pub fn set_local_item_tag(
        &self,
        tag_id: &str,
        local_item_id: &str,
        assigned: bool,
    ) -> Result<(), StorageError> {
        if assigned {
            self.conn.execute(
                "INSERT OR IGNORE INTO tag_local_item (tag_id, local_item_id) VALUES (?1, ?2)",
                params![tag_id, local_item_id],
            )?;
        } else {
            self.conn.execute(
                "DELETE FROM tag_local_item WHERE tag_id = ?1 AND local_item_id = ?2",
                params![tag_id, local_item_id],
            )?;
        }
        Ok(())
    }

    pub fn list_workspace_item_tags(
        &self,
        workspace_id: &str,
    ) -> Result<std::collections::HashMap<String, Vec<String>>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT tli.local_item_id, tli.tag_id
             FROM tag_local_item tli
             JOIN tag t ON t.id = tli.tag_id
             WHERE t.workspace_id = ?1
             ORDER BY t.label ASC",
        )?;
        let mut map: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();
        let rows = stmt.query_map([workspace_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for pair in rows {
            let (item_id, tag_id) = pair?;
            map.entry(item_id).or_default().push(tag_id);
        }
        Ok(map)
    }

    pub fn save_view(
        &self,
        workspace_id: &str,
        label: &str,
        filter_json: &str,
        sort_json: &str,
    ) -> Result<String, StorageError> {
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO saved_view (id, workspace_id, label, schema_version, filter_json, sort_json, columns_json, updated_at)
             VALUES (?1, ?2, ?3, 1, ?4, ?5, '[]', datetime('now'))",
            params![id, workspace_id, label.trim(), filter_json, sort_json],
        )?;
        Ok(id)
    }

    pub fn list_saved_views(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<SavedViewRecord>, StorageError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, workspace_id, label, filter_json, sort_json FROM saved_view WHERE workspace_id = ?1 ORDER BY label ASC",
        )?;
        let rows = stmt
            .query_map([workspace_id], |row| {
                Ok(SavedViewRecord {
                    id: row.get(0)?,
                    workspace_id: row.get(1)?,
                    label: row.get(2)?,
                    filter_json: row.get(3)?,
                    sort_json: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn delete_saved_view(&self, view_id: &str) -> Result<usize, StorageError> {
        Ok(self
            .conn
            .execute("DELETE FROM saved_view WHERE id = ?1", [view_id])?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::export_metadata;
    use spidergit_domain::AnnotationTargetKind;

    #[test]
    fn product_grouping_reversible_merge_split_collections_tags_and_saved_views() {
        let mut catalog = Catalog::open_in_memory().expect("open catalog");
        let ws = catalog
            .create_workspace("Work", Some("work@example.com"))
            .expect("ws");

        // Group web, API and mobile repositories into one product, then split one out.
        let prod = catalog
            .create_project(&ws, "Flagship Product")
            .expect("project");
        let web = catalog
            .create_repository(&ws, Some(&prod), "web")
            .expect("web");
        let api = catalog
            .create_repository(&ws, Some(&prod), "api")
            .expect("api");
        let mobile = catalog
            .create_repository(&ws, Some(&prod), "mobile")
            .expect("mobile");
        assert_eq!(
            catalog
                .list_project_repositories(&prod)
                .expect("list")
                .len(),
            3
        );

        // Split mobile out and then merge back transactionally.
        let split_proj = catalog
            .create_project(&ws, "Mobile Standalone")
            .expect("split proj");
        catalog
            .assign_repository_to_project(&mobile, Some(&split_proj))
            .expect("split");
        assert_eq!(
            catalog
                .list_project_repositories(&prod)
                .expect("list")
                .len(),
            2
        );

        let moved = catalog
            .merge_projects_transactional(&split_proj, &prod)
            .expect("merge");
        assert_eq!(moved, vec![mobile.clone()]);
        assert_eq!(
            catalog
                .list_project_repositories(&prod)
                .expect("list")
                .len(),
            3
        );

        // Archive and restore project.
        catalog.set_project_archived(&prod, true).expect("archive");
        catalog.set_project_archived(&prod, false).expect("restore");

        // Collections, tags, notes, saved views survive and deleting collection leaves repos & notes.
        let col = catalog
            .create_collection(&ws, "Core Services")
            .expect("col");
        catalog
            .add_repository_to_collection(&col, &web)
            .expect("add web");
        catalog
            .add_repository_to_collection(&col, &api)
            .expect("add api");

        let tag = catalog.create_tag(&ws, "backend").expect("tag");
        catalog.tag_repository(&tag, &api).expect("tag api");
        catalog
            .set_annotation(
                AnnotationTargetKind::Repository,
                &api,
                "Private API note",
                true,
            )
            .expect("note");

        let view_id = catalog
            .save_view(
                &ws,
                "Backend View",
                r#"{"tagIds":["backend"]}"#,
                r#"{"field":"name"}"#,
            )
            .expect("saved view");
        assert_eq!(catalog.list_saved_views(&ws).expect("views")[0].id, view_id);

        catalog.delete_collection(&col).expect("delete col");
        assert_eq!(
            catalog
                .list_project_repositories(&prod)
                .expect("repos intact")
                .len(),
            3
        );
        let exported = export_metadata(&catalog).expect("export");
        assert_eq!(exported.annotations[0].note, "Private API note");
    }
}
