import { useMemo, useState } from "react";
import { Activity, Check, Cloud, Download, Monitor, RefreshCw } from "lucide-react";
import { getWeeklyActivityReport, type InventoryRow } from "../../lib/ipc.ts";
import { OperationJournalPanel } from "./OperationJournalPanel.tsx";

const CHART_COLORS = [
  "var(--sg-info)",
  "var(--sg-ok)",
  "var(--sg-tag-1)",
  "var(--sg-warn)",
  "var(--sg-tag-2)",
  "var(--sg-accent-hover)",
  "var(--sg-tag-3)",
  "var(--sg-tag-4)",
  "var(--sg-danger)",
] as const;

function colorForKey(key: string): string {
  let hash = 0;
  for (let i = 0; i < key.length; i += 1) {
    hash = (hash * 31 + key.charCodeAt(i)) >>> 0;
  }
  return CHART_COLORS[hash % CHART_COLORS.length] ?? CHART_COLORS[0];
}

function parentGroup(displayPath: string): string {
  const parts = displayPath.replace(/\\/g, "/").split("/").filter(Boolean);
  if (parts.length >= 2) return parts[parts.length - 2] ?? "workspace";
  return "workspace";
}

function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${(parts[0] ?? "").slice(0, 1)}${(parts[1] ?? "").slice(0, 1)}`.toUpperCase();
  }
  return name.slice(0, 1).toUpperCase() || "?";
}

/**
 * Ink that stays readable on a coloured chip: dark on light fills, white on dark ones. White on the
 * emerald author colour measured 1.92:1, which is below any usable threshold.
 */
function parseChannels(value: string): [number, number, number] | null {
  const text = value.trim();
  if (text.startsWith("#")) {
    const hex = text.slice(1);
    const full =
      hex.length === 3
        ? hex
            .split("")
            .map((c) => c + c)
            .join("")
        : hex;
    if (full.length < 6) return null;
    return [
      parseInt(full.slice(0, 2), 16),
      parseInt(full.slice(2, 4), 16),
      parseInt(full.slice(4, 6), 16),
    ];
  }
  const numbers = text.match(/[\d.]+/g);
  if (numbers && numbers.length >= 3) {
    return [Number(numbers[0]), Number(numbers[1]), Number(numbers[2])];
  }
  return null;
}

function inkFor(color: string): string {
  const resolved = color.startsWith("var(")
    ? getComputedStyle(document.documentElement).getPropertyValue(color.slice(4, -1)).trim()
    : color;
  const channels = parseChannels(resolved);
  if (!channels) return "var(--sg-text-strong)";
  const lin = (c: number) => {
    const v = c / 255;
    return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  };
  const lum = 0.2126 * lin(channels[0]) + 0.7152 * lin(channels[1]) + 0.0722 * lin(channels[2]);
  return lum > 0.18 ? "var(--sg-accent-ink)" : "var(--sg-text-strong)";
}

function rowTimestamp(row: InventoryRow): number | null {
  if (row.lastCommitEpoch && row.lastCommitEpoch > 0) return row.lastCommitEpoch;
  if (row.scannedAt?.startsWith("epoch:")) {
    const n = Number(row.scannedAt.slice(6));
    if (Number.isFinite(n) && n > 0) return n;
  }
  return null;
}

export interface ActivityViewProps {
  readonly rows: readonly InventoryRow[];
  readonly workspaceLabel: string;
  readonly busyAction: string | null;
  readonly onRefresh: () => void;
  readonly onSelectRepo: (row: InventoryRow) => void;
}

export function ActivityView({
  rows,
  workspaceLabel,
  busyAction,
  onRefresh,
  onSelectRepo,
}: ActivityViewProps) {
  const [scope, setScope] = useState<"all" | "remote" | "local">("all");
  const [groupFilter, setGroupFilter] = useState<string>("all");
  const [nowSec] = useState<number>(() => Math.floor(Date.now() / 1000));
  const [reportState, setReportState] = useState<"idle" | "loading" | "copied" | "error">("idle");

  /** Fetches the Rust-computed weekly activity report (plan 18.2 — distinct commit OIDs deduped
   * across clones, 30-day-inactive flag, versioned, PII-free) and copies it as JSON. This is a
   * different, backend-verified capability from the dashboard above, which is a UI-level 14-day
   * visualization computed from already-fetched row snapshots, not a report export. */
  async function handleExportReport() {
    setReportState("loading");
    try {
      const report = await getWeeklyActivityReport();
      await navigator.clipboard?.writeText(JSON.stringify(report, null, 2));
      setReportState("copied");
    } catch {
      setReportState("error");
    } finally {
      setTimeout(() => setReportState("idle"), 1800);
    }
  }

  const allGroups = useMemo(() => {
    const set = new Set<string>();
    for (const r of rows) set.add(parentGroup(r.displayPath));
    return Array.from(set).sort((a, b) => a.localeCompare(b));
  }, [rows]);

  const scopedRows = useMemo(() => {
    return rows.filter((r) => {
      if (scope === "remote" && !r.status?.upstream) return false;
      if (scope === "local" && r.status?.upstream) return false;
      if (groupFilter !== "all" && parentGroup(r.displayPath) !== groupFilter) return false;
      return true;
    });
  }, [rows, scope, groupFilter]);

  const metrics = useMemo(() => {
    const daySec = 86400;
    const todayStart = Math.floor(nowSec / daySec) * daySec;

    let cleanCount = 0;
    let dirtyCount = 0;
    let attentionCount = 0;
    let aheadTotal = 0;
    let behindTotal = 0;
    let activeThisWeek = 0;
    let activePrevWeek = 0;

    const authorCounts = new Map<string, number>();
    const groupCounts = new Map<string, number>();
    const dayBuckets: Array<{
      dayStart: number;
      label: string;
      weekday: string;
      byGroup: Map<string, number>;
      total: number;
    }> = [];

    for (let i = 13; i >= 0; i -= 1) {
      const start = todayStart - i * daySec;
      const d = new Date(start * 1000);
      dayBuckets.push({
        dayStart: start,
        label: d.toLocaleDateString(undefined, { month: "short", day: "numeric" }),
        weekday: d.toLocaleDateString(undefined, { weekday: "long" }),
        byGroup: new Map(),
        total: 0,
      });
    }

    for (const r of scopedRows) {
      const g = parentGroup(r.displayPath);
      groupCounts.set(g, (groupCounts.get(g) ?? 0) + 1);

      if (r.lastCommitAuthor) {
        authorCounts.set(r.lastCommitAuthor, (authorCounts.get(r.lastCommitAuthor) ?? 0) + 1);
      }

      const s = r.status;
      const isDirty = Boolean(s && (s.staged > 0 || s.unstaged > 0 || s.untrackedEntries > 0));
      const hasIssue = Boolean(
        r.lastError || r.trust === "quarantined" || (s && s.conflicts > 0) || r.needsAttention,
      );
      if (isDirty) dirtyCount += 1;
      if (hasIssue) attentionCount += 1;
      else cleanCount += 1;

      if (s?.ahead) aheadTotal += s.ahead;
      if (s?.behind) behindTotal += s.behind;

      const ts = rowTimestamp(r);
      if (ts) {
        const ageDays = Math.floor((todayStart + daySec - ts) / daySec);
        if (ageDays >= 0 && ageDays < 7) activeThisWeek += 1;
        else if (ageDays >= 7 && ageDays < 14) activePrevWeek += 1;

        const bucketIdx = 13 - ageDays;
        if (bucketIdx >= 0 && bucketIdx < 14) {
          const b = dayBuckets[bucketIdx];
          if (b) {
            b.total += 1;
            b.byGroup.set(g, (b.byGroup.get(g) ?? 0) + 1);
          }
        }
      }
    }

    const total = scopedRows.length;
    const healthPct = total > 0 ? Math.round((cleanCount / total) * 100) : 100;

    // Consecutive active days ending today (or most recent active day)
    let streak = 0;
    for (let i = dayBuckets.length - 1; i >= 0; i -= 1) {
      if ((dayBuckets[i]?.total ?? 0) > 0) streak += 1;
      else if (streak > 0) break;
    }

    const mostActiveDay = dayBuckets.reduce(
      (best, cur) => (cur.total > best.total ? cur : best),
      dayBuckets[0] ?? { dayStart: 0, label: "—", weekday: "—", byGroup: new Map(), total: 0 },
    );

    const topAuthors = Array.from(authorCounts.entries())
      .sort((a, b) => b[1] - a[1])
      .slice(0, 5);

    const groupMix = Array.from(groupCounts.entries())
      .sort((a, b) => b[1] - a[1])
      .map(([name, count]) => ({
        name,
        count,
        pct: total > 0 ? Math.round((count / total) * 100) : 0,
        color: colorForKey(name),
      }));

    const maxDayTotal = Math.max(1, ...dayBuckets.map((b) => b.total));
    const recentRepos = [...scopedRows]
      .sort((a, b) => (rowTimestamp(b) ?? 0) - (rowTimestamp(a) ?? 0))
      .slice(0, 5);

    return {
      total,
      cleanCount,
      dirtyCount,
      attentionCount,
      aheadTotal,
      behindTotal,
      healthPct,
      activeThisWeek,
      weekDelta: activeThisWeek - activePrevWeek,
      streak,
      mostActiveDay,
      topAuthors,
      groupMix,
      dayBuckets,
      maxDayTotal,
      recentRepos,
    };
  }, [scopedRows, nowSec]);

  // SVG Donut math for Health Ring
  const healthRadius = 22;
  const healthCirc = 2 * Math.PI * healthRadius;
  const healthOffset = healthCirc - (metrics.healthPct / 100) * healthCirc;

  // SVG Donut math for Group Mix
  const mixRadius = 42;
  const mixCirc = 2 * Math.PI * mixRadius;
  const mixSegments = useMemo(() => {
    const result: Array<{
      name: string;
      count: number;
      pct: number;
      color: string;
      dashArray: string;
      dashOffset: number;
    }> = [];
    let offset = 0;
    const total = Math.max(1, metrics.total);
    for (const g of metrics.groupMix) {
      const len = (g.count / total) * mixCirc;
      result.push({ ...g, dashArray: `${len} ${mixCirc - len}`, dashOffset: -offset });
      offset += len;
    }
    return result;
  }, [metrics.groupMix, metrics.total, mixCirc]);

  return (
    <div className="space-y-4">
      {/* Header + Scope / Group Controls */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <Activity className="h-4 w-4 text-[var(--sg-accent)]" />
            <h2 className="sg-text-strong text-base font-semibold tracking-tight">
              Activity · last 14 days
            </h2>
          </div>
          <p className="sg-text-muted text-xs">
            {workspaceLabel} · {metrics.total} repositories in scope
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="sg-pill inline-flex h-8 items-center rounded-md border p-0.5 text-xs">
            {(
              [
                ["all", "All", null],
                ["remote", "Remote", Cloud],
                ["local", "Local", Monitor],
              ] as const
            ).map(([key, label, Icon]) => (
              <button
                key={key}
                type="button"
                onClick={() => setScope(key)}
                className={`inline-flex h-7 cursor-pointer items-center gap-1 rounded px-2.5 font-medium transition ${
                  scope === key ? "sg-badge sg-text-strong" : "sg-text-muted sg-row"
                }`}
              >
                {Icon && <Icon className="h-3 w-3" />}
                {label}
              </button>
            ))}
          </div>

          <select
            aria-label="Filter activity by group"
            value={groupFilter}
            onChange={(e) => setGroupFilter(e.target.value)}
            className="sg-input h-8 cursor-pointer rounded-md border px-2.5 text-xs focus:outline-none"
          >
            <option value="all">All groups</option>
            {allGroups.map((g) => (
              <option key={g} value={g}>
                #{g}
              </option>
            ))}
          </select>

          <button
            type="button"
            disabled={busyAction !== null}
            onClick={onRefresh}
            className="sg-pill sg-pill-btn inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border px-3 text-xs font-medium transition disabled:opacity-60"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${busyAction ? "animate-spin" : ""}`} />
            {busyAction ?? "Refresh"}
          </button>

          <button
            type="button"
            disabled={reportState === "loading"}
            onClick={() => {
              void handleExportReport();
            }}
            title="Export the 7-day weekly activity report (JSON) computed from real commit history"
            className="sg-pill sg-pill-btn inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border px-3 text-xs font-medium transition disabled:opacity-60"
          >
            {reportState === "copied" ? (
              <Check className="h-3.5 w-3.5" />
            ) : (
              <Download className="h-3.5 w-3.5" />
            )}
            {reportState === "loading"
              ? "Building…"
              : reportState === "copied"
                ? "Copied JSON"
                : reportState === "error"
                  ? "Failed"
                  : "Export report"}
          </button>
        </div>
      </div>

      {/* Row 1 — 4-Card KPI Strip (Activity Dots, Active Authors, Pending Sync, Health Ring) */}
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        {/* Card 1: Active This Week + 7-day dot strip */}
        <div className="sg-card flex flex-col justify-between rounded-lg border p-4">
          <div>
            <p className="sg-text-faint text-[11px] font-medium tracking-wider uppercase">
              Active · This week
            </p>
            <p className="font-mono-tabular sg-text-strong mt-1 text-2xl font-bold">
              {metrics.activeThisWeek}
            </p>
          </div>
          <div className="mt-3 flex items-center justify-between gap-2">
            <div className="flex items-center gap-1.5">
              {metrics.dayBuckets.slice(7).map((b) => {
                const size = b.total > 0 ? Math.min(18, 9 + b.total * 2) : 7;
                return (
                  <span
                    key={b.dayStart}
                    title={`${b.label}: ${b.total} repos`}
                    style={{ width: `${size}px`, height: `${size}px` }}
                    className={`rounded-full transition ${
                      b.total > 0
                        ? "bg-[var(--sg-warn)]/80 dark:bg-[var(--sg-warn)]/80"
                        : "sg-badge"
                    }`}
                  />
                );
              })}
            </div>
            <span
              className={`font-mono-tabular text-[11px] font-medium ${
                metrics.weekDelta >= 0
                  ? "text-emerald-600 dark:text-emerald-400"
                  : "text-amber-600 dark:text-amber-400"
              }`}
            >
              {metrics.weekDelta >= 0 ? `↑ +${metrics.weekDelta}` : `↓ ${metrics.weekDelta}`} vs
              prev
            </span>
          </div>
        </div>

        {/* Card 2: Active Authors + Overlapping Initials */}
        <div className="sg-card flex flex-col justify-between rounded-lg border p-4">
          <div>
            <p className="sg-text-faint text-[11px] font-medium tracking-wider uppercase">
              Active authors
            </p>
            <p className="font-mono-tabular sg-text-strong mt-1 text-2xl font-bold">
              {metrics.topAuthors.length}
            </p>
          </div>
          <div className="mt-3 flex items-center justify-between gap-2">
            <div className="flex -space-x-1.5">
              {metrics.topAuthors.length === 0 ? (
                <span className="sg-text-faint text-xs">No authors yet</span>
              ) : (
                metrics.topAuthors.slice(0, 5).map(([author]) => (
                  <span
                    key={author}
                    title={author}
                    style={{
                      backgroundColor: colorForKey(author),
                      color: inkFor(colorForKey(author)),
                    }}
                    className="flex h-6 w-6 items-center justify-center rounded-full text-[10px] font-bold ring-2 ring-[var(--sg-card)]"
                  >
                    {initials(author)}
                  </span>
                ))
              )}
            </div>
            <span className="sg-text-faint text-[11px]">across workspace</span>
          </div>
        </div>

        {/* Card 3: Local Changes & Sync Queue */}
        <div className="sg-card flex flex-col justify-between rounded-lg border p-4">
          <div>
            <p className="sg-text-faint text-[11px] font-medium tracking-wider uppercase">
              Pending sync
            </p>
            <p className="font-mono-tabular sg-text-strong mt-1 text-2xl font-bold">
              {metrics.dirtyCount + metrics.aheadTotal + metrics.behindTotal}
            </p>
          </div>
          <p className="sg-text-muted mt-3 text-xs">
            {metrics.dirtyCount} dirty · {metrics.aheadTotal} to push · {metrics.behindTotal} to
            pull
          </p>
        </div>

        {/* Card 4: Repo Health Ring (SVG Donut) */}
        <div className="sg-card flex items-center justify-between gap-3 rounded-lg border p-4">
          <div className="flex items-center gap-3">
            <div className="relative flex h-14 w-14 shrink-0 items-center justify-center">
              <svg className="h-14 w-14 -rotate-90" viewBox="0 0 56 56" aria-hidden="true">
                <circle
                  cx="28"
                  cy="28"
                  r={healthRadius}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="5"
                  className="text-[var(--sg-border)]"
                />
                <circle
                  cx="28"
                  cy="28"
                  r={healthRadius}
                  fill="none"
                  stroke={metrics.healthPct >= 80 ? "var(--sg-ok)" : "var(--sg-warn)"}
                  strokeWidth="5"
                  strokeLinecap="round"
                  strokeDasharray={healthCirc}
                  strokeDashoffset={healthOffset}
                />
              </svg>
              <span className="font-mono-tabular sg-text-strong absolute text-xs font-bold">
                {metrics.healthPct}%
              </span>
            </div>
            <div>
              <p className="sg-text-faint text-[11px] font-medium tracking-wider uppercase">
                Repo health
              </p>
              <div className="mt-1 flex flex-wrap items-center gap-x-2.5 gap-y-0.5 text-xs">
                <span className="inline-flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                  <span className="h-1.5 w-1.5 rounded-full bg-emerald-500" />
                  {metrics.cleanCount} clean
                </span>
                <span className="inline-flex items-center gap-1 text-red-600 dark:text-red-400">
                  <span className="h-1.5 w-1.5 rounded-full bg-red-500" />
                  {metrics.attentionCount} attention
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Row 2 — 3-Card Insight Row (Streak, Most Active Day, Top Authors) */}
      <div className="grid grid-cols-1 gap-3 lg:grid-cols-3">
        <div className="sg-card flex flex-col justify-between rounded-lg border p-4">
          <div>
            <p className="sg-text-strong text-xs font-semibold">Activity streak</p>
            <p className="sg-text-faint text-[11px]">Consecutive days with repository updates</p>
            <p className="font-mono-tabular sg-text-strong mt-3 text-2xl font-bold">
              {metrics.streak} {metrics.streak === 1 ? "day" : "days"}
            </p>
          </div>
          <p className="sg-text-faint mt-3 text-[11px]">
            Most active: {metrics.mostActiveDay.weekday} ({metrics.mostActiveDay.total} repos)
          </p>
        </div>

        <div className="sg-card flex flex-col justify-between rounded-lg border p-4">
          <div>
            <p className="sg-text-strong text-xs font-semibold">Recently updated</p>
            <p className="sg-text-faint text-[11px]">Click any repository to open inspector</p>
          </div>
          <ul className="mt-2.5 space-y-1.5">
            {metrics.recentRepos.length === 0 ? (
              <li className="sg-text-faint text-xs">No repositories scanned yet.</li>
            ) : (
              metrics.recentRepos.slice(0, 4).map((r) => (
                <li key={r.id}>
                  <button
                    type="button"
                    onClick={() => onSelectRepo(r)}
                    className="sg-row flex w-full cursor-pointer items-center justify-between rounded px-2 py-1 text-left text-xs transition"
                  >
                    <span className="flex min-w-0 items-center gap-2">
                      <span
                        style={{ backgroundColor: colorForKey(parentGroup(r.displayPath)) }}
                        className="h-2 w-2 shrink-0 rounded-full"
                      />
                      <span className="sg-text-strong truncate font-medium">
                        <bdi>{r.name}</bdi>
                      </span>
                    </span>
                    <span className="font-mono-tabular sg-text-faint shrink-0 text-[11px]">
                      {r.status?.branchHead ?? r.kind}
                    </span>
                  </button>
                </li>
              ))
            )}
          </ul>
        </div>

        <div className="sg-card flex flex-col justify-between rounded-lg border p-4">
          <div>
            <p className="sg-text-strong text-xs font-semibold">Top authors</p>
            <p className="sg-text-faint text-[11px]">By latest commit across repositories</p>
          </div>
          <ul className="mt-2.5 space-y-2">
            {metrics.topAuthors.length === 0 ? (
              <li className="sg-text-faint text-xs">No commit authors detected yet.</li>
            ) : (
              metrics.topAuthors.map(([author, count]) => (
                <li key={author} className="flex items-center justify-between text-xs">
                  <span className="flex min-w-0 items-center gap-2">
                    <span
                      style={{
                        backgroundColor: colorForKey(author),
                        color: inkFor(colorForKey(author)),
                      }}
                      className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-[10px] font-bold"
                    >
                      {initials(author)}
                    </span>
                    <span className="sg-text truncate font-medium">{author}</span>
                  </span>
                  <span className="font-mono-tabular sg-text-muted">{count}</span>
                </li>
              ))
            )}
          </ul>
        </div>
      </div>

      {/* Row 3 — Stacked 14-Day Activity Chart + Group Mix Donut */}
      <div className="grid grid-cols-1 gap-3 lg:grid-cols-3">
        {/* Stacked 14-Day Bar Chart */}
        <div className="sg-card rounded-lg border p-4 lg:col-span-2">
          <div className="mb-4 flex items-center justify-between">
            <div>
              <p className="sg-text-strong text-xs font-semibold">Repository activity · 14 days</p>
              <p className="sg-text-faint text-[11px]">
                Stacked by folder group ({metrics.total} repos)
              </p>
            </div>
          </div>

          <div className="flex h-44 items-end gap-2 pt-2">
            {metrics.dayBuckets.map((bucket) => {
              const entries = Array.from(bucket.byGroup.entries());
              const heightPct =
                bucket.total > 0
                  ? Math.max(12, Math.round((bucket.total / metrics.maxDayTotal) * 100))
                  : 4;
              return (
                <div
                  key={bucket.dayStart}
                  title={`${bucket.label}: ${bucket.total} repos updated`}
                  className="flex h-full flex-1 flex-col items-center justify-end gap-1.5"
                >
                  <div
                    style={{ height: `${heightPct}%` }}
                    className={`flex w-full max-w-[26px] flex-col-reverse overflow-hidden rounded-sm ${
                      bucket.total === 0 ? "sg-badge opacity-40" : ""
                    }`}
                  >
                    {entries.map(([g, cnt]) => (
                      <div
                        key={g}
                        style={{
                          flexGrow: cnt,
                          backgroundColor: colorForKey(g),
                        }}
                        className="w-full"
                      />
                    ))}
                  </div>
                  <span className="font-mono-tabular sg-text-faint text-[9px] whitespace-nowrap">
                    {bucket.label.split(" ")[1] ?? bucket.label}
                  </span>
                </div>
              );
            })}
          </div>
        </div>

        {/* Group Mix Multi-Color Donut */}
        <div className="sg-card flex flex-col justify-between rounded-lg border p-4">
          <div>
            <p className="sg-text-strong text-xs font-semibold">Group mix</p>
            <p className="sg-text-faint text-[11px]">Distribution across scanned folders</p>
          </div>

          <div className="mt-4 flex items-center gap-5">
            <div className="relative flex h-28 w-28 shrink-0 items-center justify-center">
              <svg className="h-28 w-28 -rotate-90" viewBox="0 0 112 112" aria-hidden="true">
                <circle
                  cx="56"
                  cy="56"
                  r={mixRadius}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="12"
                  className="text-zinc-200 dark:text-zinc-800"
                />
                {mixSegments.map((seg) => (
                  <circle
                    key={seg.name}
                    cx="56"
                    cy="56"
                    r={mixRadius}
                    fill="none"
                    stroke={seg.color}
                    strokeWidth="12"
                    strokeDasharray={seg.dashArray}
                    strokeDashoffset={seg.dashOffset}
                  />
                ))}
              </svg>
              <div className="absolute text-center">
                <p className="font-mono-tabular sg-text-strong text-base font-bold leading-none">
                  {metrics.total}
                </p>
                <p className="sg-text-faint mt-0.5 text-[9px] tracking-wider uppercase">Repos</p>
              </div>
            </div>

            <ul className="min-w-0 flex-1 space-y-1.5 text-xs">
              {metrics.groupMix.length === 0 ? (
                <li className="sg-text-faint">No groups yet</li>
              ) : (
                metrics.groupMix.slice(0, 6).map((g) => (
                  <li key={g.name} className="flex items-center justify-between gap-2">
                    <span className="flex min-w-0 items-center gap-1.5">
                      <span
                        style={{ backgroundColor: g.color }}
                        className="h-2 w-2 shrink-0 rounded-full"
                      />
                      <span className="sg-text truncate">{g.name}</span>
                    </span>
                    <span className="font-mono-tabular sg-text-muted shrink-0">{g.pct}%</span>
                  </li>
                ))
              )}
            </ul>
          </div>
        </div>
      </div>

      <OperationJournalPanel />
    </div>
  );
}
