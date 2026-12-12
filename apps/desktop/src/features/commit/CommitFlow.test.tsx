import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { App } from "../../App.tsx";
import {
  HEALTH_SCHEMA_VERSION,
  type CheckoutDetail,
  type DashboardSnapshot,
  type HealthResponse,
  type StatusFileEntry,
} from "../../lib/ipc.ts";
import { useDashboardStore } from "../../lib/store.ts";

afterEach(() => {
  cleanup();
  useDashboardStore.getState().reset();
});

const READY_HEALTH: HealthResponse = {
  schemaVersion: HEALTH_SCHEMA_VERSION,
  appVersion: "0.1.0",
  platform: "windows",
  git: { available: true, version: "git version 2.55.0.windows.3", diagnostic: null },
  checkedAt: "epoch:1765196000",
};

const SNAPSHOT: DashboardSnapshot = {
  activeWorkspaceId: "ws-1",
  workspaces: [
    { id: "ws-1", label: "Work", identityRef: null, rootCount: 1, itemCount: 1, projectCount: 0 },
  ],
  projects: [],
  tags: [],
  savedViews: [],
  accounts: [],
  roots: [{ id: "root-1", workspaceId: "ws-1", displayPath: "C:\\Work", depth: 3, itemCount: 1 }],
  totalCheckouts: 1,
  needsAttentionCount: 0,
  plainFoldersCount: 0,
  rows: [
    {
      id: "item-1",
      rootId: "root-1",
      projectId: null,
      tagIds: [],
      name: "alpha-api",
      displayPath: "C:\\Work\\alpha-api",
      kind: "checkout",
      trust: "trusted",
      lastCommitAuthor: "Owner",
      lastCommitSubject: "Initial commit",
      lastCommitEpoch: 1765196000,
      remoteWebUrl: null,
      scannedAt: "epoch:1765196000",
      lastError: null,
      needsAttention: false,
      note: null,
      pinned: false,
      version: null,
      description: null,
      category: null,
      projectType: null,
      lifecycle: null,
      cadence: null,
      status: {
        branchOid: "1111111",
        branchHead: "main",
        unborn: false,
        detached: false,
        upstream: null,
        ahead: 0,
        behind: 0,
        staged: 0,
        unstaged: 2,
        untrackedEntries: 1,
        conflicts: 0,
        stashCount: 0,
        complete: true,
        entries: [],
      },
    },
  ],
};

const DETAIL: CheckoutDetail = {
  commits: [],
  commitsTruncated: false,
  changedFiles: [
    {
      path: "src/app.js",
      origPath: null,
      staged: null,
      unstaged: "M",
      untracked: false,
      conflict: false,
      submodule: null,
    },
    {
      path: "src/util.js",
      origPath: null,
      staged: null,
      unstaged: "M",
      untracked: false,
      conflict: false,
      submodule: null,
    },
    {
      path: "notes.txt",
      origPath: null,
      staged: null,
      unstaged: null,
      untracked: true,
      conflict: false,
      submodule: null,
    },
  ],
  remotes: [],
};

const CONFLICT_FILE: StatusFileEntry = {
  path: "src/merge.js",
  origPath: null,
  staged: "U",
  unstaged: "U",
  untracked: false,
  conflict: true,
  submodule: null,
};

function renderApp(detail: CheckoutDetail = DETAIL) {
  render(
    <App
      healthLoader={async () => READY_HEALTH}
      snapshotLoader={async () => SNAPSHOT}
      detailLoader={async () => detail}
    />,
  );
}

async function openChangesTab() {
  fireEvent.click(await screen.findByText("alpha-api"));
  fireEvent.click(await screen.findByRole("tab", { name: "changes" }));
  await screen.findByText("src/app.js");
}

function checkboxFor(path: string): HTMLInputElement {
  const label = screen.getByText(path).closest("label");
  if (label === null) {
    throw new Error(`no row label for ${path}`);
  }
  const box = label.querySelector('input[type="checkbox"]');
  if (box === null) {
    throw new Error(`no checkbox for ${path}`);
  }
  return box as HTMLInputElement;
}

describe("Commit selection in the Changes tab", () => {
  it("selects a changed file when the row is clicked, not only the checkbox", async () => {
    renderApp();
    await openChangesTab();

    expect(checkboxFor("src/app.js").checked).toBe(true);
    fireEvent.click(screen.getByText("src/app.js"));
    expect(checkboxFor("src/app.js").checked).toBe(false);
    fireEvent.click(screen.getByText("src/app.js"));
    expect(checkboxFor("src/app.js").checked).toBe(true);
  });

  it("preselects every changed file when the Changes tab opens", async () => {
    renderApp();
    await openChangesTab();

    await waitFor(() => expect(checkboxFor("src/util.js").checked).toBe(true));
    expect(checkboxFor("src/app.js").checked).toBe(true);
    expect(checkboxFor("notes.txt").checked).toBe(true);
    expect(screen.getByRole("button", { name: "Review (3) before commit" })).toBeInTheDocument();
  });

  it("leaves a conflicted file out of the preselection", async () => {
    renderApp({ ...DETAIL, changedFiles: [...DETAIL.changedFiles, CONFLICT_FILE] });
    await openChangesTab();
    await screen.findByText("src/merge.js");

    await waitFor(() => expect(checkboxFor("src/app.js").checked).toBe(true));
    expect(checkboxFor("src/merge.js").checked).toBe(false);
    expect(screen.getByRole("button", { name: "Review (3) before commit" })).toBeInTheDocument();
  });

  it("shows a commit failure under the commit button, in words rather than a banner code", async () => {
    renderApp();
    await openChangesTab();
    await waitFor(() => expect(checkboxFor("src/app.js").checked).toBe(true));

    fireEvent.change(screen.getByPlaceholderText(/Commit message/), {
      target: { value: "Update the demo app" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Review (3) before commit" }));

    const alert = await screen.findByRole("alert");
    expect(alert.closest("form")).not.toBeNull();
    expect(alert).toHaveTextContent(/The commit failed/);
    expect(alert.textContent ?? "").not.toMatch(/INTERNAL|INVALID_INPUT|STALE_REVIEW|DENIED/);
  });
});
