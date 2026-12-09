use crate::{ProviderAdapter, ProviderError, RemoteRepoRecord};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncGenerationResult {
    pub account_id: String,
    pub items: Vec<RemoteRepoRecord>,
    pub pages_fetched: u32,
    pub complete: bool,
}

/// Paginates serially per account, deduplicates by `(provider, instance_key, external_id)`,
/// detects repeated cursors, and stages a complete generation so mid-sync failures never
/// cause phantom deletions of previously synced items.
pub fn sync_account_inventory(
    adapter: &dyn ProviderAdapter,
    account_id: &str,
    max_pages: u32,
) -> Result<SyncGenerationResult, ProviderError> {
    let mut cursor: Option<String> = None;
    let mut seen_cursors: HashSet<String> = HashSet::new();
    let mut dedup: HashMap<(String, String), RemoteRepoRecord> = HashMap::new();
    let mut pages_fetched = 0u32;

    loop {
        if pages_fetched >= max_pages {
            return Ok(SyncGenerationResult {
                account_id: account_id.to_string(),
                items: dedup.into_values().collect(),
                pages_fetched,
                complete: false,
            });
        }

        let page = adapter.list_page(account_id, cursor.as_deref())?;
        pages_fetched += 1;

        for item in page.items {
            let key = (item.instance_key.clone(), item.external_id.clone());
            dedup.insert(key, item);
        }

        match page.next_cursor {
            Some(next) => {
                if !seen_cursors.insert(next.clone()) {
                    return Err(ProviderError::DuplicateCursor);
                }
                cursor = Some(next);
            }
            None => {
                return Ok(SyncGenerationResult {
                    account_id: account_id.to_string(),
                    items: dedup.into_values().collect(),
                    pages_fetched,
                    complete: page.complete,
                });
            }
        }
    }
}
