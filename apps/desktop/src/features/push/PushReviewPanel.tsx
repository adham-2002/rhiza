import { AlertCircle, CheckCircle2, Upload } from "lucide-react";

export interface PushReviewPanelProps {
  readonly remote: string;
  readonly remoteBranch: string;
  readonly localBranch: string;
  readonly sourceOid: string;
  readonly commits: readonly string[];
  readonly truncated: boolean;
  readonly setsUpstream: boolean;
  readonly busy: boolean;
  readonly onConfirm: () => void;
  readonly onCancel: () => void;
}

/** What a push is about to send, shown before anything leaves the machine. Confirm is the only
 * path to a push, and it presents the single-use review id the backend issued. */
export function PushReviewPanel({
  remote,
  remoteBranch,
  localBranch,
  sourceOid,
  commits,
  truncated,
  setsUpstream,
  busy,
  onConfirm,
  onCancel,
}: PushReviewPanelProps) {
  return (
    <section
      aria-label="Push review"
      className="sg-chrome sg-border-strong fixed bottom-20 left-1/2 z-30 w-[min(40rem,92vw)] -translate-x-1/2 space-y-2 rounded-lg border p-3 shadow-xl"
    >
      <header className="flex items-center gap-2 text-xs font-semibold sg-text-strong">
        <Upload className="h-3.5 w-3.5" />
        {localBranch} to {remote}/{remoteBranch}
        <span className="font-mono-tabular sg-text-muted font-normal">{sourceOid.slice(0, 8)}</span>
      </header>

      <p className="sg-text-muted text-[11px]">
        {commits.length === 0
          ? "The remote already has this commit; nothing new would be sent."
          : `${commits.length}${truncated ? "+" : ""} commit${commits.length === 1 ? "" : "s"} would be sent.`}
        {setsUpstream ? ` Upstream tracking would be set to ${remote}/${remoteBranch}.` : ""}
      </p>

      {commits.length > 0 && (
        <ul className="font-mono-tabular max-h-32 space-y-0.5 overflow-y-auto text-[11px]">
          {commits.map((line) => (
            <li key={line} className="sg-text-muted truncate">
              {line}
            </li>
          ))}
        </ul>
      )}

      {truncated && (
        <p className="flex items-center gap-1.5 text-[11px] text-amber-600 dark:text-amber-400">
          <AlertCircle className="h-3.5 w-3.5" />
          list truncated
        </p>
      )}

      <div className="flex items-center gap-2 pt-1">
        <button
          type="button"
          disabled={busy}
          onClick={onConfirm}
          className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold disabled:opacity-50"
        >
          <CheckCircle2 className="h-3.5 w-3.5" />
          Confirm push
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={onCancel}
          className="sg-btn-secondary inline-flex cursor-pointer items-center rounded-md border px-3 py-1.5 text-xs disabled:opacity-50"
        >
          Cancel
        </button>
      </div>
    </section>
  );
}
