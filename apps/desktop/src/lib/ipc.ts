import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { ActionJournalItem } from "./bindings/ActionJournalItem";
import type { CheckoutRefs } from "./bindings/CheckoutRefs";
import type { DiffOutput } from "./bindings/DiffOutput";
import type { ProviderRepoItem } from "./bindings/ProviderRepoItem";
import type { BatchExecutionReport } from "./bindings/BatchExecutionReport";
import type { BatchProgress } from "./bindings/BatchProgress";
import type { BulkMetadataPatch } from "./bindings/BulkMetadataPatch";
import type { PushPreview } from "./bindings/PushPreview";
import type { ProviderAccountIdentity } from "./bindings/ProviderAccountIdentity";
import type { CloneCandidate } from "./bindings/CloneCandidate";
import type { ClonePreview } from "./bindings/ClonePreview";
import type { BulkOperationKind } from "./bindings/BulkOperationKind";
import type { BulkPreviewRow } from "./bindings/BulkPreviewRow";
import type { CheckoutDetail } from "./bindings/CheckoutDetail";
import type { CommitPreview } from "./bindings/CommitPreview";
import type { DashboardSnapshot } from "./bindings/DashboardSnapshot";
import type { HealthResponse } from "./bindings/HealthResponse";
import type { IpcError } from "./bindings/IpcError";
import type { IpcErrorCode } from "./bindings/IpcErrorCode";
import type { InitPreview } from "./bindings/InitPreview";
import type { PublishPreview } from "./bindings/PublishPreview";
import type { LauncherSettings } from "./bindings/LauncherSettings";
import type { AppearanceBackground } from "./bindings/AppearanceBackground";
import type { BackgroundSource } from "./bindings/BackgroundSource";
import type { ManifestKind } from "./bindings/ManifestKind";
import type { SearchMatch } from "./bindings/SearchMatch";
import type { SearchResults } from "./bindings/SearchResults";
import type { WeeklyActivityReport } from "./bindings/WeeklyActivityReport";

export type { BatchExecutionReport } from "./bindings/BatchExecutionReport";
export type { BatchProgress } from "./bindings/BatchProgress";
export type { BulkMetadataPatch } from "./bindings/BulkMetadataPatch";
export type { PushPreview } from "./bindings/PushPreview";
export type { BatchItemResult } from "./bindings/BatchItemResult";
export type { BulkOperationKind } from "./bindings/BulkOperationKind";
export type { BulkPreviewRow } from "./bindings/BulkPreviewRow";
export type { BulkRowDisposition } from "./bindings/BulkRowDisposition";
export type { CheckoutDetail } from "./bindings/CheckoutDetail";
export type { CommitPreview } from "./bindings/CommitPreview";
export type { CheckoutStatus } from "./bindings/CheckoutStatus";
export type { CommitSummary } from "./bindings/CommitSummary";
export type { DashboardSnapshot } from "./bindings/DashboardSnapshot";
export type { GitToolStatus } from "./bindings/GitToolStatus";
export type { HealthResponse } from "./bindings/HealthResponse";
export type { InventoryRow } from "./bindings/InventoryRow";
export type { IpcError } from "./bindings/IpcError";
export type { IpcErrorCode } from "./bindings/IpcErrorCode";
export type { InitPreview } from "./bindings/InitPreview";
export type { PublishPreview } from "./bindings/PublishPreview";
export type { LauncherSettings } from "./bindings/LauncherSettings";
export type { AppearanceBackground } from "./bindings/AppearanceBackground";
export type { BackgroundSource } from "./bindings/BackgroundSource";
export type { ManifestKind } from "./bindings/ManifestKind";
export type { ProviderAccountSummary } from "./bindings/ProviderAccountSummary";
export type { ProviderAccountIdentity } from "./bindings/ProviderAccountIdentity";
export type { CloneCandidate } from "./bindings/CloneCandidate";
export type { ClonePreview } from "./bindings/ClonePreview";
export type { ClonePreviewRow } from "./bindings/ClonePreviewRow";
export type { CloneRowState } from "./bindings/CloneRowState";
export type { CloneRowAction } from "./bindings/CloneRowAction";
export type { ProviderKind } from "./bindings/ProviderKind";
export type { RemoteEntry } from "./bindings/RemoteEntry";
export type { RepoActivitySummary } from "./bindings/RepoActivitySummary";
export type { RootSummary } from "./bindings/RootSummary";
export type { SearchMatch } from "./bindings/SearchMatch";
export type { SearchResults } from "./bindings/SearchResults";
export type { StatusFileEntry } from "./bindings/StatusFileEntry";
export type { WeeklyActivityReport } from "./bindings/WeeklyActivityReport";
export type { ActionJournalItem } from "./bindings/ActionJournalItem";
export type { BranchSummary } from "./bindings/BranchSummary";
export type { CheckoutRefs } from "./bindings/CheckoutRefs";
export type { DiffOutput } from "./bindings/DiffOutput";
export type { ProjectSummary } from "./bindings/ProjectSummary";
export type { ProviderRepoItem } from "./bindings/ProviderRepoItem";
export type { SavedViewSummary } from "./bindings/SavedViewSummary";
export type { StashSummary } from "./bindings/StashSummary";
export type { TagSummary } from "./bindings/TagSummary";
export type { WorkspaceSummary } from "./bindings/WorkspaceSummary";

export const HEALTH_SCHEMA_VERSION = 1 as const;

export type RawInvoker = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

const VALID_ERROR_CODES: ReadonlySet<string> = new Set<IpcErrorCode>([
  "denied",
  "missing",
  "corrupt",
  "unavailable",
  "timeout",
  "cancelled",
  "invalid_input",
  "authentication",
  "rate_limit",
  "stale_review",
  "internal",
]);

export class SpiderGitIpcError extends Error {
  readonly ipcError: IpcError;

  constructor(ipcError: IpcError) {
    super(ipcError.safeMessage);
    this.name = "SpiderGitIpcError";
    this.ipcError = ipcError;
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isNonEmptyString(value: unknown): value is string {
  return typeof value === "string" && value.trim().length > 0;
}

function isNullableString(value: unknown): value is string | null {
  return value === null || typeof value === "string";
}

function sanitizeSafeMessage(raw: string): string {
  const firstLine = raw.split(/\r?\n/, 1)[0] ?? "";
  if (/[A-Za-z]:\\|\/Users\/|\/home\/|\\\\/.test(firstLine)) {
    return "An unexpected native error occurred.";
  }
  const trimmed = firstLine.trim();
  return trimmed.length > 0 ? trimmed.slice(0, 240) : "An unexpected native error occurred.";
}

export function normalizeIpcError(input: unknown): IpcError {
  if (input instanceof SpiderGitIpcError) {
    return input.ipcError;
  }

  if (isRecord(input)) {
    const code =
      typeof input.code === "string" && VALID_ERROR_CODES.has(input.code)
        ? (input.code as IpcErrorCode)
        : "internal";
    const safeMessage = isNonEmptyString(input.safeMessage)
      ? sanitizeSafeMessage(input.safeMessage)
      : "An unexpected native error occurred.";
    const retryable = typeof input.retryable === "boolean" ? input.retryable : false;
    const diagnosticId = isNonEmptyString(input.diagnosticId) ? input.diagnosticId : undefined;

    return diagnosticId !== undefined
      ? { code, safeMessage, retryable, diagnosticId }
      : { code, safeMessage, retryable };
  }

  return {
    code: "internal",
    safeMessage: "Unable to communicate with the native desktop service.",
    retryable: true,
  };
}

function assertValidHealthResponse(payload: unknown): HealthResponse {
  if (
    !isRecord(payload) ||
    payload.schemaVersion !== HEALTH_SCHEMA_VERSION ||
    !isNonEmptyString(payload.appVersion) ||
    !isNonEmptyString(payload.platform) ||
    !isNonEmptyString(payload.checkedAt) ||
    !isRecord(payload.git)
  ) {
    throw new SpiderGitIpcError({
      code: "corrupt",
      safeMessage: "Received an incompatible health payload from the native host.",
      retryable: true,
    });
  }

  const git = payload.git;
  if (
    typeof git.available !== "boolean" ||
    !isNullableString(git.version) ||
    !isNullableString(git.diagnostic) ||
    (git.available && !isNonEmptyString(git.version)) ||
    (!git.available && !isNonEmptyString(git.diagnostic))
  ) {
    throw new SpiderGitIpcError({
      code: "corrupt",
      safeMessage: "Received an invalid Git diagnostic payload from the native host.",
      retryable: true,
    });
  }

  return {
    schemaVersion: payload.schemaVersion,
    appVersion: payload.appVersion,
    platform: payload.platform,
    git: {
      available: git.available,
      version: git.version,
      diagnostic: git.diagnostic,
    },
    checkedAt: payload.checkedAt,
  };
}

async function defaultInvoke(command: string, args?: Record<string, unknown>): Promise<unknown> {
  return invoke(command, args);
}

export async function checkHealth(rawInvoke: RawInvoker = defaultInvoke): Promise<HealthResponse> {
  let payload: unknown;
  try {
    payload = await rawInvoke("health");
  } catch (error) {
    throw new SpiderGitIpcError(normalizeIpcError(error));
  }

  return assertValidHealthResponse(payload);
}

async function invokeTyped<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return (await defaultInvoke(command, args)) as T;
  } catch (error) {
    throw new SpiderGitIpcError(normalizeIpcError(error));
  }
}

/**
 * Ask the desktop runtime for a blurred OS backdrop behind the window (Windows 11 acrylic, mica as
 * the fallback), or to clear it. Resolves to the material the OS actually applied, or "none" when
 * the runtime cannot do an OS backdrop at all, so the UI can say which one it got.
 */
export function setWindowBackdrop(material: "acrylic" | "clear" | "none"): Promise<string> {
  return invokeTyped<string>("set_window_backdrop", { material });
}

/**
 * Paint the native caption bar in the app's own colours. Resolves true when Windows accepted the
 * colours; false means this build ignores caption colouring and the caption keeps system colours.
 */
export function setWindowCaption(base: string, text: string, dark: boolean): Promise<boolean> {
  return invokeTyped<boolean>("set_window_caption", { base, text, dark });
}

export function getDashboardSnapshot(): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("get_dashboard_snapshot");
}

export function registerAndScanRoot(path: string, depth: number): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("register_and_scan_root", { path, depth });
}

export function detachRoot(rootId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("detach_root", { rootId });
}

export function trustItemAndScan(itemId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("trust_item_and_scan", { itemId });
}

export function trustRootAndScan(rootId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("trust_root_and_scan", { rootId });
}

export function refreshAllCheckouts(): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("refresh_all_checkouts");
}

/** Cancels an in-flight batch job by its well-known id ("refresh_all" or "fetch_all"), or a
 * single-item mutation by its checkout id. Returns false if the job already finished or the id
 * is unknown. */
export function cancelJob(jobId: string): Promise<boolean> {
  return invokeTyped<boolean>("cancel_job", { jobId });
}

export function createWorkspace(label: string, identityRef?: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("create_workspace", {
    label,
    identityRef: identityRef ?? null,
  });
}

export function switchWorkspace(workspaceId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("switch_workspace", { workspaceId });
}

export function updateWorkspace(
  workspaceId: string,
  label: string,
  identityRef?: string,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("update_workspace", {
    workspaceId,
    label,
    identityRef: identityRef ?? null,
  });
}

export function deleteWorkspace(workspaceId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("delete_workspace", { workspaceId });
}

export function moveRootToWorkspace(
  rootId: string,
  targetWorkspaceId: string,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("move_root_to_workspace", {
    rootId,
    targetWorkspaceId,
  });
}

export function createProject(label: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("create_project", { label });
}

export function renameProject(projectId: string, newLabel: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("rename_project", { projectId, newLabel });
}

export function setProjectArchived(
  projectId: string,
  archived: boolean,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("set_project_archived", { projectId, archived });
}

export function deleteProject(projectId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("delete_project", { projectId });
}

export function assignItemToProject(
  itemId: string,
  projectId: string | null,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("assign_item_to_project", { itemId, projectId });
}

export function createTag(label: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("create_tag", { label });
}

export function deleteTag(tagId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("delete_tag", { tagId });
}

export function toggleItemTag(
  itemId: string,
  tagId: string,
  assigned: boolean,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("toggle_item_tag", { itemId, tagId, assigned });
}

export function listRecentActions(limit = 50): Promise<ActionJournalItem[]> {
  return invokeTyped<ActionJournalItem[]>("list_recent_actions", { limit });
}

export function backupCatalog(destPath: string): Promise<string> {
  return invokeTyped<string>("backup_catalog", { destPath });
}

export function exportCatalogMetadata(destPath: string): Promise<string> {
  return invokeTyped<string>("export_catalog_metadata", { destPath });
}

export function clearDisposableCaches(): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("clear_disposable_caches");
}

export function listCheckoutRefs(itemId: string): Promise<CheckoutRefs> {
  return invokeTyped<CheckoutRefs>("list_checkout_refs", { itemId });
}

export function switchBranch(itemId: string, branchName: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("switch_branch", { itemId, branchName });
}

export function createBranch(itemId: string, branchName: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("create_branch", { itemId, branchName });
}

export function createStash(itemId: string, message?: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("create_stash", { itemId, message: message ?? null });
}

export function applyStash(
  itemId: string,
  stashRef: string,
  pop: boolean,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("apply_stash", { itemId, stashRef, pop });
}

export function getFileDiff(itemId: string, path: string): Promise<DiffOutput> {
  return invokeTyped<DiffOutput>("get_file_diff", { itemId, path });
}

export function discardFileChanges(itemId: string, path: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("discard_file_changes", { itemId, path });
}

export function getCommitDiff(itemId: string, oid: string): Promise<DiffOutput> {
  return invokeTyped<DiffOutput>("get_commit_diff", { itemId, oid });
}

export function deleteBranch(itemId: string, branchName: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("delete_branch", { itemId, branchName });
}

export function dropStash(itemId: string, stashRef: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("drop_stash", { itemId, stashRef });
}

export function addRemote(itemId: string, name: string, url: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("add_remote", { itemId, name, url });
}

export function removeRemote(itemId: string, name: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("remove_remote", { itemId, name });
}

export function createSavedView(
  label: string,
  filterJson: string,
  sortJson: string,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("create_saved_view", { label, filterJson, sortJson });
}

export function deleteSavedView(viewId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("delete_saved_view", { viewId });
}

export function verifyCatalogBackup(backupPath: string): Promise<string> {
  return invokeTyped<string>("verify_catalog_backup", { backupPath });
}

export function importCatalogMetadataPreview(exportPath: string): Promise<string> {
  return invokeTyped<string>("import_catalog_metadata_preview", { exportPath });
}

export function rescanWorkspaceRoots(): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("rescan_workspace_roots");
}

export function listProviderAccountRepos(accountId: string): Promise<ProviderRepoItem[]> {
  return invokeTyped<ProviderRepoItem[]>("list_provider_account_repos", { accountId });
}

export function connectProviderAccount(
  provider: "github" | "gitlab",
  instanceUrl: string,
  label: string,
  token: string,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("connect_provider_account", {
    provider,
    instanceUrl,
    label,
    token,
  });
}

/** Who the connected account is: handle, display name and avatar as a data URL. */
export function getProviderAccountIdentity(accountId: string): Promise<ProviderAccountIdentity> {
  return invokeTyped<ProviderAccountIdentity>("get_provider_account_identity", { accountId });
}

export function disconnectProviderAccount(accountId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("disconnect_provider_account", { accountId });
}

export function saveItemAnnotation(
  itemId: string,
  note: string,
  pinned: boolean,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("save_item_annotation", { itemId, note, pinned });
}

export function fetchItem(itemId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("fetch_item", { itemId });
}

export function fetchAllCheckouts(): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("fetch_all_checkouts");
}

/** Clones `sourceUrl` into a new folder named `folderName` under the registered root `rootId`.
 * Called from `ClonePickerModal` (the "Clone…" toolbar button). */
/** Where a batch of repositories would land, and what the default choice does with each. Writes nothing. */
export function previewRepoClone(
  rootId: string,
  candidates: CloneCandidate[],
): Promise<ClonePreview> {
  return invokeTyped<ClonePreview>("preview_repo_clone", { rootId, candidates });
}

export function cloneRepository(
  rootId: string,
  folderName: string,
  sourceUrl: string,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("clone_repository", { rootId, folderName, sourceUrl });
}

/** Converts a registered plain folder into a Git checkout in place (git init if needed, a
 * manifest-appropriate .gitignore if missing, reclassified under the same catalog id). Commit
 * normally afterward via `previewCommit`/`confirmCommit`, then call `publishRepository`. */
export function initializePlainFolder(
  itemId: string,
  manifest: ManifestKind,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("initialize_plain_folder", { itemId, manifest });
}

/** Read-only preview of what initializing this folder would do: the branch, whether a `.gitignore`
 * would be written or kept (and which template lines an existing one is missing), and the files
 * that would make up the first commit. Writes nothing and runs no Git. */
export function previewInitializePlainFolder(
  itemId: string,
  manifest: ManifestKind,
): Promise<InitPreview> {
  return invokeTyped<InitPreview>("preview_initialize_plain_folder", { itemId, manifest });
}

/** Read-only preview of a publish: the private repository it would create, on which account, from
 * what first commit, and what would stop it right now. Creates nothing and contacts no provider. */
export function previewPublish(
  itemId: string,
  accountId: string,
  ownerId: string,
  repoSlug: string,
  manifest: ManifestKind,
): Promise<PublishPreview> {
  return invokeTyped<PublishPreview>("preview_publish", {
    itemId,
    accountId,
    ownerId,
    repoSlug,
    manifest,
  });
}

/** Publishes an already-committed checkout as a new private repository on `accountId`'s
 * provider, adds the remote, and pushes. Called from `PublishFormModal` (the "Publish…" button
 * in the inspector) — fails with a clear message if the checkout has no commits yet, since this
 * reuses an existing reviewed commit rather than creating one. */
export function publishRepository(
  itemId: string,
  accountId: string,
  ownerId: string,
  repoSlug: string,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("publish_repository", {
    itemId,
    accountId,
    ownerId,
    repoSlug,
  });
}

/** Read-only, frozen preview for a bulk operation over `itemIds` — touches no Git state. */
export function previewBatch(
  op: BulkOperationKind,
  itemIds: string[],
  metadata?: BulkMetadataPatch,
): Promise<BulkPreviewRow[]> {
  return invokeTyped<BulkPreviewRow[]>("preview_batch", {
    op,
    itemIds,
    metadata: metadata ?? null,
  });
}

/** Executes `op` against exactly `itemIds` — the frozen eligible set from a prior
 * `previewBatch` call, not re-derived from current filters. Returns a final summary, not a
 * live progress stream. `clone` and `metadata_assign` are rejected — see the Rust doc comment
 * on `execute_batch_operation` for why. */
export function executeBatchOperation(
  op: BulkOperationKind,
  itemIds: string[],
  metadata?: BulkMetadataPatch,
): Promise<BatchExecutionReport> {
  return invokeTyped<BatchExecutionReport>("execute_batch_operation", {
    op,
    itemIds,
    metadata: metadata ?? null,
  });
}

/** Where the running batch has got to. Polled by the batch bar while `executeBatchOperation` is in
 * flight; returns the idle snapshot (finished, zero counts) when nothing is running. */
export function getBatchProgress(): Promise<BatchProgress> {
  return invokeTyped<BatchProgress>("get_batch_progress", {});
}

/** Reviews a proposed commit: rejects already-staged content outside the selection and
 * partially-staged selected files, then returns a short-lived, single-use `reviewId` that
 * `confirmCommit` must present. Nothing is staged or committed by this call. */
export function previewCommit(
  itemId: string,
  paths: string[],
  message: string,
): Promise<CommitPreview> {
  return invokeTyped<CommitPreview>("preview_commit", { itemId, paths, message });
}

/** Stages and commits exactly what a prior `previewCommit` reviewed. Fails with a `staleReview`
 * error if HEAD, the index, or the message changed since that review. */
export function confirmCommit(
  itemId: string,
  reviewId: string,
  paths: string[],
  message: string,
): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("confirm_commit", { itemId, reviewId, paths, message });
}

export function pullFastForward(itemId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("pull_fast_forward", { itemId });
}

/** What a push would send. Nothing leaves the machine until `pushCurrentBranch` presents the
 * review id this returns. */
export function previewPush(itemId: string): Promise<PushPreview> {
  return invokeTyped<PushPreview>("preview_push", { itemId });
}

/** Pushes exactly what a prior `previewPush` showed. Fails with a `staleReview` error if HEAD or
 * the remote moved since that review. */
export function pushCurrentBranch(itemId: string, reviewId: string): Promise<DashboardSnapshot> {
  return invokeTyped<DashboardSnapshot>("push_current_branch", { itemId, reviewId });
}

export function getCheckoutDetail(itemId: string): Promise<CheckoutDetail> {
  return invokeTyped<CheckoutDetail>("get_checkout_detail", { itemId });
}

/** Rolling 7-day weekly activity report (distinct commit OIDs deduped across clones, 30-day
 * inactive flag, versioned, PII-free), computed in Rust from each trusted checkout's real commit
 * log — not a client-side approximation. */
export function getWeeklyActivityReport(): Promise<WeeklyActivityReport> {
  return invokeTyped<WeeklyActivityReport>("get_weekly_activity_report");
}

/** Searches every trusted checkout in the current workspace for `query` via a trusted `rg`
 * resolved from PATH. Nothing is persisted; results exist only for this call. Fails with an
 * `unavailable` IpcError if ripgrep isn't installed — every other feature stays unaffected. */
export function searchCode(query: string, regexMode: boolean): Promise<SearchResults> {
  return invokeTyped<SearchResults>("search_code", { query, regexMode });
}

/** One checkout's matches, pushed on the `search://checkout` event while a search is running. */
export interface SearchCheckoutEvent {
  readonly query: string;
  readonly checkoutLabel: string;
  readonly matches: SearchMatch[];
  readonly searchedCheckouts: number;
}

/** Same search as `searchCode`, but each checkout's matches arrive on `search://checkout` as that
 * checkout finishes. The promise still resolves with the complete result at the end. */
export function searchStream(query: string, regexMode: boolean): Promise<SearchResults> {
  return invokeTyped<SearchResults>("search_stream", { query, regexMode });
}

/** Subscribes to the per-checkout results a running search pushes. Resolves with the unsubscribe
 * function; the caller must call it when the view goes away. */
export function onSearchCheckout(
  handler: (payload: SearchCheckoutEvent) => void,
): Promise<() => void> {
  return listen<SearchCheckoutEvent>("search://checkout", (event) => handler(event.payload));
}

export interface SyncProgressEvent {
  readonly itemId: string;
  readonly state: "checking" | "done" | "error";
  readonly checkedAt: string | null;
  readonly completed: number;
  readonly total: number;
}

/** Subscribes to live per-repository check progress emitted during refresh/fetch/trust scans. */
export function onSyncProgress(handler: (payload: SyncProgressEvent) => void): Promise<() => void> {
  try {
    return listen<SyncProgressEvent>("sync://progress", (event) => handler(event.payload)).catch(
      () => () => {},
    );
  } catch {
    return Promise.resolve(() => {});
  }
}

export type LocalLauncher = "vscode" | "terminal" | "explorer" | "remote";

export function openInLauncher(itemId: string, launcher: LocalLauncher): Promise<void> {
  return invokeTyped<void>("open_in_launcher", { itemId, launcher });
}

/** Opens one search result at its file and line with the configured open-at-line template. The
 * relative path is validated in the backend to stay inside its checkout before anything runs. */
export function openSearchResult(
  checkoutId: string,
  path: string,
  lineNumber: number,
): Promise<void> {
  return invokeTyped<void>("open_search_result", { itemId: checkoutId, path, lineNumber });
}

/** Reads the currently configured (or default, if never customized) IDE/terminal/explorer
 * launcher command templates — e.g. `code.cmd {path}` or `cursor --new-window {path}`. */
export function getLauncherSettings(): Promise<LauncherSettings> {
  return invokeTyped<LauncherSettings>("get_launcher_settings");
}

/** Validates and persists all four launcher command templates. The whole update is rejected if
 * any one template is empty, unparsable, missing the required `{path}` placeholder, or — for the
 * open-at-line template — missing `{file}` or `{line}`. */
export function saveLauncherSettings(
  ideTemplate: string,
  terminalTemplate: string,
  explorerTemplate: string,
  ideGotoTemplate: string,
): Promise<LauncherSettings> {
  return invokeTyped<LauncherSettings>("save_launcher_settings", {
    ideTemplate,
    terminalTemplate,
    explorerTemplate,
    ideGotoTemplate,
  });
}

export async function pickFolder(): Promise<string | null> {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Select Project Root Folder",
    });
    return typeof selected === "string" ? selected : null;
  } catch {
    return null;
  }
}

export async function pickSaveFile(
  title: string,
  defaultPath: string,
  extension: string,
): Promise<string | null> {
  try {
    const selected = await save({
      title,
      defaultPath,
      filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
    });
    return typeof selected === "string" ? selected : null;
  } catch {
    return null;
  }
}

export async function pickOpenFile(title: string, extension: string): Promise<string | null> {
  try {
    const selected = await open({
      directory: false,
      multiple: false,
      title,
      filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
    });
    return typeof selected === "string" ? selected : null;
  } catch {
    return null;
  }
}

/** Why Windows may be withholding the blur behind the window. */
export interface DesktopEffects {
  transparencyEnabled: boolean;
  remoteSession: boolean;
  batterySaver: boolean;
  compositionEnabled: boolean;
}

export function getDesktopEffects(): Promise<DesktopEffects> {
  return invokeTyped<DesktopEffects>("desktop_effects_state");
}

/** The device-wide backdrop choice, resolved against what is actually on disk. */
export function getAppearanceBackground(): Promise<AppearanceBackground> {
  return invokeTyped<AppearanceBackground>("get_appearance_background");
}

/** Persists the source, and the picture path when one is given (empty string = use the shipped
 * default, omitted = keep whatever was stored). */
export function saveAppearanceBackground(
  source: BackgroundSource,
  imagePath?: string | null,
): Promise<AppearanceBackground> {
  return invokeTyped<AppearanceBackground>("save_appearance_background", {
    source,
    imagePath: imagePath ?? null,
  });
}

/** The chosen picture as a data URL, or null when there is nothing to paint. */
export function getBackgroundImage(): Promise<string | null> {
  return invokeTyped<string | null>("get_background_image");
}

export async function pickImageFile(): Promise<string | null> {
  try {
    const selected = await open({
      directory: false,
      multiple: false,
      title: "Choose a background image",
      filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp", "bmp", "gif"] }],
    });
    return typeof selected === "string" ? selected : null;
  } catch {
    return null;
  }
}

/// A GitHub account resolved by username, with no token involved.
export interface GithubPublicAccount {
  login: string;
  displayName: string;
  avatarUrl: string | null;
}

/// One public repository row.
export interface GithubPublicRepo {
  externalId: string;
  fullPath: string;
  name: string;
  owner: string;
  visibility: string;
  sizeKb: number;
  updatedAt: string | null;
  defaultBranch: string | null;
  webUrl: string;
  httpsCloneUrl: string;
}

export interface GithubPublicRepoPage {
  repos: GithubPublicRepo[];
  nextCursor: string | null;
  complete: boolean;
}

export function probeGithubPublic(username: string): Promise<GithubPublicAccount> {
  return invokeTyped<GithubPublicAccount>("probe_github_public", { username });
}

export function listGithubPublicRepos(
  username: string,
  cursor: string | null,
): Promise<GithubPublicRepoPage> {
  return invokeTyped<GithubPublicRepoPage>("list_github_public_repos", { username, cursor });
}

export function getGithubPublicAvatar(username: string): Promise<string | null> {
  return invokeTyped<string | null>("get_github_public_avatar", { username });
}
