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

const SAMPLE_SNAPSHOT: DashboardSnapshot = {
  activeWorkspaceId: "ws-1",
  workspaces: [
    { id: "ws-1", label: "Work", identityRef: null, rootCount: 1, itemCount: 2, projectCount: 0 },
  ],
  projects: [],
  tags: [],
  savedViews: [],
  accounts: [],
  roots: [{ id: "root-1", workspaceId: "ws-1", displayPath: "C:\\Work", depth: 3, itemCount: 2 }],
  totalCheckouts: 2,
  needsAttentionCount: 1,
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
      lastCommitAuthor: "Luca Ferri",
      lastCommitSubject: "Cache product pages at the edge",
      lastCommitEpoch: 1765196000,
      remoteWebUrl: "https://github.com/acme/alpha-api",
      scannedAt: "epoch:1765196000",
      lastError: null,
      needsAttention: false,
      note: null,
      pinned: false,
      version: "2.4.1",
      description: "REST service behind the public catalogue",
      category: "Web",
      projectType: "api",
      lifecycle: "active",
      cadence: "weekly",
      status: {
        branchOid: "1111111",
        branchHead: "main",
        unborn: false,
        detached: false,
        upstream: "origin/main",
        ahead: 0,
        behind: 0,
        staged: 0,
        unstaged: 0,
        untrackedEntries: 0,
        conflicts: 0,
        stashCount: 0,
        complete: true,
        entries: [],
      },
    },
    {
      id: "item-2",
      rootId: "root-1",
      projectId: null,
      tagIds: [],
      name: "arabic-app",
      displayPath: "C:\\Work\\مشاريع\\arabic-app",
      kind: "checkout",
      trust: "trusted",
      lastCommitAuthor: "Giulia Neri",
      lastCommitSubject: "WIP: RTL layout fixes",
      lastCommitEpoch: 1765196000,
      remoteWebUrl: null,
      scannedAt: "epoch:1765196000",
      lastError: null,
      needsAttention: true,
      note: null,
      pinned: false,
      version: "2.4.1",
      description: "REST service behind the public catalogue",
      category: "Web",
      projectType: "api",
      lifecycle: "active",
      cadence: "weekly",
      status: {
        branchOid: "2222222",
        branchHead: "feature/dirty-branch",
        unborn: false,
        detached: false,
        upstream: null,
        ahead: null,
        behind: null,
        staged: 1,
        unstaged: 2,
        untrackedEntries: 0,
        conflicts: 0,
        stashCount: 0,
        complete: true,
        entries: [],
      },
    },
  ],
};

const SAMPLE_DETAIL: CheckoutDetail = {
  commits: [
    {
      oid: "abcdef123456",
      shortOid: "abcdef1",
      committerEpoch: 1765196000,
      author: "Owner",
      subject: "Fix RTL layout",
    },
  ],
  commitsTruncated: false,
  changedFiles: [],
  remotes: [],
};

describe("Local dashboard (Plan 06)", () => {
  it("filters by Arabic path/branch via search, inspects commit history, and preserves selection across sort", async () => {
    render(
      <App
        healthLoader={async () => READY_HEALTH}
        snapshotLoader={async () => SAMPLE_SNAPSHOT}
        detailLoader={async () => SAMPLE_DETAIL}
      />,
    );

    expect(await screen.findByText("arabic-app")).toBeInTheDocument();

    // Search matches Arabic path
    const search = screen.getByLabelText("Search projects");
    fireEvent.change(search, { target: { value: "مشاريع" } });
    expect(screen.queryByText("alpha-api")).not.toBeInTheDocument();
    expect(screen.getByText("arabic-app")).toBeInTheDocument();

    // Select row and open History tab
    fireEvent.click(screen.getByText("arabic-app"));
    fireEvent.click(screen.getByRole("tab", { name: "history" }));
    expect(await screen.findByText("Fix RTL layout")).toBeInTheDocument();

    // Clear search and toggle sort -> active selected target remains item-2
    fireEvent.change(search, { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: /^Project/i }));
    expect(useDashboardStore.getState().selectedItemId).toBe("item-2");

    // Escape closes inspector
    fireEvent.keyDown(window, { key: "Escape" });
    expect(useDashboardStore.getState().selectedItemId).toBeNull();
  });
});
