import { useEffect, useState } from "react";
import { AlertCircle, Cloud, X } from "lucide-react";
import { previewInitializePlainFolder, previewPublish } from "../../lib/ipc.ts";
import type {
  InitPreview,
  InventoryRow,
  ManifestKind,
  ProviderAccountSummary,
  PublishPreview,
} from "../../lib/ipc.ts";

const MANIFEST_OPTIONS: readonly { value: ManifestKind; label: string }[] = [
  { value: "node", label: "Node.js" },
  { value: "python", label: "Python" },
  { value: "dot_net", label: ".NET" },
  { value: "rust", label: "Rust" },
];

export interface PublishFormModalProps {
  readonly row: InventoryRow;
  readonly providerAccounts: readonly ProviderAccountSummary[];
  readonly busy: boolean;
  readonly onPublish: (
    itemId: string,
    accountId: string,
    ownerId: string,
    repoSlug: string,
    manifest: ManifestKind | null,
  ) => Promise<void>;
  readonly onClose: () => void;
  readonly onGoToProviders: () => void;
}

export function PublishFormModal({
  row,
  providerAccounts,
  busy,
  onPublish,
  onClose,
  onGoToProviders,
}: PublishFormModalProps) {
  const needsInit = row.kind === "plain_folder";
  const [accountId, setAccountId] = useState(providerAccounts[0]?.id ?? "");
  const [ownerId, setOwnerId] = useState("");
  const [repoSlug, setRepoSlug] = useState(row.name);
  const [manifest, setManifest] = useState<ManifestKind>("node");
  const [error, setError] = useState<string | null>(null);
  const [preview, setPreview] = useState<InitPreview | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [publishPreview, setPublishPreview] = useState<PublishPreview | null>(null);
  const [publishPreviewError, setPublishPreviewError] = useState<string | null>(null);

  // The publish preview step: what would be created, where, from what, and what would stop it.
  // Read-only on the backend, debounced here so typing an owner or a name is not one call a key.
  useEffect(() => {
    if (!accountId) return;
    let cancelled = false;
    const timer = window.setTimeout(() => {
      previewPublish(row.id, accountId, ownerId, repoSlug, manifest)
        .then((result) => {
          if (cancelled) return;
          setPublishPreview(result);
          setPublishPreviewError(null);
        })
        .catch((err: unknown) => {
          if (cancelled) return;
          setPublishPreview(null);
          setPublishPreviewError(err instanceof Error ? err.message : "Preview failed.");
        });
    }, 250);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [row.id, accountId, ownerId, repoSlug, manifest]);

  // A plain folder gets initialized as part of publishing, so show what that would do before the
  // user commits to it. The preview is read-only and re-reads when the project type changes.
  useEffect(() => {
    if (!needsInit) return;
    let cancelled = false;
    previewInitializePlainFolder(row.id, manifest)
      .then((result) => {
        if (cancelled) return;
        setPreview(result);
        setPreviewError(null);
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setPreview(null);
        setPreviewError(err instanceof Error ? err.message : "Preview failed.");
      });
    return () => {
      cancelled = true;
    };
  }, [needsInit, manifest, row.id]);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!accountId) {
      setError("Connect a provider account first.");
      return;
    }
    if (!ownerId.trim()) {
      setError("Enter an owner or namespace.");
      return;
    }
    if (!repoSlug.trim()) {
      setError("Enter a repository name.");
      return;
    }
    setError(null);
    try {
      await onPublish(
        row.id,
        accountId,
        ownerId.trim(),
        repoSlug.trim(),
        needsInit ? manifest : null,
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : "Publish failed.");
    }
  }

  return (
    <div
      role="dialog"
      aria-label="Publish repository"
      className="fixed inset-0 z-30 flex items-center justify-center bg-black/40 px-4"
      onClick={onClose}
    >
      <div
        className="sg-chrome sg-border-strong w-full max-w-md rounded-lg border p-5 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-4 flex items-center justify-between">
          <h2 className="sg-text-strong flex items-center gap-2 text-sm font-semibold">
            <Cloud className="h-4 w-4 text-[var(--sg-accent)]" />
            Publish &quot;{row.name}&quot;
          </h2>
          <button
            type="button"
            aria-label="Close"
            onClick={onClose}
            className="sg-text-muted cursor-pointer rounded-md p-1 transition hover:bg-black/5 dark:hover:bg-white/5"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {providerAccounts.length === 0 ? (
          <div className="space-y-3">
            <p className="sg-text-muted text-sm">
              No provider account is connected yet. Connect GitHub or GitLab from Providers before
              publishing.
            </p>
            <button
              type="button"
              onClick={() => {
                onGoToProviders();
                onClose();
              }}
              className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3.5 py-1.5 text-xs font-semibold transition"
            >
              Go to Providers
            </button>
          </div>
        ) : (
          <form onSubmit={handleSubmit} className="space-y-3.5">
            {needsInit && (
              <p className="sg-text-muted rounded-md border sg-border bg-amber-500/5 px-3 py-2 text-xs">
                This folder isn&apos;t a Git repository yet — it will be initialized first. If it
                has no commits, you&apos;ll need to commit via the Changes tab before the actual
                publish step succeeds.
              </p>
            )}

            {needsInit && (
              <div className="sg-text-muted space-y-1 rounded-md border sg-border px-3 py-2 text-xs">
                {previewError !== null ? (
                  <p>Could not read a preview: {previewError}</p>
                ) : preview === null ? (
                  <p>Reading what initializing would do...</p>
                ) : (
                  <>
                    <p>
                      Branch <span className="font-mono">{preview.branch}</span>;{" "}
                      {preview.fileCountCapped
                        ? `more than ${preview.fileCount}`
                        : preview.fileCount}{" "}
                      file{preview.fileCount === 1 ? "" : "s"} would make up the first commit.
                    </p>
                    <p>
                      {preview.gitignoreExists
                        ? preview.gitignoreMissingLines.length === 0
                          ? "The existing .gitignore already covers this project type."
                          : `The existing .gitignore is missing ${preview.gitignoreMissingLines.length} line(s): ${preview.gitignoreMissingLines.join(", ")}`
                        : ".gitignore will be created from the template."}
                    </p>
                  </>
                )}
              </div>
            )}

            {needsInit && (
              <div>
                <label
                  htmlFor="publish-manifest"
                  className="sg-text-muted mb-1.5 block text-xs font-medium"
                >
                  Project type (for .gitignore)
                </label>
                <select
                  id="publish-manifest"
                  value={manifest}
                  onChange={(e) => setManifest(e.currentTarget.value as ManifestKind)}
                  className="sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
                >
                  {MANIFEST_OPTIONS.map((opt) => (
                    <option key={opt.value} value={opt.value}>
                      {opt.label}
                    </option>
                  ))}
                </select>
              </div>
            )}

            <div>
              <label
                htmlFor="publish-account"
                className="sg-text-muted mb-1.5 block text-xs font-medium"
              >
                Provider account
              </label>
              <select
                id="publish-account"
                value={accountId}
                onChange={(e) => setAccountId(e.currentTarget.value)}
                className="sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
              >
                {providerAccounts.map((acc) => (
                  <option key={acc.id} value={acc.id}>
                    {acc.label} ({acc.provider})
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="publish-owner"
                className="sg-text-muted mb-1.5 block text-xs font-medium"
              >
                Owner / namespace
              </label>
              <input
                id="publish-owner"
                value={ownerId}
                onChange={(e) => setOwnerId(e.currentTarget.value)}
                placeholder="your-username or org-name"
                className="font-mono-tabular sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
              />
            </div>

            <div>
              <label
                htmlFor="publish-slug"
                className="sg-text-muted mb-1.5 block text-xs font-medium"
              >
                Repository name
              </label>
              <input
                id="publish-slug"
                value={repoSlug}
                onChange={(e) => setRepoSlug(e.currentTarget.value)}
                className="font-mono-tabular sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
              />
            </div>

            {publishPreviewError !== null ? (
              <p className="text-xs text-red-600 dark:text-red-300">{publishPreviewError}</p>
            ) : publishPreview !== null ? (
              <div className="sg-text-muted space-y-1 rounded-md border sg-border px-3 py-2 text-xs">
                <p>
                  Creates the private repository{" "}
                  <span className="font-mono">{publishPreview.target}</span> on{" "}
                  {publishPreview.accountLabel} ({publishPreview.provider}).
                </p>
                <p>
                  {publishPreview.fileCountCapped
                    ? `More than ${publishPreview.fileCount}`
                    : publishPreview.fileCount}{" "}
                  file{publishPreview.fileCount === 1 ? "" : "s"} from {publishPreview.folderLabel}
                  {publishPreview.hasCommit ? "; the reviewed first commit is pushed" : ""}.
                </p>
                {publishPreview.existingRepository !== null && (
                  <p className="text-amber-600 dark:text-amber-300">
                    {publishPreview.existingRepository} already exists on this account. Type a
                    different repository name to create a new one.
                  </p>
                )}
                {publishPreview.blockingIssue !== null && (
                  <p className="text-red-600 dark:text-red-300">{publishPreview.blockingIssue}</p>
                )}
              </div>
            ) : null}

            {error && (
              <p className="flex items-center gap-1.5 text-xs text-red-600 dark:text-red-300">
                <AlertCircle className="h-3.5 w-3.5 shrink-0" />
                {error}
              </p>
            )}

            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={onClose}
                className="sg-btn-secondary cursor-pointer rounded-md border px-3 py-1.5 text-xs font-medium transition"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={busy}
                className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3.5 py-1.5 text-xs font-semibold transition disabled:opacity-50"
              >
                {busy ? "Publishing…" : "Publish"}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
