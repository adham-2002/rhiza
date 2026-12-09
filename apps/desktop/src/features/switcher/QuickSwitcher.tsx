import { useEffect, useMemo, useRef, useState } from "react";
import { Code2, Download, FolderOpen, GitBranch, Search, Star, Terminal, X } from "lucide-react";
import type { InventoryRow, LocalLauncher } from "../../lib/ipc.ts";

export interface QuickSwitcherProps {
  readonly open: boolean;
  readonly rows: readonly InventoryRow[];
  readonly onClose: () => void;
  readonly onSelect: (row: InventoryRow) => void;
  readonly onLaunch: (itemId: string, launcher: LocalLauncher) => void;
  readonly onFetch: (itemId: string) => void;
}

function parentGroup(displayPath: string): string {
  const parts = displayPath.replace(/\\/g, "/").split("/").filter(Boolean);
  if (parts.length >= 2) return parts[parts.length - 2] ?? "workspace";
  return "workspace";
}

export function QuickSwitcher({
  open,
  rows,
  onClose,
  onSelect,
  onLaunch,
  onFetch,
}: QuickSwitcherProps) {
  const [query, setQuery] = useState("");
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (open) {
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  const matches = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = !q
      ? [...rows]
      : rows.filter((r) => {
          const branch = r.status?.branchHead?.toLowerCase() ?? "";
          const grp = `#${parentGroup(r.displayPath).toLowerCase()}`;
          return (
            r.name.toLowerCase().includes(q) ||
            r.displayPath.toLowerCase().includes(q) ||
            branch.includes(q) ||
            grp.includes(q)
          );
        });
    // Pinned first, then alphabetical
    return list
      .sort((a, b) => Number(b.pinned) - Number(a.pinned) || a.name.localeCompare(b.name))
      .slice(0, 12);
  }, [rows, query]);

  if (!open) return null;

  const clampedIdx = Math.min(activeIdx, Math.max(0, matches.length - 1));

  function handleKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setActiveIdx((i) => Math.min(i + 1, Math.max(0, matches.length - 1)));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setActiveIdx((i) => Math.max(0, i - 1));
    } else if (e.key === "Enter") {
      const target = matches[clampedIdx];
      if (target) {
        e.preventDefault();
        onSelect(target);
        onClose();
      }
    }
  }

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Quick project switcher"
      onClick={onClose}
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/50 pt-20 backdrop-blur-[2px]"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="sg-chrome sg-border-strong w-full max-w-xl overflow-hidden rounded-xl border shadow-2xl"
      >
        <div className="sg-border flex items-center gap-2.5 border-b px-4 py-3">
          <Search className="sg-text-faint h-4 w-4 shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setActiveIdx(0);
            }}
            onKeyDown={handleKeyDown}
            placeholder="Jump to repo, branch, path, or #group…"
            className="sg-text-strong w-full bg-transparent text-sm placeholder:text-[var(--sg-text-faint)] focus:outline-none"
          />
          <kbd className="font-mono-tabular sg-badge rounded px-1.5 py-0.5 text-[10px]">ESC</kbd>
          <button
            type="button"
            aria-label="Close switcher"
            onClick={onClose}
            className="sg-text-muted sg-row cursor-pointer rounded p-1"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <ul className="max-h-96 overflow-y-auto p-1.5">
          {matches.length === 0 ? (
            <li className="sg-text-faint py-10 text-center text-xs">
              No repositories match “{query}”.
            </li>
          ) : (
            matches.map((row, idx) => {
              const active = idx === clampedIdx;
              const s = row.status;
              return (
                <li
                  key={row.id}
                  onMouseEnter={() => setActiveIdx(idx)}
                  onClick={() => {
                    onSelect(row);
                    onClose();
                  }}
                  className={`flex cursor-pointer items-center justify-between gap-3 rounded-lg px-3 py-2 text-xs transition ${
                    active ? "sg-nav-active" : "sg-row"
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      {row.pinned && (
                        <Star className="h-3 w-3 shrink-0 fill-amber-400 text-amber-400" />
                      )}
                      <span className="sg-text-strong truncate font-semibold">
                        <bdi>{row.name}</bdi>
                      </span>
                      {s?.branchHead && (
                        <span className="font-mono-tabular sg-text-muted inline-flex items-center gap-1 text-[11px]">
                          <GitBranch className="h-3 w-3" />
                          <bdi>{s.branchHead}</bdi>
                        </span>
                      )}
                      <span className="sg-text-faint text-[11px]">
                        #{parentGroup(row.displayPath)}
                      </span>
                    </div>
                    <p className="font-mono-tabular sg-text-faint truncate text-[11px]">
                      <bdi>{row.displayPath}</bdi>
                    </p>
                  </div>

                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      title="Open folder"
                      onClick={(e) => {
                        e.stopPropagation();
                        onLaunch(row.id, "explorer");
                        onClose();
                      }}
                      className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                    >
                      <FolderOpen className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      title="Open in VS Code"
                      onClick={(e) => {
                        e.stopPropagation();
                        onLaunch(row.id, "vscode");
                        onClose();
                      }}
                      className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                    >
                      <Code2 className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      title="Open Terminal"
                      onClick={(e) => {
                        e.stopPropagation();
                        onLaunch(row.id, "terminal");
                        onClose();
                      }}
                      className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                    >
                      <Terminal className="h-3.5 w-3.5" />
                    </button>
                    {row.kind === "checkout" && row.trust === "trusted" && (
                      <button
                        type="button"
                        title="Fetch"
                        onClick={(e) => {
                          e.stopPropagation();
                          onFetch(row.id);
                          onClose();
                        }}
                        className="sg-row sg-text-muted cursor-pointer rounded p-1 hover:sg-text-strong"
                      >
                        <Download className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>
                </li>
              );
            })
          )}
        </ul>

        <div className="sg-border sg-text-faint flex items-center justify-between border-t px-4 py-2 text-[11px]">
          <span>↑↓ navigate · Enter inspect</span>
          <span>Ctrl+K / Ctrl+P</span>
        </div>
      </div>
    </div>
  );
}
