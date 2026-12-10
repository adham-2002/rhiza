import { useEffect, useState } from "react";
import { AlertCircle, CheckCircle2, Eye, Play, X } from "lucide-react";
import {
  getBatchProgress,
  normalizeIpcError,
  type BatchExecutionReport,
  type BatchProgress,
  type BulkMetadataPatch,
  type BulkOperationKind,
  type BulkPreviewRow,
} from "../../lib/ipc.ts";

/** `clone` and `metadata_assign` are rejected by the backend (see `execute_batch_operation`'s
 * doc comment) — only offer operations it actually accepts. */
const OPERATIONS: readonly { value: BulkOperationKind; label: string }[] = [
  { value: "refresh", label: "Refresh status" },
  { value: "fetch", label: "Fetch" },
  { value: "safe_fast_forward", label: "Safe fast-forward pull" },
  { value: "metadata_assign", label: "Assign note / pin" },
];

function dispositionLabel(d: BulkPreviewRow["disposition"]): { text: string; tone: string } {
  if (d === "Eligible") return { text: "Eligible", tone: "text-emerald-600 dark:text-emerald-400" };
  if ("Blocked" in d)
    return { text: `Blocked: ${d.Blocked}`, tone: "text-red-600 dark:text-red-300" };
  return { text: `Skipped: ${d.Skipped}`, tone: "sg-text-muted" };
}

export interface BatchActionBarProps {
  readonly selectedIds: readonly string[];
  readonly onClear: () => void;
  readonly onPreview: (
    op: BulkOperationKind,
    itemIds: string[],
    metadata?: BulkMetadataPatch,
  ) => Promise<BulkPreviewRow[]>;
  readonly onExecute: (
    op: BulkOperationKind,
    itemIds: string[],
    metadata?: BulkMetadataPatch,
  ) => Promise<BatchExecutionReport>;
  /** Live counts while the batch runs. Defaults to the real IPC call; tests inject a fake. */
  readonly onProgress?: () => Promise<BatchProgress>;
}

type Phase =
  | { kind: "idle" }
  | { kind: "previewing" }
  | { kind: "previewed"; rows: BulkPreviewRow[] }
  | { kind: "running" }
  | { kind: "done"; report: BatchExecutionReport }
  | { kind: "error"; message: string };

export function BatchActionBar({
  selectedIds,
  onClear,
  onPreview,
  onExecute,
  onProgress = getBatchProgress,
}: BatchActionBarProps) {
  const [op, setOp] = useState<BulkOperationKind>("refresh");
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });
  const [progress, setProgress] = useState<BatchProgress | null>(null);
  // Metadata assignment is the one bulk operation that writes catalog data rather than running
  // Git, so it needs values. A blank field means "leave this alone", the same as the per-item
  // inspector's annotation editor.
  const [noteDraft, setNoteDraft] = useState("");
  const [pinChoice, setPinChoice] = useState<"keep" | "pin" | "unpin">("keep");

  const metadataPatch: BulkMetadataPatch | undefined =
    op === "metadata_assign"
      ? {
          note: noteDraft.trim() === "" ? null : noteDraft.trim(),
          pinned: pinChoice === "keep" ? null : pinChoice === "pin",
        }
      : undefined;
  const metadataIsEmpty =
    op === "metadata_assign" && metadataPatch?.note === null && metadataPatch?.pinned === null;

  // Poll only while a batch is actually in flight. A failed poll is not a failed batch, so it is
  // swallowed here: the run's own promise is what reports the outcome.
  useEffect(() => {
    if (phase.kind !== "running") return;
    let live = true;
    const tick = async () => {
      try {
        const next = await onProgress();
        if (live) setProgress(next);
      } catch {
        /* the batch's own promise reports failure */
      }
    };
    void tick();
    const timer = setInterval(() => void tick(), 250);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [phase.kind, onProgress]);

  function handleOpChange(next: BulkOperationKind) {
    setOp(next);
    setPhase({ kind: "idle" });
  }

  async function handlePreview() {
    setPhase({ kind: "previewing" });
    try {
      const rows = metadataPatch
        ? await onPreview(op, [...selectedIds], metadataPatch)
        : await onPreview(op, [...selectedIds]);
      setPhase({ kind: "previewed", rows });
    } catch (err) {
      setPhase({ kind: "error", message: normalizeIpcError(err).safeMessage });
    }
  }

  async function handleRun() {
    // Cleared here, in the handler, rather than in the effect: a synchronous setState in an effect
    // body triggers a second render pass before the first has committed.
    setProgress(null);
    setPhase({ kind: "running" });
    try {
      const report = metadataPatch
        ? await onExecute(op, [...selectedIds], metadataPatch)
        : await onExecute(op, [...selectedIds]);
      setPhase({ kind: "done", report });
    } catch (err) {
      setPhase({ kind: "error", message: normalizeIpcError(err).safeMessage });
    }
  }

  // Eligibility is checked as soon as the selection or the operation changes, so the per-repo
  // answer is on screen without a separate Preview click. Everything that sets state happens
  // inside the async body, never synchronously in the effect.
  const selectionKey = selectedIds.join(",");
  useEffect(() => {
    if (selectionKey === "") return;
    let live = true;
    const check = async () => {
      setPhase({ kind: "previewing" });
      try {
        const ids = selectionKey.split(",");
        const patch: BulkMetadataPatch | undefined =
          op === "metadata_assign"
            ? {
                note: noteDraft.trim() === "" ? null : noteDraft.trim(),
                pinned: pinChoice === "keep" ? null : pinChoice === "pin",
              }
            : undefined;
        const rows = patch ? await onPreview(op, ids, patch) : await onPreview(op, ids);
        if (live) setPhase({ kind: "previewed", rows });
      } catch (err) {
        if (live) setPhase({ kind: "error", message: normalizeIpcError(err).safeMessage });
      }
    };
    void check();
    return () => {
      live = false;
    };
  }, [selectionKey, op, noteDraft, pinChoice, onPreview]);

  const eligibleCount =
    phase.kind === "previewed" ? phase.rows.filter((r) => r.disposition === "Eligible").length : 0;

  return (
    <div
      role="region"
      aria-label="Batch operation"
      className="sg-chrome sg-border-strong fixed bottom-0 left-0 right-0 z-20 border-t px-5 py-3 shadow-[0_-4px_12px_rgba(0,0,0,0.12)]"
    >
      <div className="mx-auto flex max-w-5xl flex-wrap items-center gap-3">
        <span className="sg-text-strong text-xs font-semibold">{selectedIds.length} selected</span>

        <select
          value={op}
          aria-label="Operation"
          onChange={(e) => handleOpChange(e.currentTarget.value as BulkOperationKind)}
          disabled={phase.kind === "previewing" || phase.kind === "running"}
          className="sg-input rounded-md border px-2.5 py-1.5 text-xs transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
        >
          {OPERATIONS.map((o) => (
            <option key={o.value} value={o.value}>
              {o.label}
            </option>
          ))}
        </select>

        {op === "metadata_assign" && phase.kind !== "done" && (
          <>
            <input
              value={noteDraft}
              onChange={(e) => setNoteDraft(e.currentTarget.value)}
              placeholder="Note (blank leaves it unchanged)"
              aria-label="Note to assign"
              className="sg-input w-64 rounded-md border px-2.5 py-1.5 text-xs transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
            />
            <select
              value={pinChoice}
              onChange={(e) => setPinChoice(e.currentTarget.value as "keep" | "pin" | "unpin")}
              aria-label="Pin to assign"
              className="sg-input rounded-md border px-2.5 py-1.5 text-xs transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
            >
              <option value="keep">Leave pin as it is</option>
              <option value="pin">Pin</option>
              <option value="unpin">Unpin</option>
            </select>
          </>
        )}

        {phase.kind === "previewing" && (
          <span className="sg-text-muted inline-flex items-center gap-1.5 text-xs">
            <Eye className="h-3.5 w-3.5" />
            Checking each repository…
          </span>
        )}

        {phase.kind === "previewed" && (
          <>
            <span className="sg-text-muted text-xs">
              {eligibleCount} of {phase.rows.length} eligible
            </span>
            <button
              type="button"
              onClick={() => void handlePreview()}
              className="sg-text-muted cursor-pointer text-xs underline decoration-dotted transition hover:sg-text-strong"
            >
              Recheck
            </button>
            <button
              type="button"
              onClick={() => void handleRun()}
              disabled={eligibleCount === 0 || metadataIsEmpty}
              className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3.5 py-1.5 text-xs font-semibold transition disabled:opacity-50"
            >
              <Play className="h-3.5 w-3.5" />
              Run
            </button>
          </>
        )}

        {phase.kind === "running" && progress !== null && progress.total > 0 && (
          <span className="sg-text-muted font-mono-tabular text-xs">
            {`${progress.succeeded + progress.failed} of ${progress.total} done`}
            {progress.running > 0 ? `, ${progress.running} running` : ""}
            {progress.queued > 0 ? `, ${progress.queued} queued` : ""}
          </span>
        )}

        {phase.kind === "running" && (progress === null || progress.total === 0) && (
          <span className="sg-text-muted text-xs">Running…</span>
        )}

        {phase.kind === "done" && (
          <span className="flex items-center gap-1.5 text-xs text-emerald-600 dark:text-emerald-400">
            <CheckCircle2 className="h-3.5 w-3.5" />
            {phase.report.succeeded} succeeded, {phase.report.failed} failed, {phase.report.skipped}{" "}
            skipped
          </span>
        )}

        {phase.kind === "error" && (
          <span className="flex items-center gap-1.5 text-xs text-red-600 dark:text-red-300">
            <AlertCircle className="h-3.5 w-3.5 shrink-0" />
            {phase.message}
          </span>
        )}

        <button
          type="button"
          onClick={onClear}
          className="sg-text-muted ml-auto inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-xs transition hover:bg-black/5 dark:hover:bg-white/5"
        >
          <X className="h-3.5 w-3.5" />
          Clear
        </button>
      </div>

      {phase.kind === "previewed" && phase.rows.some((r) => r.detail) && (
        <ul className="font-mono-tabular mx-auto mt-2 max-w-5xl max-h-24 space-y-0.5 overflow-y-auto text-[11px]">
          {phase.rows
            .filter((r) => r.detail)
            .map((r) => (
              <li key={`d-${r.checkoutId}`} className="sg-text-muted">
                {r.checkoutId}: {r.detail}
              </li>
            ))}
        </ul>
      )}

      {phase.kind === "previewed" && phase.rows.some((r) => r.disposition !== "Eligible") && (
        <ul className="font-mono-tabular mx-auto mt-2 max-w-5xl max-h-24 space-y-0.5 overflow-y-auto text-[11px]">
          {phase.rows
            .filter((r) => r.disposition !== "Eligible")
            .map((r) => {
              const { text, tone } = dispositionLabel(r.disposition);
              return (
                <li key={r.checkoutId} className={tone}>
                  {r.checkoutId}: {text}
                </li>
              );
            })}
        </ul>
      )}
    </div>
  );
}
