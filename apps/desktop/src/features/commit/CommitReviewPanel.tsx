import { Send } from "lucide-react";

export interface CommitReviewPanelProps {
  readonly paths: readonly string[];
  readonly diff: string;
  readonly truncated: boolean;
  readonly authorLabel?: string | null;
  readonly identityWarning?: string | null;
  readonly busy: boolean;
  readonly onConfirm: () => void;
}

function lineClass(line: string): string {
  if (line.startsWith("+") && !line.startsWith("+++")) {
    return "text-emerald-600 dark:text-emerald-300";
  }
  if (line.startsWith("-") && !line.startsWith("---")) {
    return "text-red-600 dark:text-red-300";
  }
  if (line.startsWith("@@")) return "text-[var(--sg-accent)]";
  return "sg-text";
}

/** The diff-preview step before a commit: what would be committed, shown before anything is.
 * The panel renders exactly the diff it is handed; the confirm click is the only way forward. */
export function CommitReviewPanel({
  paths,
  diff,
  truncated,
  authorLabel,
  identityWarning,
  busy,
  onConfirm,
}: CommitReviewPanelProps) {
  return (
    <div className="space-y-1.5 rounded-md border sg-border sg-canvas p-2">
      <div className="flex items-center justify-between text-[11px] sg-text-muted">
        <span>
          Reviewing {paths.length} file{paths.length === 1 ? "" : "s"} before commit
        </span>
        {truncated && <span className="text-amber-600 dark:text-amber-300">diff truncated</span>}
      </div>
      {authorLabel && (
        <p className="text-[11px] sg-text-muted">
          Author: <strong className="sg-text-strong">{authorLabel}</strong>
        </p>
      )}
      {identityWarning && (
        <p className="text-[11px] text-amber-600 dark:text-amber-300">{identityWarning}</p>
      )}
      <div className="max-h-64 overflow-auto rounded border sg-border font-mono text-[11px] leading-4">
        {diff.split("\n").map((line, index) => (
          <div key={`review-line-${index}`} className={lineClass(line)}>
            {line === "" ? "\u00a0" : line}
          </div>
        ))}
      </div>
      <button
        type="button"
        disabled={busy}
        onClick={onConfirm}
        className="inline-flex w-full cursor-pointer items-center justify-center gap-1.5 rounded-md sg-btn-primary px-3 py-1.5 text-xs font-semibold disabled:opacity-50"
      >
        <Send className="h-3.5 w-3.5" />
        Confirm commit
      </button>
    </div>
  );
}
