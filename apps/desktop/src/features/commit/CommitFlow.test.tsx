import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { App } from "../../App.tsx";
import {
  HEALTH_SCHEMA_VERSION,
  type CheckoutDetail,
  type DashboardSnapshot,
  type HealthResponse,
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
  workspaces: [{ id: "ws-1", label: "Work", identityRef: null, rootCount: 1 }],
  accounts: [],
  roots: [{ id: "root-1", displayPath: "C:\\Work", depth: 3, itemCount: 1 }],
  totalCheckouts: 1,
  needsAttentionCount: 0,
  plainFoldersCount: 0,
  rows: [
    {
      id: "item-1",
      rootId: "root-1",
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

function renderChangesTab() {
  render(
    <App
      healthLoader={async () => READY_HEALTH}
      snapshotLoader={async () => SNAPSHOT}
      detailLoader={async () => DETAIL}
    />,
  );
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
    renderChangesTab();
    fireEvent.click(await screen.findByText("alpha-api"));
    fireEvent.click(await screen.findByRole("tab", { name: "changes" }));
    await screen.findByText("src/app.js");

    expect(checkboxFor("src/app.js").checked).toBe(false);
    fireEvent.click(screen.getByText("src/app.js"));
    expect(checkboxFor("src/app.js").checked).toBe(true);
    fireEvent.click(screen.getByText("src/app.js"));
    expect(checkboxFor("src/app.js").checked).toBe(false);
  });
});
