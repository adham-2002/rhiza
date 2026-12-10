import { useMemo, useState } from "react";
import { Globe, Search } from "lucide-react";
import {
  getGithubPublicAvatar,
  listGithubPublicRepos,
  probeGithubPublic,
  type GithubPublicAccount,
  type GithubPublicRepo,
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

/**
 * The no-token GitHub path: name an account, see its public repositories.
 *
 * Selection here only marks rows. Nothing is cloned from this panel and nothing is written to
 * GitHub, so checking a box can never start work on its own.
 */
export function GithubPublicPanel() {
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
  const allVisibleSelected =
    visible.length > 0 && visible.every((repo) => selected[repo.externalId]);

  async function lookup() {
    const name = login.trim();
    if (!name) {
      setError("Enter a GitHub username first.");
      return;
    }
    setBusy(true);
    setError(null);
    setAccount(null);
    setAvatar(null);
    setRepos([]);
    setSelected({});
    try {
      const resolved = await probeGithubPublic(name);
      setAccount(resolved);
      const page = await listGithubPublicRepos(resolved.login, null);
      setRepos(page.repos);
      setCursor(page.nextCursor);
      setComplete(page.complete);
      try {
        setAvatar(await getGithubPublicAvatar(resolved.login));
      } catch {
        setAvatar(null);
      }
    } catch (e) {
      setError(messageOf(e));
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
    for (const repo of visible) {
      next[repo.externalId] = !allVisibleSelected;
    }
    setSelected(next);
  }

  return (
    <section className="space-y-4 rounded-lg border sg-border sg-card p-5">
      <div>
        <h3 className="text-sm font-semibold sg-text-strong">Browse a GitHub account</h3>
        <p className="mt-1 text-xs sg-text-muted">
          No token needed: enter a username to see that account&apos;s public repositories. Private
          repositories need a connected account above.
        </p>
      </div>

      <form
        onSubmit={(e) => {
          e.preventDefault();
          void lookup();
        }}
        className="flex flex-wrap items-end gap-2"
      >
        <div className="min-w-[220px] flex-1">
          <label className="mb-1 block text-xs sg-text-muted">GitHub username</label>
          <input
            value={login}
            onChange={(e) => setLogin(e.currentTarget.value)}
            placeholder="e.g. adham-2002"
            className="sg-input w-full rounded-md border px-3 py-1.5 text-xs focus:outline-none"
          />
        </div>
        <button
          type="submit"
          disabled={busy}
          className="inline-flex cursor-pointer items-center gap-1.5 rounded-md sg-btn-primary px-3.5 py-1.5 text-xs font-semibold disabled:opacity-60"
        >
          <Globe className="h-3.5 w-3.5" />
          {busy ? "Looking up…" : "Look up"}
        </button>
      </form>

      {error ? <p className="text-xs text-red-500 dark:text-red-300">{error}</p> : null}

      {account ? (
        <div className="flex items-center gap-3 rounded-md border sg-border sg-canvas px-3.5 py-2.5">
          {avatar ? (
            <img
              src={avatar}
              alt=""
              className="h-9 w-9 rounded-full border sg-border object-cover"
            />
          ) : (
            <span className="flex h-9 w-9 items-center justify-center rounded-full border sg-border text-xs font-semibold sg-text-muted">
              {account.login.slice(0, 2).toUpperCase()}
            </span>
          )}
          <div>
            <p className="text-sm font-semibold sg-text-strong">{account.displayName}</p>
            <p className="font-mono-tabular text-[11px] sg-text-muted">@{account.login}</p>
          </div>
          <span className="ml-auto rounded border sg-border-strong px-2 py-0.5 text-[10px] uppercase tracking-wide sg-text-faint">
            public only
          </span>
        </div>
      ) : null}

      {account ? (
        <>
          <div className="flex flex-wrap items-center gap-2">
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
                        onChange={(e) =>
                          setSelected((prev) => ({
                            ...prev,
                            [repo.externalId]: e.currentTarget.checked,
                          }))
                        }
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

          <div className="flex items-center justify-between">
            <p className="text-[11px] sg-text-faint">
              Selecting only marks rows. Nothing is cloned and nothing is sent to GitHub from this
              panel.
            </p>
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
          </div>
        </>
      ) : null}
    </section>
  );
}
