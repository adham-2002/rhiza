pub mod appearance;
pub mod batch;
pub mod clone_preview;
pub mod commit_review;
pub mod dashboard;
pub mod discovery;
pub mod error;
pub mod filters;
pub mod health;
pub mod identity;
pub mod launcher;
pub mod matching;
pub mod onboard;
pub mod push_preview;
pub mod remote_key;
pub mod report;
pub mod search;
pub mod status;

pub use appearance::{AppearanceBackground, BackgroundSource};
pub use batch::BatchProgress;
pub use batch::BulkMetadataPatch;
pub use batch::{
    BatchExecutionReport, BatchItemResult, BulkOperationKind, BulkPreviewRow, BulkRowDisposition,
};
pub use clone_preview::{
    CloneCandidate, ClonePreview, ClonePreviewRow, CloneRowAction, CloneRowState,
};
pub use commit_review::CommitPreview;
pub use dashboard::{
    ActionJournalItem, BranchSummary, CheckoutRefs, DashboardSnapshot, DiffOutput, InventoryRow,
    ProjectSummary, ProviderAccountIdentity, ProviderAccountSummary, ProviderRepoItem, RootSummary,
    SavedViewSummary, StashSummary, TagSummary, WorkspaceSummary,
};
pub use discovery::{
    DEFAULT_EXCLUSIONS, DEFAULT_SCAN_DEPTH, DiscoveredEntry, DiscoveryIssue, DiscoveryReport,
    ManifestKind, normalize_canonical_key, paths_overlap,
};
pub use error::{IpcError, IpcErrorCode, sanitize_safe_message};
pub use filters::{
    AuthorIdentity, FilterSpec, FilterableItem, IdentitySource, ResolvedIdentity, matches_filter,
    resolve_author_identity,
};
pub use health::{GitToolStatus, HEALTH_SCHEMA_VERSION, HealthResponse};
pub use identity::{
    AnnotationTargetKind, LocalItemKind, ProviderKind, RemoteDirection, TrustState,
};
pub use launcher::LauncherSettings;
pub use onboard::{InitPreview, PublishPreview};
pub use push_preview::PushPreview;
pub use report::{RepoActivitySummary, WeeklyActivityReport};
pub use search::{SearchMatch, SearchResults};
pub use status::{CheckoutDetail, CheckoutStatus, CommitSummary, RemoteEntry, StatusFileEntry};

#[cfg(all(test, feature = "ts-bindings"))]
mod ts_binding_tests {
    use super::*;
    use std::path::PathBuf;
    use ts_rs::TS;

    fn bindings_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("apps")
            .join("desktop")
            .join("src")
            .join("lib")
            .join("bindings")
    }

    fn normalize_newlines(input: &str) -> String {
        input.replace("\r\n", "\n")
    }

    fn assert_binding_matches<T: TS + 'static>(file_name: &str) {
        let path = bindings_dir().join(file_name);
        let cfg = ts_rs::Config::default();
        let generated =
            normalize_newlines(&T::export_to_string(&cfg).expect("generate TS binding"));
        if std::env::var_os("SPIDERGIT_UPDATE_BINDINGS").is_some() {
            std::fs::create_dir_all(bindings_dir()).expect("create bindings dir");
            std::fs::write(&path, &generated).expect("write TS binding");
            return;
        }
        let committed = std::fs::read_to_string(&path).unwrap_or_else(|_| {
            panic!(
                "Missing generated TS binding file: {}. Run with SPIDERGIT_UPDATE_BINDINGS=1 cargo test -p spidergit-domain --features ts-bindings",
                file_name
            )
        });
        assert_eq!(
            normalize_newlines(&committed),
            generated,
            "TypeScript binding drift detected in {file_name}. Regenerate with SPIDERGIT_UPDATE_BINDINGS=1 cargo test -p spidergit-domain --features ts-bindings"
        );
    }

    #[test]
    fn ts_bindings_match_committed_files() {
        assert_binding_matches::<IpcErrorCode>("IpcErrorCode.ts");
        assert_binding_matches::<IpcError>("IpcError.ts");
        assert_binding_matches::<GitToolStatus>("GitToolStatus.ts");
        assert_binding_matches::<HealthResponse>("HealthResponse.ts");
        assert_binding_matches::<LocalItemKind>("LocalItemKind.ts");
        assert_binding_matches::<ManifestKind>("ManifestKind.ts");
        assert_binding_matches::<DiscoveredEntry>("DiscoveredEntry.ts");
        assert_binding_matches::<DiscoveryIssue>("DiscoveryIssue.ts");
        assert_binding_matches::<DiscoveryReport>("DiscoveryReport.ts");
        assert_binding_matches::<RemoteDirection>("RemoteDirection.ts");
        assert_binding_matches::<StatusFileEntry>("StatusFileEntry.ts");
        assert_binding_matches::<CheckoutStatus>("CheckoutStatus.ts");
        assert_binding_matches::<CommitSummary>("CommitSummary.ts");
        assert_binding_matches::<RemoteEntry>("RemoteEntry.ts");
        assert_binding_matches::<CheckoutDetail>("CheckoutDetail.ts");
        assert_binding_matches::<TrustState>("TrustState.ts");
        assert_binding_matches::<ProviderKind>("ProviderKind.ts");
        assert_binding_matches::<WorkspaceSummary>("WorkspaceSummary.ts");
        assert_binding_matches::<ProjectSummary>("ProjectSummary.ts");
        assert_binding_matches::<TagSummary>("TagSummary.ts");
        assert_binding_matches::<ActionJournalItem>("ActionJournalItem.ts");
        assert_binding_matches::<BranchSummary>("BranchSummary.ts");
        assert_binding_matches::<StashSummary>("StashSummary.ts");
        assert_binding_matches::<CheckoutRefs>("CheckoutRefs.ts");
        assert_binding_matches::<SavedViewSummary>("SavedViewSummary.ts");
        assert_binding_matches::<ProviderRepoItem>("ProviderRepoItem.ts");
        assert_binding_matches::<DiffOutput>("DiffOutput.ts");
        assert_binding_matches::<ProviderAccountSummary>("ProviderAccountSummary.ts");
        assert_binding_matches::<ProviderAccountIdentity>("ProviderAccountIdentity.ts");
        assert_binding_matches::<RootSummary>("RootSummary.ts");
        assert_binding_matches::<InventoryRow>("InventoryRow.ts");
        assert_binding_matches::<DashboardSnapshot>("DashboardSnapshot.ts");
        assert_binding_matches::<RepoActivitySummary>("RepoActivitySummary.ts");
        assert_binding_matches::<WeeklyActivityReport>("WeeklyActivityReport.ts");
        assert_binding_matches::<CommitPreview>("CommitPreview.ts");
        assert_binding_matches::<ClonePreview>("ClonePreview.ts");
        assert_binding_matches::<CloneCandidate>("CloneCandidate.ts");
        assert_binding_matches::<ClonePreviewRow>("ClonePreviewRow.ts");
        assert_binding_matches::<CloneRowState>("CloneRowState.ts");
        assert_binding_matches::<CloneRowAction>("CloneRowAction.ts");
        assert_binding_matches::<BulkOperationKind>("BulkOperationKind.ts");
        assert_binding_matches::<BulkRowDisposition>("BulkRowDisposition.ts");
        assert_binding_matches::<BulkPreviewRow>("BulkPreviewRow.ts");
        assert_binding_matches::<BatchItemResult>("BatchItemResult.ts");
        assert_binding_matches::<BatchExecutionReport>("BatchExecutionReport.ts");
        assert_binding_matches::<BatchProgress>("BatchProgress.ts");
        assert_binding_matches::<BulkMetadataPatch>("BulkMetadataPatch.ts");
        assert_binding_matches::<SearchMatch>("SearchMatch.ts");
        assert_binding_matches::<SearchResults>("SearchResults.ts");
        assert_binding_matches::<LauncherSettings>("LauncherSettings.ts");
        assert_binding_matches::<BackgroundSource>("BackgroundSource.ts");
        assert_binding_matches::<AppearanceBackground>("AppearanceBackground.ts");
        assert_binding_matches::<InitPreview>("InitPreview.ts");
        assert_binding_matches::<PublishPreview>("PublishPreview.ts");
        assert_binding_matches::<PushPreview>("PushPreview.ts");
    }
}
