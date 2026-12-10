import { useMemo, useState } from "react";
import { Globe, Search } from "lucide-react";
import {
  cloneRepository,
  getGithubPublicAvatar,
  listGithubPublicRepos,
  previewRepoClone,
  probeGithubPublic,
  type ClonePreview,
  type GithubPublicAccount,
  type GithubPublicRepo,
  type RootSummary,
} from "../../lib/ipc";

function messageOf(error: unknown): string {
  const candidate = error as { safeMessage?: string; message?: string } | null;
  return candidate?.safeMessage ?? candidate?.message ?? "Something went wrong.";
}

function formatSize(sizeKb: number): string {
  if (sizeKb >= 1024) return `${(sizeKb / 1024).toFixed(1)} MB`;
  return `${sizeKb} KB`;
}

function formatUpdated(updatedAt: string | null): string {
  if (!updatedAt) return "—";
  return updatedAt.slice(0, 10);
}

/** What happened to one row once the clone started. */
interface RowRun {
  state: "pending" | "cloning" | "done" | "failed" | "skipped";
  message?: string;
}

const STATE_LABEL: Record<string, string> = {
  new: "Will clone",
  alreadyPresent: "Already here",
  nameCollision: "Name taken",
  invalidName: "Bad name",
  duplicateInBatch: "Duplicate",
};

/**
 * The no-token GitHub path: name an account, see its public repositories, and review a clone
 * before anything is written.
 *
 * Selection only marks rows. The review is a separate step that names the destination root, says
 * what already sits at each destination, and only clones the rows it says it will clone.
 */
export function GithubPublicPanel({ roots }: { roots: RootSummary[] }) {
  const [login, setLogin] = useState("");
  const [account, setAccount] = useState<GithubPublicAccount | null>(null);
  const [avatar, setAvatar] = useState<string | null>(null);
  const [repos, setRepos] = useState<GithubPublicRepo[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [complete, setComplete] = useState(true);
  const [query, setQuery] = useState("");
  const [visibility, setVisibility] = useState("all");
  const [selected, setSelected] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [rootId, setRootId] = useState("");
  const [review, setReview] = useState<ClonePreview | null>(null);
  const [runs, setRuns] = useState<Record<string, RowRun>>({});
  const [cloning, setCloning] = useState(false);

  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return repos.filter((repo) => {
      const matchesQuery =
        needle.length === 0 ||
        repo.fullPath.toLowerCase().includes(needle) ||
        repo.name.toLowerCase().includes(needle);
      const matchesVisibility = visibility === "all" || repo.visibility === visibility;
      return matchesQuery && matchesVisibility;
    });
  }, [repos, query, visibility]);

  const selectedIds = useMemo(() => Object.keys(selected).filter((id) => selected[id]), [selected]);

  /** Selected repos the current search or visibility filter is hiding. They stay in the review. */
  const hiddenSelected = useMemo(
    () =>
      repos.filter(
        (repo) =>
          selected[repo.externalId] && !visible.some((row) => row.externalId === repo.externalId),
      ),
    [repos, selected, visible],
  );
  const allVisibleSelected =
    visible.length > 0 && visible.every((repo) => selected[repo.externalId]);

  const effectiveRootId = rootId || roots[0]?.id || "";

  async function lookup() {
    const name = login.trim();
    if (!name) {
      setError("Enter a GitHub username first.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const found = await probeGithubPublic(name);
      setAccount(found);
      setAvatar(await getGithubPublicAvatar(found.login));
      const page = await listGithubPublicRepos(found.login, null);
      setRepos(page.repos);
      setCursor(page.nextCursor);
      setComplete(page.complete);
      setSelected({});
      setReview(null);
      setRuns({});
    } catch (e) {
      setError(messageOf(e));
      setAccount(null);
      setRepos([]);
    } finally {
      setBusy(false);
    }
  }

  async function loadMore() {
    if (!account || !cursor) return;
    setBusy(true);
    try {
      const page = await listGithubPublicRepos(account.login, cursor);
      setRepos((prev) => [...prev, ...page.repos]);
      setCursor(page.nextCursor);
      setComplete(page.complete);
    } catch (e) {
      setError(messageOf(e));
    } finally {
      setBusy(false);
    }
  }

  function toggleAll() {
    const next = { ...selected };
    const shouldSelect = !allVisibleSelected;
    for (const repo of visible) next[repo.externalId] = shouldSelect;
    setSelected(next);
    setReview(null);
    setRuns({});
  }

  async function startReview() {
    if (selectedIds.length === 0) return;
    if (!effectiveRootId) {
      setError("Register a destination root first, in Folders.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const chosen = repos.filter((repo) => selected[repo.externalId]);
      const preview = await previewRepoClone(
        effectiveRootId,
        chosen.map((repo) => ({
          externalId: repo.externalId,
          fullPath: repo.fullPath,
          folderName: repo.name,
          sourceUrl: repo.httpsCloneUrl,
        })),
      );
      setReview(preview);
      setRuns({});
    } catch (e) {
      setError(messageOf(e));
    } finally {
      setBusy(false);
    }
  }

  async function runClones() {
    if (!review) return;
    setCloning(true);
    setError(null);
    const targets = review.rows.filter((row) => row.action === "clone");
    setRuns(
      Object.fromEntries(review.rows.map((row) => [row.externalId, { state: "pending" as const }])),
    );
    for (const row of targets) {
      setRuns((prev) => ({ ...prev, [row.externalId]: { state: "cloning" } }));
      try {
        await cloneRepository(review.rootId, row.folderName, repoUrlFor(row.externalId));
        setRuns((prev) => ({
          ...prev,
          [row.externalId]: { state: "done", message: `Cloned into ${row.destination}` },
        }));
      } catch (e) {
        setRuns((prev) => ({
          ...prev,
          [row.externalId]: { state: "failed", message: messageOf(e) },
        }));
      }
    }
    setRuns((prev) =>
      Object.fromEntries(
        Object.entries(prev).map(([id, run]) => [
          id,
          run.state === "pending"
            ? { state: "skipped" as const, message: "Skipped by the review." }
            : run,
        ]),
      ),
    );
    setCloning(false);
  }

  function repoUrlFor(externalId: string): string {
    return repos.find((repo) => repo.externalId === externalId)?.httpsCloneUrl ?? "";
  }

  return (
    <section className="rounded-lg border sg-border sg-card p-5">
      <h3 className="text-sm font-semibold sg-text-strong">Browse a GitHub account</h3>
      <p className="mt-1 text-xs sg-text-muted">
        No token needed: enter a username to see that account&apos;s public repositories. Private
        repositories need a connected account above.
      </p>

      <div className="mt-3 flex flex-wrap items-end gap-2">
        <div className="min-w-[240px] flex-1">
          <label className="mb-1 block text-xs sg-text-muted">GitHub username</label>
          <input
            value={login}
            onChange={(e) => setLogin(e.currentTarget.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void lookup();
            }}
            placeholder="e.g. adham-2002"
            className="sg-input w-full rounded-md border px-3 py-1.5 text-xs focus:outline-none"
          />
        </div>
        <button
          type="button"
          onClick={() => void lookup()}
          disabled={busy}
          className="cursor-pointer rounded-md sg-btn-primary px-3.5 py-1.5 text-xs font-semibold disabled:opacity-60"
        >
          <Globe className="mr-1 inline h-3.5 w-3.5" />
          {busy ? "Looking up…" : "Look up"}
        </button>
      </div>

      {error ? (
        <p className="mt-2 rounded border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-300">
          {error}
        </p>
      ) : null}

      {account ? (
        <>
          <div className="mt-4 flex items-center gap-3 rounded-md border sg-border sg-canvas px-3.5 py-2.5">
            {avatar ? (
              <img src={avatar} alt="" className="h-9 w-9 rounded-full border sg-border" />
            ) : null}
            <div>
              <p className="text-xs font-semibold sg-text-strong">{account.displayName}</p>
              <p className="font-mono-tabular text-[11px] sg-text-muted">
                @{account.login} · public repositories only
              </p>
            </div>
          </div>

          <div className="mt-3 flex flex-wrap items-center gap-2">
            <div className="relative min-w-[220px] flex-1">
              <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 sg-text-faint" />
              <input
                value={query}
                onChange={(e) => setQuery(e.currentTarget.value)}
                placeholder="Search repositories…"
                className="sg-input w-full rounded-md border py-1.5 pl-8 pr-3 text-xs focus:outline-none"
              />
            </div>
            <select
              value={visibility}
              onChange={(e) => setVisibility(e.currentTarget.value)}
              className="sg-input rounded-md border px-2.5 py-1.5 text-xs focus:outline-none"
            >
              <option value="all">All visibility</option>
              <option value="public">Public</option>
              <option value="private">Private</option>
            </select>
            <span className="text-[11px] sg-text-faint">
              {visible.length} of {repos.length} shown · {selectedIds.length} selected
            </span>
          </div>

          <div className="overflow-x-auto rounded-md border sg-border">
            <table className="w-full border-collapse text-xs">
              <thead className="sg-chrome">
                <tr className="text-left sg-text-muted">
                  <th className="w-8 px-2 py-2">
                    <input
                      type="checkbox"
                      aria-label="Select all shown repositories"
                      checked={allVisibleSelected}
                      onChange={toggleAll}
                      disabled={visible.length === 0}
                    />
                  </th>
                  <th className="px-2 py-2 font-medium">Repository</th>
                  <th className="px-2 py-2 font-medium">Owner</th>
                  <th className="px-2 py-2 font-medium">Visibility</th>
                  <th className="px-2 py-2 font-medium">Size</th>
                  <th className="px-2 py-2 font-medium">Updated</th>
                  <th className="px-2 py-2 font-medium">Default branch</th>
                </tr>
              </thead>
              <tbody>
                {visible.map((repo) => (
                  <tr key={repo.externalId} className="border-t sg-border">
                    <td className="px-2 py-1.5">
                      <input
                        type="checkbox"
                        aria-label={`Select ${repo.fullPath}`}
                        checked={Boolean(selected[repo.externalId])}
                        onChange={(e) => {
                          // Read the box before the state update runs: React clears currentTarget
                          // by the time the updater executes, which crashed the whole panel.
                          const isChecked = e.currentTarget.checked;
                          setSelected((prev) => ({
                            ...prev,
                            [repo.externalId]: isChecked,
                          }));
                          setReview(null);
                          setRuns({});
                        }}
                      />
                    </td>
                    <td className="px-2 py-1.5">
                      <span className="font-semibold sg-text-strong">{repo.name}</span>
                      <span className="ml-2 font-mono-tabular text-[10px] sg-text-faint">
                        {repo.fullPath}
                      </span>
                    </td>
                    <td className="px-2 py-1.5 sg-text-muted">{repo.owner}</td>
                    <td className="px-2 py-1.5 sg-text-muted">{repo.visibility}</td>
                    <td className="px-2 py-1.5 font-mono-tabular sg-text-muted">
                      {formatSize(repo.sizeKb)}
                    </td>
                    <td className="px-2 py-1.5 font-mono-tabular sg-text-muted">
                      {formatUpdated(repo.updatedAt)}
                    </td>
                    <td className="px-2 py-1.5 font-mono-tabular sg-text-muted">
                      {repo.defaultBranch ?? "—"}
                    </td>
                  </tr>
                ))}
                {visible.length === 0 ? (
                  <tr>
                    <td colSpan={7} className="px-2 py-3 text-center text-xs sg-text-faint">
                      No public repositories match this search.
                    </td>
                  </tr>
                ) : null}
              </tbody>
            </table>
          </div>

          <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
            <p className="text-[11px] sg-text-faint">
              Selecting only marks rows. Nothing is cloned and nothing is sent to GitHub from this
              panel.
            </p>
            <div className="flex items-center gap-2">
              {!complete && cursor ? (
                <button
                  type="button"
                  onClick={() => void loadMore()}
                  disabled={busy}
                  className="cursor-pointer rounded border sg-border-strong px-2.5 py-1 text-xs sg-text-muted disabled:opacity-60"
                >
                  Load more
                </button>
              ) : null}
              <select
                aria-label="Destination root"
                value={effectiveRootId}
                onChange={(e) => {
                  setRootId(e.currentTarget.value);
                  setReview(null);
                  setRuns({});
                }}
                className="sg-input rounded-md border px-2.5 py-1.5 text-xs focus:outline-none"
              >
                {roots.map((root) => (
                  <option key={root.id} value={root.id}>
                    {root.displayPath}
                  </option>
                ))}
              </select>
              <button
                type="button"
                onClick={() => void startReview()}
                disabled={busy || selectedIds.length === 0}
                className="cursor-pointer rounded-md sg-btn-primary px-3.5 py-1.5 text-xs font-semibold disabled:opacity-60"
              >
                Review {selectedIds.length} selected
              </button>
            </div>
          </div>

          {review ? (
            <div className="mt-4 rounded-md border sg-border sg-canvas p-3.5">
              <div className="flex flex-wrap items-baseline justify-between gap-2">
                <h4 className="text-xs font-semibold sg-text-strong">Review before cloning</h4>
                <p className="font-mono-tabular text-[11px] sg-text-muted">
                  {review.destinationRoot}
                </p>
              </div>
              <p className="mt-1 text-[11px] sg-text-muted">
                {review.cloneCount} will clone, {review.skipCount} will be skipped. Nothing has been
                written yet.
              </p>
              {hiddenSelected.length > 0 ? (
                <p className="mt-1 text-[11px] text-amber-700 dark:text-amber-300">
                  {hiddenSelected.length === 1
                    ? "1 selected repository is"
                    : hiddenSelected.length + " selected repositories are"}{" "}
                  hidden by the current filter: {hiddenSelected.map((repo) => repo.name).join(", ")}
                  . They are still listed below and will be cloned if the review says so.
                </p>
              ) : null}
              <ul className="mt-2 divide-y divide-[var(--sg-border)]">
                {review.rows.map((row) => {
                  const run = runs[row.externalId];
                  const label = run
                    ? run.state === "cloning"
                      ? "Cloning…"
                      : run.state === "done"
                        ? "Cloned"
                        : run.state === "failed"
                          ? "Failed"
                          : run.state === "skipped"
                            ? "Skipped"
                            : "Waiting"
                    : (STATE_LABEL[row.state] ?? row.state);
                  return (
                    <li
                      key={row.externalId}
                      className="flex items-start justify-between gap-3 py-2"
                    >
                      <div className="min-w-0">
                        <p className="truncate text-xs font-semibold sg-text-strong">
                          {row.folderName}
                          <span className="ml-2 font-mono-tabular text-[10px] font-normal sg-text-faint">
                            {row.fullPath}
                          </span>
                        </p>
                        <p className="truncate font-mono-tabular text-[11px] sg-text-muted">
                          {row.destination}
                        </p>
                        <p
                          className={`text-[11px] ${run?.state === "failed" ? "text-red-300" : "sg-text-muted"}`}
                        >
                          {run?.message ?? row.detail}
                          {row.suggestion && !run ? ` Try "${row.suggestion}".` : ""}
                        </p>
                      </div>
                      <span
                        className={`shrink-0 rounded-full border px-2 py-0.5 text-[10px] ${
                          run?.state === "failed"
                            ? "border-red-500/40 text-red-300"
                            : run?.state === "done"
                              ? "border-emerald-500/40 text-emerald-300"
                              : "sg-border sg-text-muted"
                        }`}
                      >
                        {label}
                      </span>
                    </li>
                  );
                })}
              </ul>
              <div className="mt-2 flex justify-end">
                <button
                  type="button"
                  onClick={() => void runClones()}
                  disabled={cloning || review.cloneCount === 0}
                  className="cursor-pointer rounded-md sg-btn-primary px-3.5 py-1.5 text-xs font-semibold disabled:opacity-60"
                >
                  {cloning ? "Cloning…" : `Clone ${review.cloneCount}`}
                </button>
              </div>
            </div>
          ) : null}
        </>
      ) : null}
    </section>
  );
}
