import { useEffect, useMemo, useRef, useState } from "react";
import { AlertCircle, ExternalLink, Search as SearchIcon, Square } from "lucide-react";
import {
  cancelJob,
  normalizeIpcError,
  onSearchCheckout,
  searchStream,
  type SearchCheckoutEvent,
  type SearchMatch,
  type SearchResults,
} from "../../lib/ipc.ts";

export interface SearchViewProps {
  /** Opens the checkout holding a match in the user's configured IDE launcher. */
  readonly onOpenInIde: (checkoutId: string) => void;
  /** Opens one match at its file and line in the user's configured open-at-line launcher. */
  readonly onOpenMatch: (checkoutId: string, path: string, lineNumber: number) => void;
}

type SearchState =
  | { kind: "idle" }
  | { kind: "loading" }
  | { kind: "results"; results: SearchResults }
  | { kind: "stopped"; results: SearchResults }
  | { kind: "unavailable"; message: string }
  | { kind: "error"; message: string };

interface CheckoutGroup {
  readonly label: string;
  readonly matches: SearchMatch[];
}

function CheckoutSection({
  checkoutId,
  group,
  onOpenInIde,
  onOpenMatch,
}: {
  readonly checkoutId: string;
  readonly group: CheckoutGroup;
  readonly onOpenInIde: (checkoutId: string) => void;
  readonly onOpenMatch: (checkoutId: string, path: string, lineNumber: number) => void;
}) {
  return (
    <section className="sg-card rounded-lg border p-4">
      <div className="mb-2.5 flex items-center justify-between">
        <h3 className="sg-text-strong text-sm font-semibold">{group.label}</h3>
        <button
          type="button"
          title="Open in IDE"
          aria-label={`Open ${group.label} in IDE`}
          onClick={() => onOpenInIde(checkoutId)}
          className="sg-text-muted sg-row inline-flex cursor-pointer items-center gap-1 rounded-md px-2 py-1 text-xs transition"
        >
          <ExternalLink className="h-3.5 w-3.5" />
          Open
        </button>
      </div>
      <ul className="font-mono-tabular space-y-1 text-xs">
        {group.matches.map((m, idx) => (
          <li key={`${m.path}-${m.lineNumber}-${idx}`}>
            <button
              type="button"
              title={`Open ${m.path}:${m.lineNumber} in your editor`}
              aria-label={`Open ${m.path} at line ${m.lineNumber} in your editor`}
              onClick={() => onOpenMatch(m.checkoutId, m.path, m.lineNumber)}
              className="sg-canvas flex w-full cursor-pointer items-start gap-2 rounded px-2.5 py-1.5 text-left transition hover:brightness-110"
            >
              <span className="sg-text-faint shrink-0">
                {m.path}:{m.lineNumber}
              </span>
              <span className="sg-text-muted truncate">{m.lineText}</span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

export function SearchView({ onOpenInIde, onOpenMatch }: SearchViewProps) {
  const [query, setQuery] = useState("");
  const [regexMode, setRegexMode] = useState(false);
  const [state, setState] = useState<SearchState>({ kind: "idle" });
  // Checkouts that already reported while the sweep is still running, so a wide workspace fills in
  // as it goes instead of showing nothing until the last checkout is done.
  const [liveGroups, setLiveGroups] = useState<readonly CheckoutGroup[]>([]);
  const [liveSearched, setLiveSearched] = useState(0);
  const [stopping, setStopping] = useState(false);
  const activeQuery = useRef<string | null>(null);
  const stopRequested = useRef(false);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void onSearchCheckout((payload: SearchCheckoutEvent) => {
      // A late event from a superseded search must never land in the new one's results.
      if (activeQuery.current === null || payload.query !== activeQuery.current) return;
      setLiveSearched(payload.searchedCheckouts);
      if (payload.matches.length === 0) return;
      setLiveGroups((prev) => {
        const next = prev.filter((group) => group.label !== payload.checkoutLabel);
        next.push({ label: payload.checkoutLabel, matches: payload.matches });
        return next.sort((a, b) => a.label.localeCompare(b.label));
      });
    }).then((stop) => {
      if (disposed) stop();
      else unlisten = stop;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    const trimmed = query.trim();
    if (!trimmed) return;
    activeQuery.current = trimmed;
    stopRequested.current = false;
    setStopping(false);
    setLiveGroups([]);
    setLiveSearched(0);
    setState({ kind: "loading" });
    try {
      const results = await searchStream(trimmed, regexMode);
      setState(stopRequested.current ? { kind: "stopped", results } : { kind: "results", results });
    } catch (err) {
      const ipcError = normalizeIpcError(err);
      if (ipcError.code === "unavailable") {
        setState({ kind: "unavailable", message: ipcError.safeMessage });
      } else {
        setState({ kind: "error", message: ipcError.safeMessage });
      }
    } finally {
      activeQuery.current = null;
      setStopping(false);
    }
  }

  async function handleStop() {
    stopRequested.current = true;
    setStopping(true);
    try {
      // The sweep already checks this token between checkouts and between matches, so it stops
      // promptly and returns what it has instead of searching the rest of the workspace.
      await cancelJob("search");
    } catch {
      setStopping(false);
    }
  }

  const finalResults = state.kind === "results" || state.kind === "stopped" ? state.results : null;

  const grouped = useMemo(() => {
    if (!finalResults) return [];
    const byCheckout = new Map<string, CheckoutGroup>();
    for (const m of finalResults.matches) {
      const entry = byCheckout.get(m.checkoutId);
      if (entry) {
        entry.matches.push(m);
      } else {
        byCheckout.set(m.checkoutId, { label: m.checkoutLabel, matches: [m] });
      }
    }
    return Array.from(byCheckout.entries()).sort((a, b) => a[1].label.localeCompare(b[1].label));
  }, [finalResults]);

  return (
    <div className="mx-auto max-w-4xl space-y-5">
      <div>
        <h2 className="text-lg font-semibold sg-text-strong">Search code</h2>
        <p className="text-sm sg-text-muted">
          Searches every trusted checkout in this workspace using ripgrep. Results appear as each
          checkout is searched. Nothing is persisted. Click a result to open it at that line in your
          editor.
        </p>
      </div>

      <form onSubmit={handleSubmit} className="flex items-center gap-2.5">
        <div className="relative flex-1">
          <SearchIcon className="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 sg-text-muted" />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.currentTarget.value)}
            placeholder="Search for a literal string or regex…"
            className="font-mono-tabular sg-input w-full rounded-md border py-2 pl-9 pr-3 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
          />
        </div>
        <label className="sg-text-muted flex shrink-0 cursor-pointer items-center gap-1.5 text-xs">
          <input
            type="checkbox"
            checked={regexMode}
            onChange={(e) => setRegexMode(e.currentTarget.checked)}
            className="accent-[var(--sg-accent)]"
          />
          Regex
        </label>
        {state.kind === "loading" ? (
          <button
            type="button"
            onClick={() => void handleStop()}
            disabled={stopping}
            title="Stop this search and keep what it has found so far"
            className="sg-row inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-md border px-3.5 py-2 text-xs font-semibold transition disabled:opacity-50"
          >
            <Square className="h-3.5 w-3.5" />
            {stopping ? "Stopping…" : "Stop"}
          </button>
        ) : (
          <button
            type="submit"
            disabled={query.trim().length === 0}
            className="sg-btn-primary inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-md px-3.5 py-2 text-xs font-semibold transition disabled:opacity-50"
          >
            Search
          </button>
        )}
      </form>

      {state.kind === "unavailable" && (
        <div className="flex items-center gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-4 py-2.5 text-xs text-amber-700 dark:text-amber-300">
          <AlertCircle className="h-4 w-4 shrink-0" />
          <span>{state.message} Every other feature is unaffected.</span>
        </div>
      )}

      {state.kind === "error" && (
        <div className="flex items-center gap-2 rounded-md border border-red-500/40 bg-red-500/10 px-4 py-2.5 text-xs text-red-600 dark:text-red-300">
          <AlertCircle className="h-4 w-4 shrink-0" />
          <span>{state.message}</span>
        </div>
      )}

      {state.kind === "loading" && (
        <div className="space-y-4">
          <div className="sg-text-muted flex items-center gap-2 text-xs">
            <span className="inline-block h-3 w-3 animate-spin rounded-full border-2 border-current border-t-transparent" />
            <span>
              Searching…{" "}
              {liveSearched > 0
                ? `${liveSearched} checkout${liveSearched === 1 ? "" : "s"} searched so far`
                : "starting"}
            </span>
          </div>
          {liveGroups.map((group) => (
            <CheckoutSection
              key={group.label}
              checkoutId={group.matches[0]?.checkoutId ?? group.label}
              group={group}
              onOpenInIde={onOpenInIde}
              onOpenMatch={onOpenMatch}
            />
          ))}
        </div>
      )}

      {finalResults && (
        <div className="space-y-4">
          <div className="sg-text-muted flex items-center justify-between text-xs">
            <span>
              {finalResults.matches.length} match
              {finalResults.matches.length === 1 ? "" : "es"} across{" "}
              {finalResults.searchedCheckouts} checkout
              {finalResults.searchedCheckouts === 1 ? "" : "s"}
              {state.kind === "stopped" ? " (search stopped early)" : ""}
            </span>
          </div>

          {state.kind === "stopped" && (
            <p className="sg-text-muted text-xs">
              You stopped this search, so checkouts after the one it reached were not searched.
            </p>
          )}

          {finalResults.truncated && (
            <div className="flex items-center gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-700 dark:text-amber-300">
              <AlertCircle className="h-3.5 w-3.5 shrink-0" />
              Results were capped — refine your search to see more.
            </div>
          )}

          {grouped.length === 0 ? (
            <p className="sg-text-muted text-sm">No matches found.</p>
          ) : (
            grouped.map(([checkoutId, group]) => (
              <CheckoutSection
                key={checkoutId}
                checkoutId={checkoutId}
                group={group}
                onOpenInIde={onOpenInIde}
                onOpenMatch={onOpenMatch}
              />
            ))
          )}

          {finalResults.unavailableCheckouts.length > 0 && (
            <p className="sg-text-faint text-[11px]">
              {finalResults.unavailableCheckouts.length} checkout
              {finalResults.unavailableCheckouts.length === 1 ? "" : "s"} could not be searched
              (missing from disk or a boundary violation).
            </p>
          )}
        </div>
      )}
    </div>
  );
}
