import { useMemo, useState } from "react";
import { AlertCircle, ExternalLink, Search as SearchIcon } from "lucide-react";
import {
  normalizeIpcError,
  searchCode,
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
  | { kind: "unavailable"; message: string }
  | { kind: "error"; message: string };

export function SearchView({ onOpenInIde, onOpenMatch }: SearchViewProps) {
  const [query, setQuery] = useState("");
  const [regexMode, setRegexMode] = useState(false);
  const [state, setState] = useState<SearchState>({ kind: "idle" });

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    const trimmed = query.trim();
    if (!trimmed) return;
    setState({ kind: "loading" });
    try {
      const results = await searchCode(trimmed, regexMode);
      setState({ kind: "results", results });
    } catch (err) {
      const ipcError = normalizeIpcError(err);
      if (ipcError.code === "unavailable") {
        setState({ kind: "unavailable", message: ipcError.safeMessage });
      } else {
        setState({ kind: "error", message: ipcError.safeMessage });
      }
    }
  }

  const grouped = useMemo(() => {
    if (state.kind !== "results") return [];
    const byCheckout = new Map<string, { label: string; matches: SearchMatch[] }>();
    for (const m of state.results.matches) {
      const entry = byCheckout.get(m.checkoutId);
      if (entry) {
        entry.matches.push(m);
      } else {
        byCheckout.set(m.checkoutId, { label: m.checkoutLabel, matches: [m] });
      }
    }
    return Array.from(byCheckout.entries()).sort((a, b) => a[1].label.localeCompare(b[1].label));
  }, [state]);

  return (
    <div className="mx-auto max-w-4xl space-y-5">
      <div>
        <h2 className="text-lg font-semibold sg-text-strong">Search code</h2>
        <p className="text-sm sg-text-muted">
          Searches every trusted checkout in this workspace using ripgrep. Nothing is persisted.
          Click a result to open it at that line in your editor.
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
            className="font-mono-tabular sg-input w-full rounded-md border py-2 pl-9 pr-3 text-sm transition focus:border-[#25b89a] focus:ring-2 focus:ring-[#25b89a]/25 focus:outline-none"
          />
        </div>
        <label className="sg-text-muted flex shrink-0 cursor-pointer items-center gap-1.5 text-xs">
          <input
            type="checkbox"
            checked={regexMode}
            onChange={(e) => setRegexMode(e.currentTarget.checked)}
            className="accent-[#25b89a]"
          />
          Regex
        </label>
        <button
          type="submit"
          disabled={state.kind === "loading" || query.trim().length === 0}
          className="sg-btn-primary inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-md px-3.5 py-2 text-xs font-semibold transition disabled:opacity-50"
        >
          {state.kind === "loading" ? "Searching…" : "Search"}
        </button>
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

      {state.kind === "results" && (
        <div className="space-y-4">
          <div className="sg-text-muted flex items-center justify-between text-xs">
            <span>
              {state.results.matches.length} match
              {state.results.matches.length === 1 ? "" : "es"} across{" "}
              {state.results.searchedCheckouts} checkout
              {state.results.searchedCheckouts === 1 ? "" : "s"}
            </span>
          </div>

          {state.results.truncated && (
            <div className="flex items-center gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-700 dark:text-amber-300">
              <AlertCircle className="h-3.5 w-3.5 shrink-0" />
              Results were capped — refine your search to see more.
            </div>
          )}

          {grouped.length === 0 ? (
            <p className="sg-text-muted text-sm">No matches found.</p>
          ) : (
            grouped.map(([checkoutId, group]) => (
              <section key={checkoutId} className="sg-card rounded-lg border p-4">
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
            ))
          )}

          {state.results.unavailableCheckouts.length > 0 && (
            <p className="sg-text-faint text-[11px]">
              {state.results.unavailableCheckouts.length} checkout
              {state.results.unavailableCheckouts.length === 1 ? "" : "s"} could not be searched
              (missing from disk or a boundary violation).
            </p>
          )}
        </div>
      )}
    </div>
  );
}
