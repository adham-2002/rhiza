import { useMemo, type ReactElement } from "react";
import { AlertTriangle, ArrowDown, ArrowUp, GitBranch, Layers, Package } from "lucide-react";
import type { InventoryRow } from "../../lib/ipc";

/**
 * Ten treatments for the repository health strip, for comparison only.
 *
 * Nothing here is wired to the shipped view: `stripVariant()` reads `?strip=N` from the URL, and the
 * Dashboard falls back to the existing minimap when the parameter is absent. This file is a design
 * probe, not a feature.
 */

type StateKey =
  | "attention"
  | "stash"
  | "changed"
  | "ahead"
  | "behind"
  | "plain"
  | "untrusted"
  | "synced";

const STATE_COLOR: Record<StateKey, string> = {
  attention: "var(--sg-danger)",
  stash: "var(--sg-tag-1)",
  changed: "var(--sg-warn)",
  ahead: "var(--sg-info)",
  behind: "var(--sg-tag-1)",
  plain: "var(--sg-text-faint)",
  untrusted: "var(--sg-accent-hover)",
  synced: "var(--sg-ok)",
};

const STATE_LABEL: Record<StateKey, string> = {
  attention: "Needs attention",
  stash: "Stashed work",
  changed: "Uncommitted changes",
  ahead: "Ahead of remote",
  behind: "Behind remote",
  plain: "Plain folder",
  untrusted: "Untrusted",
  synced: "In sync",
};

function stateOf(row: InventoryRow): StateKey {
  const s = row.status;
  if (row.lastError || row.trust === "quarantined" || (s && s.conflicts > 0)) return "attention";
  if (s && s.stashCount > 0) return "stash";
  if (s && s.staged + s.unstaged + s.untrackedEntries > 0) return "changed";
  if (s && (s.ahead ?? 0) > 0) return "ahead";
  if (s && (s.behind ?? 0) > 0) return "behind";
  if (row.kind === "plain_folder") return "plain";
  if (row.trust === "untrusted") return "untrusted";
  return "synced";
}

const ORDER: StateKey[] = [
  "attention",
  "changed",
  "stash",
  "ahead",
  "behind",
  "untrusted",
  "plain",
  "synced",
];

function tally(rows: InventoryRow[]) {
  const counts = new Map<StateKey, number>();
  for (const row of rows) {
    const key = stateOf(row);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return ORDER.filter((k) => (counts.get(k) ?? 0) > 0).map((k) => ({
    key: k,
    count: counts.get(k) ?? 0,
  }));
}

/** 1. One stacked bar: every repo as a proportional segment, state order left to right. */
function StackedBar({ rows }: { rows: InventoryRow[] }) {
  const groups = tally(rows);
  const total = rows.length || 1;
  return (
    <div className="space-y-1.5">
      <div
        className="flex h-3 w-full overflow-hidden rounded-full"
        role="img"
        aria-label="Repository states"
      >
        {groups.map((g) => (
          <div
            key={g.key}
            title={`${STATE_LABEL[g.key]}: ${g.count}`}
            style={{ backgroundColor: STATE_COLOR[g.key], flexGrow: g.count / total }}
            className="h-full"
          />
        ))}
      </div>
      <div className="flex flex-wrap gap-x-3 gap-y-1 text-[11px] sg-text-muted">
        {groups.map((g) => (
          <span key={g.key} className="inline-flex items-center gap-1.5">
            <span className="h-2 w-2 rounded-sm" style={{ backgroundColor: STATE_COLOR[g.key] }} />
            {STATE_LABEL[g.key]} <span className="font-mono-tabular sg-text-strong">{g.count}</span>
          </span>
        ))}
      </div>
    </div>
  );
}

/** 2. The chips, enlarged: icon, count and label per state. */
function BigChips({ rows }: { rows: InventoryRow[] }) {
  const groups = tally(rows);
  const icon = (k: StateKey) =>
    k === "attention" ? (
      <AlertTriangle className="h-3.5 w-3.5" />
    ) : k === "ahead" ? (
      <ArrowUp className="h-3.5 w-3.5" />
    ) : k === "behind" ? (
      <ArrowDown className="h-3.5 w-3.5" />
    ) : k === "stash" ? (
      <Layers className="h-3.5 w-3.5" />
    ) : k === "changed" ? (
      <GitBranch className="h-3.5 w-3.5" />
    ) : (
      <Package className="h-3.5 w-3.5" />
    );
  return (
    <div className="flex flex-wrap gap-2">
      {groups.map((g) => (
        <span
          key={g.key}
          className="inline-flex items-center gap-2 rounded-lg border px-3 py-1.5 text-xs"
          style={{ borderColor: STATE_COLOR[g.key] }}
        >
          <span style={{ color: STATE_COLOR[g.key] }}>{icon(g.key)}</span>
          <span className="font-mono-tabular text-sm font-semibold sg-text-strong">{g.count}</span>
          <span className="sg-text-muted">{STATE_LABEL[g.key]}</span>
        </span>
      ))}
    </div>
  );
}

/** 3. One compact sentence plus a jump to whatever needs attention first. */
function SummaryLine({ rows }: { rows: InventoryRow[] }) {
  const groups = tally(rows);
  const attention = rows.find((r) => stateOf(r) === "attention");
  const changed = groups.find((g) => g.key === "changed")?.count ?? 0;
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
      <p className="sg-text-muted">
        <span className="font-semibold sg-text-strong">{rows.length}</span> repositories ·{" "}
        <span className="font-semibold sg-text-strong">{changed}</span> with uncommitted work ·{" "}
        <span className="font-semibold sg-text-strong">
          {groups.find((g) => g.key === "attention")?.count ?? 0}
        </span>{" "}
        needing attention
      </p>
      {attention ? (
        <span
          className="inline-flex items-center gap-1.5 rounded-md border px-2 py-1 text-[11px]"
          style={{ borderColor: STATE_COLOR.attention }}
        >
          <AlertTriangle className="h-3 w-3" style={{ color: STATE_COLOR.attention }} />
          <span className="sg-text-strong">{attention.name}</span>
        </span>
      ) : null}
    </div>
  );
}

/** 4. Pills grouped by state, counts inside, in a fixed reading order. */
function GroupedPills({ rows }: { rows: InventoryRow[] }) {
  const groups = tally(rows);
  return (
    <div className="space-y-1">
      {groups.map((g) => (
        <div key={g.key} className="flex items-center gap-2 text-[11px]">
          <span className="w-[150px] shrink-0 sg-text-muted">{STATE_LABEL[g.key]}</span>
          <span
            className="inline-flex h-4 items-center rounded-full px-1.5 font-mono-tabular text-[10px] font-semibold"
            style={{ backgroundColor: STATE_COLOR[g.key], color: "var(--sg-accent-ink)" }}
          >
            {g.count}
          </span>
          <span className="h-1.5 flex-1 rounded-full bg-[var(--sg-border)]">
            <span
              className="block h-1.5 rounded-full"
              style={{
                width: `${(g.count / (rows.length || 1)) * 100}%`,
                backgroundColor: STATE_COLOR[g.key],
              }}
            />
          </span>
        </div>
      ))}
    </div>
  );
}

/** 5. Packed squares weighted by state: area follows the count. */
function PackedSquares({ rows }: { rows: InventoryRow[] }) {
  const groups = tally(rows);
  return (
    <div className="flex flex-wrap items-end gap-1.5">
      {groups.map((g) => {
        const peak = Math.max(...groups.map((x) => x.count), 1);
        const side = Math.round(16 + (g.count / peak) * 58);
        return (
          <span
            key={g.key}
            title={`${STATE_LABEL[g.key]}: ${g.count}`}
            className="inline-flex items-center justify-center rounded-md font-mono-tabular text-[10px] font-bold"
            style={{
              width: side,
              height: side,
              backgroundColor: STATE_COLOR[g.key],
              color: "var(--sg-accent-ink)",
            }}
          >
            {g.count}
          </span>
        );
      })}
    </div>
  );
}

/** 6. Grouped by the folder each repo sits in, one thin strip per folder. */
function PerFolderStrip({ rows }: { rows: InventoryRow[] }) {
  const folders = useMemo(() => {
    const map = new Map<string, InventoryRow[]>();
    for (const row of rows) {
      const parts = row.displayPath.split(/[\\/]/).filter(Boolean);
      const parent = parts.length > 1 ? (parts[parts.length - 2] ?? "root") : "root";
      map.set(parent, [...(map.get(parent) ?? []), row]);
    }
    return [...map.entries()].sort((a, b) => b[1].length - a[1].length).slice(0, 5);
  }, [rows]);
  return (
    <div className="space-y-1">
      {folders.map(([folder, list]) => (
        <div key={folder} className="flex items-center gap-2 text-[11px]">
          <span className="w-[130px] shrink-0 truncate font-mono-tabular sg-text-muted">
            {folder}
          </span>
          <span className="flex flex-wrap gap-0.5">
            {list.map((row) => (
              <span
                key={row.id}
                title={row.name}
                className="h-2.5 w-2.5 rounded-sm"
                style={{ backgroundColor: STATE_COLOR[stateOf(row)] }}
              />
            ))}
          </span>
          <span className="font-mono-tabular sg-text-faint">{list.length}</span>
        </div>
      ))}
    </div>
  );
}

/** 7. Density over the last two weeks: how many repos were touched per day. */
// Captured once at module load so rendering the probe stays pure.
const STRIP_NOW_MS = Date.now();

function ActivityDensity({ rows }: { rows: InventoryRow[] }) {
  const days = useMemo(() => {
    const now = STRIP_NOW_MS;
    const buckets = Array.from({ length: 14 }, () => 0);
    for (const row of rows) {
      if (!row.lastCommitEpoch) continue;
      const ageDays = Math.floor((now - row.lastCommitEpoch * 1000) / 86400000);
      if (ageDays >= 0 && ageDays < 14) buckets[13 - ageDays] = (buckets[13 - ageDays] ?? 0) + 1;
    }
    return buckets;
  }, [rows]);
  const peak = Math.max(1, ...days);
  return (
    <div className="flex items-end gap-1">
      {days.map((count, index) => (
        <span
          key={index}
          title={`${count} commits ${13 - index} days ago`}
          className="w-3 rounded-sm"
          style={{
            height: 6 + (count / peak) * 26,
            backgroundColor: count === 0 ? "var(--sg-border)" : "var(--sg-accent)",
          }}
        />
      ))}
      <span className="ml-2 text-[11px] sg-text-faint">commits per day, last 14 days</span>
    </div>
  );
}

/** 8. Only what needs attention, as a list; silence when there is nothing. */
function AttentionList({ rows }: { rows: InventoryRow[] }) {
  const needy = rows
    .filter((r) => ["attention", "changed", "stash"].includes(stateOf(r)))
    .slice(0, 3);
  if (needy.length === 0) {
    return (
      <p className="text-[11px] sg-text-muted">
        Nothing needs attention across {rows.length} repositories.
      </p>
    );
  }
  return (
    <ul className="space-y-0.5">
      {needy.map((row) => (
        <li key={row.id} className="flex items-center gap-2 text-[11px]">
          <span
            className="h-2 w-2 rounded-full"
            style={{ backgroundColor: STATE_COLOR[stateOf(row)] }}
          />
          <span className="font-semibold sg-text-strong">{row.name}</span>
          <span className="sg-text-muted">{STATE_LABEL[stateOf(row)]}</span>
        </li>
      ))}
      {rows.filter((r) => ["attention", "changed", "stash"].includes(stateOf(r))).length > 3 ? (
        <li className="text-[11px] sg-text-faint">
          and{" "}
          {rows.filter((r) => ["attention", "changed", "stash"].includes(stateOf(r))).length - 3}{" "}
          more
        </li>
      ) : null}
    </ul>
  );
}

/** 9. Numbers only, no colour at all. */
function NumericRow({ rows }: { rows: InventoryRow[] }) {
  const groups = tally(rows);
  return (
    <div className="flex flex-wrap gap-x-4 gap-y-1 font-mono-tabular text-[11px] sg-text-muted">
      <span>
        <span className="sg-text-strong">{rows.length}</span> total
      </span>
      {groups.map((g) => (
        <span key={g.key}>
          <span className="sg-text-strong">{g.count}</span> {STATE_LABEL[g.key].toLowerCase()}
        </span>
      ))}
    </div>
  );
}

/** 10. The current minimap, capped, and only once the list is narrowed. */
function CappedMinimap({ rows }: { rows: InventoryRow[] }) {
  const CAP = 40;
  if (rows.length > CAP) {
    return (
      <p className="text-[11px] sg-text-muted">
        {rows.length} repositories — minimap hidden until the list is filtered to {CAP} or fewer.
      </p>
    );
  }
  return (
    <div className="flex flex-wrap items-center gap-1">
      {rows.map((row) => (
        <span
          key={row.id}
          title={`${row.name} · ${STATE_LABEL[stateOf(row)]}`}
          className="h-2.5 w-6 rounded-sm"
          style={{ backgroundColor: STATE_COLOR[stateOf(row)] }}
        />
      ))}
    </div>
  );
}

const VARIANTS: Array<{ name: string; render: (rows: InventoryRow[]) => ReactElement }> = [
  { name: "1 stacked proportion bar", render: (rows) => <StackedBar rows={rows} /> },
  { name: "2 enlarged chips with icons", render: (rows) => <BigChips rows={rows} /> },
  { name: "3 one-line summary and jump", render: (rows) => <SummaryLine rows={rows} /> },
  { name: "4 pills grouped by state", render: (rows) => <GroupedPills rows={rows} /> },
  { name: "5 packed squares by count", render: (rows) => <PackedSquares rows={rows} /> },
  { name: "6 per-folder grouped strip", render: (rows) => <PerFolderStrip rows={rows} /> },
  { name: "7 activity density sparkline", render: (rows) => <ActivityDensity rows={rows} /> },
  { name: "8 attention-only list", render: (rows) => <AttentionList rows={rows} /> },
  { name: "9 numbers only, no colour", render: (rows) => <NumericRow rows={rows} /> },
  { name: "10 capped minimap", render: (rows) => <CappedMinimap rows={rows} /> },
];

/** Which variant the URL asks for, or 0 for the shipped strip. */
export function stripVariant(): number {
  if (typeof window === "undefined") return 0;
  const value = Number(new URLSearchParams(window.location.search).get("strip") ?? "0");
  return Number.isFinite(value) && value >= 1 && value <= VARIANTS.length ? value : 0;
}

export function StripVariantProbe({ rows }: { rows: InventoryRow[] }) {
  const index = stripVariant();
  if (index === 0) return null;
  const variant = VARIANTS[index - 1];
  if (!variant) return null;
  return (
    <section className="rounded-lg border border-dashed border-[var(--sg-accent)]/60 px-3 py-2">
      <p className="mb-1.5 text-[10px] uppercase tracking-wide sg-text-faint">
        Variant {index} of {VARIANTS.length} · {variant.name} · dev only
      </p>
      {variant.render(rows)}
    </section>
  );
}

export const STRIP_VARIANT_NAMES = VARIANTS.map((v) => v.name);
