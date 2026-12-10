import { useState } from "react";
import { AlertCircle, GitBranch, X } from "lucide-react";
import type { RootSummary } from "../../lib/ipc.ts";

export interface ClonePickerModalProps {
  readonly roots: readonly RootSummary[];
  readonly busy: boolean;
  readonly onClone: (rootId: string, folderName: string, sourceUrl: string) => Promise<void>;
  readonly onClose: () => void;
}

export function ClonePickerModal({ roots, busy, onClone, onClose }: ClonePickerModalProps) {
  const [rootId, setRootId] = useState(roots[0]?.id ?? "");
  const [folderName, setFolderName] = useState("");
  const [sourceUrl, setSourceUrl] = useState("");
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!rootId) {
      setError("Register a root before cloning.");
      return;
    }
    if (!folderName.trim()) {
      setError("Enter a destination folder name.");
      return;
    }
    if (!sourceUrl.trim()) {
      setError("Enter a source URL to clone.");
      return;
    }
    setError(null);
    try {
      await onClone(rootId, folderName.trim(), sourceUrl.trim());
    } catch (err) {
      setError(err instanceof Error ? err.message : "Clone failed.");
    }
  }

  return (
    <div
      role="dialog"
      aria-label="Clone a repository"
      className="fixed inset-0 z-30 flex items-center justify-center bg-black/40 px-4"
      onClick={onClose}
    >
      <div
        className="sg-chrome sg-border-strong w-full max-w-md rounded-lg border p-5 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-4 flex items-center justify-between">
          <h2 className="sg-text-strong flex items-center gap-2 text-sm font-semibold">
            <GitBranch className="h-4 w-4 text-[var(--sg-accent)]" />
            Clone a repository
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

        <form onSubmit={handleSubmit} className="space-y-3.5">
          <div>
            <label htmlFor="clone-root" className="sg-text-muted mb-1.5 block text-xs font-medium">
              Destination root
            </label>
            {roots.length === 0 ? (
              <p className="sg-text-muted text-xs">
                No roots registered yet. Register one from Roots &amp; Settings first.
              </p>
            ) : (
              <select
                id="clone-root"
                value={rootId}
                onChange={(e) => setRootId(e.currentTarget.value)}
                className="sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
              >
                {roots.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.displayPath}
                  </option>
                ))}
              </select>
            )}
          </div>

          <div>
            <label
              htmlFor="clone-folder"
              className="sg-text-muted mb-1.5 block text-xs font-medium"
            >
              Folder name
            </label>
            <input
              id="clone-folder"
              value={folderName}
              onChange={(e) => setFolderName(e.currentTarget.value)}
              placeholder="my-project"
              className="font-mono-tabular sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
            />
          </div>

          <div>
            <label htmlFor="clone-url" className="sg-text-muted mb-1.5 block text-xs font-medium">
              Source URL
            </label>
            <input
              id="clone-url"
              value={sourceUrl}
              onChange={(e) => setSourceUrl(e.currentTarget.value)}
              placeholder="https://github.com/owner/repo.git"
              className="font-mono-tabular sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
            />
          </div>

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
              disabled={busy || roots.length === 0}
              className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3.5 py-1.5 text-xs font-semibold transition disabled:opacity-50"
            >
              {busy ? "Cloning…" : "Clone"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
