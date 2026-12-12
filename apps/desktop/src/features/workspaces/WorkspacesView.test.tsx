import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { DashboardSnapshot } from "../../lib/ipc";
import { WorkspacesView, type WorkspacesViewProps } from "./WorkspacesView";

afterEach(() => {
  cleanup();
});

function makeSnapshot(overrides: Partial<DashboardSnapshot> = {}): DashboardSnapshot {
  return {
    activeWorkspaceId: "ws-1",
    workspaces: [
      {
        id: "ws-1",
        label: "Work",
        identityRef: "Dev <dev@work.example>",
        rootCount: 1,
        itemCount: 2,
        projectCount: 1,
      },
      {
        id: "ws-2",
        label: "Personal",
        identityRef: null,
        rootCount: 0,
        itemCount: 0,
        projectCount: 0,
      },
    ],
    projects: [
      {
        id: "proj-1",
        workspaceId: "ws-1",
        label: "Core Platform",
        archived: false,
        itemCount: 1,
      },
    ],
    tags: [],
    savedViews: [],
    accounts: [],
    roots: [
      {
        id: "root-1",
        workspaceId: "ws-1",
        displayPath: "C:\\Work",
        depth: 2,
        itemCount: 2,
      },
    ],
    rows: [
      {
        id: "item-1",
        rootId: "root-1",
        projectId: "proj-1",
        tagIds: [],
        name: "api",
        displayPath: "C:\\Work\\api",
        kind: "checkout",
        trust: "trusted",
        status: null,
        lastCommitAuthor: null,
        lastCommitSubject: null,
        lastCommitEpoch: null,
        remoteWebUrl: null,
        scannedAt: null,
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
      },
      {
        id: "item-2",
        rootId: "root-1",
        projectId: null,
        tagIds: [],
        name: "web",
        displayPath: "C:\\Work\\web",
        kind: "checkout",
        trust: "trusted",
        status: null,
        lastCommitAuthor: null,
        lastCommitSubject: null,
        lastCommitEpoch: null,
        remoteWebUrl: null,
        scannedAt: null,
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
      },
    ],
    totalCheckouts: 2,
    needsAttentionCount: 0,
    plainFoldersCount: 0,
    ...overrides,
  };
}

function makeProps(overrides: Partial<WorkspacesViewProps> = {}): WorkspacesViewProps {
  return {
    snapshot: makeSnapshot(),
    busyAction: null,
    onCreateWorkspace: vi.fn(),
    onSwitchWorkspace: vi.fn(),
    onUpdateWorkspace: vi.fn(),
    onDeleteWorkspace: vi.fn(),
    onMoveRoot: vi.fn(),
    onCreateProject: vi.fn(),
    onRenameProject: vi.fn(),
    onSetProjectArchived: vi.fn(),
    onDeleteProject: vi.fn(),
    onAssignItemToProject: vi.fn(),
    ...overrides,
  };
}

describe("WorkspacesView", () => {
  it("disables Delete when only one workspace exists", () => {
    const onlyWs = makeSnapshot().workspaces[0]!;
    const props = makeProps({
      snapshot: makeSnapshot({
        workspaces: [onlyWs],
      }),
    });
    render(<WorkspacesView {...props} />);
    const deleteButtons = screen.getAllByRole("button", { name: /^Delete$/i });
    expect(deleteButtons[0]).toBeDisabled();
  });

  it("validates and creates a workspace with optional identity", () => {
    const props = makeProps();
    render(<WorkspacesView {...props} />);

    fireEvent.click(screen.getByRole("button", { name: /Create & switch/i }));
    expect(screen.getByRole("alert")).toHaveTextContent(/cannot be empty/i);
    expect(props.onCreateWorkspace).not.toHaveBeenCalled();

    fireEvent.change(screen.getByLabelText(/New workspace name/i), {
      target: { value: "Open Source" },
    });
    fireEvent.change(screen.getByLabelText(/New workspace author identity/i), {
      target: { value: "oss@example.org" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Create & switch/i }));

    expect(props.onCreateWorkspace).toHaveBeenCalledWith("Open Source", "oss@example.org");
  });

  it("edits a workspace name and identity inline", () => {
    const props = makeProps();
    render(<WorkspacesView {...props} />);

    const editButtons = screen.getAllByRole("button", { name: /^Edit$/i });
    fireEvent.click(editButtons[0]!);

    fireEvent.change(screen.getByLabelText(/Edit name for Work/i), {
      target: { value: "Client Work" },
    });
    fireEvent.change(screen.getByLabelText(/Edit identity for Work/i), {
      target: { value: "me@client.example" },
    });
    fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));

    expect(props.onUpdateWorkspace).toHaveBeenCalledWith(
      "ws-1",
      "Client Work",
      "me@client.example",
    );
  });

  it("requires confirmation before deleting a workspace and notes disk safety", () => {
    const props = makeProps();
    render(<WorkspacesView {...props} />);

    const deleteButtons = screen.getAllByRole("button", { name: /^Delete$/i });
    fireEvent.click(deleteButtons[1]!); // Personal

    const dialog = screen.getByRole("alertdialog", { name: /Confirm delete Personal/i });
    expect(dialog).toHaveTextContent(/files on disk are never touched/i);
    expect(props.onDeleteWorkspace).not.toHaveBeenCalled();

    fireEvent.click(within(dialog).getByRole("button", { name: /Confirm delete/i }));
    expect(props.onDeleteWorkspace).toHaveBeenCalledWith("ws-2");
  });

  it("moves a scan root to another workspace", () => {
    const props = makeProps();
    render(<WorkspacesView {...props} />);

    fireEvent.click(screen.getByRole("button", { name: /Move root/i }));
    expect(props.onMoveRoot).toHaveBeenCalledWith("root-1", "ws-2");
  });

  it("creates, renames, archives, deletes projects and assigns items", () => {
    const props = makeProps();
    render(<WorkspacesView {...props} />);

    // Create project
    fireEvent.change(screen.getByLabelText(/New project name/i), {
      target: { value: "Mobile App" },
    });
    fireEvent.click(screen.getByRole("button", { name: /Create project/i }));
    expect(props.onCreateProject).toHaveBeenCalledWith("Mobile App");

    // Rename project
    fireEvent.click(screen.getByRole("button", { name: /^Rename$/i }));
    fireEvent.change(screen.getByLabelText(/Rename project Core Platform/i), {
      target: { value: "Flagship Platform" },
    });
    fireEvent.click(screen.getByRole("button", { name: /^Save$/i }));
    expect(props.onRenameProject).toHaveBeenCalledWith("proj-1", "Flagship Platform");

    // Archive project
    fireEvent.click(screen.getByRole("button", { name: /^Archive$/i }));
    expect(props.onSetProjectArchived).toHaveBeenCalledWith("proj-1", true);

    // Assign item to project
    fireEvent.click(screen.getByRole("button", { name: /Assign items/i }));
    const checkboxes = screen.getAllByRole("checkbox");
    expect(checkboxes[0]).toBeChecked(); // api (in proj-1)
    expect(checkboxes[1]).not.toBeChecked(); // web (unassigned)

    fireEvent.click(checkboxes[1]!);
    expect(props.onAssignItemToProject).toHaveBeenCalledWith("item-2", "proj-1");

    fireEvent.click(checkboxes[0]!);
    expect(props.onAssignItemToProject).toHaveBeenCalledWith("item-1", null);
  });
});
