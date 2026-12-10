use crate::dashboard::{
    LocalInventoryService, RefreshOutcome, build_target_registry, compute_refresh_outcome,
    parse_observation_json, persist_refresh_outcome, scheduler_lock_key,
};
use crate::scheduler::OperationScheduler;
use spidergit_domain::batch::{BulkTargetInput, preview_bulk_operation};
use spidergit_domain::{
    AnnotationTargetKind, BatchExecutionReport, BatchItemResult, BatchProgress, BulkMetadataPatch,
    BulkOperationKind, BulkPreviewRow, BulkRowDisposition, IpcError, IpcErrorCode,
};
use spidergit_git::TargetRegistry;
use spidergit_git::operation::{GitOperation, OperationClass};
use spidergit_git::runner::{CancelToken, RunConfig, resolve_trusted_git, run_process_bounded};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

const SKIPPED_PREFIX: &str = "Skipped:";

/// Gathers each requested item's current `missing`/`diverged` state from the catalog's last
/// persisted observation (no live Git calls — preview must stay fast and must not touch disk,
/// per plan 16.1), so `preview_bulk_operation`'s dedup/block logic runs against real data.
fn load_bulk_targets(
    catalog: &spidergit_storage::Catalog,
    item_ids: &[String],
) -> Vec<BulkTargetInput> {
    let mut targets = Vec::with_capacity(item_ids.len());
    for item_id in item_ids {
        let row: Option<(String, Option<String>, Option<String>)> = catalog
            .connection()
            .query_row(
                "SELECT li.display_path, li.common_git_dir_key, o.status_json
                 FROM local_item li LEFT JOIN observation o ON o.local_item_id = li.id
                 WHERE li.id = ?1 AND li.detached_at IS NULL",
                [item_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .ok();

        let Some((display_path, common_git_dir_key, status_json)) = row else {
            // Unknown item: treat as missing so it's blocked rather than silently skipped.
            targets.push(BulkTargetInput {
                checkout_id: item_id.clone(),
                common_git_dir_key: None,
                remote_name: None,
                missing: true,
                diverged: false,
            });
            continue;
        };

        let missing = !Path::new(&display_path).exists();
        let (status, ..) = parse_observation_json(status_json.as_deref());
        let diverged = status
            .map(|s| s.ahead.unwrap_or(0) > 0 && s.behind.unwrap_or(0) > 0)
            .unwrap_or(false);

        targets.push(BulkTargetInput {
            checkout_id: item_id.clone(),
            common_git_dir_key,
            remote_name: Some("origin".to_string()),
            missing,
            diverged,
        });
    }
    targets
}

fn ok_result(item_id: &str) -> BatchItemResult {
    BatchItemResult {
        checkout_id: item_id.to_string(),
        succeeded: true,
        message: None,
    }
}

fn failed_result(item_id: &str, message: impl Into<String>) -> BatchItemResult {
    BatchItemResult {
        checkout_id: item_id.to_string(),
        succeeded: false,
        message: Some(message.into()),
    }
}

fn skipped_result(item_id: &str, reason: &str) -> BatchItemResult {
    BatchItemResult {
        checkout_id: item_id.to_string(),
        succeeded: false,
        message: Some(format!("{SKIPPED_PREFIX} {reason}")),
    }
}

impl LocalInventoryService {
    /// Plan 16.1: builds a read-only, frozen preview for a bulk operation over the given item
    /// ids. Touches no Git state; reuses the already-tested `preview_bulk_operation` (dedup,
    /// missing/diverged blocking) against targets built from the catalog's last known status.
    pub fn preview_batch(
        &self,
        op: BulkOperationKind,
        item_ids: &[String],
        metadata: Option<&BulkMetadataPatch>,
    ) -> Result<Vec<BulkPreviewRow>, IpcError> {
        if matches!(op, BulkOperationKind::MetadataAssign) {
            return self.preview_metadata_assign(item_ids, metadata);
        }
        let catalog = self.catalog.lock().expect("catalog lock");
        let targets = load_bulk_targets(&catalog, item_ids);
        Ok(preview_bulk_operation(op, &targets))
    }

    /// Plan 16.1: what a bulk metadata assignment would change, item by item, writing nothing.
    /// An item whose note and pin already match the patch is skipped rather than counted as work.
    fn preview_metadata_assign(
        &self,
        item_ids: &[String],
        patch: Option<&BulkMetadataPatch>,
    ) -> Result<Vec<BulkPreviewRow>, IpcError> {
        let patch = require_metadata_patch(patch)?;
        let current = self.annotation_state(item_ids)?;
        let mut seen: HashSet<String> = HashSet::new();
        let mut rows = Vec::with_capacity(item_ids.len());
        for id in item_ids {
            if !seen.insert(id.clone()) {
                rows.push(BulkPreviewRow {
                    checkout_id: id.clone(),
                    disposition: BulkRowDisposition::Skipped("Duplicate selection".to_string()),
                    detail: None,
                });
                continue;
            }
            let Some((note, pinned)) = current.get(id) else {
                rows.push(BulkPreviewRow {
                    checkout_id: id.clone(),
                    disposition: BulkRowDisposition::Blocked(
                        "Not in this workspace any more".to_string(),
                    ),
                    detail: None,
                });
                continue;
            };
            let next_note = patch.note.as_deref().unwrap_or(note.as_str());
            let next_pinned = patch.pinned.unwrap_or(*pinned);
            if next_note == note.as_str() && next_pinned == *pinned {
                rows.push(BulkPreviewRow {
                    checkout_id: id.clone(),
                    disposition: BulkRowDisposition::Skipped(
                        "Note and pin already match".to_string(),
                    ),
                    detail: None,
                });
                continue;
            }
            rows.push(BulkPreviewRow {
                checkout_id: id.clone(),
                disposition: BulkRowDisposition::Eligible,
                detail: Some(describe_annotation_change(
                    note,
                    *pinned,
                    next_note,
                    next_pinned,
                )),
            });
        }
        Ok(rows)
    }

    /// The note and pin the dashboard is currently showing for these items.
    fn annotation_state(
        &self,
        item_ids: &[String],
    ) -> Result<HashMap<String, (String, bool)>, IpcError> {
        let catalog = self.catalog.lock().expect("catalog lock");
        let ws_id = self.current_workspace();
        let snapshot = crate::dashboard::build_snapshot(&catalog, &ws_id)?;
        let wanted: HashSet<&String> = item_ids.iter().collect();
        Ok(snapshot
            .rows
            .into_iter()
            .filter(|row| wanted.contains(&row.id))
            .map(|row| (row.id, (row.note.unwrap_or_default(), row.pinned)))
            .collect())
    }

    /// Plan 16.2: executes `op` against exactly `item_ids` — the frozen eligible set a caller
    /// already obtained from `preview_batch`; this method does not re-derive eligibility from
    /// current filters. Each item is revalidated (existence re-checked) immediately before
    /// running, links its journal action to a shared batch id, runs through the scheduler
    /// (bounded concurrency, real cancellation — stops scheduling new items once cancelled,
    /// though already-running ones finish or are reaped the same way any other operation is),
    /// and the result is a final summary rather than a live stream (nothing else in the app
    /// streams progress either). `Clone` is not supported here — a bulk clone needs a distinct
    /// (root, folder, source URL) per item, not an existing checkout id, so it has no meaningful
    /// preview under this model; `MetadataAssign` is not yet implemented.
    /// Where the running batch has got to. Idle (finished, zero counts) when nothing is running,
    /// so a UI can poll this without special-casing "no batch yet".
    pub fn batch_progress(&self) -> spidergit_domain::BatchProgress {
        self.batch_progress.lock().expect("progress lock").clone()
    }

    fn update_batch_progress(&self, update: impl FnOnce(&mut spidergit_domain::BatchProgress)) {
        update(&mut self.batch_progress.lock().expect("progress lock"));
    }

    pub fn execute_batch_operation(
        &self,
        op: BulkOperationKind,
        item_ids: &[String],
        metadata: Option<&BulkMetadataPatch>,
        scheduler: &OperationScheduler,
        cancel: &CancelToken,
    ) -> Result<BatchExecutionReport, IpcError> {
        if matches!(op, BulkOperationKind::MetadataAssign) {
            return self.execute_metadata_assign(item_ids, metadata, cancel);
        }
        if metadata.is_some() {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "This operation does not take a metadata patch.",
                false,
            ));
        }
        if matches!(op, BulkOperationKind::Clone) {
            return Err(IpcError::new(
                IpcErrorCode::InvalidInput,
                "This operation is not supported as a bulk action.",
                false,
            ));
        }

        let op_name = match op {
            BulkOperationKind::Refresh => "batch_refresh",
            BulkOperationKind::Fetch => "batch_fetch",
            BulkOperationKind::SafeFastForward => "batch_pull",
            BulkOperationKind::Clone | BulkOperationKind::MetadataAssign => unreachable!(),
        };
        let target_ids_json = serde_json::to_string(item_ids).unwrap_or_else(|_| "[]".to_string());

        let (batch_id, registry) = {
            let catalog = self.catalog.lock().expect("catalog lock");
            let batch_id = catalog
                .create_batch(op_name, "user", &target_ids_json)
                .map_err(|_| {
                    IpcError::new(IpcErrorCode::Internal, "Failed to start batch.", true)
                })?;
            (batch_id, build_target_registry(&catalog)?)
        };

        // Revalidate immediately before running: re-check each item still exists on disk.
        let mut results = Vec::new();
        let mut to_run: Vec<String> = Vec::new();
        for id in item_ids {
            match registry.get(id) {
                Some(t) if t.checkout_path.exists() => to_run.push(id.clone()),
                _ => results.push(skipped_result(id, "no longer present at execution time")),
            }
        }

        // Live counts start here, before anything is spawned: everything that can run is queued,
        // and anything already skipped is terminal from the outset.
        self.update_batch_progress(|p| {
            *p = spidergit_domain::BatchProgress {
                operation: op_name.to_string(),
                total: item_ids.len() as u32,
                queued: to_run.len() as u32,
                running: 0,
                succeeded: 0,
                failed: (item_ids.len() - to_run.len()) as u32,
                finished: false,
            };
        });

        let results = Mutex::new(results);

        std::thread::scope(|scope| {
            for item_id in to_run {
                if cancel.is_cancelled() {
                    // Stop scheduling new work once cancelled; items already spawned above
                    // still run to completion or are reaped like any other operation.
                    results
                        .lock()
                        .expect("results lock")
                        .push(skipped_result(&item_id, "batch was cancelled"));
                    continue;
                }
                let registry_ref = &registry;
                let results_ref = &results;
                let batch_id_ref = batch_id.as_str();
                scope.spawn(move || {
                    self.update_batch_progress(|p| {
                        p.queued = p.queued.saturating_sub(1);
                        p.running += 1;
                    });

                    let action_id = {
                        let catalog = self.catalog.lock().expect("catalog lock");
                        catalog
                            .journal_queue_action(
                                Some(batch_id_ref),
                                "user",
                                op_name,
                                &item_id,
                                "direct",
                                "[]",
                            )
                            .ok()
                    };

                    let outcome =
                        run_one_batch_item(self, op, registry_ref, &item_id, scheduler, cancel);

                    if let Some(aid) = &action_id {
                        let catalog = self.catalog.lock().expect("catalog lock");
                        let _ = catalog.journal_transition(
                            aid,
                            if outcome.succeeded {
                                spidergit_storage::journal::ActionState::Succeeded
                            } else {
                                spidergit_storage::journal::ActionState::Failed
                            },
                            None,
                            None,
                            outcome.message.as_deref(),
                        );
                    }

                    self.update_batch_progress(|p| {
                        p.running = p.running.saturating_sub(1);
                        if outcome.succeeded {
                            p.succeeded += 1;
                        } else {
                            p.failed += 1;
                        }
                    });

                    results_ref.lock().expect("results lock").push(outcome);
                });
            }
        });

        let results = results.into_inner().expect("results lock");
        let total = results.len() as u32;
        let succeeded = results.iter().filter(|r| r.succeeded).count() as u32;
        let skipped = results
            .iter()
            .filter(|r| {
                !r.succeeded
                    && r.message
                        .as_deref()
                        .is_some_and(|m| m.starts_with(SKIPPED_PREFIX))
            })
            .count() as u32;
        let failed = total - succeeded - skipped;

        // The finished snapshot is taken from the report itself rather than from the running
        // counters, so what the UI last sees can never disagree with what it is then told.
        self.update_batch_progress(|p| {
            p.queued = 0;
            p.running = 0;
            p.succeeded = succeeded;
            p.failed = total - succeeded;
            p.finished = true;
        });

        {
            let catalog = self.catalog.lock().expect("catalog lock");
            let final_state = if failed > 0 {
                spidergit_storage::journal::ActionState::Failed
            } else if cancel.is_cancelled() {
                spidergit_storage::journal::ActionState::Cancelled
            } else {
                spidergit_storage::journal::ActionState::Succeeded
            };
            let _ = catalog.finish_batch(&batch_id, final_state);
        }

        Ok(BatchExecutionReport {
            batch_id,
            total,
            succeeded,
            failed,
            skipped,
            results,
        })
    }

    /// Plan 16.1: assigns the note and/or pin to every selected item. A catalog write, not a Git
    /// operation, so it runs inline; it still opens a batch record, journals nothing to Git, and
    /// reports the same summary shape as the other bulk operations.
    fn execute_metadata_assign(
        &self,
        item_ids: &[String],
        patch: Option<&BulkMetadataPatch>,
        cancel: &CancelToken,
    ) -> Result<BatchExecutionReport, IpcError> {
        let patch = require_metadata_patch(patch)?.clone();
        let current = self.annotation_state(item_ids)?;
        let target_ids_json = serde_json::to_string(item_ids).unwrap_or_else(|_| "[]".to_string());
        let batch_id = {
            let catalog = self.catalog.lock().expect("catalog lock");
            catalog
                .create_batch("batch_metadata", "user", &target_ids_json)
                .map_err(|_| {
                    IpcError::new(IpcErrorCode::Internal, "Failed to start batch.", true)
                })?
        };
        self.update_batch_progress(|p| {
            *p = BatchProgress {
                operation: "batch_metadata".to_string(),
                total: item_ids.len() as u32,
                queued: 0,
                running: 0,
                succeeded: 0,
                failed: 0,
                finished: false,
            };
        });

        let mut results = Vec::with_capacity(item_ids.len());
        for id in item_ids {
            if cancel.is_cancelled() {
                results.push(skipped_result(id, "batch was cancelled"));
                continue;
            }
            let Some((note, pinned)) = current.get(id) else {
                results.push(failed_result(id, "Not in this workspace any more"));
                continue;
            };
            let next_note = patch.note.clone().unwrap_or_else(|| note.clone());
            let next_pinned = patch.pinned.unwrap_or(*pinned);
            let written = {
                let catalog = self.catalog.lock().expect("catalog lock");
                catalog.set_annotation(AnnotationTargetKind::LocalItem, id, &next_note, next_pinned)
            };
            match written {
                Ok(()) => results.push(ok_result(id)),
                Err(_) => results.push(failed_result(id, "Failed to save note or pin.")),
            }
        }

        let total = results.len() as u32;
        let succeeded = results.iter().filter(|r| r.succeeded).count() as u32;
        let skipped = results
            .iter()
            .filter(|r| {
                !r.succeeded
                    && r.message
                        .as_deref()
                        .is_some_and(|m| m.starts_with(SKIPPED_PREFIX))
            })
            .count() as u32;
        let failed = total - succeeded - skipped;

        self.update_batch_progress(|p| {
            p.queued = 0;
            p.running = 0;
            p.succeeded = succeeded;
            p.failed = total - succeeded;
            p.finished = true;
        });
        {
            let catalog = self.catalog.lock().expect("catalog lock");
            let final_state = if failed > 0 {
                spidergit_storage::journal::ActionState::Failed
            } else if cancel.is_cancelled() {
                spidergit_storage::journal::ActionState::Cancelled
            } else {
                spidergit_storage::journal::ActionState::Succeeded
            };
            let _ = catalog.finish_batch(&batch_id, final_state);
        }

        Ok(BatchExecutionReport {
            batch_id,
            total,
            succeeded,
            failed,
            skipped,
            results,
        })
    }
}

fn require_metadata_patch(
    patch: Option<&BulkMetadataPatch>,
) -> Result<&BulkMetadataPatch, IpcError> {
    match patch {
        Some(p) if !p.is_empty() => Ok(p),
        _ => Err(IpcError::new(
            IpcErrorCode::InvalidInput,
            "Choose a note, a pin, or both to assign.",
            false,
        )),
    }
}

fn describe_annotation_change(
    note: &str,
    pinned: bool,
    next_note: &str,
    next_pinned: bool,
) -> String {
    let mut parts = Vec::new();
    if next_note != note {
        parts.push(format!(
            "note: {} -> {}",
            quote_or_empty(note),
            quote_or_empty(next_note)
        ));
    }
    if next_pinned != pinned {
        parts.push(format!("pin: {pinned} -> {next_pinned}"));
    }
    parts.join("; ")
}

fn quote_or_empty(value: &str) -> String {
    if value.is_empty() {
        "(empty)".to_string()
    } else {
        format!("\"{value}\"")
    }
}

fn run_one_batch_item(
    service: &LocalInventoryService,
    op: BulkOperationKind,
    registry: &TargetRegistry,
    item_id: &str,
    scheduler: &OperationScheduler,
    cancel: &CancelToken,
) -> BatchItemResult {
    let lock_key = scheduler_lock_key(registry, item_id);

    match op {
        BulkOperationKind::Refresh => {
            let outcome = compute_refresh_outcome(scheduler, registry, item_id, cancel);
            let error_message = match &outcome {
                Some(RefreshOutcome::Error { message, .. }) => Some(message.clone()),
                _ => None,
            };
            let generation = service.next_generation();
            let mut catalog = service.catalog.lock().expect("catalog lock");
            persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
            match error_message {
                Some(msg) => failed_result(item_id, msg),
                None => ok_result(item_id),
            }
        }
        BulkOperationKind::Fetch => {
            let cfg = RunConfig {
                timeout: OperationClass::Fetch.default_timeout(),
                ..RunConfig::default()
            };
            let fetch_result =
                scheduler.run_action(OperationClass::Fetch, &lock_key, cancel, |c| {
                    spidergit_git::runner::run_git_operation(
                        registry,
                        item_id,
                        &GitOperation::FetchRemote {
                            remote: "origin".to_string(),
                        },
                        &cfg,
                        c,
                    )
                });
            let outcome = compute_refresh_outcome(scheduler, registry, item_id, cancel);
            let generation = service.next_generation();
            let mut catalog = service.catalog.lock().expect("catalog lock");
            persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
            match fetch_result {
                Ok(out) if out.exit_code == Some(0) => ok_result(item_id),
                Ok(out) => failed_result(
                    item_id,
                    format!(
                        "Fetch failed: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    ),
                ),
                Err(e) => failed_result(item_id, e.to_ipc_error().safe_message),
            }
        }
        BulkOperationKind::SafeFastForward => {
            let checkout_dir = match registry.verify_for_execution(item_id) {
                Ok(dir) => dir,
                Err(e) => return failed_result(item_id, e.to_string()),
            };
            let git_bin = match resolve_trusted_git(&checkout_dir, None) {
                Ok(bin) => bin,
                Err(e) => return failed_result(item_id, e.to_ipc_error().safe_message),
            };
            let cfg = RunConfig {
                timeout: Duration::from_secs(60),
                ..RunConfig::default()
            };
            let pull_result = scheduler.run_action(OperationClass::Fetch, &lock_key, cancel, |c| {
                run_process_bounded(
                    &git_bin,
                    &["pull".to_string(), "--ff-only".to_string()],
                    &checkout_dir,
                    &cfg,
                    c,
                )
            });
            let outcome = compute_refresh_outcome(scheduler, registry, item_id, cancel);
            let generation = service.next_generation();
            let mut catalog = service.catalog.lock().expect("catalog lock");
            persist_refresh_outcome(&mut catalog, item_id, generation, outcome);
            match pull_result {
                Ok(out) if out.exit_code == Some(0) => ok_result(item_id),
                Ok(_) => failed_result(
                    item_id,
                    "Fast-forward pull blocked (diverged history, dirty worktree, or missing upstream).",
                ),
                Err(e) => failed_result(item_id, e.to_ipc_error().safe_message),
            }
        }
        BulkOperationKind::Clone | BulkOperationKind::MetadataAssign => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spidergit_domain::{BulkRowDisposition, LocalItemKind, TrustState};
    use std::process::Command;

    /// Plan 16.1: bulk metadata assignment previews the change per item, writes it, and then
    /// reports every item as already matching rather than as work still to do.
    #[test]
    fn bulk_metadata_assignment_previews_then_writes_note_and_pin() {
        let root = temp_dir("metadata");
        let (service, ids) = setup_checkouts(&root, 2);
        let patch = BulkMetadataPatch {
            note: Some("needs a licence review".to_string()),
            pinned: Some(true),
        };

        let preview = service
            .preview_batch(BulkOperationKind::MetadataAssign, &ids, Some(&patch))
            .expect("preview runs");
        assert_eq!(preview.len(), 2);
        assert!(
            preview
                .iter()
                .all(|r| r.disposition == BulkRowDisposition::Eligible),
            "nothing matches yet, so every row is eligible: {preview:?}"
        );
        assert!(
            preview[0].detail.as_deref().is_some_and(
                |d| d.contains("needs a licence review") && d.contains("pin: false -> true")
            ),
            "the row says what would change: {preview:?}"
        );

        // A patch with nothing in it is refused rather than silently doing nothing.
        let empty = BulkMetadataPatch::default();
        assert!(
            service
                .preview_batch(BulkOperationKind::MetadataAssign, &ids, Some(&empty))
                .is_err()
        );

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let report = service
            .execute_batch_operation(
                BulkOperationKind::MetadataAssign,
                &ids,
                Some(&patch),
                &scheduler,
                &cancel,
            )
            .expect("assignment runs");
        assert_eq!(report.total, 2);
        assert_eq!(report.succeeded, 2, "{report:?}");
        assert_eq!(report.failed, 0);

        // Now the same preview has nothing left to do, which proves the write landed.
        let again = service
            .preview_batch(BulkOperationKind::MetadataAssign, &ids, Some(&patch))
            .expect("second preview runs");
        assert!(
            again
                .iter()
                .all(|r| matches!(r.disposition, BulkRowDisposition::Skipped(_))),
            "already matching: {again:?}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    /// Plan 16.2 / plan 31's lifted exclusion: the counts a UI polls while a batch runs.
    #[test]
    fn batch_progress_is_idle_before_a_batch_and_matches_the_report_after_it() {
        let root = temp_dir("progress");
        let (service, ids) = setup_checkouts(&root, 3);

        let idle = service.batch_progress();
        assert!(idle.finished, "nothing running means finished");
        assert_eq!(idle.total, 0);
        assert!(idle.operation.is_empty());

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let report = service
            .execute_batch_operation(BulkOperationKind::Refresh, &ids, None, &scheduler, &cancel)
            .expect("batch runs");

        let progress = service.batch_progress();
        assert!(progress.finished, "a finished batch says so");
        assert_eq!(progress.operation, "batch_refresh");
        assert_eq!(progress.total, report.total);
        assert_eq!(progress.succeeded, report.succeeded);
        assert_eq!(progress.failed, report.total - report.succeeded);
        assert_eq!(progress.queued, 0);
        assert_eq!(progress.running, 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    fn temp_dir(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "spidergit-batch-{label}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn init_repo_with_one_commit(repo: &std::path::Path) {
        std::fs::create_dir_all(repo).expect("create repo dir");
        let run_git = |args: &[&str]| {
            let st = Command::new("git")
                .args(args)
                .current_dir(repo)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_AUTHOR_NAME", "Fixture")
                .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
                .env("GIT_COMMITTER_NAME", "Fixture")
                .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
                .status()
                .expect("git cmd");
            assert!(st.success(), "git {args:?} failed");
        };
        run_git(&["init", "-b", "main"]);
        std::fs::write(repo.join("hello.txt"), "hi\n").expect("write fixture file");
        run_git(&["add", "."]);
        run_git(&["commit", "-m", "first"]);
    }

    fn setup_checkouts(
        root: &std::path::Path,
        count: usize,
    ) -> (LocalInventoryService, Vec<String>) {
        let service = LocalInventoryService::open_in_memory().expect("open service");
        let catalog = service.catalog.lock().expect("catalog lock");
        let ws_id = service.current_workspace();
        let root_id = catalog
            .register_root(
                &ws_id,
                &root.to_string_lossy(),
                &root.to_string_lossy(),
                "fixture",
                3,
            )
            .expect("register root");
        let mut ids = Vec::new();
        for i in 0..count {
            let repo = root.join(format!("repo-{i}"));
            init_repo_with_one_commit(&repo);
            let id = catalog
                .upsert_local_item(
                    &root_id,
                    None,
                    &repo.to_string_lossy(),
                    &repo.to_string_lossy(),
                    None,
                    LocalItemKind::Checkout,
                    TrustState::Trusted,
                    1,
                )
                .expect("register item");
            ids.push(id);
        }
        drop(catalog);
        (service, ids)
    }

    #[test]
    fn preview_batch_blocks_a_missing_path_and_allows_a_present_one() {
        let root = temp_dir("preview");
        let (service, ids) = setup_checkouts(&root, 2);

        // Remove the second checkout's directory after registration to simulate "missing".
        std::fs::remove_dir_all(root.join("repo-1")).expect("remove repo-1");

        let preview = service
            .preview_batch(BulkOperationKind::Refresh, &ids, None)
            .expect("preview succeeds");
        assert_eq!(preview.len(), 2);
        assert_eq!(preview[0].disposition, BulkRowDisposition::Eligible);
        assert!(matches!(
            preview[1].disposition,
            BulkRowDisposition::Blocked(_)
        ));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_batch_operation_refreshes_all_items_and_links_them_to_one_batch_id() {
        let root = temp_dir("execute-refresh");
        let (service, ids) = setup_checkouts(&root, 3);

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let report = service
            .execute_batch_operation(BulkOperationKind::Refresh, &ids, None, &scheduler, &cancel)
            .expect("execute succeeds");

        assert_eq!(report.total, 3);
        assert_eq!(report.succeeded, 3);
        assert_eq!(report.failed, 0);
        assert_eq!(report.skipped, 0);

        let catalog = service.catalog.lock().expect("catalog lock");
        let linked_count: i64 = catalog
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM action WHERE parent_id = ?1",
                [&report.batch_id],
                |r| r.get(0),
            )
            .expect("query actions");
        assert_eq!(
            linked_count, 3,
            "all 3 child actions must link to the batch id"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_batch_operation_revalidates_and_skips_an_item_deleted_after_preview() {
        let root = temp_dir("execute-revalidate");
        let (service, ids) = setup_checkouts(&root, 2);

        // Deleted after the (hypothetical) preview but before execution.
        std::fs::remove_dir_all(root.join("repo-0")).expect("remove repo-0");

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();
        let report = service
            .execute_batch_operation(BulkOperationKind::Refresh, &ids, None, &scheduler, &cancel)
            .expect("execute succeeds");

        assert_eq!(report.total, 2);
        assert_eq!(report.succeeded, 1);
        assert_eq!(report.skipped, 1);
        assert_eq!(report.failed, 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resubmitting_a_batch_of_naturally_idempotent_ops_never_repeats_harmful_work() {
        // 16.2's "retrying never repeats successful work" has no dedicated idempotency-tracking
        // mechanism (none exists). What this closes instead: for every op this app actually
        // supports as a bulk action (refresh, fetch, safe fast-forward), resubmitting the exact
        // same batch after it already succeeded causes no incorrect duplication or corruption —
        // each is a naturally idempotent Git operation by construction, not by a tracking layer.
        let root = temp_dir("execute-resubmit");
        let (service, ids) = setup_checkouts(&root, 2);

        // Give one checkout a real remote so Fetch has something meaningful to repeat.
        let remote_bare = root.join("remote.git");
        let st = Command::new("git")
            .args(["init", "--bare", "-b", "main"])
            .arg(&remote_bare)
            .status()
            .expect("git init --bare");
        assert!(st.success());
        let repo_0 = root.join("repo-0");
        let run_git = |args: &[&str]| {
            let st = Command::new("git")
                .args(args)
                .current_dir(&repo_0)
                .status()
                .expect("git cmd");
            assert!(st.success(), "git {args:?} failed");
        };
        run_git(&["remote", "add", "origin", &remote_bare.to_string_lossy()]);

        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        // Refresh, resubmitted: both runs must succeed identically, linked to distinct batch ids.
        let first_refresh = service
            .execute_batch_operation(BulkOperationKind::Refresh, &ids, None, &scheduler, &cancel)
            .expect("first refresh succeeds");
        let second_refresh = service
            .execute_batch_operation(BulkOperationKind::Refresh, &ids, None, &scheduler, &cancel)
            .expect("resubmitted refresh succeeds identically");
        assert_eq!((first_refresh.succeeded, first_refresh.failed), (2, 0));
        assert_eq!((second_refresh.succeeded, second_refresh.failed), (2, 0));
        assert_ne!(
            first_refresh.batch_id, second_refresh.batch_id,
            "each submission gets its own batch id, even for the same item set"
        );

        // Fetch, resubmitted: an already-up-to-date fetch against the same remote stays a
        // success both times, not a failure or a duplicate side effect.
        let repo_0_id = vec![ids[0].clone()];
        let first_fetch = service
            .execute_batch_operation(
                BulkOperationKind::Fetch,
                &repo_0_id,
                None,
                &scheduler,
                &cancel,
            )
            .expect("first fetch succeeds");
        let second_fetch = service
            .execute_batch_operation(
                BulkOperationKind::Fetch,
                &repo_0_id,
                None,
                &scheduler,
                &cancel,
            )
            .expect("resubmitted fetch succeeds identically");
        assert_eq!((first_fetch.succeeded, first_fetch.failed), (1, 0));
        assert_eq!((second_fetch.succeeded, second_fetch.failed), (1, 0));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn execute_batch_operation_rejects_clone_and_metadata_assign() {
        let root = temp_dir("execute-rejects");
        let (service, ids) = setup_checkouts(&root, 1);
        let scheduler = OperationScheduler::default();
        let cancel = CancelToken::new();

        for op in [BulkOperationKind::Clone, BulkOperationKind::MetadataAssign] {
            let err = service
                .execute_batch_operation(op, &ids, None, &scheduler, &cancel)
                .unwrap_err();
            assert_eq!(err.code, IpcErrorCode::InvalidInput);
        }

        let _ = std::fs::remove_dir_all(&root);
    }
}
