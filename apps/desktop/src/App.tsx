import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  QueryClient,
  QueryClientProvider,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import {
  Activity,
  ArrowDown,
  ArrowLeftRight,
  ArrowUp,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Cloud,
  CloudOff,
  Code2,
  Copy,
  Cpu,
  Download,
  Eye,
  EyeOff,
  Folder,
  FolderGit2,
  FolderOpen,
  GitBranch,
  GitCommitHorizontal,
  Globe,
  HardDrive,
  History,
  Home,
  Layers,
  LayoutGrid,
  LayoutList,
  Monitor,
  Moon,
  Pencil,
  Pin,
  Plus,
  RefreshCw,
  Rows3,
  Save,
  Search,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Square,
  Star,
  Sun,
  Terminal,
  Trash2,
  Upload,
  X,
} from "lucide-react";
import {
  setWindowBackdrop,
  setWindowCaption,
  addRemote,
  assignItemToProject,
  cancelJob,
  checkHealth,
  cloneRepository,
  confirmCommit,
  connectProviderAccount,
  createProject,
  createSavedView,
  createTag,
  createWorkspace,
  deleteProject,
  deleteSavedView,
  deleteTag,
  deleteWorkspace,
  detachRoot,
  discardFileChanges,
  disconnectProviderAccount,
  getCommitDiff,
  getFileDiff,
  getProviderAccountIdentity,
  executeBatchOperation,
  fetchAllCheckouts,
  fetchItem,
  getAppearanceBackground,
  getDesktopEffects,
  type DesktopEffects,
  getBackgroundImage,
  getCheckoutDetail,
  getDashboardSnapshot,
  initializePlainFolder,
  moveRootToWorkspace,
  normalizeIpcError,
  onSyncProgress,
  openInLauncher,
  openSearchResult,
  pickImageFile,
  previewBatch,
  previewCommit,
  publishRepository,
  pullFastForward,
  previewPush,
  pushCurrentBranch,
  refreshAllCheckouts,
  registerAndScanRoot,
  removeRemote,
  renameProject,
  rescanWorkspaceRoots,
  saveAppearanceBackground,
  saveItemAnnotation,
  setProjectArchived,
  switchWorkspace,
  toggleItemTag,
  trustItemAndScan,
  trustRootAndScan,
  updateWorkspace,
  type AppearanceBackground,
  type BackgroundSource,
  type BatchExecutionReport,
  type BulkOperationKind,
  type BulkPreviewRow,
  type CheckoutDetail,
  type DashboardSnapshot,
  type DiffOutput,
  type HealthResponse,
  type InventoryRow,
  type IpcError,
  type LocalLauncher,
  type ManifestKind,
  type SyncProgressEvent,
} from "./lib/ipc.ts";
import { useDashboardStore } from "./lib/store.ts";
import { WorkspacesView } from "./features/workspaces/WorkspacesView.tsx";
import { DataRecoveryPanel } from "./features/settings/DataRecoveryPanel.tsx";
import { BranchesStashesPanel } from "./features/inspector/BranchesStashesPanel.tsx";
import { StripVariantProbe, stripVariant } from "./features/dashboard/StripVariants.tsx";
import { applyTheme, captionBaseColor, captionTextColor, getTheme } from "./lib/themes.ts";
import { ThemePicker } from "./features/settings/ThemePicker.tsx";
import { GlassControls } from "./features/settings/GlassControls.tsx";
import { applyGlass, loadGlass } from "./lib/glass.ts";
import { DEFAULT_BACKGROUND_IMAGE } from "./lib/background.ts";
import { RootPicker } from "./features/roots/RootPicker.tsx";
import { LauncherSettingsPanel } from "./features/settings/LauncherSettingsPanel.tsx";
import { ActivityView } from "./features/activity/ActivityView.tsx";
import { SearchView } from "./features/search/SearchView.tsx";
import { QuickSwitcher } from "./features/switcher/QuickSwitcher.tsx";
import { ClonePickerModal } from "./features/clone/ClonePickerModal.tsx";
import type { ProviderAccountIdentity } from "./lib/ipc";
import { GithubPublicPanel } from "./features/providers/GithubPublicPanel";
import { ProviderAccountRow } from "./features/providers/ProviderAccountRow";
import { ProviderReposPanel } from "./features/providers/ProviderReposPanel";
import { BackgroundControls } from "./features/settings/BackgroundControls.tsx";
import { BackgroundLayer } from "./features/shell/BackgroundLayer.tsx";
import { PublishFormModal } from "./features/publish/PublishFormModal.tsx";
import { BatchActionBar } from "./features/batch/BatchActionBar.tsx";
import { CommitReviewPanel } from "./features/commit/CommitReviewPanel.tsx";
import { PushReviewPanel } from "./features/push/PushReviewPanel.tsx";
import type { BulkMetadataPatch, PushPreview } from "./lib/ipc.ts";
import "./App.css";

/** A commit failure in the words a person can act on, instead of an error code. */
function commitErrorMessage(err: unknown): string {
  const { code, safeMessage } = normalizeIpcError(err);
  const detail = safeMessage.trim();
  switch (code) {
    case "stale_review":
      return "The files changed since you reviewed them, so nothing was committed. Review them again and confirm.";
    case "timeout":
      return "Git took too long, so the commit was not made. Try again.";
    case "unavailable":
      return "Git is not available right now, so nothing was committed.";
    case "cancelled":
      return "The commit was cancelled. Nothing was committed.";
    default:
      return detail.length > 0
        ? `The commit failed: ${detail}`
        : "The commit failed. Nothing was committed.";
  }
}

export interface AppProps {
  readonly healthLoader?: () => Promise<HealthResponse>;
  readonly snapshotLoader?: () => Promise<DashboardSnapshot>;
  readonly detailLoader?: (itemId: string) => Promise<CheckoutDetail>;
}

type HealthState =
  | { readonly kind: "loading" }
  | { readonly kind: "ready"; readonly data: HealthResponse }
  | { readonly kind: "error"; readonly error: IpcError };

/**
 * True only for a value shaped like a dashboard snapshot. Mutations are not all snapshots: the
 * appearance and background ones return their own records, and writing those into the snapshot
 * cache left the dashboard without `roots`, which threw on the next render and blanked the window.
 */
function isDashboardSnapshot(value: unknown): value is DashboardSnapshot {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Partial<DashboardSnapshot>;
  return Array.isArray(candidate.roots) && Array.isArray(candidate.rows);
}

const EMPTY_SNAPSHOT: DashboardSnapshot = {
  activeWorkspaceId: "",
  workspaces: [],
  projects: [],
  tags: [],
  savedViews: [],
  accounts: [],
  roots: [],
  rows: [],
  totalCheckouts: 0,
  needsAttentionCount: 0,
  plainFoldersCount: 0,
};

/** The Rhiza mark, taken verbatim from the supplied 32px SVG (three roots below 32px). */
function RhizaMark({ size = 16 }: { readonly size?: number }) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 512 512"
      width={size}
      height={size}
      aria-hidden="true"
      focusable="false"
    >
      <rect x="232" y="120" width="48" height="150" rx="24" fill="#E9EDF2" />
      <path
        d="M256 250 L168 392"
        stroke="#E9EDF2"
        strokeWidth="44"
        strokeLinecap="round"
        fill="none"
      />
      <path
        d="M256 250 L256 404"
        stroke="#E9EDF2"
        strokeWidth="44"
        strokeLinecap="round"
        fill="none"
      />
      <path
        d="M256 250 L344 392"
        stroke="#E9EDF2"
        strokeWidth="44"
        strokeLinecap="round"
        fill="none"
      />
      <circle cx="168" cy="392" r="30" fill="#B6E05B" />
      <circle cx="256" cy="404" r="30" fill="#B6E05B" />
      <circle cx="344" cy="392" r="30" fill="#B6E05B" />
    </svg>
  );
}

function parentGroupName(displayPath: string): string {
  const parts = displayPath.replace(/\\/g, "/").split("/").filter(Boolean);
  if (parts.length >= 2) {
    return parts[parts.length - 2] ?? "workspace";
  }
  return "workspace";
}

function compactPath(displayPath: string): string {
  const normalized = displayPath.replace(/\//g, "\\");
  if (normalized.length <= 36) return normalized;
  const parts = normalized.split("\\").filter(Boolean);
  if (parts.length <= 3) return normalized;
  return `${parts[0]}\\${parts[1]}\\…\\${parts[parts.length - 1]}`;
}

function formatCommitDate(epoch: number | null): string {
  if (!epoch) return "";
  const d = new Date(epoch * 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

function formatRelativeScan(scannedAt: string | null): string {
  if (!scannedAt) return "not scanned";
  if (scannedAt.startsWith("epoch:")) {
    const secs = Number(scannedAt.slice(6));
    if (Number.isFinite(secs) && secs > 0) {
      const diff = Math.max(0, Math.floor(Date.now() / 1000) - secs);
      if (diff < 60) return "just now";
      if (diff < 3600) return `${Math.floor(diff / 60)} min ago`;
      return `${Math.floor(diff / 3600)} hr ago`;
    }
  }
  return "synced";
}

function formatShortRelativeDate(epoch: number | null, scannedAt: string | null): string {
  const ts = epoch ?? (scannedAt?.startsWith("epoch:") ? Number(scannedAt.slice(6)) : null);
  if (!ts || !Number.isFinite(ts) || ts <= 0) return "recently";
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - ts);
  if (diff < 60) return "just now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  const days = Math.floor(diff / 86400);
  if (days < 7) return `${days}d ago`;
  if (days < 30) return `${Math.floor(days / 7)}w ago`;
  const d = new Date(ts * 1000);
  return d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

const GROUP_PALETTE = [
  {
    hex: "var(--sg-info)",
    text: "text-sky-600 dark:text-sky-400",
    tint: "bg-sky-500/15 text-sky-700 dark:text-sky-300 border-sky-500/30",
  },
  {
    hex: "var(--sg-ok)",
    text: "text-emerald-600 dark:text-emerald-400",
    tint: "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 border-emerald-500/30",
  },
  {
    hex: "var(--sg-tag-1)",
    text: "text-violet-600 dark:text-violet-400",
    tint: "bg-violet-500/15 text-violet-700 dark:text-violet-300 border-violet-500/30",
  },
  {
    hex: "var(--sg-warn)",
    text: "text-amber-600 dark:text-amber-400",
    tint: "bg-amber-500/15 text-amber-700 dark:text-amber-300 border-amber-500/30",
  },
  {
    hex: "var(--sg-tag-2)",
    text: "text-pink-600 dark:text-pink-400",
    tint: "bg-pink-500/15 text-pink-700 dark:text-pink-300 border-pink-500/30",
  },
  {
    hex: "var(--sg-accent-hover)",
    text: "text-teal-600 dark:text-teal-400",
    tint: "bg-teal-500/15 text-teal-700 dark:text-teal-300 border-teal-500/30",
  },
  {
    hex: "var(--sg-warn)",
    text: "text-orange-600 dark:text-orange-400",
    tint: "bg-orange-500/15 text-orange-700 dark:text-orange-300 border-orange-500/30",
  },
  {
    hex: "var(--sg-tag-1)",
    text: "text-indigo-600 dark:text-indigo-400",
    tint: "bg-indigo-500/15 text-indigo-700 dark:text-indigo-300 border-indigo-500/30",
  },
] as const;

function groupColor(groupName: string) {
  let hash = 0;
  for (let i = 0; i < groupName.length; i += 1) {
    hash = (hash * 31 + groupName.charCodeAt(i)) >>> 0;
  }
  return GROUP_PALETTE[hash % GROUP_PALETTE.length] ?? GROUP_PALETTE[0];
}

function repoMonogram(name: string): string {
  const parts = name
    .replace(/[^a-zA-Z0-9\u0600-\u06FF]+/g, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length >= 2) {
    return `${(parts[0] ?? "").slice(0, 1)}${(parts[1] ?? "").slice(0, 1)}`.toUpperCase();
  }
  return name.slice(0, 2).toUpperCase();
}

function repoHealthSegments(
  row: InventoryRow,
): Array<{ color: string; label: string; striped?: boolean }> {
  const segs: Array<{ color: string; label: string; striped?: boolean }> = [];
  const s = row.status;
  if (row.lastError || row.trust === "quarantined" || (s && s.conflicts > 0)) {
    segs.push({ color: "var(--sg-danger)", label: "attention", striped: true });
  }
  if (s && s.stashCount > 0) {
    segs.push({ color: "var(--sg-tag-1)", label: `${s.stashCount} stash` });
  }
  if (s && s.staged + s.unstaged + s.untrackedEntries > 0) {
    segs.push({
      color: "var(--sg-warn)",
      label: `${s.staged + s.unstaged + s.untrackedEntries} changed`,
    });
  }
  if (s && (s.ahead ?? 0) > 0) {
    segs.push({ color: "var(--sg-info)", label: `${s.ahead} ahead` });
  }
  if (s && (s.behind ?? 0) > 0) {
    segs.push({ color: "var(--sg-tag-1)", label: `${s.behind} behind` });
  }
  if (segs.length === 0) {
    if (row.kind === "plain_folder") {
      segs.push({ color: "var(--sg-text-faint)", label: "plain folder" });
    } else if (row.trust === "untrusted") {
      const grpCol = groupColor(parentGroupName(row.displayPath));
      segs.push({ color: grpCol.hex, label: "untrusted — click Trust & scan all" });
    } else {
      segs.push({ color: "var(--sg-ok)", label: "synced" });
    }
  }
  return segs;
}

const STRIP_CAP = 40;

type StripKey =
  | "attention"
  | "changed"
  | "stash"
  | "ahead"
  | "behind"
  | "untrusted"
  | "plain"
  | "synced";

/** Reading order for the strip: what needs a human first, the quiet majority last. */
const STRIP_ORDER: StripKey[] = [
  "attention",
  "changed",
  "stash",
  "ahead",
  "behind",
  "untrusted",
  "plain",
  "synced",
];

const STRIP_LABEL: Record<StripKey, string> = {
  attention: "Needs attention",
  changed: "Uncommitted changes",
  stash: "Stashed work",
  ahead: "Ahead of remote",
  behind: "Behind remote",
  untrusted: "Untrusted",
  plain: "Plain folder",
  synced: "In sync",
};

/**
 * The state a row contributes to the strip. Kept in the same order as `repoHealthSegments`, so the
 * first segment of a row is always the state this returns and the two colours can never disagree.
 */
function repoHealthKey(row: InventoryRow): StripKey {
  const s = row.status;
  if (row.lastError || row.trust === "quarantined" || (s && s.conflicts > 0)) return "attention";
  if (s && s.stashCount > 0) return "stash";
  if (s && s.staged + s.unstaged + s.untrackedEntries > 0) return "changed";
  if (s && (s.ahead ?? 0) > 0) return "ahead";
  if (s && (s.behind ?? 0) > 0) return "behind";
  if (row.kind === "plain_folder") return "plain";
  if (row.trust === "untrusted") return "untrusted";
  return "synced";
}

/**
 * Repository health strip: one proportional bar for the whole list, its legend with counts, and the
 * per-repo squares only once the list is narrowed down to something a person can actually scan.
 */
function RepoHealthStrip({
  rows,
  narrowed,
  selectedItemId,
  onSelect,
}: {
  rows: InventoryRow[];
  narrowed: boolean;
  selectedItemId: string | null;
  onSelect: (row: InventoryRow) => void;
}) {
  const groups = useMemo(() => {
    const counts = new Map<StripKey, number>();
    const colors = new Map<StripKey, string>();
    const striped = new Map<StripKey, boolean>();
    for (const row of rows) {
      const key = repoHealthKey(row);
      const segment = repoHealthSegments(row)[0];
      counts.set(key, (counts.get(key) ?? 0) + 1);
      if (segment && !colors.has(key)) colors.set(key, segment.color);
      if (segment?.striped) striped.set(key, true);
    }
    return STRIP_ORDER.filter((key) => (counts.get(key) ?? 0) > 0).map((key) => ({
      key,
      count: counts.get(key) ?? 0,
      color: colors.get(key) ?? "var(--sg-ok)",
      striped: striped.get(key) ?? false,
    }));
  }, [rows]);

  const showSquares = narrowed && rows.length <= STRIP_CAP;
  const compactPill = rows.length > 30;

  return (
    <section aria-label="Repository health" className="space-y-1.5">
      <div
        role="img"
        aria-label={groups.map((g) => `${STRIP_LABEL[g.key]}: ${g.count}`).join(", ")}
        className="flex h-2.5 w-full overflow-hidden rounded-full"
      >
        {groups.map((g) => (
          <span
            key={g.key}
            title={`${STRIP_LABEL[g.key]}: ${g.count}`}
            className={g.striped ? "sg-hazard-stripe" : undefined}
            style={{
              flexGrow: g.count,
              flexBasis: 0,
              minWidth: 3,
              backgroundColor: g.striped ? undefined : g.color,
            }}
          />
        ))}
      </div>
      <div className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 text-[11px]">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          {groups.map((g) => (
            <span key={g.key} className="inline-flex items-center gap-1.5 sg-text-muted">
              <span
                aria-hidden="true"
                className="h-2 w-2 rounded-sm"
                style={{ backgroundColor: g.color }}
              />
              {STRIP_LABEL[g.key]}
              <span className="font-mono-tabular sg-text-strong">{g.count}</span>
            </span>
          ))}
        </div>
        <span className="sg-text-muted">
          {narrowed ? `${rows.length} shown` : `${rows.length} repositories`}
        </span>
      </div>
      {showSquares ? (
        <div aria-label="Repository health minimap" className="flex flex-wrap items-center gap-1">
          {rows.map((row) => {
            const primary = repoHealthSegments(row)[0] ?? {
              color: "var(--sg-ok)",
              label: "synced",
            };
            const isSelected = row.id === selectedItemId;
            return (
              <button
                key={row.id}
                type="button"
                title={`${row.name} · ${row.status?.branchHead ?? row.trust} · ${primary.label}`}
                aria-label={`Jump to ${row.name} (${primary.label})`}
                onClick={() => onSelect(row)}
                style={primary.striped ? undefined : { backgroundColor: primary.color }}
                className={`${compactPill ? "h-2 w-4" : "h-2.5 w-6"} cursor-pointer rounded-sm transition hover:scale-y-125 ${
                  primary.striped ? "sg-hazard-stripe" : ""
                } ${
                  isSelected
                    ? "ring-2 ring-offset-1 ring-[var(--sg-accent)]"
                    : row.trust === "untrusted"
                      ? "opacity-55 hover:opacity-100"
                      : "opacity-90 hover:opacity-100"
                }`}
              />
            );
          })}
        </div>
      ) : null}
    </section>
  );
}

function hasChangesOrSync(row: InventoryRow): boolean {
  if (row.needsAttention || row.lastError || row.trust === "untrusted") return true;
  if (!row.status) return false;
  return (
    row.status.staged > 0 ||
    row.status.unstaged > 0 ||
    row.status.untrackedEntries > 0 ||
    row.status.conflicts > 0 ||
    row.status.stashCount > 0 ||
    (row.status.ahead ?? 0) > 0 ||
    (row.status.behind ?? 0) > 0
  );
}

const MCP_CONFIG_SNIPPET = JSON.stringify(
  {
    mcpServers: {
      spidergit: {
        command: "C:/Tools/SpiderGit/spidergit-mcp.exe",
        args: [],
        env: {
          SPIDERGIT_MCP_WORKSPACES: "<your-workspace-uuid>",
        },
      },
    },
  },
  null,
  2,
);

/**
 * Owns its own `QueryClient` rather than relying on a provider from `main.tsx`, so `App` works
 * standalone in tests (which render `<App />` directly) and in production identically.
 */
export function App(props: AppProps) {
  const [client] = useState(
    () =>
      new QueryClient({
        defaultOptions: {
          queries: { retry: false, refetchOnWindowFocus: true },
        },
      }),
  );
  return (
    <QueryClientProvider client={client}>
      <AppContent {...props} />
    </QueryClientProvider>
  );
}

function AppContent({
  healthLoader = checkHealth,
  snapshotLoader = getDashboardSnapshot,
  detailLoader = getCheckoutDetail,
}: AppProps) {
  const queryClient = useQueryClient();
  const { data: snapshot = EMPTY_SNAPSHOT } = useQuery({
    queryKey: ["dashboardSnapshot"],
    queryFn: snapshotLoader,
  });
  const mutation = useMutation({
    mutationFn: (fn: () => Promise<unknown>) => fn(),
  });
  const [health, setHealth] = useState<HealthState>({ kind: "loading" });
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [syncProgress, setSyncProgress] = useState<{ completed: number; total: number } | null>(
    null,
  );
  const [itemSyncStates, setItemSyncStates] = useState<
    Record<string, { state: "checking" | "done" | "error"; checkedAt: string | null }>
  >({});
  const [actionError, setActionError] = useState<IpcError | null>(null);
  const [actionNotice, setActionNotice] = useState<string | null>(null);
  const [detail, setDetail] = useState<CheckoutDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [copiedMcp, setCopiedMcp] = useState(false);
  const [updatedLabel, setUpdatedLabel] = useState<string>(() =>
    new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }),
  );

  // Workspace switcher popover & Quick Switcher modal state
  const [wsMenuOpen, setWsMenuOpen] = useState(false);
  const [switcherOpen, setSwitcherOpen] = useState(false);
  // Bumped on every open so the palette remounts with an empty query instead of reusing the filter
  // left over from the previous visit.
  const [switcherSession, setSwitcherSession] = useState(0);
  const [cloneModalOpen, setCloneModalOpen] = useState(false);
  const [cloneBusy, setCloneBusy] = useState(false);
  const [publishModalOpen, setPublishModalOpen] = useState(false);
  const [publishBusy, setPublishBusy] = useState(false);
  const [selectMode, setSelectMode] = useState(false);
  const [selectedBatchIds, setSelectedBatchIds] = useState<string[]>([]);
  const [newWsName, setNewWsName] = useState("");
  const [newWsEmail, setNewWsEmail] = useState("");
  const [newTagDraft, setNewTagDraft] = useState("");

  // Provider connect form state
  const [provKind, setProvKind] = useState<"github" | "gitlab">("github");
  const [provUrl, setProvUrl] = useState("https://api.github.com");
  const [provLabel, setProvLabel] = useState("");
  const [provToken, setProvToken] = useState("");
  // Who each connected account is on the provider: handle and avatar, read live once per account.
  const [providerIdentities, setProviderIdentities] = useState<
    Record<string, ProviderAccountIdentity>
  >({});

  // Inspector commit & notes state
  const [selectedPaths, setSelectedPaths] = useState<string[]>([]);
  const [commitMsg, setCommitMsg] = useState("");
  // A commit failure belongs under the commit button, in words: the page-level banner at the
  // top of the pane reads as a raw error code and sits far from what actually failed.
  const [commitError, setCommitError] = useState<string | null>(null);
  const [commitReview, setCommitReview] = useState<{
    reviewId: string;
    paths: string[];
    msg: string;
    diff: string;
    truncated: boolean;
    authorLabel: string | null;
    identityWarning: string | null;
  } | null>(null);
  const [activeFileDiff, setActiveFileDiff] = useState<{
    path: string;
    output: DiffOutput;
  } | null>(null);
  const [activeCommitDiff, setActiveCommitDiff] = useState<{
    oid: string;
    output: DiffOutput;
  } | null>(null);
  const [newRemoteName, setNewRemoteName] = useState("");
  const [newRemoteUrl, setNewRemoteUrl] = useState("");
  const [newViewName, setNewViewName] = useState("");
  // A review only speaks for the message and selection it was made from: change either and the
  // panel disappears rather than showing a diff that no longer matches what would be committed.
  const currentCommitReview =
    commitReview !== null &&
    commitReview.msg === commitMsg.trim() &&
    commitReview.paths.length === selectedPaths.length &&
    commitReview.paths.every((p) => selectedPaths.includes(p))
      ? commitReview
      : null;
  // Plan 14.3: a push shows what it would send first. The panel holds the single-use review id
  // the backend issued, and only Confirm spends it.
  const [pushReview, setPushReview] = useState<(PushPreview & { itemId: string }) | null>(null);
  const startPushPreview = (itemId: string): Promise<void> => {
    setActionError(null);
    setBusyAction("Preparing push review\u2026");
    return previewPush(itemId)
      .then((preview) => setPushReview({ itemId, ...preview }))
      .catch((err: unknown) => setActionError(normalizeIpcError(err)))
      .finally(() => setBusyAction(null));
  };
  const [noteDraft, setNoteDraft] = useState("");

  const {
    activeNav,
    viewMode,
    themeId,
    selectedGroup,
    selectedProjectId,
    selectedTagId,
    statusFilter,
    onlyChangedOrSync,
    searchQuery,
    sortField,
    sortAsc,
    selectedItemId,
    inspectorTab,
    collapsedGroups,
    hiddenIds,
    setActiveNav,
    setViewMode,
    toggleTheme,
    setThemeId,
    setSelectedGroup,
    setSelectedProjectId,
    setSelectedTagId,
    setStatusFilter,
    setOnlyChangedOrSync,
    setSearchQuery,
    setSort,
    selectItem,
    setInspectorTab,
    toggleGroup,
    toggleHidden,
  } = useDashboardStore();

  const theme = getTheme(themeId);
  const [backdrop, setBackdrop] = useState<"clear" | "none">("none");
  // What the transparent window paints behind itself: a picture the app owns (image mode), or the
  // Windows acrylic material (desktop mode). The backend resolves a moved or deleted picture into
  // a note plus the shipped default, so this state never has to guess.
  const [appearance, setAppearance] = useState<AppearanceBackground>({
    source: "image",
    imagePath: null,
    imageAvailable: false,
    usingDefaultImage: true,
    note: null,
  });
  const [backgroundImageUrl, setBackgroundImageUrl] = useState<string | null>(null);

  const refreshAppearance = useCallback(async () => {
    try {
      const next = await getAppearanceBackground();
      setAppearance(next);
      if (next.source === "image" && next.imageAvailable) {
        setBackgroundImageUrl(await getBackgroundImage());
      } else {
        setBackgroundImageUrl(null);
      }
    } catch {
      // A settings read failure is not worth a banner: image mode with the shipped default is
      // exactly what a fresh install shows.
    }
  }, []);

  const accountIds = (snapshot?.accounts ?? []).map((account) => account.id).join(",");

  useEffect(() => {
    if (accountIds === "") return;
    let cancelled = false;
    void (async () => {
      for (const accountId of accountIds.split(",")) {
        if (providerIdentities[accountId]) continue;
        try {
          const identity = await getProviderAccountIdentity(accountId);
          if (cancelled) return;
          setProviderIdentities((prev) => ({ ...prev, [accountId]: identity }));
        } catch {
          // A row without an identity still shows its label and initials; nothing to report.
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [accountIds, providerIdentities]);

  useEffect(() => {
    void refreshAppearance();
  }, [refreshAppearance]);

  const backdropSource: BackgroundSource = appearance.source;
  const wantsPaintedBackdrop = theme.flags.backdrop === "acrylic";

  // Windows can withhold the blur entirely (transparency effects off, a remote session, battery
  // saver). The app can detect which applies and say so, instead of leaving a black slab that
  // looks like a bug in Rhiza.
  const [effects, setEffects] = useState<DesktopEffects | null>(null);
  useEffect(() => {
    getDesktopEffects()
      .then(setEffects)
      .catch(() => {
        /* Older Windows builds may not answer; the note simply does not appear. */
      });
  }, []);
  const withheldReason =
    backdropSource === "desktop" && backdrop === "none"
      ? !effects
        ? "Windows is drawing this window solid, so nothing behind it can show through."
        : !effects.transparencyEnabled
          ? "Windows transparency effects are off, so Windows paints this window solid. Turn on Settings, Personalisation, Colours, Transparency effects, then reopen Rhiza."
          : effects.remoteSession
            ? "This looks like a remote desktop session, where Windows usually drops the blur behind windows."
            : effects.batterySaver
              ? "Battery saver is on, which switches the blur off. Plug in or turn battery saver off to see through the window."
              : "Windows refused the blur for this window, so the theme paints its own surface."
      : null;

  useEffect(() => {
    applyTheme(theme);
    // The OS draws the caption bar above a transparent window, so it has to wear the theme's own
    // colours; a light strip over a dark app is the one piece of chrome CSS cannot reach.
    setWindowCaption(
      captionBaseColor(theme.tokens),
      captionTextColor(theme.tokens),
      theme.mode === "dark",
    ).catch(() => {
      /* Older Windows builds ignore caption colours; the caption keeps system colours. */
    });
    // Desktop mode asks for a plain see-through window ("clear"), not a Windows material: Windows 11
    // acrylic is a luminance-remapped grey slab that never reads as transparency, so the desktop
    // showed as a flat dark panel. Frost is drawn by the app as a haze layer over the see-through
    // window instead. Image mode paints its own picture and clears any material so they never stack.
    const wantsClear = theme.flags.backdrop === "acrylic" && backdropSource === "desktop";
    setWindowBackdrop(wantsClear ? "clear" : "none")
      .then((applied) => {
        const resolved: "clear" | "none" = applied === "clear" ? "clear" : "none";
        setBackdrop(resolved);
        // The theme asks for glass whether or not Windows granted it. Record what the window
        // actually got, so the stylesheet can paint opaque surfaces when there is nothing to see
        // through instead of leaving translucent panels over the window's white.
        document.documentElement.setAttribute("data-backdrop-applied", resolved);
      })
      .catch(() => {
        setBackdrop("none");
        document.documentElement.setAttribute("data-backdrop-applied", "none");
      });
  }, [theme, backdropSource]);

  useEffect(() => {
    applyGlass(loadGlass());
  }, []);

  const didInitRef = useRef(false);
  const mountedRef = useRef(true);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  // Opening the Changes tab starts with every changed file selected: the usual case is "commit
  // what I just touched", and unticking one file is cheaper than ticking ten. The key holds the
  // item plus the exact file list, so a manual untick survives a snapshot refresh while a
  // genuinely different working tree selects again. Conflicted files stay out: Git refuses them
  // until they are resolved.
  const autoSelectedKeyRef = useRef<string | null>(null);
  useEffect(() => {
    if (inspectorTab !== "changes") return;
    if (selectedItemId === null || detail === null || detailLoading) return;
    const selectable = detail.changedFiles.filter((f) => !f.conflict).map((f) => f.path);
    const key = `${selectedItemId}::${selectable.length}::${selectable.join("|")}`;
    if (autoSelectedKeyRef.current === key) return;
    autoSelectedKeyRef.current = key;
    setSelectedPaths(selectable);
  }, [detail, detailLoading, inspectorTab, selectedItemId]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const loadHealth = useCallback(async () => {
    setHealth({ kind: "loading" });
    try {
      const response = await healthLoader();
      if (mountedRef.current) setHealth({ kind: "ready", data: response });
    } catch (err) {
      if (mountedRef.current) setHealth({ kind: "error", error: normalizeIpcError(err) });
    }
  }, [healthLoader]);

  const loadSnapshot = useCallback(async () => {
    try {
      const data = await snapshotLoader();
      if (mountedRef.current && isDashboardSnapshot(data)) {
        queryClient.setQueryData(["dashboardSnapshot"], data);
        setUpdatedLabel(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
      }
    } catch {
      // Optional in unit tests without Tauri runtime.
    }
  }, [snapshotLoader, queryClient]);

  useEffect(() => {
    if (didInitRef.current) return;
    didInitRef.current = true;

    healthLoader()
      .then((response) => {
        if (mountedRef.current) setHealth({ kind: "ready", data: response });
      })
      .catch((err: unknown) => {
        if (mountedRef.current) setHealth({ kind: "error", error: normalizeIpcError(err) });
      });

    // Initial dashboard snapshot load is owned by the `useQuery` call above.
  }, [healthLoader]);

  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (
        (e.ctrlKey || e.metaKey) &&
        (e.key.toLowerCase() === "k" || e.key.toLowerCase() === "p")
      ) {
        e.preventDefault();
        setSwitcherOpen((open) => {
          if (!open) setSwitcherSession((session) => session + 1);
          return !open;
        });
      } else if (e.key === "Escape") {
        if (switcherOpen) setSwitcherOpen(false);
        else if (wsMenuOpen) setWsMenuOpen(false);
        else if (selectedItemId) selectItem(null);
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [selectedItemId, selectItem, wsMenuOpen, switcherOpen]);

  const activeWorkspace = useMemo(
    () =>
      snapshot.workspaces.find((w) => w.id === snapshot.activeWorkspaceId) ??
      snapshot.workspaces[0] ?? {
        id: "default",
        label: "Local Workspace",
        identityRef: null,
        rootCount: snapshot.roots.length,
        itemCount: snapshot.rows.length,
        projectCount: snapshot.projects.length,
      },
    [
      snapshot.workspaces,
      snapshot.activeWorkspaceId,
      snapshot.roots.length,
      snapshot.rows.length,
      snapshot.projects.length,
    ],
  );

  const kpis = useMemo(() => {
    let localChangesRepos = 0;
    let aheadCommits = 0;
    let aheadRepos = 0;
    let behindCommits = 0;
    let behindRepos = 0;
    let stashesRepos = 0;
    let untrustedCount = 0;
    let attentionCount = 0;

    for (const row of snapshot.rows) {
      if (row.kind === "checkout" && row.trust === "untrusted") {
        untrustedCount += 1;
      }
      const s = row.status;
      if (s && (s.staged > 0 || s.unstaged > 0 || s.untrackedEntries > 0)) {
        localChangesRepos += 1;
      }
      if (s && s.stashCount > 0) {
        stashesRepos += 1;
      }
      if (s && (s.ahead ?? 0) > 0) {
        aheadCommits += s.ahead ?? 0;
        aheadRepos += 1;
      }
      if (s && (s.behind ?? 0) > 0) {
        behindCommits += s.behind ?? 0;
        behindRepos += 1;
      }
      if (row.lastError || row.trust === "quarantined" || (s && s.conflicts > 0)) {
        attentionCount += 1;
      }
    }

    return {
      totalRepos: snapshot.rows.length,
      localChangesRepos,
      aheadCommits,
      aheadRepos,
      behindCommits,
      behindRepos,
      stashesRepos,
      untrustedCount,
      attentionCount: attentionCount || snapshot.needsAttentionCount,
    };
  }, [snapshot]);

  const pinnedRows = useMemo(() => snapshot.rows.filter((r) => r.pinned), [snapshot.rows]);

  const availableGroups = useMemo(() => {
    const set = new Set<string>();
    for (const row of snapshot.rows) {
      set.add(parentGroupName(row.displayPath));
    }
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [snapshot.rows]);

  const filteredRows = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const filtered = snapshot.rows.filter((row) => {
      const isHidden = hiddenIds.includes(row.id);
      if (activeNav === "hidden") {
        if (!isHidden) return false;
      } else if (isHidden) {
        return false;
      }
      if (activeNav === "attention" && !row.needsAttention) return false;
      if (activeNav === "starred" && !row.pinned) return false;
      if (activeNav === "remote" && !row.status?.upstream) return false;
      if (activeNav === "local" && row.status?.upstream) return false;
      if (activeNav === "folders" && row.kind !== "plain_folder") return false;
      if (selectedGroup !== "all" && parentGroupName(row.displayPath) !== selectedGroup) {
        return false;
      }
      if (selectedProjectId === "unassigned") {
        if (row.projectId !== null) return false;
      } else if (selectedProjectId !== "all" && row.projectId !== selectedProjectId) {
        return false;
      }
      if (selectedTagId !== "all" && !row.tagIds.includes(selectedTagId)) {
        return false;
      }
      if (statusFilter === "dirty") {
        const s = row.status;
        if (!s || s.staged + s.unstaged + s.untrackedEntries === 0) return false;
      } else if (statusFilter === "ahead") {
        if ((row.status?.ahead ?? 0) === 0) return false;
      } else if (statusFilter === "behind") {
        if ((row.status?.behind ?? 0) === 0) return false;
      } else if (statusFilter === "stashes") {
        if ((row.status?.stashCount ?? 0) === 0) return false;
      } else if (statusFilter === "issues") {
        if (!row.needsAttention && !row.lastError && row.trust !== "quarantined") return false;
      }
      if (onlyChangedOrSync && !hasChangesOrSync(row)) return false;
      if (!q) return true;
      const branch = row.status?.branchHead?.toLowerCase() ?? "";
      const tags = [
        `#${parentGroupName(row.displayPath)}`,
        row.category ? `#${row.category}` : "",
        row.projectType ? `#${row.projectType}` : "",
        row.lifecycle ? `#${row.lifecycle}` : "",
        row.cadence ? `#${row.cadence}` : "",
      ]
        .join(" ")
        .toLowerCase();
      return (
        row.name.toLowerCase().includes(q) ||
        row.displayPath.toLowerCase().includes(q) ||
        branch.includes(q) ||
        tags.includes(q) ||
        (row.description?.toLowerCase().includes(q) ?? false) ||
        (row.lastCommitSubject?.toLowerCase().includes(q) ?? false)
      );
    });

    return [...filtered].sort((a, b) => {
      let cmp = 0;
      if (sortField === "name") {
        cmp = a.name.localeCompare(b.name);
      } else if (sortField === "branch") {
        cmp = (a.status?.branchHead ?? "").localeCompare(b.status?.branchHead ?? "");
      } else {
        cmp = Number(b.needsAttention) - Number(a.needsAttention);
      }
      return sortAsc ? cmp : -cmp;
    });
  }, [
    snapshot.rows,
    activeNav,
    selectedGroup,
    selectedProjectId,
    selectedTagId,
    statusFilter,
    onlyChangedOrSync,
    searchQuery,
    sortField,
    sortAsc,
    hiddenIds,
  ]);

  const stripNarrowed = useMemo(() => {
    const baseCount = snapshot.rows.filter((row) =>
      activeNav === "hidden" ? hiddenIds.includes(row.id) : !hiddenIds.includes(row.id),
    ).length;
    return (
      filteredRows.length !== baseCount ||
      searchQuery.trim() !== "" ||
      statusFilter !== "all" ||
      selectedGroup !== "all" ||
      onlyChangedOrSync
    );
  }, [
    snapshot.rows,
    activeNav,
    hiddenIds,
    filteredRows.length,
    searchQuery,
    statusFilter,
    selectedGroup,
    onlyChangedOrSync,
  ]);

  const groupedRows = useMemo(() => {
    const map = new Map<string, InventoryRow[]>();
    for (const row of filteredRows) {
      const group = parentGroupName(row.displayPath);
      const list = map.get(group);
      if (list) list.push(row);
      else map.set(group, [row]);
    }
    return Array.from(map.entries()).sort((a, b) => a[0].localeCompare(b[0]));
  }, [filteredRows]);

  const selectedRow = useMemo(
    () => snapshot.rows.find((r) => r.id === selectedItemId) ?? null,
    [snapshot.rows, selectedItemId],
  );

  useEffect(() => {
    if (!selectedRow || selectedRow.kind !== "checkout" || selectedRow.trust !== "trusted") {
      return;
    }
    let cancelled = false;
    detailLoader(selectedRow.id)
      .then((res) => {
        if (!cancelled && mountedRef.current) {
          setDetail(res);
          setDetailLoading(false);
        }
      })
      .catch(() => {
        if (!cancelled && mountedRef.current) {
          setDetail(null);
          setDetailLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [selectedRow, detailLoader]);

  function toggleBatchSelection(itemId: string) {
    setSelectedBatchIds((prev) =>
      prev.includes(itemId) ? prev.filter((id) => id !== itemId) : [...prev, itemId],
    );
  }

  function exitSelectMode() {
    setSelectMode(false);
    setSelectedBatchIds([]);
  }

  useEffect(() => {
    if (selectMode) exitSelectMode();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeNav]);

  const handleSelectRow = (row: InventoryRow) => {
    setDetail(null);
    setSelectedPaths([]);
    setCommitMsg("");
    setActiveFileDiff(null);
    setActiveCommitDiff(null);
    setNoteDraft(row.note ?? "");
    setDetailLoading(row.kind === "checkout" && row.trust === "trusted");
    selectItem(row.id);
  };

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void onSyncProgress((payload: SyncProgressEvent) => {
      if (disposed) return;
      setSyncProgress({ completed: payload.completed, total: payload.total });
      setItemSyncStates((prev) => ({
        ...prev,
        [payload.itemId]: { state: payload.state, checkedAt: payload.checkedAt },
      }));
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  async function runMutation(
    label: string,
    fn: () => Promise<unknown>,
    successNotice?: string,
    onError?: (err: unknown) => void,
  ): Promise<boolean> {
    setBusyAction(label);
    setActionError(null);
    setActionNotice(null);
    try {
      const updated = await mutation.mutateAsync(fn);
      if (mountedRef.current) {
        if (isDashboardSnapshot(updated)) {
          queryClient.setQueryData(["dashboardSnapshot"], updated);
        }
        setUpdatedLabel(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
        if (successNotice) {
          setActionNotice(successNotice);
          setTimeout(() => {
            if (mountedRef.current) setActionNotice(null);
          }, 3000);
        }
      }
      return true;
    } catch (err) {
      if (mountedRef.current) {
        if (onError) {
          onError(err);
        } else {
          setActionError(normalizeIpcError(err));
        }
      }
      return false;
    } finally {
      if (mountedRef.current) {
        setBusyAction(null);
        setSyncProgress(null);
        setItemSyncStates((prev) => {
          const next: typeof prev = {};
          for (const [id, entry] of Object.entries(prev)) {
            if (entry.state !== "checking") next[id] = entry;
          }
          return next;
        });
      }
    }
  }

  async function handleClone(rootId: string, folderName: string, sourceUrl: string) {
    setCloneBusy(true);
    try {
      const updated = await cloneRepository(rootId, folderName, sourceUrl);
      if (mountedRef.current) {
        queryClient.setQueryData(["dashboardSnapshot"], updated);
        setUpdatedLabel(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
        setActionNotice(`Cloned "${folderName}".`);
        setTimeout(() => {
          if (mountedRef.current) setActionNotice(null);
        }, 3000);
      }
      setCloneModalOpen(false);
    } catch (err) {
      throw new Error(normalizeIpcError(err).safeMessage);
    } finally {
      if (mountedRef.current) setCloneBusy(false);
    }
  }

  async function handlePublish(
    itemId: string,
    accountId: string,
    ownerId: string,
    repoSlug: string,
    manifest: ManifestKind | null,
  ) {
    setPublishBusy(true);
    try {
      if (manifest) {
        const afterInit = await initializePlainFolder(itemId, manifest);
        if (mountedRef.current) {
          queryClient.setQueryData(["dashboardSnapshot"], afterInit);
        }
      }
      const updated = await publishRepository(itemId, accountId, ownerId, repoSlug);
      if (mountedRef.current) {
        queryClient.setQueryData(["dashboardSnapshot"], updated);
        setUpdatedLabel(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
        setActionNotice(`Published "${repoSlug}".`);
        setTimeout(() => {
          if (mountedRef.current) setActionNotice(null);
        }, 3000);
      }
      setPublishModalOpen(false);
    } catch (err) {
      throw new Error(normalizeIpcError(err).safeMessage);
    } finally {
      if (mountedRef.current) setPublishBusy(false);
    }
  }

  async function handleBatchPreview(
    op: BulkOperationKind,
    itemIds: string[],
    metadata?: BulkMetadataPatch,
  ): Promise<BulkPreviewRow[]> {
    return previewBatch(op, itemIds, metadata);
  }

  async function handleBatchExecute(
    op: BulkOperationKind,
    itemIds: string[],
    metadata?: BulkMetadataPatch,
  ): Promise<BatchExecutionReport> {
    const report = await executeBatchOperation(op, itemIds, metadata);
    const updated = await getDashboardSnapshot();
    if (mountedRef.current) {
      queryClient.setQueryData(["dashboardSnapshot"], updated);
      setUpdatedLabel(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
    }
    return report;
  }

  async function handleLaunch(itemId: string, launcher: LocalLauncher) {
    setActionError(null);
    try {
      await openInLauncher(itemId, launcher);
    } catch (err) {
      if (mountedRef.current) setActionError(normalizeIpcError(err));
    }
  }

  async function handleOpenSearchResult(itemId: string, path: string, lineNumber: number) {
    setActionError(null);
    try {
      await openSearchResult(itemId, path, lineNumber);
    } catch (err) {
      if (mountedRef.current) setActionError(normalizeIpcError(err));
    }
  }

  function handleTableKeyDown(e: React.KeyboardEvent<HTMLTableSectionElement>) {
    if (filteredRows.length === 0) return;
    const currentIdx = filteredRows.findIndex((r) => r.id === selectedItemId);
    if (e.key === "ArrowDown") {
      e.preventDefault();
      const next = filteredRows[Math.min(currentIdx + 1, filteredRows.length - 1)];
      if (next) handleSelectRow(next);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      const prev = filteredRows[Math.max(currentIdx - 1, 0)];
      if (prev) handleSelectRow(prev);
    }
  }

  const appVersion = health.kind === "ready" ? health.data.appVersion : "0.1.0";

  return (
    <>
      {wantsPaintedBackdrop && (
        <BackgroundLayer
          imageUrl={
            backdropSource === "image"
              ? ((appearance.imageAvailable ? backgroundImageUrl : null) ??
                DEFAULT_BACKGROUND_IMAGE)
              : null
          }
        />
      )}
      <div
        data-theme={theme.mode}
        className="sg-canvas sg-shell-root relative z-10 flex h-screen w-screen flex-col overflow-hidden"
      >
        {/* Top Application Header Bar */}
        <header className="sg-chrome sg-shell sg-border relative z-20 flex h-12 shrink-0 items-center justify-between border-b px-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-7 w-7 items-center justify-center rounded-md bg-[var(--sg-tint)] ring-1 ring-[var(--sg-border)]">
              <RhizaMark size={18} />
            </div>
            <h1 className="sg-text-strong text-sm font-bold tracking-[-0.02em]">rhiza</h1>
            <span className="font-mono-tabular sg-text-muted text-xs">
              Version <span>{appVersion}</span>
            </span>
          </div>

          <div className="relative flex items-center gap-2">
            <button
              type="button"
              title={theme.mode === "dark" ? "Switch to Light mode" : "Switch to Dark mode"}
              aria-label={theme.mode === "dark" ? "Switch to Light mode" : "Switch to Dark mode"}
              onClick={toggleTheme}
              className="sg-text-muted sg-row cursor-pointer rounded-md p-1.5 transition"
            >
              {theme.mode === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
            </button>
            <button
              type="button"
              title="MCP Server"
              aria-label="Open MCP Server settings"
              onClick={() => setActiveNav("mcp")}
              className="sg-text-muted sg-row cursor-pointer rounded-md p-1.5 transition"
            >
              <Cpu className="h-4 w-4" />
            </button>
            <button
              type="button"
              title="Roots & Settings"
              aria-label="Open Roots and Settings"
              onClick={() => setActiveNav("settings")}
              className="sg-text-muted sg-row cursor-pointer rounded-md p-1.5 transition"
            >
              <Settings className="h-4 w-4" />
            </button>

            {/* Interactive Workspace Switcher */}
            <button
              type="button"
              aria-label="Switch workspace"
              onClick={() => setWsMenuOpen((v) => !v)}
              className="sg-btn-secondary ml-1 inline-flex cursor-pointer items-center gap-2 rounded-md border px-2.5 py-1 text-xs font-medium transition"
            >
              <span className="flex h-5 w-5 items-center justify-center rounded bg-[var(--sg-accent)] text-[11px] font-bold text-[var(--sg-accent-ink)]">
                {activeWorkspace.label.slice(0, 1).toUpperCase()}
              </span>
              <span>{activeWorkspace.label}</span>
              <ArrowLeftRight className="sg-text-muted h-3 w-3" />
            </button>

            {wsMenuOpen && (
              <div className="sg-chrome sg-border-strong absolute top-10 right-0 w-72 rounded-lg border p-3 shadow-2xl shadow-black/30">
                <p className="mb-2 text-[11px] font-semibold tracking-wide sg-text-muted uppercase">
                  Workspaces
                </p>
                <ul className="mb-3 space-y-1">
                  {snapshot.workspaces.map((ws) => (
                    <li key={ws.id}>
                      <button
                        type="button"
                        onClick={() => {
                          setWsMenuOpen(false);
                          selectItem(null);
                          void runMutation("Switching…", () => switchWorkspace(ws.id));
                        }}
                        className={`flex w-full cursor-pointer items-center justify-between rounded-md px-2.5 py-1.5 text-xs transition ${
                          ws.id === snapshot.activeWorkspaceId
                            ? "sg-badge font-semibold sg-text-strong"
                            : "sg-text hover:sg-group"
                        }`}
                      >
                        <span className="flex items-center gap-2">
                          <span className="flex h-5 w-5 items-center justify-center rounded bg-[var(--sg-accent)]/20 text-[10px] font-bold text-[var(--sg-accent)]">
                            {ws.label.slice(0, 1).toUpperCase()}
                          </span>
                          {ws.label}
                        </span>
                        <span className="font-mono-tabular text-[11px] sg-text-faint">
                          {ws.rootCount} roots
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>

                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const name = newWsName.trim();
                    if (!name) {
                      setActionError({
                        code: "invalid_input",
                        safeMessage: "Please enter a workspace name before creating.",
                        retryable: false,
                      });
                      return;
                    }
                    const email = newWsEmail.trim() || undefined;
                    setNewWsName("");
                    setNewWsEmail("");
                    setWsMenuOpen(false);
                    void runMutation("Creating workspace…", () => createWorkspace(name, email));
                  }}
                  className="space-y-2 border-t sg-border pt-2.5"
                >
                  <p className="text-[11px] font-medium sg-text-muted">New workspace</p>
                  <input
                    value={newWsName}
                    onChange={(e) => setNewWsName(e.currentTarget.value)}
                    placeholder="Workspace name (e.g. Work)"
                    className="w-full rounded border sg-border-strong sg-canvas px-2.5 py-1 text-xs sg-text-strong placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
                  />
                  <input
                    value={newWsEmail}
                    onChange={(e) => setNewWsEmail(e.currentTarget.value)}
                    placeholder="Author email (optional)"
                    className="w-full rounded border sg-border-strong sg-canvas px-2.5 py-1 text-xs sg-text-strong placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
                  />
                  <button
                    type="submit"
                    className="inline-flex w-full cursor-pointer items-center justify-center gap-1 rounded sg-btn-primary px-2.5 py-1.5 text-xs font-semibold"
                  >
                    <Plus className="h-3.5 w-3.5" />
                    Create &amp; switch
                  </button>
                </form>

                <button
                  type="button"
                  onClick={() => {
                    setWsMenuOpen(false);
                    setActiveNav("workspaces");
                  }}
                  className="sg-border sg-text-muted hover:sg-text-strong mt-2.5 flex w-full cursor-pointer items-center justify-center gap-1.5 border-t pt-2 text-[11px] font-medium transition"
                >
                  <Layers className="h-3 w-3" />
                  Manage workspaces…
                </button>
              </div>
            )}
          </div>
        </header>

        {/* Main Body */}
        <div className="flex min-h-0 flex-1 overflow-hidden">
          {/* Left Sidebar — Calm WinUI Navigation */}
          <aside
            aria-label="Primary navigation"
            className="sg-chrome sg-shell sg-border flex w-52 shrink-0 flex-col border-r px-2.5 py-3"
          >
            <nav className="space-y-0.5">
              <button
                type="button"
                onClick={() => {
                  setActiveNav("all");
                  setOnlyChangedOrSync(false);
                }}
                className={`flex w-full cursor-pointer items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "all" && !onlyChangedOrSync ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <Home className="h-4 w-4 shrink-0" />
                <span>Dashboard</span>
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("activity")}
                className={`flex w-full cursor-pointer items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "activity" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <Activity className="h-4 w-4 shrink-0" />
                <span>Activity</span>
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("search")}
                className={`flex w-full cursor-pointer items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "search" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <Search className="h-4 w-4 shrink-0" />
                <span>Search</span>
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("attention")}
                className={`flex w-full cursor-pointer items-center justify-between rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "attention" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <Pencil className="h-4 w-4 shrink-0" />
                  <span>Dirty</span>
                </span>
                {snapshot.needsAttentionCount > 0 && (
                  <span className="font-mono-tabular text-[11px] text-amber-600 dark:text-amber-400">
                    {snapshot.needsAttentionCount}
                  </span>
                )}
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("starred")}
                className={`flex w-full cursor-pointer items-center justify-between rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "starred" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <Star className="h-4 w-4 shrink-0" />
                  <span>Starred</span>
                </span>
                {pinnedRows.length > 0 && (
                  <span className="font-mono-tabular sg-text-faint text-[11px]">
                    {pinnedRows.length}
                  </span>
                )}
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("remote")}
                className={`flex w-full cursor-pointer items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "remote" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <Globe className="h-4 w-4 shrink-0" />
                <span>Remote</span>
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("local")}
                className={`flex w-full cursor-pointer items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "local" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <Monitor className="h-4 w-4 shrink-0" />
                <span>Local Only</span>
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("hidden")}
                className={`flex w-full cursor-pointer items-center justify-between rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "hidden" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <EyeOff className="h-4 w-4 shrink-0" />
                  <span>Hidden</span>
                </span>
                {hiddenIds.length > 0 && (
                  <span className="font-mono-tabular sg-text-faint text-[11px]">
                    {hiddenIds.length}
                  </span>
                )}
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("folders")}
                className={`flex w-full cursor-pointer items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "folders" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <Folder className="h-4 w-4 shrink-0" />
                <span>Folders</span>
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("workspaces")}
                className={`flex w-full cursor-pointer items-center justify-between rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "workspaces" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <Layers className="h-4 w-4 shrink-0" />
                  <span>Workspaces</span>
                </span>
                {snapshot.workspaces.length > 0 && (
                  <span className="font-mono-tabular sg-text-faint text-[11px]">
                    {snapshot.workspaces.length}
                  </span>
                )}
              </button>

              <button
                type="button"
                onClick={() => setActiveNav("providers")}
                className={`flex w-full cursor-pointer items-center justify-between rounded-md px-3 py-2 text-[13px] font-medium transition ${
                  activeNav === "providers" ? "sg-nav-active" : "sg-nav-idle"
                }`}
              >
                <span className="flex items-center gap-2.5">
                  <Cloud className="h-4 w-4 shrink-0" />
                  <span>Providers</span>
                </span>
                {snapshot.accounts.length > 0 && (
                  <span className="font-mono-tabular text-[11px] text-[var(--sg-accent)] dark:text-[var(--sg-accent)]">
                    {snapshot.accounts.length}
                  </span>
                )}
              </button>
            </nav>

            {/* Pinned Projects quick access */}
            {pinnedRows.length > 0 && (
              <div className="sg-border mt-4 border-t pt-3">
                <p className="sg-text-faint mb-1.5 px-3 text-[11px] font-medium">Pinned</p>
                <ul className="space-y-0.5">
                  {pinnedRows.slice(0, 6).map((row) => (
                    <li key={row.id}>
                      <button
                        type="button"
                        onClick={() => {
                          setActiveNav("all");
                          handleSelectRow(row);
                        }}
                        className="sg-nav-idle flex w-full cursor-pointer items-center gap-2 rounded-md px-3 py-1.5 text-left text-xs transition"
                      >
                        <Star className="h-3 w-3 shrink-0 fill-amber-400 text-amber-400" />
                        <span className="truncate">
                          <bdi>{row.name}</bdi>
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
            )}

            <div className="mt-auto space-y-2 pt-3">
              {health.kind === "error" && (
                <div
                  role="alert"
                  className="rounded-md border border-red-500/40 bg-red-500/10 p-2.5 text-[11px] text-red-600 dark:text-red-200"
                >
                  <p className="font-semibold text-red-500 dark:text-red-400">
                    Error code: {health.error.code}
                  </p>
                  <p className="mt-0.5">{health.error.safeMessage}</p>
                  {health.error.retryable && (
                    <button
                      type="button"
                      onClick={() => {
                        void loadHealth();
                      }}
                      className="mt-1.5 cursor-pointer rounded bg-red-500/20 px-2 py-0.5 font-medium hover:bg-red-500/30"
                    >
                      Retry check
                    </button>
                  )}
                </div>
              )}

              {health.kind === "ready" && !health.data.git.available && (
                <div
                  role="status"
                  className="rounded-md border border-amber-500/40 bg-amber-500/10 p-2.5 text-[11px] text-amber-700 dark:text-amber-200"
                >
                  <p>{health.data.git.diagnostic}</p>
                  <button
                    type="button"
                    onClick={() => {
                      void loadHealth();
                    }}
                    className="mt-1.5 cursor-pointer rounded bg-amber-500/20 px-2 py-0.5 font-medium hover:bg-amber-500/30"
                  >
                    Retry Git detection
                  </button>
                </div>
              )}

              <div className="sg-border space-y-0.5 border-t pt-2.5">
                <button
                  type="button"
                  onClick={() => setActiveNav("mcp")}
                  className={`flex w-full cursor-pointer items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition ${
                    activeNav === "mcp" ? "sg-nav-active" : "sg-nav-idle"
                  }`}
                >
                  <Cpu className="h-4 w-4 shrink-0" />
                  <span>MCP Server</span>
                </button>

                <button
                  type="button"
                  onClick={() => setActiveNav("settings")}
                  className={`flex w-full cursor-pointer items-center gap-2.5 rounded-md px-3 py-2 text-[13px] font-medium transition ${
                    activeNav === "settings" ? "sg-nav-active" : "sg-nav-idle"
                  }`}
                >
                  <Settings className="h-4 w-4 shrink-0" />
                  <span>Settings</span>
                </button>
              </div>
            </div>
          </aside>

          {/* Center Pane */}
          <main className="min-w-0 flex-1 overflow-y-auto px-6 py-5">
            {actionError && (
              <div
                role="alert"
                className="mb-4 flex items-center justify-between rounded-md border border-red-500/30 bg-red-500/10 px-4 py-2 text-xs text-red-600 dark:text-red-200"
              >
                <span className="flex items-center gap-2">
                  <ShieldAlert className="h-4 w-4 text-red-400" />
                  <strong className="uppercase">{actionError.code}</strong>:{" "}
                  {actionError.safeMessage}
                </span>
                <button
                  type="button"
                  onClick={() => setActionError(null)}
                  className="cursor-pointer rounded px-2 py-0.5 hover:bg-red-500/20"
                >
                  Dismiss
                </button>
              </div>
            )}

            {actionNotice && (
              <div className="mb-4 flex items-center gap-2 rounded-md border border-[var(--sg-accent)]/40 bg-[var(--sg-accent)]/10 px-4 py-2 text-xs text-[var(--sg-accent)]">
                <Check className="h-4 w-4" />
                <span>{actionNotice}</span>
              </div>
            )}

            {activeNav === "activity" ? (
              <ActivityView
                rows={snapshot.rows}
                workspaceLabel={activeWorkspace.label}
                busyAction={busyAction}
                onRefresh={() => {
                  void runMutation("Refreshing…", refreshAllCheckouts, "Status refreshed.");
                }}
                onSelectRepo={handleSelectRow}
              />
            ) : activeNav === "search" ? (
              <SearchView
                onOpenInIde={(itemId) => void handleLaunch(itemId, "vscode")}
                onOpenMatch={(itemId, path, lineNumber) =>
                  void handleOpenSearchResult(itemId, path, lineNumber)
                }
              />
            ) : activeNav === "workspaces" ? (
              <WorkspacesView
                snapshot={snapshot}
                busyAction={busyAction}
                onCreateWorkspace={(label, identityRef) => {
                  selectItem(null);
                  void runMutation(
                    "Creating workspace…",
                    () => createWorkspace(label, identityRef),
                    `Created and switched to ${label}.`,
                  );
                }}
                onSwitchWorkspace={(workspaceId) => {
                  selectItem(null);
                  void runMutation("Switching…", () => switchWorkspace(workspaceId));
                }}
                onUpdateWorkspace={(workspaceId, label, identityRef) => {
                  void runMutation(
                    "Updating workspace…",
                    () => updateWorkspace(workspaceId, label, identityRef),
                    `Updated workspace ${label}.`,
                  );
                }}
                onDeleteWorkspace={(workspaceId) => {
                  selectItem(null);
                  void runMutation(
                    "Deleting workspace…",
                    () => deleteWorkspace(workspaceId),
                    "Workspace removed from catalog.",
                  );
                }}
                onMoveRoot={(rootId, targetWorkspaceId) => {
                  selectItem(null);
                  void runMutation(
                    "Moving root…",
                    () => moveRootToWorkspace(rootId, targetWorkspaceId),
                    "Root moved to target workspace.",
                  );
                }}
                onCreateProject={(label) => {
                  void runMutation(
                    "Creating project…",
                    () => createProject(label),
                    `Created project ${label}.`,
                  );
                }}
                onRenameProject={(projectId, newLabel) => {
                  void runMutation(
                    "Renaming project…",
                    () => renameProject(projectId, newLabel),
                    `Renamed project to ${newLabel}.`,
                  );
                }}
                onSetProjectArchived={(projectId, archived) => {
                  void runMutation(
                    archived ? "Archiving project…" : "Restoring project…",
                    () => setProjectArchived(projectId, archived),
                    archived ? "Project archived." : "Project restored.",
                  );
                }}
                onDeleteProject={(projectId) => {
                  void runMutation(
                    "Deleting project…",
                    () => deleteProject(projectId),
                    "Project deleted. Repositories were left intact.",
                  );
                }}
                onAssignItemToProject={(itemId, projectId) => {
                  void runMutation("Updating project assignment…", () =>
                    assignItemToProject(itemId, projectId),
                  );
                }}
              />
            ) : activeNav === "providers" ? (
              <div className="mx-auto max-w-3xl space-y-5">
                <div>
                  <h2 className="text-lg font-semibold sg-text-strong">Connected Providers</h2>
                  <p className="text-sm sg-text-muted">
                    Connect GitHub or GitLab (including self-managed HTTPS hosts). Tokens are never
                    written to SQLite.
                  </p>
                </div>

                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const url = provUrl.trim();
                    if (!url.startsWith("https://")) {
                      setActionError({
                        code: "invalid_input",
                        safeMessage: "HTTPS Instance URL must start with https://",
                        retryable: false,
                      });
                      return;
                    }
                    const tok = provToken.trim();
                    if (!tok) {
                      setActionError({
                        code: "authentication",
                        safeMessage:
                          "Personal Access Token is required to verify and authenticate your account.",
                        retryable: false,
                      });
                      return;
                    }
                    const lbl = provLabel.trim();
                    setProvToken("");
                    void runMutation(
                      "Verifying token…",
                      () => connectProviderAccount(provKind, url, lbl, tok),
                      `Authenticated and connected ${provKind} account.`,
                    ).then(() => {
                      setProvLabel("");
                    });
                  }}
                  className="space-y-3 rounded-lg border sg-border sg-card p-5"
                >
                  <h3 className="text-sm font-semibold sg-text-strong">
                    Authenticate provider account
                  </h3>
                  <div className="grid gap-3 sm:grid-cols-2">
                    <div>
                      <label className="mb-1 block text-xs sg-text-muted">Provider</label>
                      <select
                        value={provKind}
                        onChange={(e) => {
                          const v = e.currentTarget.value as "github" | "gitlab";
                          setProvKind(v);
                          setProvUrl(
                            v === "github" ? "https://api.github.com" : "https://gitlab.com",
                          );
                        }}
                        className="sg-input w-full rounded-md border px-3 py-1.5 text-xs focus:outline-none"
                      >
                        <option value="github">GitHub</option>
                        <option value="gitlab">GitLab</option>
                      </select>
                    </div>
                    <div>
                      <label className="mb-1 block text-xs sg-text-muted">HTTPS Instance URL</label>
                      <input
                        value={provUrl}
                        onChange={(e) => setProvUrl(e.currentTarget.value)}
                        className="font-mono-tabular sg-input w-full rounded-md border px-3 py-1.5 text-xs focus:outline-none"
                      />
                    </div>
                    <div>
                      <label className="mb-1 block text-xs sg-text-muted">
                        Personal Access Token (required)
                      </label>
                      <input
                        type="password"
                        autoComplete="off"
                        value={provToken}
                        onChange={(e) => setProvToken(e.currentTarget.value)}
                        placeholder={provKind === "github" ? "ghp_… or github_pat_…" : "glpat-…"}
                        className="font-mono-tabular sg-input w-full rounded-md border px-3 py-1.5 text-xs focus:outline-none"
                      />
                    </div>
                    <div>
                      <label className="mb-1 block text-xs sg-text-muted">
                        Account label (optional)
                      </label>
                      <input
                        value={provLabel}
                        onChange={(e) => setProvLabel(e.currentTarget.value)}
                        placeholder="e.g. Work GitHub"
                        className="sg-input w-full rounded-md border px-3 py-1.5 text-xs focus:outline-none"
                      />
                    </div>
                  </div>
                  <p className="sg-text-muted text-[11px]">
                    {provKind === "github"
                      ? "Use a fine-grained token with read-only Contents access. Rhiza reads your repository list and clones with it; it never pushes. Anything wider than read-only Contents is more access than the app needs."
                      : "Use a token with read_api and read_repository scope. Rhiza reads your project list and clones with it; it never pushes."}
                  </p>
                  <p className="sg-text-faint text-[11px]">
                    Verified live against{" "}
                    {provKind === "github" ? "GitHub /user" : "GitLab /api/v4/user"} and encrypted
                    with Windows DPAPI (never stored in SQLite).
                  </p>
                  <div className="flex justify-end">
                    <button
                      type="submit"
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      className="inline-flex cursor-pointer items-center gap-1.5 rounded-md sg-btn-primary px-3.5 py-1.5 text-xs font-semibold disabled:opacity-60"
                    >
                      <ShieldCheck className="h-3.5 w-3.5" />
                      {busyAction === "Verifying token…" ? "Verifying token…" : "Verify & connect"}
                    </button>
                  </div>
                </form>

                <section className="rounded-lg border sg-border sg-card p-5">
                  <h3 className="mb-3 text-sm font-semibold sg-text-strong">Active accounts</h3>
                  {snapshot.accounts.length === 0 ? (
                    <p className="text-xs sg-text-faint">No provider accounts connected yet.</p>
                  ) : (
                    <ul className="space-y-2">
                      {snapshot.accounts.map((acc) => (
                        <ProviderAccountRow
                          key={acc.id}
                          account={acc}
                          identity={providerIdentities[acc.id] ?? null}
                          onDisconnect={() => {
                            void runMutation(
                              "Disconnecting…",
                              () => disconnectProviderAccount(acc.id),
                              `Disconnected "${acc.label}".`,
                            );
                          }}
                        />
                      ))}
                    </ul>
                  )}
                </section>

                <ProviderReposPanel
                  accounts={snapshot.accounts}
                  roots={snapshot.roots}
                  onCloned={(updated, notice) => {
                    queryClient.setQueryData(["dashboardSnapshot"], updated);
                    setActionNotice(notice);
                    setTimeout(() => {
                      if (mountedRef.current) setActionNotice(null);
                    }, 3000);
                  }}
                />

                <GithubPublicPanel roots={snapshot.roots} />
              </div>
            ) : activeNav === "mcp" ? (
              <div className="mx-auto max-w-3xl space-y-4">
                <div className="flex items-start justify-between gap-4">
                  <div>
                    <h2 className="text-lg font-semibold sg-text-strong">
                      Read-Only Rust MCP Server
                    </h2>
                    <p className="mt-0.5 text-sm sg-text-muted">
                      Standalone{" "}
                      <code className="font-mono-tabular sg-text">spidergit-mcp.exe</code> (official{" "}
                      <code className="font-mono-tabular sg-text">rmcp</code> stdio) — works while
                      Rhiza desktop is closed, zero Node.js required.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      void navigator.clipboard?.writeText(MCP_CONFIG_SNIPPET);
                      setCopiedMcp(true);
                      setTimeout(() => setCopiedMcp(false), 1800);
                    }}
                    className="inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-md sg-btn-primary px-3 py-1.5 text-xs font-semibold transition"
                  >
                    {copiedMcp ? (
                      <Check className="h-3.5 w-3.5" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                    {copiedMcp ? "Copied JSON" : "Copy Claude config"}
                  </button>
                </div>
                <pre className="font-mono-tabular overflow-x-auto rounded-lg border sg-border sg-chrome p-4 text-xs leading-relaxed text-[var(--sg-accent)]">
                  {MCP_CONFIG_SNIPPET}
                </pre>
              </div>
            ) : activeNav === "settings" || snapshot.roots.length === 0 ? (
              <div className="mx-auto max-w-3xl space-y-5">
                <RootPicker
                  existingRoots={snapshot.roots.map((r) => r.displayPath)}
                  onRegister={(draft) => {
                    void runMutation("Scanning…", () =>
                      registerAndScanRoot(draft.path, draft.depth),
                    ).then((ok) => {
                      if (ok) setActiveNav("all");
                    });
                  }}
                />

                <section aria-label="Appearance" className="sg-card rounded-lg border p-5">
                  <h3 className="sg-text-strong mb-3 flex items-center gap-2 text-sm font-semibold">
                    <Sun className="h-4 w-4 text-[var(--sg-accent)]" />
                    Appearance
                  </h3>
                  <ThemePicker activeId={themeId} onSelect={setThemeId} />
                  <div className="sg-border mt-5 border-t pt-4">
                    <h4 className="sg-text-strong mb-2 flex items-center gap-2 text-xs font-semibold">
                      Background
                    </h4>
                    {!wantsPaintedBackdrop && (
                      <p className="sg-text-muted mb-2 text-xs">
                        This theme paints its own surface, so there is nothing behind the window to
                        show. Choose Clear to use the background and glass controls.
                      </p>
                    )}
                    <BackgroundControls
                      state={appearance}
                      imageUrl={
                        appearance.imageAvailable && backgroundImageUrl !== null
                          ? backgroundImageUrl
                          : DEFAULT_BACKGROUND_IMAGE
                      }
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      onSelectSource={(source) => {
                        void runMutation(
                          "Saving background\u2026",
                          () => saveAppearanceBackground(source),
                          source === "image"
                            ? "The app paints the picture behind the window."
                            : "Windows draws the acrylic backdrop.",
                        ).then(() => refreshAppearance());
                      }}
                      onPickImage={() => {
                        void pickImageFile().then((picked) => {
                          if (picked === null) return;
                          void runMutation(
                            "Saving background\u2026",
                            () => saveAppearanceBackground("image", picked),
                            "Background image updated.",
                          ).then(() => refreshAppearance());
                        });
                      }}
                      onUseDefault={() => {
                        void runMutation(
                          "Saving background\u2026",
                          () => saveAppearanceBackground("image", ""),
                          "Back to the shipped default background.",
                        ).then(() => refreshAppearance());
                      }}
                    />
                    <div className="sg-border mt-4 border-t pt-4">
                      <h4 className="sg-text-strong mb-2 flex items-center gap-2 text-xs font-semibold">
                        Glass controls
                      </h4>
                      <GlassControls
                        backdrop={backdrop}
                        source={backdropSource}
                        withheldReason={withheldReason}
                      />
                    </div>
                  </div>
                </section>

                <LauncherSettingsPanel />

                <DataRecoveryPanel
                  onSnapshotUpdated={(updated) => {
                    queryClient.setQueryData(["dashboardSnapshot"], updated);
                  }}
                />

                {snapshot.roots.length > 0 && (
                  <section className="rounded-lg border sg-border sg-card p-5">
                    <h3 className="mb-3 flex items-center gap-2 text-sm font-semibold sg-text-strong">
                      <HardDrive className="h-4 w-4 text-[var(--sg-accent)]" />
                      Registered roots ({activeWorkspace.label})
                    </h3>
                    {busyAction !== null && (
                      <p className="mb-2 text-[11px] sg-text-faint">
                        Detach and Trust stay disabled until “{busyAction}” finishes, so they never
                        look dead without saying why.
                      </p>
                    )}
                    <ul className="space-y-2.5">
                      {snapshot.roots.map((root) => (
                        <li
                          key={root.id}
                          className="flex flex-wrap items-center justify-between gap-3 rounded-md border sg-border sg-canvas px-3.5 py-2.5"
                        >
                          <div>
                            <bdi className="font-mono-tabular text-xs font-medium sg-text-strong">
                              {root.displayPath}
                            </bdi>
                            <p className="mt-0.5 text-[11px] sg-text-muted">
                              Depth {root.depth} · {root.itemCount} item(s)
                            </p>
                          </div>
                          <div className="flex items-center gap-2">
                            <button
                              type="button"
                              disabled={busyAction !== null || !wantsPaintedBackdrop}
                              onClick={() => {
                                void runMutation("Scanning…", () => trustRootAndScan(root.id)).then(
                                  () => setActiveNav("all"),
                                );
                              }}
                              className="inline-flex cursor-pointer items-center gap-1.5 rounded-md sg-btn-primary px-3 py-1.5 text-xs font-semibold transition disabled:opacity-50"
                            >
                              <ShieldCheck className="h-3.5 w-3.5" />
                              Trust all &amp; scan
                            </button>
                            <button
                              type="button"
                              disabled={busyAction !== null || !wantsPaintedBackdrop}
                              onClick={() => {
                                void runMutation("Detaching…", () => detachRoot(root.id));
                              }}
                              className="inline-flex cursor-pointer items-center gap-1 rounded-md border sg-border-strong px-2.5 py-1.5 text-xs sg-text-muted transition hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-600 dark:hover:text-red-300"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                              Detach
                            </button>
                          </div>
                        </li>
                      ))}
                    </ul>
                  </section>
                )}
              </div>
            ) : (
              <div className="space-y-3.5">
                {/* Row 1 — Color-Coded Repo Health Minimap Strip (syncs to active filter) */}
                {stripVariant() > 0 ? <StripVariantProbe rows={filteredRows} /> : null}
                {stripVariant() === 0 && filteredRows.length > 0 && (
                  <RepoHealthStrip
                    rows={filteredRows}
                    narrowed={stripNarrowed}
                    selectedItemId={selectedItemId}
                    onSelect={handleSelectRow}
                  />
                )}

                {/* One-click Trust & Scan All banner when untrusted checkouts exist */}
                {kpis.untrustedCount > 0 && snapshot.roots.length > 0 && (
                  <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-500/35 bg-amber-500/10 px-3.5 py-2 text-xs">
                    <span className="flex items-center gap-2 text-amber-700 dark:text-amber-300">
                      <ShieldCheck className="h-4 w-4 shrink-0" />
                      <span>
                        <strong>{kpis.untrustedCount}</strong> discovered{" "}
                        {kpis.untrustedCount === 1 ? "repository needs" : "repositories need"} trust
                        before live Git status colors (dirty / ahead / behind / synced) can be read.
                      </span>
                    </span>
                    <button
                      type="button"
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      onClick={() => {
                        void runMutation(
                          "Scanning all…",
                          async () => {
                            let latest = snapshot;
                            for (const root of snapshot.roots) {
                              latest = await trustRootAndScan(root.id);
                            }
                            return latest;
                          },
                          `Trusted and scanned ${kpis.untrustedCount} repositories.`,
                        );
                      }}
                      className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1 text-xs font-semibold transition disabled:opacity-60"
                    >
                      <ShieldCheck className="h-3.5 w-3.5" />
                      {busyAction === "Scanning all…"
                        ? "Scanning all…"
                        : `Trust & scan all (${kpis.untrustedCount})`}
                    </button>
                  </div>
                )}

                {/* Row 2 — Clickable Stat Filter Pills + Color-Coded #Group Tags + Action Buttons */}
                <div className="flex flex-wrap items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => {
                      setActiveNav("all");
                      setOnlyChangedOrSync(false);
                      setSelectedGroup("all");
                      setStatusFilter("all");
                    }}
                    className={`sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium transition ${
                      activeNav === "all" &&
                      statusFilter === "all" &&
                      !onlyChangedOrSync &&
                      selectedGroup === "all"
                        ? "sg-border-strong ring-1 ring-[var(--sg-border-strong)]"
                        : ""
                    }`}
                  >
                    <span className="font-mono-tabular sg-text-strong font-semibold">
                      {kpis.totalRepos}
                    </span>
                    <span className="sg-text-muted">repos</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => setStatusFilter(statusFilter === "dirty" ? "all" : "dirty")}
                    className={`sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium transition ${
                      statusFilter === "dirty" ? "ring-1 ring-amber-500/70" : ""
                    }`}
                  >
                    <span className="font-mono-tabular font-semibold text-amber-600 dark:text-amber-400">
                      {kpis.localChangesRepos}
                    </span>
                    <span className="sg-text-muted">with changes</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => setStatusFilter(statusFilter === "behind" ? "all" : "behind")}
                    className={`sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium transition ${
                      statusFilter === "behind" ? "ring-1 ring-violet-500/70" : ""
                    }`}
                  >
                    <span className="font-mono-tabular font-semibold text-violet-600 dark:text-violet-400">
                      {kpis.behindRepos}
                    </span>
                    <span className="sg-text-muted">behind</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => setStatusFilter(statusFilter === "ahead" ? "all" : "ahead")}
                    className={`sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium transition ${
                      statusFilter === "ahead" ? "ring-1 ring-sky-500/70" : ""
                    }`}
                  >
                    <span className="font-mono-tabular font-semibold text-sky-600 dark:text-sky-400">
                      {kpis.aheadRepos}
                    </span>
                    <span className="sg-text-muted">ahead</span>
                  </button>

                  {kpis.stashesRepos > 0 && (
                    <button
                      type="button"
                      onClick={() =>
                        setStatusFilter(statusFilter === "stashes" ? "all" : "stashes")
                      }
                      className={`sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium transition ${
                        statusFilter === "stashes" ? "ring-1 ring-purple-500/70" : ""
                      }`}
                    >
                      <span className="font-mono-tabular font-semibold text-purple-600 dark:text-purple-400">
                        {kpis.stashesRepos}
                      </span>
                      <span className="sg-text-muted">with stashes</span>
                    </button>
                  )}

                  <button
                    type="button"
                    onClick={() => setStatusFilter(statusFilter === "issues" ? "all" : "issues")}
                    className={`sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium transition ${
                      statusFilter === "issues" ? "ring-1 ring-red-500/70" : ""
                    }`}
                  >
                    <span className="font-mono-tabular font-semibold text-red-600 dark:text-red-400">
                      {kpis.attentionCount}
                    </span>
                    <span className="sg-text-muted">issues</span>
                  </button>

                  {snapshot.projects.length > 0 && (
                    <select
                      aria-label="Filter by project"
                      value={selectedProjectId}
                      onChange={(e) => setSelectedProjectId(e.currentTarget.value)}
                      className="sg-pill sg-pill-btn h-7 cursor-pointer rounded-full border px-2.5 text-xs font-medium focus:border-[var(--sg-accent)] focus:outline-none"
                    >
                      <option value="all">All projects</option>
                      <option value="unassigned">Unassigned</option>
                      {snapshot.projects.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.label}
                          {p.archived ? " (archived)" : ""} ({p.itemCount})
                        </option>
                      ))}
                    </select>
                  )}

                  {snapshot.tags.length > 0 && (
                    <select
                      aria-label="Filter by tag"
                      value={selectedTagId}
                      onChange={(e) => setSelectedTagId(e.currentTarget.value)}
                      className="sg-pill sg-pill-btn h-7 cursor-pointer rounded-full border px-2.5 text-xs font-medium focus:border-[var(--sg-accent)] focus:outline-none"
                    >
                      <option value="all">All tags</option>
                      {snapshot.tags.map((t) => (
                        <option key={t.id} value={t.id}>
                          #{t.label} ({t.itemCount})
                        </option>
                      ))}
                    </select>
                  )}

                  {availableGroups.length > 0 && (
                    <>
                      <span className="sg-border mx-1 h-4 border-l" aria-hidden="true" />
                      {availableGroups.slice(0, 6).map((g) => {
                        const col = groupColor(g);
                        const active = selectedGroup === g;
                        return (
                          <button
                            key={g}
                            type="button"
                            onClick={() => setSelectedGroup(active ? "all" : g)}
                            className={`inline-flex h-7 cursor-pointer items-center rounded-full border px-2.5 text-[11px] font-medium transition ${
                              active ? col.tint : `sg-pill sg-pill-btn ${col.text}`
                            }`}
                          >
                            #{g}
                          </button>
                        );
                      })}
                    </>
                  )}

                  {snapshot.savedViews.length > 0 && (
                    <>
                      <span className="sg-border mx-1 h-4 border-l" aria-hidden="true" />
                      {snapshot.savedViews.map((v) => (
                        <span
                          key={v.id}
                          className="sg-pill inline-flex h-7 items-center gap-1 rounded-full border px-2.5 text-[11px]"
                        >
                          <button
                            type="button"
                            onClick={() => {
                              try {
                                const f = JSON.parse(v.filterJson) as {
                                  statusFilter?: string;
                                  selectedGroup?: string;
                                  selectedProjectId?: string;
                                  selectedTagId?: string;
                                  searchQuery?: string;
                                };
                                if (
                                  f.statusFilter === "all" ||
                                  f.statusFilter === "dirty" ||
                                  f.statusFilter === "ahead" ||
                                  f.statusFilter === "behind" ||
                                  f.statusFilter === "stashes" ||
                                  f.statusFilter === "issues"
                                ) {
                                  setStatusFilter(f.statusFilter);
                                }
                                if (typeof f.selectedGroup === "string") {
                                  setSelectedGroup(f.selectedGroup);
                                }
                                if (typeof f.selectedProjectId === "string") {
                                  setSelectedProjectId(f.selectedProjectId);
                                }
                                if (typeof f.selectedTagId === "string") {
                                  setSelectedTagId(f.selectedTagId);
                                }
                                if (typeof f.searchQuery === "string") {
                                  setSearchQuery(f.searchQuery);
                                }
                              } catch {
                                // Ignore malformed saved view JSON.
                              }
                            }}
                            className="cursor-pointer font-medium hover:underline"
                          >
                            {v.label}
                          </button>
                          <button
                            type="button"
                            title={`Delete view ${v.label}`}
                            onClick={() => {
                              void runMutation("Deleting view…", () => deleteSavedView(v.id));
                            }}
                            className="sg-text-faint cursor-pointer hover:text-red-500"
                          >
                            ×
                          </button>
                        </span>
                      ))}
                    </>
                  )}

                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      const label = newViewName.trim();
                      if (!label) return;
                      const filterJson = JSON.stringify({
                        statusFilter,
                        selectedGroup,
                        selectedProjectId,
                        selectedTagId,
                        searchQuery,
                      });
                      const sortJson = JSON.stringify({ sortField, sortAsc });
                      setNewViewName("");
                      void runMutation(
                        "Saving view…",
                        () => createSavedView(label, filterJson, sortJson),
                        `Saved view "${label}".`,
                      );
                    }}
                    className="inline-flex items-center gap-1"
                  >
                    <input
                      aria-label="Save current filter as view"
                      value={newViewName}
                      onChange={(e) => setNewViewName(e.currentTarget.value)}
                      placeholder="Save view…"
                      className="sg-border-strong sg-canvas sg-text-strong h-7 w-24 rounded-full border px-2.5 text-[11px] placeholder-zinc-500 focus:w-32 focus:border-[var(--sg-accent)] focus:outline-none"
                    />
                    {newViewName.trim() && (
                      <button
                        type="submit"
                        disabled={busyAction !== null}
                        className="sg-btn-secondary h-7 cursor-pointer rounded-full border px-2 text-[11px] font-medium"
                      >
                        Save
                      </button>
                    )}
                  </form>

                  <div className="ml-auto flex flex-wrap items-center gap-1.5">
                    <button
                      type="button"
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      title="Walk registered roots to discover newly created repositories"
                      onClick={() => {
                        void runMutation(
                          "Discovering…",
                          rescanWorkspaceRoots,
                          "Discovered repositories across registered roots.",
                        );
                      }}
                      className="sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition disabled:opacity-60"
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                      Discover
                    </button>

                    <button
                      type="button"
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      onClick={() => {
                        void runMutation("Refreshing…", refreshAllCheckouts, "Status refreshed.");
                      }}
                      className="sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition disabled:opacity-60"
                    >
                      <RefreshCw className={`h-3.5 w-3.5 ${busyAction ? "animate-spin" : ""}`} />
                      {busyAction
                        ? syncProgress && syncProgress.total > 0
                          ? `${busyAction} ${syncProgress.completed}/${syncProgress.total}`
                          : busyAction
                        : "Refresh"}
                    </button>

                    <button
                      type="button"
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      onClick={() => {
                        void runMutation("Syncing all…", fetchAllCheckouts, "Fetched all remotes.");
                      }}
                      className="sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition disabled:opacity-60"
                    >
                      <Download className="h-3.5 w-3.5" />
                      Sync All
                    </button>

                    {(busyAction === "Refreshing…" || busyAction === "Syncing all…") && (
                      <button
                        type="button"
                        onClick={() => {
                          void cancelJob(
                            busyAction === "Refreshing…" ? "refresh_all" : "fetch_all",
                          );
                        }}
                        title="Stop the in-progress batch operation"
                        className="inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-md border border-red-500/40 px-2.5 text-xs font-medium text-red-500 transition hover:bg-red-500/10"
                      >
                        <Square className="h-3.5 w-3.5" />
                        Stop
                      </button>
                    )}

                    <button
                      type="button"
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      title={
                        busyAction !== null
                          ? `Cloning waits until “${busyAction}” finishes`
                          : "Clone a repository into one of your roots"
                      }
                      onClick={() => setCloneModalOpen(true)}
                      className="sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition disabled:opacity-60"
                    >
                      <GitBranch className="h-3.5 w-3.5" />
                      Clone…
                    </button>
                    {busyAction !== null && (
                      <span className="sg-text-faint text-[11px]">waits for “{busyAction}”</span>
                    )}

                    <button
                      type="button"
                      aria-pressed={selectMode}
                      onClick={() => (selectMode ? exitSelectMode() : setSelectMode(true))}
                      className={`sg-pill sg-pill-btn inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition ${
                        selectMode ? "sg-nav-active" : ""
                      }`}
                    >
                      <CheckCircle2 className="h-3.5 w-3.5" />
                      {selectMode ? "Cancel select" : "Select"}
                    </button>

                    <button
                      type="button"
                      onClick={() => setActiveNav("settings")}
                      className="sg-btn-primary inline-flex h-7 cursor-pointer items-center gap-1 rounded-md px-2.5 text-xs font-semibold transition"
                    >
                      <Plus className="h-3.5 w-3.5" />
                      Add
                    </button>
                  </div>
                </div>

                {/* Row 3 — Search, Sort, View Mode */}
                <div className="flex flex-wrap items-center gap-2">
                  <div className="relative min-w-[200px] flex-1 max-w-md">
                    <Search className="sg-text-faint pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2" />
                    <input
                      ref={searchInputRef}
                      type="search"
                      aria-label="Search projects"
                      placeholder="Search repos, paths, branches..."
                      value={searchQuery}
                      onChange={(e) => setSearchQuery(e.target.value)}
                      className="sg-input h-8 w-full rounded-md border pr-14 pl-8 text-xs transition focus:outline-none"
                    />
                    {searchQuery ? (
                      <button
                        type="button"
                        aria-label="Clear search"
                        onClick={() => setSearchQuery("")}
                        className="sg-text-muted absolute top-1/2 right-2 -translate-y-1/2 cursor-pointer"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    ) : (
                      <button
                        type="button"
                        title="Open Quick Switcher (Ctrl+K)"
                        onClick={() => setSwitcherOpen(true)}
                        className="font-mono-tabular sg-badge absolute top-1/2 right-1.5 -translate-y-1/2 cursor-pointer rounded px-1.5 py-0.5 text-[10px]"
                      >
                        Ctrl+K
                      </button>
                    )}
                  </div>

                  <button
                    type="button"
                    onClick={() => setSort("name")}
                    title="Toggle Project name sort order"
                    className="sg-pill sg-pill-btn inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition"
                  >
                    <span>Project</span>
                    {sortField === "name" &&
                      (sortAsc ? (
                        <ArrowUp className="h-3 w-3" />
                      ) : (
                        <ArrowDown className="h-3 w-3" />
                      ))}
                  </button>

                  <select
                    aria-label="Sort repositories by"
                    value={sortField}
                    onChange={(e) => setSort(e.target.value as "name" | "branch" | "status")}
                    className="sg-input h-8 cursor-pointer rounded-md border px-2.5 text-xs focus:outline-none"
                  >
                    <option value="name">Sort: Name</option>
                    <option value="branch">Sort: Branch</option>
                    <option value="status">Sort: Status</option>
                  </select>

                  {/* Segmented View Mode Switcher (Grid / Compact / Table) */}
                  <div
                    role="group"
                    aria-label="View mode"
                    className="sg-pill ml-auto inline-flex h-8 items-center rounded-md border p-0.5"
                  >
                    {(
                      [
                        ["grid", "Grid", LayoutGrid],
                        ["compact", "Compact", Rows3],
                        ["table", "Table", LayoutList],
                      ] as const
                    ).map(([mode, label, Icon]) => (
                      <button
                        key={mode}
                        type="button"
                        aria-pressed={viewMode === mode}
                        onClick={() => setViewMode(mode)}
                        className={`inline-flex h-7 cursor-pointer items-center gap-1.5 rounded px-2.5 text-xs font-medium transition ${
                          viewMode === mode ? "sg-badge sg-text-strong" : "sg-text-muted sg-row"
                        }`}
                      >
                        <Icon className="h-3.5 w-3.5" />
                        {label}
                      </button>
                    ))}
                  </div>
                </div>

                {/* Multi-View Repository Display (Grid / Compact / Table) */}
                {filteredRows.length === 0 ? (
                  <div className="sg-card rounded-lg border border-dashed py-14 text-center">
                    {activeNav === "starred" && pinnedRows.length === 0 ? (
                      <>
                        <Star className="sg-text-faint mx-auto mb-3 h-6 w-6" />
                        <p className="sg-text-strong text-sm font-semibold">Nothing starred yet</p>
                        <p className="sg-text-muted mt-1 text-xs">
                          Click the star on a repository card to keep it here and at the top of the
                          board.
                        </p>
                      </>
                    ) : (
                      <p className="sg-text-muted text-sm">
                        No repositories match the current filter.
                      </p>
                    )}
                    {(searchQuery ||
                      selectedGroup !== "all" ||
                      statusFilter !== "all" ||
                      onlyChangedOrSync) && (
                      <button
                        type="button"
                        onClick={() => {
                          setSearchQuery("");
                          setSelectedGroup("all");
                          setStatusFilter("all");
                          setOnlyChangedOrSync(false);
                        }}
                        className="sg-pill sg-pill-btn mt-3 cursor-pointer rounded-md border px-3 py-1.5 text-xs"
                      >
                        Clear filters
                      </button>
                    )}
                  </div>
                ) : viewMode === "grid" ? (
                  (() => {
                    const pinnedFiltered = filteredRows.filter((r) => r.pinned);
                    const unpinnedGrouped: Array<[string, InventoryRow[]]> = [];
                    const map = new Map<string, InventoryRow[]>();
                    for (const row of filteredRows) {
                      if (row.pinned && activeNav !== "starred") continue;
                      const g = parentGroupName(row.displayPath);
                      const list = map.get(g);
                      if (list) list.push(row);
                      else map.set(g, [row]);
                    }
                    for (const entry of Array.from(map.entries()).sort((a, b) =>
                      a[0].localeCompare(b[0]),
                    )) {
                      unpinnedGrouped.push(entry);
                    }

                    const renderCheckBadge = (row: InventoryRow) => {
                      const live = itemSyncStates[row.id];
                      if (live?.state === "checking") {
                        return (
                          <span className="inline-flex items-center gap-1 text-[10px] font-medium text-[var(--sg-accent)]">
                            <RefreshCw className="h-2.5 w-2.5 animate-spin" />
                            Checking…
                          </span>
                        );
                      }
                      if (live?.state === "error" || row.lastError) {
                        return (
                          <span
                            title={row.lastError ?? "Check failed"}
                            className="inline-flex items-center gap-1 text-[10px] font-medium text-amber-600 dark:text-amber-400"
                          >
                            <ShieldAlert className="h-2.5 w-2.5" />
                            Check failed
                          </span>
                        );
                      }
                      const effectiveScannedAt = live?.checkedAt ?? row.scannedAt;
                      if (live?.state === "done") {
                        return (
                          <span className="inline-flex items-center gap-1 text-[10px] font-medium text-emerald-600 dark:text-emerald-400">
                            <CheckCircle2 className="h-2.5 w-2.5" />
                            Checked
                          </span>
                        );
                      }
                      if (effectiveScannedAt) {
                        return (
                          <span
                            title={`Last checked: ${formatRelativeScan(effectiveScannedAt)}`}
                            className="sg-text-faint text-[10px]"
                          >
                            Checked {formatRelativeScan(effectiveScannedAt)}
                          </span>
                        );
                      }
                      if (row.kind === "checkout") {
                        return <span className="sg-text-faint text-[10px]">Not checked</span>;
                      }
                      return null;
                    };

                    const renderCard = (row: InventoryRow) => {
                      const isSelected = row.id === selectedItemId;
                      const s = row.status;
                      const uncommittedCount = s ? s.staged + s.unstaged + s.untrackedEntries : 0;
                      const hasRemote = Boolean(s?.upstream);
                      const groupName = parentGroupName(row.displayPath);
                      const col = groupColor(groupName);
                      const healthSegs = repoHealthSegments(row);

                      return (
                        <article
                          key={row.id}
                          onClick={() => handleSelectRow(row)}
                          style={{ borderLeftColor: col.hex, borderLeftWidth: "3px" }}
                          className={`sg-card sg-card-interactive group relative flex min-h-[180px] cursor-pointer flex-col justify-between overflow-hidden rounded-lg border transition ${
                            isSelected ? "ring-1 ring-[var(--sg-accent)]" : ""
                          }`}
                        >
                          <div className="space-y-2.5 p-4 pb-3">
                            {/* Header: Color-Tinted Monogram Avatar + Name/Path + Pin */}
                            <div className="flex items-start justify-between gap-2.5">
                              <div className="flex min-w-0 items-center gap-2.5">
                                {selectMode && (
                                  <input
                                    type="checkbox"
                                    aria-label={`Select ${row.name}`}
                                    checked={selectedBatchIds.includes(row.id)}
                                    onClick={(e) => e.stopPropagation()}
                                    onChange={() => toggleBatchSelection(row.id)}
                                    className="shrink-0 accent-[var(--sg-accent)]"
                                  />
                                )}
                                <span
                                  className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-md border text-xs font-bold tracking-tight ${col.tint}`}
                                >
                                  {repoMonogram(row.name)}
                                </span>
                                <div className="min-w-0">
                                  <h3 className="sg-text-strong truncate text-[14px] font-semibold leading-snug">
                                    <bdi>{row.name}</bdi>
                                  </h3>
                                  <p
                                    title={row.displayPath}
                                    className="font-mono-tabular sg-text-faint truncate text-[11px]"
                                  >
                                    <bdi>{compactPath(row.displayPath)}</bdi>
                                  </p>
                                </div>
                              </div>
                              <div className="flex shrink-0 items-center gap-0.5">
                                <button
                                  type="button"
                                  title={
                                    hiddenIds.includes(row.id)
                                      ? `Unhide ${row.name}`
                                      : `Hide ${row.name}`
                                  }
                                  aria-label={
                                    hiddenIds.includes(row.id)
                                      ? `Unhide ${row.name}`
                                      : `Hide ${row.name}`
                                  }
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    toggleHidden(row.id);
                                  }}
                                  className="sg-text-faint cursor-pointer p-0.5 opacity-0 transition group-hover:opacity-100 hover:sg-text-strong"
                                >
                                  {hiddenIds.includes(row.id) ? (
                                    <Eye className="h-3.5 w-3.5" />
                                  ) : (
                                    <EyeOff className="h-3.5 w-3.5" />
                                  )}
                                </button>
                                <button
                                  type="button"
                                  title={row.pinned ? `Unstar ${row.name}` : `Star ${row.name}`}
                                  aria-label={
                                    row.pinned ? `Unstar ${row.name}` : `Star ${row.name}`
                                  }
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    void runMutation("Saving star…", () =>
                                      saveItemAnnotation(row.id, row.note ?? "", !row.pinned),
                                    );
                                  }}
                                  className={`cursor-pointer p-0.5 transition ${
                                    row.pinned
                                      ? "text-amber-400"
                                      : "sg-text-faint opacity-60 hover:text-amber-400 hover:opacity-100"
                                  }`}
                                >
                                  <Star
                                    className={`h-3.5 w-3.5 ${row.pinned ? "fill-amber-400" : ""}`}
                                  />
                                </button>
                              </div>
                            </div>

                            {/* Version + Lifecycle Badge (active / experimental / maintenance) */}
                            {(row.version || row.lifecycle) && (
                              <div className="flex items-center gap-2 text-[11px]">
                                {row.version && (
                                  <span className="font-mono-tabular sg-text-muted font-medium">
                                    {row.version}
                                  </span>
                                )}
                                {row.lifecycle && (
                                  <span
                                    className={`rounded px-1.5 py-0.5 text-[10px] font-medium ${
                                      row.lifecycle === "active"
                                        ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                                        : row.lifecycle === "experimental"
                                          ? "bg-violet-500/15 text-violet-700 dark:text-violet-300"
                                          : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                                    }`}
                                  >
                                    {row.lifecycle}
                                  </span>
                                )}
                              </div>
                            )}

                            {/* Calm Git status row */}
                            <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs">
                              {row.trust === "untrusted" && row.kind === "checkout" ? (
                                <button
                                  type="button"
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    void runMutation("Trusting…", () => trustItemAndScan(row.id));
                                  }}
                                  className="inline-flex cursor-pointer items-center gap-1 rounded bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-600 dark:text-amber-300"
                                >
                                  <ShieldCheck className="h-3 w-3" />
                                  Trust &amp; scan
                                </button>
                              ) : row.kind === "plain_folder" ? (
                                <span className="sg-text-muted inline-flex items-center gap-1.5">
                                  <Folder className="h-3.5 w-3.5" />
                                  Plain folder
                                </span>
                              ) : s ? (
                                <>
                                  <span className="font-mono-tabular sg-text inline-flex items-center gap-1 font-medium">
                                    <GitBranch className="sg-text-faint h-3 w-3" />
                                    <bdi>{s.detached ? "detached" : (s.branchHead ?? "HEAD")}</bdi>
                                  </span>
                                  {uncommittedCount > 0 ? (
                                    <span className="inline-flex items-center gap-1 text-amber-600 dark:text-amber-400">
                                      <Pencil className="h-3 w-3" />
                                      {uncommittedCount} changed
                                    </span>
                                  ) : !hasRemote ? (
                                    <span className="sg-text-muted inline-flex items-center gap-1">
                                      <CloudOff className="h-3 w-3" />
                                      local only
                                    </span>
                                  ) : (
                                    <span className="inline-flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                                      <CheckCircle2 className="h-3 w-3" />
                                      in sync
                                    </span>
                                  )}
                                  {(s.ahead ?? 0) > 0 && (
                                    <span className="font-mono-tabular text-[11px] font-medium text-sky-600 dark:text-sky-400">
                                      ↑{s.ahead}
                                    </span>
                                  )}
                                  {(s.behind ?? 0) > 0 && (
                                    <span className="font-mono-tabular text-[11px] font-medium text-violet-600 dark:text-violet-400">
                                      ↓{s.behind}
                                    </span>
                                  )}
                                  {s.stashCount > 0 && (
                                    <span className="rounded border border-violet-500/30 bg-violet-500/10 px-1.5 py-0.5 text-[10px] font-medium text-violet-600 dark:text-violet-300">
                                      {s.stashCount} stash
                                    </span>
                                  )}
                                  {s.conflicts > 0 && (
                                    <span className="rounded bg-red-500/15 px-1.5 py-0.5 text-[10px] font-medium text-red-600 dark:text-red-300">
                                      !{s.conflicts}
                                    </span>
                                  )}
                                </>
                              ) : (
                                <span className="sg-text-faint">{row.trust}</span>
                              )}
                            </div>

                            {/* Detected Stack, Type, Cadence, and Remote/Local Pills */}
                            <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                              {row.category && (
                                <span className="sg-badge rounded px-1.5 py-0.5 font-medium">
                                  {row.category}
                                </span>
                              )}
                              {row.projectType && (
                                <span className="sg-badge rounded px-1.5 py-0.5">
                                  {row.projectType}
                                </span>
                              )}
                              {row.cadence && (
                                <span
                                  className={`rounded px-1.5 py-0.5 font-medium ${
                                    row.cadence === "daily"
                                      ? "bg-rose-500/15 text-rose-700 dark:text-rose-300"
                                      : row.cadence === "weekly"
                                        ? "bg-sky-500/15 text-sky-700 dark:text-sky-300"
                                        : "sg-badge"
                                  }`}
                                >
                                  {row.cadence}
                                </span>
                              )}
                              {row.kind === "checkout" && s && (
                                <span
                                  className={`inline-flex items-center gap-1 rounded px-1.5 py-0.5 ${
                                    hasRemote
                                      ? "bg-sky-500/12 text-sky-700 dark:text-sky-300"
                                      : "bg-red-500/12 text-red-700 dark:text-red-300"
                                  }`}
                                >
                                  {hasRemote ? (
                                    <>
                                      <Cloud className="h-3 w-3" />
                                      remote
                                    </>
                                  ) : (
                                    <>
                                      <Monitor className="h-3 w-3" />
                                      local
                                    </>
                                  )}
                                </span>
                              )}
                              <span className={`font-medium ${col.text}`}>#{groupName}</span>
                            </div>

                            {/* Auto-detected Description (from package.json / Cargo.toml / README) or User Note */}
                            {(row.note?.trim() || row.description) && (
                              <p
                                title={row.note?.trim() || row.description || undefined}
                                className="sg-text-muted line-clamp-2 text-xs leading-relaxed"
                              >
                                <bdi>{row.note?.trim() ? row.note : row.description}</bdi>
                              </p>
                            )}

                            {/* Latest Commit Subject + Relative Time (Repo Board style) */}
                            {row.lastCommitSubject && (
                              <div className="flex items-center justify-between gap-2 text-[11px]">
                                <span title={row.lastCommitSubject} className="sg-text truncate">
                                  <bdi>{row.lastCommitSubject}</bdi>
                                </span>
                                <span className="sg-text-faint shrink-0">
                                  {formatShortRelativeDate(row.lastCommitEpoch, row.scannedAt)}
                                </span>
                              </div>
                            )}
                          </div>

                          {/* Fast-Action Footer (Open + VS Code + Terminal + Remote Web + Copy + Pull/Push/Fetch) */}
                          <div className="sg-border flex items-center justify-between border-t px-4 py-2 text-[11px]">
                            <div className="flex items-center gap-1">
                              <button
                                type="button"
                                title={`Open ${row.name} in File Explorer`}
                                aria-label={`Open ${row.name} in File Explorer`}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  void handleLaunch(row.id, "explorer");
                                }}
                                className="sg-pill sg-pill-btn inline-flex cursor-pointer items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium transition"
                              >
                                <FolderOpen className="h-3 w-3" />
                                Open
                              </button>
                              <button
                                type="button"
                                title="Open in VS Code"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  void handleLaunch(row.id, "vscode");
                                }}
                                className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                              >
                                <Code2 className="h-3.5 w-3.5" />
                              </button>
                              <button
                                type="button"
                                title="Open Terminal"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  void handleLaunch(row.id, "terminal");
                                }}
                                className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                              >
                                <Terminal className="h-3.5 w-3.5" />
                              </button>
                              {row.remoteWebUrl && (
                                <button
                                  type="button"
                                  title={`Open remote: ${row.remoteWebUrl}`}
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    void handleLaunch(row.id, "remote");
                                  }}
                                  className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                                >
                                  <Globe className="h-3.5 w-3.5" />
                                </button>
                              )}
                              <button
                                type="button"
                                title="Copy local path"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  void navigator.clipboard?.writeText(row.displayPath);
                                  setCopiedId(row.id);
                                  setTimeout(() => setCopiedId(null), 1500);
                                }}
                                className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                              >
                                {copiedId === row.id ? (
                                  <Check className="h-3.5 w-3.5 text-emerald-500" />
                                ) : (
                                  <Copy className="h-3.5 w-3.5" />
                                )}
                              </button>
                            </div>

                            <div className="flex items-center gap-1.5">
                              {renderCheckBadge(row)}
                              {row.kind === "checkout" &&
                                row.trust === "trusted" &&
                                (s?.behind ?? 0) > 0 && (
                                  <button
                                    type="button"
                                    title={`Pull (${s?.behind} behind)`}
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      void runMutation(
                                        "Pulling…",
                                        () => pullFastForward(row.id),
                                        `Pulled ${row.name}.`,
                                      );
                                    }}
                                    className="sg-row cursor-pointer rounded p-1 text-amber-600 dark:text-amber-400"
                                  >
                                    <Download className="h-3.5 w-3.5" />
                                  </button>
                                )}
                              {row.kind === "checkout" &&
                                row.trust === "trusted" &&
                                (s?.ahead ?? 0) > 0 && (
                                  <button
                                    type="button"
                                    title={`Push (${s?.ahead} ahead)`}
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      void runMutation(
                                        "Preparing review…",
                                        () => startPushPreview(row.id),
                                        `Pushed ${row.name}.`,
                                      );
                                    }}
                                    className="sg-row cursor-pointer rounded p-1 text-sky-600 dark:text-sky-400"
                                  >
                                    <Upload className="h-3.5 w-3.5" />
                                  </button>
                                )}
                              {row.kind === "checkout" && row.trust === "trusted" && (
                                <button
                                  type="button"
                                  title="Fetch"
                                  onClick={(e) => {
                                    e.stopPropagation();
                                    void runMutation("Fetching…", () => fetchItem(row.id));
                                  }}
                                  className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                                >
                                  <RefreshCw className="h-3 w-3" />
                                </button>
                              )}
                            </div>
                          </div>

                          {/* Bottom Multi-Segment Health Color Bar */}
                          <div className="flex h-[3px] w-full">
                            {healthSegs.map((seg, idx) => (
                              <span
                                key={`${row.id}-seg-${idx}`}
                                style={seg.striped ? undefined : { backgroundColor: seg.color }}
                                className={`h-full flex-1 ${seg.striped ? "sg-hazard-stripe" : ""}`}
                              />
                            ))}
                          </div>
                        </article>
                      );
                    };

                    return (
                      <div className="space-y-5">
                        {/* Pinned Section fixed at top (Repo Board style) */}
                        {pinnedFiltered.length > 0 && activeNav !== "starred" && (
                          <section className="space-y-2.5">
                            <button
                              type="button"
                              onClick={() => toggleGroup("__pinned__")}
                              className="sg-text-muted flex cursor-pointer items-center gap-2 text-xs font-medium hover:sg-text-strong"
                            >
                              {collapsedGroups.includes("__pinned__") ? (
                                <ChevronRight className="h-3.5 w-3.5" />
                              ) : (
                                <ChevronDown className="h-3.5 w-3.5" />
                              )}
                              <Pin className="h-3.5 w-3.5 text-amber-400" />
                              <span className="sg-text-strong font-semibold">Pinned</span>
                              <span className="font-mono-tabular sg-text-faint">
                                {pinnedFiltered.length}
                              </span>
                            </button>
                            {!collapsedGroups.includes("__pinned__") && (
                              <div className="sg-repo-grid grid grid-cols-1 gap-3.5 md:grid-cols-2 xl:grid-cols-3">
                                {pinnedFiltered.map(renderCard)}
                              </div>
                            )}
                          </section>
                        )}

                        {/* Color-Dotted Collapsible Group Sections */}
                        {unpinnedGrouped.map(([group, rows]) => {
                          const isCollapsed = collapsedGroups.includes(group);
                          const col = groupColor(group);
                          return (
                            <section key={group} className="space-y-2.5">
                              <button
                                type="button"
                                onClick={() => toggleGroup(group)}
                                className="sg-text-muted flex cursor-pointer items-center gap-2 text-xs font-medium hover:sg-text-strong"
                              >
                                {isCollapsed ? (
                                  <ChevronRight className="h-3.5 w-3.5" />
                                ) : (
                                  <ChevronDown className="h-3.5 w-3.5" />
                                )}
                                <span
                                  style={{ backgroundColor: col.hex }}
                                  className="h-2.5 w-2.5 rounded-full"
                                />
                                <span className="sg-text-strong font-semibold">{group}</span>
                                <span className="font-mono-tabular sg-text-faint">
                                  {rows.length}
                                </span>
                              </button>
                              {!isCollapsed && (
                                <div className="sg-repo-grid grid grid-cols-1 gap-3.5 md:grid-cols-2 xl:grid-cols-3">
                                  {rows.map(renderCard)}
                                </div>
                              )}
                            </section>
                          );
                        })}
                      </div>
                    );
                  })()
                ) : viewMode === "compact" ? (
                  <div className="sg-table divide-y divide-[var(--sg-border)] overflow-hidden rounded-lg border text-xs">
                    {filteredRows.map((row) => {
                      const s = row.status;
                      const isSelected = row.id === selectedItemId;
                      return (
                        <div
                          key={row.id}
                          onClick={() => handleSelectRow(row)}
                          className={`flex cursor-pointer items-center justify-between gap-3 px-3.5 py-2 transition ${
                            isSelected ? "sg-row-selected" : "sg-row"
                          }`}
                        >
                          <div className="flex min-w-0 items-center gap-2.5">
                            {selectMode && (
                              <input
                                type="checkbox"
                                aria-label={`Select ${row.name}`}
                                checked={selectedBatchIds.includes(row.id)}
                                onClick={(e) => e.stopPropagation()}
                                onChange={() => toggleBatchSelection(row.id)}
                                className="shrink-0 accent-[var(--sg-accent)]"
                              />
                            )}
                            <FolderGit2 className="h-3.5 w-3.5 shrink-0 text-[var(--sg-accent)]" />
                            <span className="sg-text-strong truncate font-semibold">
                              <bdi>{row.name}</bdi>
                            </span>
                            {s?.branchHead && (
                              <span className="font-mono-tabular sg-text-muted text-[11px]">
                                {s.branchHead}
                              </span>
                            )}
                          </div>
                          <div className="font-mono-tabular flex shrink-0 items-center gap-2 text-[11px]">
                            {s ? (
                              <>
                                {s.staged > 0 && (
                                  <span className="text-emerald-500">+{s.staged}</span>
                                )}
                                {s.unstaged > 0 && (
                                  <span className="text-amber-500">~{s.unstaged}</span>
                                )}
                                {s.untrackedEntries > 0 && (
                                  <span className="sg-text-muted">?{s.untrackedEntries}</span>
                                )}
                                {(s.ahead ?? 0) > 0 && (
                                  <span className="text-[var(--sg-accent)]">↑{s.ahead}</span>
                                )}
                                {(s.behind ?? 0) > 0 && (
                                  <span className="text-[var(--sg-tag-1)]">↓{s.behind}</span>
                                )}
                              </>
                            ) : (
                              <span className="sg-text-faint">{row.trust}</span>
                            )}
                            <ChevronRight className="sg-text-faint h-3.5 w-3.5" />
                          </div>
                        </div>
                      );
                    })}
                  </div>
                ) : (
                  <div className="sg-table overflow-x-auto rounded-lg border">
                    <table aria-label="Local projects" className="w-full border-collapse text-left">
                      <thead>
                        <tr className="sg-chrome sg-border sg-text-muted border-b text-[11px] font-medium">
                          {selectMode && <th className="w-8 px-2 py-2.5" />}
                          <th className="px-4 py-2.5">
                            <button
                              type="button"
                              onClick={() => setSort("name")}
                              className="inline-flex cursor-pointer items-center gap-1 hover:sg-text-strong"
                            >
                              Project
                              {sortField === "name" &&
                                (sortAsc ? (
                                  <ArrowUp className="h-3 w-3" />
                                ) : (
                                  <ArrowDown className="h-3 w-3" />
                                ))}
                            </button>
                          </th>
                          <th className="px-3 py-2.5">
                            <button
                              type="button"
                              onClick={() => setSort("branch")}
                              className="inline-flex cursor-pointer items-center gap-1 hover:sg-text-strong"
                            >
                              Branch
                              {sortField === "branch" &&
                                (sortAsc ? (
                                  <ArrowUp className="h-3 w-3" />
                                ) : (
                                  <ArrowDown className="h-3 w-3" />
                                ))}
                            </button>
                          </th>
                          <th className="px-3 py-2.5">Last commit</th>
                          <th className="px-3 py-2.5">Local changes</th>
                          <th className="px-3 py-2.5">To push</th>
                          <th className="px-3 py-2.5">To pull</th>
                          <th className="px-3 py-2.5">Last scan</th>
                          <th className="px-4 py-2.5 text-right" />
                        </tr>
                      </thead>

                      <tbody
                        onKeyDown={handleTableKeyDown}
                        className="divide-y divide-[var(--sg-border)] text-xs"
                      >
                        {groupedRows.map(([group, rows]) => {
                          const isCollapsed = collapsedGroups.includes(group);
                          const groupAttention = rows.filter((r) => r.needsAttention).length;
                          return (
                            <Fragment key={group}>
                              <tr
                                onClick={() => toggleGroup(group)}
                                className="cursor-pointer sg-group sg-row"
                              >
                                <td colSpan={selectMode ? 9 : 8} className="px-3 py-2">
                                  <div className="flex items-center gap-2 text-xs">
                                    {isCollapsed ? (
                                      <ChevronRight className="h-3.5 w-3.5 sg-text-muted" />
                                    ) : (
                                      <ChevronDown className="h-3.5 w-3.5 sg-text-muted" />
                                    )}
                                    <Folder className="h-3.5 w-3.5 text-[var(--sg-accent)]" />
                                    <span className="font-semibold sg-text-strong">{group}</span>
                                    <span className="sg-text-muted">
                                      {rows.length}{" "}
                                      {rows.length === 1 ? "repository" : "repositories"}
                                    </span>
                                    {groupAttention > 0 && (
                                      <span className="font-medium text-[var(--sg-danger)]">
                                        {groupAttention} need attention
                                      </span>
                                    )}
                                  </div>
                                </td>
                              </tr>

                              {!isCollapsed &&
                                rows.map((row) => {
                                  const isSelected = row.id === selectedItemId;
                                  const s = row.status;
                                  const isClean =
                                    s &&
                                    s.staged === 0 &&
                                    s.unstaged === 0 &&
                                    s.untrackedEntries === 0 &&
                                    s.conflicts === 0 &&
                                    s.stashCount === 0;
                                  return (
                                    <tr
                                      key={row.id}
                                      tabIndex={0}
                                      aria-selected={isSelected}
                                      onClick={() => handleSelectRow(row)}
                                      onKeyDown={(e) => {
                                        if (e.key === "Enter") handleSelectRow(row);
                                      }}
                                      className={`group cursor-pointer transition ${
                                        isSelected
                                          ? "sg-row-selected"
                                          : "sg-row  focus:outline-none"
                                      }`}
                                    >
                                      {selectMode && (
                                        <td
                                          className="px-2 py-2.5"
                                          onClick={(e) => e.stopPropagation()}
                                        >
                                          <input
                                            type="checkbox"
                                            aria-label={`Select ${row.name}`}
                                            checked={selectedBatchIds.includes(row.id)}
                                            onChange={() => toggleBatchSelection(row.id)}
                                            className="accent-[var(--sg-accent)]"
                                          />
                                        </td>
                                      )}
                                      {/* Repository + SQLite-backed Star + Compact Path */}
                                      <td className="px-4 py-2.5">
                                        <div className="flex items-start gap-2">
                                          <button
                                            type="button"
                                            title={
                                              row.pinned ? `Unstar ${row.name}` : `Star ${row.name}`
                                            }
                                            aria-label={
                                              row.pinned ? `Unstar ${row.name}` : `Star ${row.name}`
                                            }
                                            onClick={(e) => {
                                              e.stopPropagation();
                                              void runMutation("Saving star…", () =>
                                                saveItemAnnotation(
                                                  row.id,
                                                  row.note ?? "",
                                                  !row.pinned,
                                                ),
                                              );
                                            }}
                                            className={`mt-0.5 cursor-pointer transition ${
                                              row.pinned
                                                ? "text-amber-400"
                                                : "sg-text-faint opacity-60 hover:text-amber-600 hover:opacity-100 dark:hover:text-amber-300"
                                            }`}
                                          >
                                            <Star
                                              className={`h-3.5 w-3.5 ${row.pinned ? "fill-amber-400" : ""}`}
                                            />
                                          </button>
                                          <div className="min-w-0">
                                            <div className="font-semibold sg-text-strong">
                                              <bdi>{row.name}</bdi>
                                            </div>
                                            <div
                                              title={row.displayPath}
                                              className="font-mono-tabular truncate text-[11px] sg-text-faint"
                                            >
                                              <bdi>{compactPath(row.displayPath)}</bdi>
                                            </div>
                                          </div>
                                        </div>
                                      </td>

                                      {/* Branch + Upstream */}
                                      <td className="px-3 py-2.5">
                                        {s ? (
                                          <div className="font-mono-tabular">
                                            <div className="flex items-center gap-1 sg-text">
                                              <GitBranch className="h-3 w-3 sg-text-muted" />
                                              <bdi>{s.branchHead ?? "(detached)"}</bdi>
                                            </div>
                                            <div className="text-[11px] sg-text-faint">
                                              → <bdi>{s.upstream ?? "no upstream"}</bdi>
                                            </div>
                                          </div>
                                        ) : (
                                          <span className="sg-text-faint">—</span>
                                        )}
                                      </td>

                                      {/* Last Commit (Author + DD/MM/YYYY HH:MM) */}
                                      <td className="px-3 py-2.5">
                                        {row.lastCommitAuthor ? (
                                          <div>
                                            <div className="font-medium sg-text">
                                              {row.lastCommitAuthor}
                                            </div>
                                            <div className="font-mono-tabular text-[11px] sg-text-faint">
                                              {formatCommitDate(row.lastCommitEpoch)}
                                            </div>
                                          </div>
                                        ) : (
                                          <span className="sg-text-faint">—</span>
                                        )}
                                      </td>

                                      {/* Local changes pills */}
                                      <td className="px-3 py-2.5">
                                        {row.kind === "plain_folder" ? (
                                          <span className="rounded sg-badge px-2 py-0.5 text-[11px] sg-text-muted">
                                            Folder
                                          </span>
                                        ) : row.trust === "untrusted" ? (
                                          <button
                                            type="button"
                                            onClick={(e) => {
                                              e.stopPropagation();
                                              void runMutation("Trusting…", () =>
                                                trustItemAndScan(row.id),
                                              );
                                            }}
                                            className="inline-flex cursor-pointer items-center gap-1 rounded bg-amber-500/15 px-2 py-0.5 text-[11px] font-medium text-amber-600 dark:text-amber-300 ring-1 ring-amber-500/30 hover:bg-amber-500/25"
                                          >
                                            <ShieldCheck className="h-3 w-3" />
                                            Trust &amp; scan
                                          </button>
                                        ) : isClean ? (
                                          <span className="inline-flex items-center gap-1 sg-text-muted">
                                            <Check className="h-3.5 w-3.5 sg-text-faint" />
                                            clean
                                          </span>
                                        ) : s ? (
                                          <div className="font-mono-tabular flex flex-wrap items-center gap-1 text-[11px] font-medium">
                                            {s.staged > 0 && (
                                              <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-emerald-600 dark:text-emerald-300">
                                                +{s.staged}
                                              </span>
                                            )}
                                            {s.unstaged > 0 && (
                                              <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-amber-600 dark:text-amber-300">
                                                ~{s.unstaged}
                                              </span>
                                            )}
                                            {s.untrackedEntries > 0 && (
                                              <span className="rounded sg-badge px-1.5 py-0.5 sg-text">
                                                ?{s.untrackedEntries}
                                              </span>
                                            )}
                                            {s.conflicts > 0 && (
                                              <span className="rounded bg-red-500/25 px-1.5 py-0.5 text-red-600 dark:text-red-300">
                                                !{s.conflicts}
                                              </span>
                                            )}
                                            {s.stashCount > 0 && (
                                              <span className="rounded sg-badge px-1.5 py-0.5 sg-text">
                                                stash {s.stashCount}
                                              </span>
                                            )}
                                          </div>
                                        ) : (
                                          <span className="sg-text-faint">—</span>
                                        )}
                                      </td>

                                      {/* To push */}
                                      <td className="font-mono-tabular px-3 py-2.5">
                                        {s && (s.ahead ?? 0) > 0 ? (
                                          <span className="font-medium text-[var(--sg-accent)]">
                                            ↑ {s.ahead}
                                          </span>
                                        ) : (
                                          <span className="sg-text-faint">0</span>
                                        )}
                                      </td>

                                      {/* To pull */}
                                      <td className="font-mono-tabular px-3 py-2.5">
                                        {s && (s.behind ?? 0) > 0 ? (
                                          <span className="font-medium text-[var(--sg-tag-1)]">
                                            ↓ {s.behind}
                                          </span>
                                        ) : (
                                          <span className="sg-text-faint">0</span>
                                        )}
                                      </td>

                                      {/* Last scan */}
                                      <td className="px-3 py-2.5 sg-text-muted">
                                        {itemSyncStates[row.id]?.state === "checking" ? (
                                          <span className="inline-flex items-center gap-1 text-[var(--sg-accent)]">
                                            <RefreshCw className="h-3 w-3 animate-spin" />
                                            Checking…
                                          </span>
                                        ) : itemSyncStates[row.id]?.state === "error" ||
                                          row.lastError ? (
                                          <span
                                            title={row.lastError ?? "Check failed"}
                                            className="inline-flex items-center gap-1 text-amber-600 dark:text-amber-400"
                                          >
                                            <ShieldAlert className="h-3 w-3" />
                                            Failed
                                          </span>
                                        ) : itemSyncStates[row.id]?.state === "done" ? (
                                          <span className="inline-flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                                            <CheckCircle2 className="h-3 w-3" />
                                            Checked just now
                                          </span>
                                        ) : row.scannedAt ? (
                                          formatRelativeScan(row.scannedAt)
                                        ) : (
                                          <span className="sg-text-faint">Not checked</span>
                                        )}
                                      </td>

                                      {/* Per-row Fetch + Launchers + Inspector chevron */}
                                      <td className="px-4 py-2.5 text-right">
                                        <div className="inline-flex items-center gap-1">
                                          {row.kind === "checkout" && row.trust === "trusted" && (
                                            <button
                                              type="button"
                                              title="Fetch origin"
                                              aria-label={`Fetch ${row.name}`}
                                              onClick={(e) => {
                                                e.stopPropagation();
                                                void runMutation(
                                                  "Fetching…",
                                                  () => fetchItem(row.id),
                                                  `Fetched ${row.name}.`,
                                                );
                                              }}
                                              className="cursor-pointer rounded p-1 sg-text-muted transition sg-row hover:text-[var(--sg-accent)]"
                                            >
                                              <Download className="h-3.5 w-3.5" />
                                            </button>
                                          )}
                                          <button
                                            type="button"
                                            title="Open in VS Code"
                                            aria-label={`Open ${row.name} in VS Code`}
                                            onClick={(e) => {
                                              e.stopPropagation();
                                              void handleLaunch(row.id, "vscode");
                                            }}
                                            className="cursor-pointer rounded p-1 sg-text-faint opacity-0 transition group-hover:opacity-100 sg-row hover:text-sky-300"
                                          >
                                            <Code2 className="h-3.5 w-3.5" />
                                          </button>
                                          <ChevronRight className="h-4 w-4 sg-text-faint group-hover:sg-text" />
                                        </div>
                                      </td>
                                    </tr>
                                  );
                                })}
                            </Fragment>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            )}
          </main>

          {/* Right Slide-Over Inspector with Git Actions & Notes */}
          {selectedRow && (
            <aside
              aria-label="Checkout inspector"
              className="sg-chrome sg-border flex w-[410px] shrink-0 flex-col border-l"
            >
              <div className="flex items-start justify-between gap-2 border-b sg-border p-4">
                <div className="min-w-0">
                  <h2 className="truncate text-sm font-semibold sg-text-strong">
                    <bdi>{selectedRow.name}</bdi>
                  </h2>
                  <p className="font-mono-tabular mt-0.5 truncate text-[11px] sg-text-muted">
                    <bdi>{selectedRow.displayPath}</bdi>
                  </p>
                </div>
                <button
                  type="button"
                  aria-label="Close inspector"
                  onClick={() => selectItem(null)}
                  className="cursor-pointer rounded p-1 sg-text-muted hover:sg-badge hover:sg-text-strong"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>

              {/* Action Bar */}
              <div className="flex flex-wrap items-center gap-1.5 border-b sg-border px-4 py-2.5">
                <button
                  type="button"
                  onClick={() => {
                    void navigator.clipboard?.writeText(selectedRow.displayPath);
                    setCopiedId(selectedRow.id);
                    setTimeout(() => setCopiedId(null), 1500);
                  }}
                  className="inline-flex cursor-pointer items-center gap-1 rounded border sg-border-strong sg-badge px-2 py-1 text-xs sg-text sg-row"
                >
                  {copiedId === selectedRow.id ? (
                    <Check className="h-3.5 w-3.5 text-[var(--sg-accent)]" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  {copiedId === selectedRow.id ? "Copied" : "Copy"}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    void handleLaunch(selectedRow.id, "vscode");
                  }}
                  className="inline-flex cursor-pointer items-center gap-1 rounded border sg-border-strong sg-badge px-2 py-1 text-xs sg-text sg-row"
                >
                  <Code2 className="h-3.5 w-3.5 text-sky-400" />
                  Code
                </button>
                <button
                  type="button"
                  onClick={() => {
                    void handleLaunch(selectedRow.id, "terminal");
                  }}
                  className="inline-flex cursor-pointer items-center gap-1 rounded border sg-border-strong sg-badge px-2 py-1 text-xs sg-text sg-row"
                >
                  <Terminal className="h-3.5 w-3.5 text-[var(--sg-accent)]" />
                  Term
                </button>
                <button
                  type="button"
                  title="Reveal this folder in File Explorer"
                  onClick={() => {
                    void handleLaunch(selectedRow.id, "explorer");
                  }}
                  className="inline-flex cursor-pointer items-center gap-1 rounded border sg-border-strong sg-badge px-2 py-1 text-xs sg-text sg-row"
                >
                  <FolderOpen className="h-3.5 w-3.5 text-amber-400" />
                  Reveal folder
                </button>
                {selectedRow.kind === "checkout" && selectedRow.trust === "trusted" && (
                  <>
                    <button
                      type="button"
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      onClick={() => {
                        void runMutation(
                          "Pulling…",
                          () => pullFastForward(selectedRow.id),
                          "Fast-forward pull completed.",
                        );
                      }}
                      className="inline-flex cursor-pointer items-center gap-1 rounded border sg-border-strong sg-badge px-2 py-1 text-xs text-purple-600 dark:text-purple-300 sg-row"
                    >
                      <Download className="h-3.5 w-3.5" />
                      Pull FF
                    </button>
                    <button
                      type="button"
                      disabled={busyAction !== null || !wantsPaintedBackdrop}
                      onClick={() => {
                        void runMutation(
                          "Preparing review…",
                          () => startPushPreview(selectedRow.id),
                          "Branch pushed.",
                        );
                      }}
                      className="inline-flex cursor-pointer items-center gap-1 rounded bg-[var(--sg-accent)]/20 px-2 py-1 text-xs font-medium text-[var(--sg-accent)] ring-1 ring-[var(--sg-accent)]/40 hover:bg-[var(--sg-accent)]/30"
                    >
                      <Upload className="h-3.5 w-3.5" />
                      Push
                    </button>
                  </>
                )}
                {(selectedRow.kind === "plain_folder" ||
                  (selectedRow.kind === "checkout" && !selectedRow.remoteWebUrl)) && (
                  <button
                    type="button"
                    disabled={busyAction !== null || !wantsPaintedBackdrop}
                    onClick={() => setPublishModalOpen(true)}
                    className="inline-flex cursor-pointer items-center gap-1 rounded bg-[var(--sg-accent)]/20 px-2 py-1 text-xs font-medium text-[var(--sg-accent)] ring-1 ring-[var(--sg-accent)]/40 hover:bg-[var(--sg-accent)]/30"
                  >
                    <Cloud className="h-3.5 w-3.5" />
                    Publish…
                  </button>
                )}
              </div>

              <div role="tablist" className="flex flex-wrap gap-1 border-b sg-border px-4 py-2">
                {(["overview", "branches", "changes", "history", "remotes", "notes"] as const).map(
                  (tab) => (
                    <button
                      key={tab}
                      type="button"
                      role="tab"
                      aria-selected={inspectorTab === tab}
                      onClick={() => setInspectorTab(tab)}
                      className={`cursor-pointer rounded px-2.5 py-1 text-xs font-medium capitalize transition ${
                        inspectorTab === tab
                          ? "sg-badge sg-text-strong"
                          : "sg-text-muted hover:sg-group hover:sg-text"
                      }`}
                    >
                      {tab}
                    </button>
                  ),
                )}
              </div>

              <div className="flex-1 overflow-y-auto p-4">
                {inspectorTab === "overview" && (
                  <dl className="grid grid-cols-[95px_1fr] gap-y-3 text-xs">
                    <dt className="sg-text-muted">Kind</dt>
                    <dd className="font-medium sg-text">{selectedRow.kind}</dd>
                    <dt className="sg-text-muted">Trust</dt>
                    <dd className="font-medium sg-text">{selectedRow.trust}</dd>
                    <dt className="sg-text-muted">Branch</dt>
                    <dd className="font-mono-tabular sg-text">
                      <bdi>{selectedRow.status?.branchHead ?? "—"}</bdi>
                    </dd>
                    <dt className="sg-text-muted">Upstream</dt>
                    <dd className="font-mono-tabular sg-text">
                      <bdi>{selectedRow.status?.upstream ?? "None"}</bdi>
                    </dd>
                    <dt className="sg-text-muted">Last commit</dt>
                    <dd className="sg-text">
                      {selectedRow.lastCommitAuthor
                        ? `${selectedRow.lastCommitAuthor} · ${formatCommitDate(selectedRow.lastCommitEpoch)}`
                        : "—"}
                    </dd>
                    <dt className="sg-text-muted">Project</dt>
                    <dd>
                      <select
                        aria-label={`Project for ${selectedRow.name}`}
                        disabled={busyAction !== null}
                        value={selectedRow.projectId ?? ""}
                        onChange={(e) => {
                          const next = e.currentTarget.value || null;
                          void runMutation("Updating project…", () =>
                            assignItemToProject(selectedRow.id, next),
                          );
                        }}
                        className="sg-border-strong sg-canvas sg-text-strong w-full max-w-[220px] rounded border px-2 py-1 text-xs focus:border-[var(--sg-accent)] focus:outline-none disabled:opacity-50"
                      >
                        <option value="">Unassigned</option>
                        {snapshot.projects
                          .filter((p) => !p.archived || p.id === selectedRow.projectId)
                          .map((p) => (
                            <option key={p.id} value={p.id}>
                              {p.label}
                              {p.archived ? " (archived)" : ""}
                            </option>
                          ))}
                      </select>
                    </dd>
                    <dt className="sg-text-muted">Stashes</dt>
                    <dd className="font-mono-tabular sg-text">
                      {selectedRow.status?.stashCount ?? 0}
                    </dd>
                    <dt className="sg-text-muted">Tags</dt>
                    <dd className="space-y-1.5">
                      <div className="flex flex-wrap gap-1">
                        {snapshot.tags.map((t) => {
                          const assigned = selectedRow.tagIds.includes(t.id);
                          return (
                            <span
                              key={t.id}
                              className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] transition ${
                                assigned
                                  ? "border-[var(--sg-accent)]/60 bg-[var(--sg-accent)]/15 text-[var(--sg-accent)]"
                                  : "sg-border sg-canvas sg-text-muted"
                              }`}
                            >
                              <button
                                type="button"
                                disabled={busyAction !== null}
                                onClick={() => {
                                  void runMutation("Updating tag…", () =>
                                    toggleItemTag(selectedRow.id, t.id, !assigned),
                                  );
                                }}
                                className="cursor-pointer font-medium"
                              >
                                #{t.label}
                              </button>
                              <button
                                type="button"
                                title={`Delete tag ${t.label}`}
                                disabled={busyAction !== null}
                                onClick={() => {
                                  void runMutation("Deleting tag…", () => deleteTag(t.id));
                                }}
                                className="cursor-pointer opacity-60 hover:opacity-100"
                              >
                                ×
                              </button>
                            </span>
                          );
                        })}
                      </div>
                      <form
                        onSubmit={(e) => {
                          e.preventDefault();
                          const trimmed = newTagDraft.trim();
                          if (!trimmed) return;
                          setNewTagDraft("");
                          void runMutation("Creating tag…", () => createTag(trimmed));
                        }}
                        className="flex gap-1"
                      >
                        <input
                          aria-label="New tag name"
                          value={newTagDraft}
                          onChange={(e) => setNewTagDraft(e.currentTarget.value)}
                          placeholder="Add tag…"
                          className="sg-border-strong sg-canvas sg-text-strong w-28 rounded border px-2 py-0.5 text-[11px] focus:border-[var(--sg-accent)] focus:outline-none"
                        />
                        <button
                          type="submit"
                          disabled={busyAction !== null || !newTagDraft.trim()}
                          className="sg-btn-secondary cursor-pointer rounded border px-2 py-0.5 text-[11px] disabled:opacity-50"
                        >
                          Add
                        </button>
                      </form>
                    </dd>
                  </dl>
                )}

                {inspectorTab === "branches" &&
                  (selectedRow.kind === "checkout" && selectedRow.trust === "trusted" ? (
                    <BranchesStashesPanel
                      itemId={selectedRow.id}
                      disabled={busyAction !== null}
                      onSnapshotUpdated={(updated, notice) => {
                        queryClient.setQueryData(["dashboardSnapshot"], updated);
                        setActionNotice(notice);
                        setTimeout(() => {
                          if (mountedRef.current) setActionNotice(null);
                        }, 3000);
                      }}
                    />
                  ) : (
                    <p className="sg-text-muted text-xs">
                      Trust this Git checkout first to manage branches and stashes.
                    </p>
                  ))}

                {inspectorTab === "changes" && (
                  <div className="space-y-4">
                    {detailLoading ? (
                      <p className="text-xs sg-text-muted">Loading changed files…</p>
                    ) : detail && detail.changedFiles.length > 0 ? (
                      <>
                        <ul className="font-mono-tabular space-y-1.5 text-xs">
                          {detail.changedFiles.map((f, idx) => {
                            const checked = selectedPaths.includes(f.path);
                            return (
                              <li key={`${f.path}-${idx}`} className="space-y-1">
                                <div className="flex items-start justify-between gap-1.5 rounded sg-canvas px-2.5 py-1.5 hover:bg-black/5 dark:hover:bg-white/5">
                                  <label className="flex min-w-0 flex-1 cursor-pointer items-start gap-2">
                                    <input
                                      type="checkbox"
                                      checked={checked}
                                      onChange={(e) => {
                                        if (e.currentTarget.checked) {
                                          setSelectedPaths((prev) => [...prev, f.path]);
                                        } else {
                                          setSelectedPaths((prev) =>
                                            prev.filter((p) => p !== f.path),
                                          );
                                        }
                                      }}
                                      className="mt-0.5 accent-[var(--sg-accent)]"
                                    />
                                    <span
                                      className={`shrink-0 rounded px-1 font-semibold ${
                                        f.conflict
                                          ? "bg-red-500/20 text-red-600 dark:text-red-300"
                                          : f.untracked
                                            ? "sg-badge sg-text"
                                            : "bg-amber-500/20 text-amber-600 dark:text-amber-300"
                                      }`}
                                    >
                                      {f.conflict
                                        ? "!"
                                        : f.untracked
                                          ? "?"
                                          : `${f.staged ?? "."}${f.unstaged ?? "."}`}
                                    </span>
                                    <bdi className="break-all sg-text">{f.path}</bdi>
                                  </label>
                                  <div className="flex shrink-0 items-center gap-1">
                                    <button
                                      type="button"
                                      onClick={() => {
                                        if (activeFileDiff?.path === f.path) {
                                          setActiveFileDiff(null);
                                          return;
                                        }
                                        void getFileDiff(selectedRow.id, f.path)
                                          .then((output) =>
                                            setActiveFileDiff({ path: f.path, output }),
                                          )
                                          .catch((err: unknown) =>
                                            setActionError(normalizeIpcError(err)),
                                          );
                                      }}
                                      className="sg-btn-secondary cursor-pointer rounded border px-1.5 py-0.5 text-[10px]"
                                    >
                                      {activeFileDiff?.path === f.path ? "Hide" : "Diff"}
                                    </button>
                                    {!f.untracked && (
                                      <button
                                        type="button"
                                        title={`Discard changes to ${f.path}`}
                                        disabled={busyAction !== null}
                                        onClick={() => {
                                          void runMutation(
                                            "Discarding…",
                                            () => discardFileChanges(selectedRow.id, f.path),
                                            `Discarded changes in ${f.path}.`,
                                          ).then((ok) => {
                                            if (ok) {
                                              setActiveFileDiff(null);
                                              void detailLoader(selectedRow.id).then(setDetail);
                                            }
                                          });
                                        }}
                                        className="sg-border-strong sg-text-muted cursor-pointer rounded border px-1.5 py-0.5 text-[10px] hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-500 disabled:opacity-50"
                                      >
                                        Discard
                                      </button>
                                    )}
                                  </div>
                                </div>
                                {activeFileDiff?.path === f.path && (
                                  <pre className="sg-border sg-card max-h-52 overflow-auto rounded border p-2 text-[11px] leading-4 whitespace-pre-wrap">
                                    {activeFileDiff.output.text || "(No diff output)"}
                                    {activeFileDiff.output.truncated ? "\n… (truncated)" : ""}
                                  </pre>
                                )}
                              </li>
                            );
                          })}
                        </ul>

                        <form
                          onSubmit={(e) => {
                            e.preventDefault();
                            if (!commitMsg.trim()) return;
                            const msg = commitMsg.trim();
                            const paths = [...selectedPaths];
                            setBusyAction("Preparing review…");
                            setActionError(null);
                            setCommitError(null);
                            previewCommit(selectedRow.id, paths, msg)
                              .then((preview) =>
                                setCommitReview({
                                  reviewId: preview.reviewId,
                                  paths,
                                  msg,
                                  diff: preview.diff,
                                  truncated: preview.diffTruncated,
                                  authorLabel: preview.authorLabel,
                                  identityWarning: preview.identityWarning,
                                }),
                              )
                              .catch((err: unknown) => setCommitError(commitErrorMessage(err)))
                              .finally(() => setBusyAction(null));
                          }}
                          className="space-y-2 border-t sg-border pt-3"
                        >
                          <textarea
                            rows={2}
                            value={commitMsg}
                            onChange={(e) => setCommitMsg(e.currentTarget.value)}
                            placeholder="Commit message (selected files are secret-scanned before commit)"
                            className="w-full rounded-md border sg-border-strong sg-canvas p-2 text-xs sg-text-strong placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
                          />
                          {currentCommitReview !== null && (
                            <CommitReviewPanel
                              paths={currentCommitReview.paths}
                              diff={currentCommitReview.diff}
                              truncated={currentCommitReview.truncated}
                              authorLabel={currentCommitReview.authorLabel}
                              identityWarning={currentCommitReview.identityWarning}
                              busy={busyAction !== null}
                              onConfirm={() => {
                                const review = currentCommitReview;
                                void runMutation(
                                  "Committing…",
                                  () =>
                                    confirmCommit(
                                      selectedRow.id,
                                      review.reviewId,
                                      review.paths,
                                      review.msg,
                                    ),
                                  "Committed changes (secret review passed).",
                                  (err) => setCommitError(commitErrorMessage(err)),
                                ).then((ok) => {
                                  if (!ok) return;
                                  setCommitMsg("");
                                  setSelectedPaths([]);
                                  setCommitReview(null);
                                  void loadSnapshot();
                                });
                              }}
                            />
                          )}
                          <button
                            type="submit"
                            disabled={busyAction !== null || !commitMsg.trim()}
                            className="inline-flex w-full cursor-pointer items-center justify-center gap-1.5 rounded-md border sg-border-strong px-3 py-1.5 text-xs font-semibold disabled:opacity-50"
                          >
                            Review ({selectedPaths.length}) before commit
                          </button>
                          {commitError !== null && (
                            <p
                              role="alert"
                              className="rounded-md border border-red-500/30 bg-red-500/10 px-2.5 py-1.5 text-[11px] leading-4 text-red-600 dark:text-red-200"
                            >
                              {commitError}
                            </p>
                          )}
                        </form>
                      </>
                    ) : (
                      <p className="text-xs sg-text-muted">
                        Working tree clean or checkout not yet trusted.
                      </p>
                    )}
                  </div>
                )}

                {inspectorTab === "history" && (
                  <div>
                    {detailLoading ? (
                      <p className="text-xs sg-text-muted">Loading recent commits…</p>
                    ) : detail && detail.commits.length > 0 ? (
                      <ul className="space-y-2.5">
                        {detail.commits.map((c) => (
                          <li
                            key={c.oid}
                            className="rounded-md border sg-border sg-canvas p-2.5 text-xs"
                          >
                            <button
                              type="button"
                              onClick={() => {
                                if (activeCommitDiff?.oid === c.oid) {
                                  setActiveCommitDiff(null);
                                  return;
                                }
                                void getCommitDiff(selectedRow.id, c.oid)
                                  .then((output) => setActiveCommitDiff({ oid: c.oid, output }))
                                  .catch((err: unknown) => setActionError(normalizeIpcError(err)));
                              }}
                              className="w-full cursor-pointer text-left"
                            >
                              <div className="flex items-center justify-between gap-1.5">
                                <span className="inline-flex items-center gap-1 font-mono-tabular text-[11px] text-[var(--sg-accent)]">
                                  <GitCommitHorizontal className="h-3.5 w-3.5" />
                                  {c.shortOid}
                                </span>
                                <span className="font-mono-tabular text-[10px] sg-text-faint">
                                  {formatCommitDate(c.committerEpoch)}
                                </span>
                              </div>
                              <p className="mt-1 font-medium sg-text-strong">{c.subject}</p>
                              <p className="mt-0.5 text-[11px] sg-text-muted">{c.author}</p>
                            </button>
                            {activeCommitDiff?.oid === c.oid && (
                              <pre className="sg-border sg-card mt-2 max-h-60 overflow-auto rounded border p-2 font-mono text-[11px] leading-4 whitespace-pre-wrap">
                                {activeCommitDiff.output.text || "(Empty commit diff)"}
                                {activeCommitDiff.output.truncated ? "\n… (truncated)" : ""}
                              </pre>
                            )}
                          </li>
                        ))}
                      </ul>
                    ) : (
                      <div className="flex items-center gap-2 text-xs sg-text-muted">
                        <History className="h-4 w-4 sg-text-faint" />
                        No commits available.
                      </div>
                    )}
                  </div>
                )}

                {inspectorTab === "remotes" && (
                  <div className="space-y-3">
                    {detail && detail.remotes.length > 0 ? (
                      <ul className="font-mono-tabular space-y-2 text-xs">
                        {detail.remotes.map((r, idx) => (
                          <li
                            key={`${r.name}-${r.direction}-${idx}`}
                            className="rounded-md border sg-border sg-canvas p-2.5"
                          >
                            <div className="flex items-center justify-between gap-2">
                              <strong className="sg-text-strong">{r.name}</strong>
                              <div className="flex items-center gap-1.5">
                                <span className="rounded sg-badge px-1.5 py-0.5 text-[10px] sg-text-muted uppercase">
                                  {r.direction}
                                </span>
                                {r.direction === "fetch" && (
                                  <button
                                    type="button"
                                    title={`Remove remote ${r.name}`}
                                    disabled={busyAction !== null}
                                    onClick={() => {
                                      void runMutation(
                                        "Removing remote…",
                                        () => removeRemote(selectedRow.id, r.name),
                                        `Removed remote ${r.name}.`,
                                      ).then((ok) => {
                                        if (ok) void detailLoader(selectedRow.id).then(setDetail);
                                      });
                                    }}
                                    className="sg-border-strong sg-text-muted cursor-pointer rounded border p-0.5 hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-500 disabled:opacity-50"
                                  >
                                    <Trash2 className="h-3 w-3" />
                                  </button>
                                )}
                              </div>
                            </div>
                            <p className="mt-1 break-all text-[11px] sg-text-muted">
                              <bdi>{r.url}</bdi>
                            </p>
                          </li>
                        ))}
                      </ul>
                    ) : (
                      <p className="text-xs sg-text-muted">No remotes configured.</p>
                    )}

                    {selectedRow.kind === "checkout" && selectedRow.trust === "trusted" && (
                      <form
                        onSubmit={(e) => {
                          e.preventDefault();
                          const name = newRemoteName.trim();
                          const url = newRemoteUrl.trim();
                          if (!name || !url) return;
                          void runMutation(
                            "Adding remote…",
                            () => addRemote(selectedRow.id, name, url),
                            `Added remote ${name}.`,
                          ).then((ok) => {
                            if (ok) {
                              setNewRemoteName("");
                              setNewRemoteUrl("");
                              void detailLoader(selectedRow.id).then(setDetail);
                            }
                          });
                        }}
                        className="sg-border space-y-2 border-t pt-3"
                      >
                        <p className="sg-text-muted text-[11px] font-medium">Add remote</p>
                        <input
                          aria-label="New remote name"
                          value={newRemoteName}
                          onChange={(e) => setNewRemoteName(e.currentTarget.value)}
                          placeholder="Remote name (e.g. origin, upstream)"
                          className="sg-border-strong sg-canvas sg-text-strong w-full rounded border px-2 py-1 text-xs focus:border-[var(--sg-accent)] focus:outline-none"
                        />
                        <input
                          aria-label="New remote URL"
                          value={newRemoteUrl}
                          onChange={(e) => setNewRemoteUrl(e.currentTarget.value)}
                          placeholder="https://github.com/owner/repo.git"
                          className="sg-border-strong sg-canvas sg-text-strong w-full rounded border px-2 py-1 text-xs focus:border-[var(--sg-accent)] focus:outline-none"
                        />
                        <button
                          type="submit"
                          disabled={
                            busyAction !== null || !newRemoteName.trim() || !newRemoteUrl.trim()
                          }
                          className="sg-btn-primary inline-flex w-full cursor-pointer items-center justify-center gap-1 rounded px-2.5 py-1 text-xs font-semibold disabled:opacity-50"
                        >
                          <Plus className="h-3.5 w-3.5" />
                          Add remote
                        </button>
                      </form>
                    )}
                  </div>
                )}

                {inspectorTab === "notes" && (
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      void runMutation(
                        "Saving note…",
                        () => saveItemAnnotation(selectedRow.id, noteDraft, selectedRow.pinned),
                        "Private note saved.",
                      );
                    }}
                    className="space-y-3"
                  >
                    <p className="text-xs sg-text-muted">
                      Private local notes stay in SQLite and are never exposed to Git or MCP.
                    </p>
                    <textarea
                      rows={6}
                      value={noteDraft}
                      onChange={(e) => setNoteDraft(e.currentTarget.value)}
                      placeholder="Add private notes about this repository…"
                      className="w-full rounded-md border sg-border-strong sg-canvas p-2.5 text-xs sg-text-strong placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
                    />
                    <button
                      type="submit"
                      className="inline-flex cursor-pointer items-center gap-1.5 rounded-md sg-btn-primary px-3 py-1.5 text-xs font-semibold"
                    >
                      <Save className="h-3.5 w-3.5" />
                      Save note
                    </button>
                  </form>
                )}
              </div>
            </aside>
          )}
        </div>

        {/* Quick Project Switcher Modal (Ctrl+K / Ctrl+P) */}
        <QuickSwitcher
          key={switcherSession}
          open={switcherOpen}
          rows={snapshot.rows}
          onClose={() => setSwitcherOpen(false)}
          onSelect={(row) => {
            setActiveNav("all");
            handleSelectRow(row);
          }}
          onLaunch={(id, launcher) => {
            void handleLaunch(id, launcher);
          }}
          onFetch={(id) => {
            void runMutation("Fetching…", () => fetchItem(id));
          }}
        />

        {cloneModalOpen && (
          <ClonePickerModal
            roots={snapshot.roots}
            busy={cloneBusy}
            onClone={handleClone}
            onClose={() => setCloneModalOpen(false)}
          />
        )}

        {publishModalOpen && selectedRow && (
          <PublishFormModal
            row={selectedRow}
            providerAccounts={snapshot.accounts}
            busy={publishBusy}
            onPublish={handlePublish}
            onClose={() => setPublishModalOpen(false)}
            onGoToProviders={() => setActiveNav("providers")}
          />
        )}

        {pushReview !== null && (
          <PushReviewPanel
            remote={pushReview.remote}
            remoteBranch={pushReview.remoteBranch}
            localBranch={pushReview.localBranch}
            sourceOid={pushReview.sourceOid}
            commits={pushReview.commits}
            truncated={pushReview.commitsTruncated}
            setsUpstream={pushReview.setsUpstream}
            busy={busyAction !== null}
            onConfirm={() => {
              const review = pushReview;
              void runMutation(
                "Pushing\u2026",
                () => pushCurrentBranch(review.itemId, review.reviewId),
                "Branch pushed.",
              ).then(() => {
                setPushReview(null);
                void loadSnapshot();
              });
            }}
            onCancel={() => setPushReview(null)}
          />
        )}

        {selectMode && selectedBatchIds.length > 0 && (
          <BatchActionBar
            selectedIds={selectedBatchIds}
            onClear={exitSelectMode}
            onPreview={handleBatchPreview}
            onExecute={handleBatchExecute}
          />
        )}

        {/* Bottom Status Bar */}
        <footer className="font-mono-tabular sg-chrome sg-shell sg-border sg-text-faint flex h-7 shrink-0 items-center justify-between border-t px-4 text-[11px]">
          <span>
            Workspace: {activeWorkspace.label} · Roots: {snapshot.roots.length} · Checkouts:{" "}
            {snapshot.totalCheckouts} · Updated {updatedLabel}
          </span>
          <span>
            {health.kind === "ready"
              ? health.data.git.available
                ? health.data.git.version
                : "Git missing"
              : health.kind === "loading"
                ? "Checking Git…"
                : "Runtime error"}
          </span>
        </footer>
      </div>
    </>
  );
}

export default App;
