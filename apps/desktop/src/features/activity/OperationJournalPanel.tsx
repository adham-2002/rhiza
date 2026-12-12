import { useCallback, useEffect, useState } from "react";
import { History, RefreshCw } from "lucide-react";
import { listRecentActions, normalizeIpcError, type ActionJournalItem } from "../../lib/ipc.ts";

function stateBadgeClass(state: string): string {
  switch (state) {
    case "succeeded":
      return "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300";
    case "failed":
      return "bg-red-500/15 text-red-700 dark:text-red-300";
    case "cancelled":
    case "interrupted":
      return "bg-amber-500/15 text-amber-700 dark:text-amber-300";
    default:
      return "sg-badge sg-text-muted";
  }
}

export function OperationJournalPanel() {
  const [entries, setEntries] = useState<ActionJournalItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await listRecentActions(50);
      setEntries(data);
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  return (
    <section className="sg-border sg-card rounded-lg border p-5">
      <div className="mb-3 flex items-center justify-between gap-2">
        <div>
          <h3 className="sg-text-strong flex items-center gap-2 text-sm font-semibold">
            <History className="h-4 w-4 text-[var(--sg-accent)]" />
            Operation journal
          </h3>
          <p className="sg-text-muted mt-0.5 text-xs">
            Traceable history of commits, pushes, clones, pulls, and batch runs with secrets
            redacted.
          </p>
        </div>
        <button
          type="button"
          disabled={loading}
          onClick={() => void load()}
          className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium transition disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          Reload
        </button>
      </div>

      {error && (
        <p role="alert" className="mb-3 text-xs text-red-500">
          {error}
        </p>
      )}

      {!loading && entries.length === 0 ? (
        <p className="sg-border sg-canvas sg-text-faint rounded-md border px-3.5 py-4 text-xs">
          No operations recorded yet. Actions like clone, commit, push, pull, and batch runs will
          appear here.
        </p>
      ) : (
        <ul className="max-h-72 space-y-1.5 overflow-y-auto pr-1">
          {entries.map((entry) => (
            <li
              key={entry.id}
              className="sg-border sg-canvas flex flex-wrap items-center justify-between gap-2 rounded-md border px-3 py-2 text-xs"
            >
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-mono-tabular sg-text-strong font-medium">
                    {entry.operation}
                  </span>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${stateBadgeClass(entry.state)}`}
                  >
                    {entry.state}
                  </span>
                  {entry.errorCode && (
                    <span className="font-mono-tabular text-[10px] text-red-500">
                      {entry.errorCode}
                    </span>
                  )}
                </div>
                {entry.redactedSummary && (
                  <p className="sg-text-muted mt-0.5 truncate text-[11px]">
                    {entry.redactedSummary}
                  </p>
                )}
              </div>
              <span className="font-mono-tabular sg-text-faint shrink-0 text-[10px]">
                {entry.startedAt}
              </span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
