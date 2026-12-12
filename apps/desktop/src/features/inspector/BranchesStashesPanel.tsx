import { useCallback, useEffect, useState } from "react";
import { Archive, GitBranch, Plus, RefreshCw, Trash2 } from "lucide-react";
import {
  applyStash,
  createBranch,
  createStash,
  deleteBranch,
  dropStash,
  listCheckoutRefs,
  normalizeIpcError,
  switchBranch,
  type CheckoutRefs,
  type DashboardSnapshot,
} from "../../lib/ipc.ts";

export interface BranchesStashesPanelProps {
  itemId: string;
  disabled: boolean;
  onSnapshotUpdated: (snapshot: DashboardSnapshot, notice: string) => void;
}

export function BranchesStashesPanel({
  itemId,
  disabled,
  onSnapshotUpdated,
}: BranchesStashesPanelProps) {
  const [refs, setRefs] = useState<CheckoutRefs | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [newBranch, setNewBranch] = useState("");
  const [stashMessage, setStashMessage] = useState("");

  const loadRefs = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await listCheckoutRefs(itemId);
      setRefs(data);
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setLoading(false);
    }
  }, [itemId]);

  useEffect(() => {
    void loadRefs();
  }, [loadRefs]);

  async function runAction(
    label: string,
    fn: () => Promise<DashboardSnapshot>,
    notice: string,
    afterSuccess?: () => void,
  ) {
    setBusy(label);
    setError(null);
    try {
      const updated = await fn();
      afterSuccess?.();
      onSnapshotUpdated(updated, notice);
      await loadRefs();
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setBusy(null);
    }
  }

  const isDisabled = disabled || busy !== null;

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <span className="sg-text-muted text-[11px] font-semibold uppercase">
          Branches &amp; Stashes
        </span>
        <button
          type="button"
          disabled={loading || isDisabled}
          onClick={() => void loadRefs()}
          className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1 rounded border px-2 py-0.5 text-[11px] disabled:opacity-50"
        >
          <RefreshCw className={`h-3 w-3 ${loading ? "animate-spin" : ""}`} />
          Reload
        </button>
      </div>

      {error && (
        <p
          role="alert"
          className="rounded border border-red-500/40 bg-red-500/10 p-2 text-xs text-red-500"
        >
          {error}
        </p>
      )}

      {/* Branches */}
      <div className="space-y-2">
        <h4 className="sg-text-strong flex items-center gap-1.5 text-xs font-semibold">
          <GitBranch className="h-3.5 w-3.5 text-[var(--sg-accent)]" />
          Local branches ({refs?.branches.length ?? 0})
        </h4>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            const trimmed = newBranch.trim();
            if (!trimmed) return;
            void runAction(
              "Creating branch…",
              () => createBranch(itemId, trimmed),
              `Created and switched to ${trimmed}.`,
              () => setNewBranch(""),
            );
          }}
          className="flex gap-1.5"
        >
          <input
            aria-label="New branch name"
            value={newBranch}
            onChange={(e) => setNewBranch(e.currentTarget.value)}
            placeholder="New branch (e.g. feat/login)"
            className="sg-border-strong sg-canvas sg-text-strong min-w-0 flex-1 rounded border px-2 py-1 text-xs placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
          />
          <button
            type="submit"
            disabled={isDisabled || !newBranch.trim()}
            className="sg-btn-primary inline-flex cursor-pointer items-center gap-1 rounded px-2.5 py-1 text-xs font-semibold disabled:opacity-50"
          >
            <Plus className="h-3 w-3" />
            Create
          </button>
        </form>

        {loading && !refs ? (
          <p className="sg-text-faint text-xs">Loading branches…</p>
        ) : refs && refs.branches.length > 0 ? (
          <ul className="max-h-44 space-y-1 overflow-y-auto pr-1">
            {refs.branches.map((b) => (
              <li
                key={b.name}
                className="sg-border sg-canvas flex items-center justify-between gap-2 rounded border px-2.5 py-1.5 text-xs"
              >
                <div className="min-w-0">
                  <span className="font-mono-tabular sg-text-strong block truncate font-medium">
                    <bdi>{b.name}</bdi>
                  </span>
                  {b.upstream && (
                    <span className="font-mono-tabular sg-text-faint block truncate text-[10px]">
                      → {b.upstream}
                    </span>
                  )}
                </div>
                {b.isCurrent ? (
                  <span className="rounded-full bg-[var(--sg-accent)]/15 px-2 py-0.5 text-[10px] font-semibold text-[var(--sg-accent)]">
                    Current
                  </span>
                ) : (
                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      disabled={isDisabled}
                      onClick={() =>
                        void runAction(
                          "Switching branch…",
                          () => switchBranch(itemId, b.name),
                          `Switched to ${b.name}.`,
                        )
                      }
                      className="sg-btn-secondary cursor-pointer rounded border px-2 py-0.5 text-[11px] font-medium disabled:opacity-50"
                    >
                      Switch
                    </button>
                    <button
                      type="button"
                      title={`Delete merged branch ${b.name}`}
                      disabled={isDisabled}
                      onClick={() =>
                        void runAction(
                          "Deleting branch…",
                          () => deleteBranch(itemId, b.name),
                          `Deleted branch ${b.name}.`,
                        )
                      }
                      className="sg-border-strong sg-text-muted cursor-pointer rounded border p-1 transition hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-500 disabled:opacity-50"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>
                )}
              </li>
            ))}
          </ul>
        ) : (
          <p className="sg-text-faint text-xs">No local branches yet.</p>
        )}
      </div>

      {/* Stashes */}
      <div className="sg-border space-y-2 border-t pt-3">
        <h4 className="sg-text-strong flex items-center gap-1.5 text-xs font-semibold">
          <Archive className="h-3.5 w-3.5 text-[var(--sg-accent)]" />
          Stashes ({refs?.stashes.length ?? 0})
        </h4>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            const msg = stashMessage.trim() || undefined;
            void runAction(
              "Stashing…",
              () => createStash(itemId, msg),
              "Stashed working tree changes.",
              () => setStashMessage(""),
            );
          }}
          className="flex gap-1.5"
        >
          <input
            aria-label="Stash message"
            value={stashMessage}
            onChange={(e) => setStashMessage(e.currentTarget.value)}
            placeholder="Stash message (optional)"
            className="sg-border-strong sg-canvas sg-text-strong min-w-0 flex-1 rounded border px-2 py-1 text-xs placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
          />
          <button
            type="submit"
            disabled={isDisabled}
            className="sg-btn-secondary cursor-pointer rounded border px-2.5 py-1 text-xs font-medium disabled:opacity-50"
          >
            Stash changes
          </button>
        </form>

        {refs && refs.stashes.length > 0 ? (
          <ul className="max-h-40 space-y-1 overflow-y-auto pr-1">
            {refs.stashes.map((st) => (
              <li
                key={st.reference}
                className="sg-border sg-canvas flex items-center justify-between gap-2 rounded border px-2.5 py-1.5 text-xs"
              >
                <div className="min-w-0">
                  <span className="font-mono-tabular sg-text-muted text-[10px]">
                    {st.reference}
                  </span>
                  <p className="sg-text-strong truncate text-[11px]">{st.message}</p>
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <button
                    type="button"
                    disabled={isDisabled}
                    onClick={() =>
                      void runAction(
                        "Applying stash…",
                        () => applyStash(itemId, st.reference, false),
                        `Applied ${st.reference}.`,
                      )
                    }
                    className="sg-btn-secondary cursor-pointer rounded border px-2 py-0.5 text-[11px] disabled:opacity-50"
                  >
                    Apply
                  </button>
                  <button
                    type="button"
                    disabled={isDisabled}
                    onClick={() =>
                      void runAction(
                        "Popping stash…",
                        () => applyStash(itemId, st.reference, true),
                        `Popped ${st.reference}.`,
                      )
                    }
                    className="sg-btn-primary cursor-pointer rounded px-2 py-0.5 text-[11px] font-semibold disabled:opacity-50"
                  >
                    Pop
                  </button>
                  <button
                    type="button"
                    title={`Drop ${st.reference}`}
                    disabled={isDisabled}
                    onClick={() =>
                      void runAction(
                        "Dropping stash…",
                        () => dropStash(itemId, st.reference),
                        `Dropped ${st.reference}.`,
                      )
                    }
                    className="sg-border-strong sg-text-muted cursor-pointer rounded border p-1 transition hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-500 disabled:opacity-50"
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              </li>
            ))}
          </ul>
        ) : (
          <p className="sg-text-faint text-xs">No stashes in this repository.</p>
        )}
      </div>
    </div>
  );
}
