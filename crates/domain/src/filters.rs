use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct FilterSpec {
    pub workspace_ids: Vec<String>,
    pub collection_ids: Vec<String>,
    pub tag_ids: Vec<String>,
    pub include_archived: bool,
    pub only_ungrouped: bool,
    pub query: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterableItem {
    pub id: String,
    pub workspace_id: String,
    pub project_id: Option<String>,
    pub label: String,
    pub archived: bool,
    pub collection_ids: Vec<String>,
    pub tag_ids: Vec<String>,
}

/// Evaluates `FilterSpec`: AND between filter types, OR within each filter type.
pub fn matches_filter(item: &FilterableItem, spec: &FilterSpec) -> bool {
    if item.archived && !spec.include_archived {
        return false;
    }
    if spec.only_ungrouped && item.project_id.is_some() {
        return false;
    }
    if !spec.workspace_ids.is_empty() && !spec.workspace_ids.contains(&item.workspace_id) {
        return false;
    }
    if !spec.collection_ids.is_empty()
        && !item
            .collection_ids
            .iter()
            .any(|c| spec.collection_ids.contains(c))
    {
        return false;
    }
    if !spec.tag_ids.is_empty() && !item.tag_ids.iter().any(|t| spec.tag_ids.contains(t)) {
        return false;
    }
    if let Some(ref q) = spec.query {
        let needle = q.trim().to_ascii_lowercase();
        if !needle.is_empty() && !item.label.to_ascii_lowercase().contains(&needle) {
            return false;
        }
    }
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct AuthorIdentity {
    pub name: String,
    pub email: String,
    pub ssh_alias: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub enum IdentitySource {
    CheckoutOverride,
    WorkspaceDefault,
    GitFallback,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts-bindings", derive(ts_rs::TS))]
pub struct ResolvedIdentity {
    pub source: IdentitySource,
    pub author: AuthorIdentity,
    pub warning: Option<String>,
}

/// Resolves author identity strictly in order:
/// 1. Explicit checkout override
/// 2. Workspace default identity
/// 3. Effective Git identity (with explicit fallback warning)
pub fn resolve_author_identity(
    checkout_override: Option<AuthorIdentity>,
    workspace_default: Option<AuthorIdentity>,
    git_fallback: Option<AuthorIdentity>,
    conflicting_workspaces: bool,
) -> Result<ResolvedIdentity, &'static str> {
    if conflicting_workspaces && checkout_override.is_none() {
        return Err("Conflicting workspaces own overlapping roots; select an explicit identity.");
    }
    if let Some(author) = checkout_override {
        return Ok(ResolvedIdentity {
            source: IdentitySource::CheckoutOverride,
            author,
            warning: None,
        });
    }
    if let Some(author) = workspace_default {
        return Ok(ResolvedIdentity {
            source: IdentitySource::WorkspaceDefault,
            author,
            warning: None,
        });
    }
    if let Some(author) = git_fallback {
        return Ok(ResolvedIdentity {
            source: IdentitySource::GitFallback,
            author,
            warning: Some(
                "Workspace has no configured identity; falling back to effective Git author."
                    .to_string(),
            ),
        });
    }
    Err("No author identity is configured for this checkout or workspace.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_uses_and_between_types_and_or_within_type() {
        let item = FilterableItem {
            id: "r1".into(),
            workspace_id: "ws-1".into(),
            project_id: Some("p1".into()),
            label: "Web API".into(),
            archived: false,
            collection_ids: vec!["col-a".into()],
            tag_ids: vec!["tag-2".into()],
        };

        let spec = FilterSpec {
            workspace_ids: vec!["ws-1".into()],
            collection_ids: vec!["col-a".into(), "col-b".into()],
            tag_ids: vec!["tag-1".into(), "tag-2".into()],
            include_archived: false,
            only_ungrouped: false,
            query: Some("api".into()),
        };
        assert!(matches_filter(&item, &spec));

        let mismatch_tag = FilterSpec {
            tag_ids: vec!["tag-9".into()],
            ..spec
        };
        assert!(!matches_filter(&item, &mismatch_tag));
    }

    #[test]
    fn identity_resolution_precedence_and_overlap_conflict() {
        let ws_id = AuthorIdentity {
            name: "Work".into(),
            email: "work@example.com".into(),
            ssh_alias: Some("github-work".into()),
        };
        let git_id = AuthorIdentity {
            name: "Local".into(),
            email: "local@example.com".into(),
            ssh_alias: None,
        };

        // Conflicting overlapping workspaces block commit preview without override
        assert!(
            resolve_author_identity(None, Some(ws_id.clone()), Some(git_id.clone()), true).is_err()
        );

        // Workspace default wins over Git fallback
        let res = resolve_author_identity(None, Some(ws_id), Some(git_id.clone()), false).unwrap();
        assert_eq!(res.source, IdentitySource::WorkspaceDefault);
        assert!(res.warning.is_none());

        // Missing workspace identity falls back with explicit warning
        let fb = resolve_author_identity(None, None, Some(git_id), false).unwrap();
        assert_eq!(fb.source, IdentitySource::GitFallback);
        assert!(fb.warning.is_some());
    }
}
