import { useState } from "react";
import { CheckCircle2, Cloud, Download, Lock, RefreshCw } from "lucide-react";
import {
  cloneRepository,
  listProviderAccountRepos,
  normalizeIpcError,
  type DashboardSnapshot,
  type ProviderAccountSummary,
  type ProviderRepoItem,
  type RootSummary,
} from "../../lib/ipc.ts";

export interface ProviderReposPanelProps {
  accounts: readonly ProviderAccountSummary[];
  roots: readonly RootSummary[];
  onCloned: (snapshot: DashboardSnapshot, notice: string) => void;
}

export function ProviderReposPanel({ accounts, roots, onCloned }: ProviderReposPanelProps) {
  const [selectedAccountId, setSelectedAccountId] = useState<string>(accounts[0]?.id ?? "");
  const [selectedRootId, setSelectedRootId] = useState<string>(roots[0]?.id ?? "");
  const [repos, setRepos] = useState<ProviderRepoItem[]>([]);
  const [filter, setFilter] = useState("");
  const [loading, setLoading] = useState(false);
  const [cloningId, setCloningId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const effectiveAccountId = selectedAccountId || accounts[0]?.id || "";
  const effectiveRootId = selectedRootId || roots[0]?.id || "";

  async function loadRepos(accountId: string) {
    if (!accountId) return;
    setLoading(true);
    setError(null);
    try {
      const list = await listProviderAccountRepos(accountId);
      setRepos(list);
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setLoading(false);
    }
  }

  async function handleClone(repo: ProviderRepoItem) {
    if (!effectiveRootId || !repo.cloneUrl) return;
    setCloningId(repo.externalId);
    setError(null);
    try {
      const updated = await cloneRepository(effectiveRootId, repo.name, repo.cloneUrl);
      setRepos((prev) =>
        prev.map((r) => (r.externalId === repo.externalId ? { ...r, clonedLocally: true } : r)),
      );
      onCloned(updated, `Cloned ${repo.fullName}.`);
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setCloningId(null);
    }
  }

  if (accounts.length === 0) return null;

  const q = filter.trim().toLowerCase();
  const visible = q
    ? repos.filter(
        (r) => r.fullName.toLowerCase().includes(q) || r.visibility.toLowerCase().includes(q),
      )
    : repos;

  return (
    <section className="sg-border sg-card rounded-lg border p-5">
      <div className="mb-3 flex flex-wrap items-start justify-between gap-2">
        <div>
          <h3 className="sg-text-strong flex items-center gap-2 text-sm font-semibold">
            <Cloud className="h-4 w-4 text-[var(--sg-accent)]" />
            Account repositories (private &amp; org)
          </h3>
          <p className="sg-text-muted mt-0.5 text-xs">
            Browse repositories from your connected account, see which ones are already cloned, and
            clone missing ones in one click.
          </p>
        </div>
      </div>

      <div className="mb-3 flex flex-wrap items-center gap-2">
        <select
          aria-label="Connected provider account"
          value={effectiveAccountId}
          onChange={(e) => setSelectedAccountId(e.currentTarget.value)}
          className="sg-border-strong sg-canvas sg-text-strong rounded border px-2.5 py-1.5 text-xs focus:border-[var(--sg-accent)] focus:outline-none"
        >
          {accounts.map((acc) => (
            <option key={acc.id} value={acc.id}>
              {acc.label} ({acc.provider})
            </option>
          ))}
        </select>

        {roots.length > 0 && (
          <select
            aria-label="Clone destination root"
            value={effectiveRootId}
            onChange={(e) => setSelectedRootId(e.currentTarget.value)}
            className="sg-border-strong sg-canvas sg-text-strong max-w-[260px] rounded border px-2.5 py-1.5 text-xs focus:border-[var(--sg-accent)] focus:outline-none"
          >
            {roots.map((r) => (
              <option key={r.id} value={r.id}>
                Clone into: {r.displayPath}
              </option>
            ))}
          </select>
        )}

        <button
          type="button"
          disabled={loading || !effectiveAccountId}
          onClick={() => void loadRepos(effectiveAccountId)}
          className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          {repos.length > 0 ? "Reload repos" : "Load repos"}
        </button>

        {repos.length > 0 && (
          <input
            aria-label="Filter provider repositories"
            value={filter}
            onChange={(e) => setFilter(e.currentTarget.value)}
            placeholder="Filter repositories…"
            className="sg-border-strong sg-canvas sg-text-strong min-w-[160px] flex-1 rounded border px-2.5 py-1.5 text-xs placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
          />
        )}
      </div>

      {error && (
        <p role="alert" className="mb-3 text-xs text-red-500">
          {error}
        </p>
      )}

      {visible.length > 0 && (
        <ul className="max-h-72 space-y-1.5 overflow-y-auto pr-1">
          {visible.map((repo) => (
            <li
              key={repo.externalId}
              className="sg-border sg-canvas flex flex-wrap items-center justify-between gap-2 rounded-md border px-3 py-2 text-xs"
            >
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-1.5">
                  <span className="font-mono-tabular sg-text-strong truncate font-medium">
                    {repo.fullName}
                  </span>
                  {repo.visibility === "private" && (
                    <span className="sg-badge inline-flex items-center gap-0.5 rounded-full px-1.5 py-0.5 text-[10px]">
                      <Lock className="h-2.5 w-2.5" />
                      private
                    </span>
                  )}
                  {repo.archived && (
                    <span className="sg-border sg-text-muted rounded-full border px-1.5 py-0.5 text-[10px]">
                      archived
                    </span>
                  )}
                </div>
              </div>

              {repo.clonedLocally ? (
                <span className="inline-flex items-center gap-1 text-[11px] font-medium text-emerald-600 dark:text-emerald-400">
                  <CheckCircle2 className="h-3.5 w-3.5" />
                  Cloned
                </span>
              ) : (
                <button
                  type="button"
                  disabled={!effectiveRootId || cloningId !== null || !repo.cloneUrl}
                  onClick={() => void handleClone(repo)}
                  className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1 rounded border px-2.5 py-1 text-[11px] font-medium transition disabled:opacity-50"
                >
                  <Download className="h-3 w-3" />
                  {cloningId === repo.externalId ? "Cloning…" : "Clone"}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
