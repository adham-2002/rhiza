import { useState } from "react";
import { AlertCircle, FolderOpen, FolderPlus, ShieldCheck, Trash2 } from "lucide-react";
import { pickFolder } from "../../lib/ipc.ts";

export interface RootDraft {
  readonly path: string;
  readonly depth: number;
  readonly exclusions: readonly string[];
}

export interface RootPickerProps {
  readonly existingRoots: readonly string[];
  readonly onRegister: (draft: RootDraft) => void;
  readonly onRemove?: (path: string) => void;
}

const DEFAULT_EXCLUSIONS = [".git", "node_modules", "dist", "target", ".venv"];

export function RootPicker({ existingRoots, onRegister, onRemove }: RootPickerProps) {
  const [path, setPath] = useState("");
  const [depth, setDepth] = useState(3);
  const [error, setError] = useState<string | null>(null);

  async function handleBrowse() {
    const picked = await pickFolder();
    if (picked) {
      setPath(picked);
      setError(null);
    }
  }

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    const trimmed = path.trim();
    if (!trimmed) {
      setError("Select or enter a root folder path.");
      return;
    }
    const normalized = trimmed.replace(/\\/g, "/").toLowerCase();
    const overlaps = existingRoots.some((r) => {
      const nr = r.replace(/\\/g, "/").toLowerCase();
      return (
        nr === normalized || normalized.startsWith(`${nr}/`) || nr.startsWith(`${normalized}/`)
      );
    });
    if (overlaps) {
      setError("This root overlaps an already registered root.");
      return;
    }
    setError(null);
    onRegister({ path: trimmed, depth, exclusions: DEFAULT_EXCLUSIONS });
    setPath("");
  }

  return (
    <section aria-label="Root registration" className="sg-card rounded-lg border p-6">
      <div className="mb-5 flex items-start gap-3">
        <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-[var(--sg-accent)]/15 text-[var(--sg-accent)] ring-1 ring-[var(--sg-accent)]/30">
          <FolderPlus className="h-5 w-5" />
        </div>
        <div>
          <h2 className="sg-text-strong text-base font-semibold">Project roots</h2>
          <p className="sg-text-muted mt-0.5 text-sm">
            Select a local workspace folder to discover Git repositories and project directories.
          </p>
          {existingRoots.length > 0 && (
            <p className="sg-text-muted mt-2 text-xs">
              Already registered:{" "}
              <bdi className="font-mono-tabular sg-text-strong">{existingRoots.join(" · ")}</bdi>
            </p>
          )}
        </div>
      </div>

      <form onSubmit={handleSubmit} className="space-y-4">
        <div className="grid gap-4 sm:grid-cols-[1fr_110px]">
          <div>
            <label htmlFor="root-path" className="sg-text-muted mb-1.5 block text-xs font-medium">
              Root folder
            </label>
            <div className="flex gap-2">
              <input
                id="root-path"
                value={path}
                onChange={(e) => setPath(e.currentTarget.value)}
                placeholder={
                  existingRoots.length > 0 ? "Add another root path…" : "C:\\Dev or W:\\work"
                }
                className="font-mono-tabular sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
              />
              <button
                type="button"
                onClick={() => {
                  void handleBrowse();
                }}
                className="sg-btn-secondary inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-md border px-3 py-2 text-xs font-medium transition"
              >
                <FolderOpen className="h-4 w-4" />
                Browse…
              </button>
            </div>
          </div>

          <div>
            <label htmlFor="root-depth" className="sg-text-muted mb-1.5 block text-xs font-medium">
              Scan depth
            </label>
            <input
              id="root-depth"
              type="number"
              min={1}
              max={8}
              value={depth}
              onChange={(e) => setDepth(Number(e.currentTarget.value) || 3)}
              className="font-mono-tabular sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
            />
          </div>
        </div>

        <div className="sg-text-muted flex flex-wrap items-center gap-1.5 text-xs">
          <span className="inline-flex items-center gap-1">
            <ShieldCheck className="h-3.5 w-3.5 text-[var(--sg-accent)]" />
            Default exclusions:
          </span>
          {DEFAULT_EXCLUSIONS.map((ex) => (
            <span key={ex} className="font-mono-tabular sg-badge rounded px-2 py-0.5 text-[11px]">
              {ex}
            </span>
          ))}
        </div>

        {error && (
          <div
            role="alert"
            className="flex items-center gap-2 rounded-md border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-500"
          >
            <AlertCircle className="h-4 w-4 shrink-0" />
            <span>{error}</span>
          </div>
        )}

        <div className="flex items-center justify-between pt-1">
          <p className="sg-text-faint text-xs">
            New checkouts start untrusted until approved for Git reads.
          </p>
          <button
            type="submit"
            className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-4 py-2 text-sm font-semibold transition"
          >
            <FolderPlus className="h-4 w-4" />
            Register root
          </button>
        </div>
      </form>

      {existingRoots.length > 0 && onRemove && (
        <ul className="sg-border mt-4 space-y-2 border-t pt-4">
          {existingRoots.map((root) => (
            <li
              key={root}
              className="sg-canvas sg-border flex items-center justify-between rounded-md border px-3 py-2 text-xs"
            >
              <bdi className="font-mono-tabular sg-text">{root}</bdi>
              <button
                type="button"
                onClick={() => onRemove(root)}
                className="sg-text-muted inline-flex cursor-pointer items-center gap-1 rounded px-2 py-1 transition hover:bg-red-500/10 hover:text-red-500"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Detach root
              </button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
