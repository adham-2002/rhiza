import { useState } from "react";
import {
  Archive,
  ArchiveRestore,
  ArrowLeftRight,
  Check,
  FolderKanban,
  HardDrive,
  Layers,
  Pencil,
  Plus,
  Trash2,
  User,
  X,
} from "lucide-react";
import type { DashboardSnapshot, ProjectSummary, WorkspaceSummary } from "../../lib/ipc";

export interface WorkspacesViewProps {
  snapshot: DashboardSnapshot;
  busyAction: string | null;
  onCreateWorkspace: (label: string, identityRef?: string) => void;
  onSwitchWorkspace: (workspaceId: string) => void;
  onUpdateWorkspace: (workspaceId: string, label: string, identityRef?: string) => void;
  onDeleteWorkspace: (workspaceId: string) => void;
  onMoveRoot: (rootId: string, targetWorkspaceId: string) => void;
  onCreateProject: (label: string) => void;
  onRenameProject: (projectId: string, newLabel: string) => void;
  onSetProjectArchived: (projectId: string, archived: boolean) => void;
  onDeleteProject: (projectId: string) => void;
  onAssignItemToProject: (itemId: string, projectId: string | null) => void;
}

export function WorkspacesView({
  snapshot,
  busyAction,
  onCreateWorkspace,
  onSwitchWorkspace,
  onUpdateWorkspace,
  onDeleteWorkspace,
  onMoveRoot,
  onCreateProject,
  onRenameProject,
  onSetProjectArchived,
  onDeleteProject,
  onAssignItemToProject,
}: WorkspacesViewProps) {
  const isBusy = busyAction !== null;

  // Create workspace state
  const [newWsName, setNewWsName] = useState("");
  const [newWsIdentity, setNewWsIdentity] = useState("");
  const [wsFormError, setWsFormError] = useState<string | null>(null);

  // Edit workspace state
  const [editingWsId, setEditingWsId] = useState<string | null>(null);
  const [editWsName, setEditWsName] = useState("");
  const [editWsIdentity, setEditWsIdentity] = useState("");

  // Delete workspace confirmation state
  const [confirmDeleteWsId, setConfirmDeleteWsId] = useState<string | null>(null);

  // Root reassignment target selection per rootId
  const [moveTargets, setMoveTargets] = useState<Record<string, string>>({});

  // Project create / rename / expand state
  const [newProjectName, setNewProjectName] = useState("");
  const [projectFormError, setProjectFormError] = useState<string | null>(null);
  const [editingProjectId, setEditingProjectId] = useState<string | null>(null);
  const [editProjectName, setEditProjectName] = useState("");
  const [expandedProjectId, setExpandedProjectId] = useState<string | null>(null);

  const activeWorkspace: WorkspaceSummary | undefined =
    snapshot.workspaces.find((w) => w.id === snapshot.activeWorkspaceId) ?? snapshot.workspaces[0];
  const otherWorkspaces = snapshot.workspaces.filter((w) => w.id !== snapshot.activeWorkspaceId);
  const canDeleteWorkspace = snapshot.workspaces.length > 1;
  const unassignedCount = snapshot.rows.filter((row) => row.projectId === null).length;

  function beginEditWorkspace(ws: WorkspaceSummary) {
    setConfirmDeleteWsId(null);
    setEditingWsId(ws.id);
    setEditWsName(ws.label);
    setEditWsIdentity(ws.identityRef ?? "");
  }

  function submitCreateWorkspace(e: React.FormEvent) {
    e.preventDefault();
    const trimmed = newWsName.trim();
    if (!trimmed) {
      setWsFormError("Workspace name cannot be empty.");
      return;
    }
    setWsFormError(null);
    const identity = newWsIdentity.trim() || undefined;
    setNewWsName("");
    setNewWsIdentity("");
    onCreateWorkspace(trimmed, identity);
  }

  function submitEditWorkspace(e: React.FormEvent, wsId: string) {
    e.preventDefault();
    const trimmed = editWsName.trim();
    if (!trimmed) return;
    const identity = editWsIdentity.trim() || undefined;
    setEditingWsId(null);
    onUpdateWorkspace(wsId, trimmed, identity);
  }

  function submitCreateProject(e: React.FormEvent) {
    e.preventDefault();
    const trimmed = newProjectName.trim();
    if (!trimmed) {
      setProjectFormError("Project name cannot be empty.");
      return;
    }
    setProjectFormError(null);
    setNewProjectName("");
    onCreateProject(trimmed);
  }

  function beginRenameProject(proj: ProjectSummary) {
    setEditingProjectId(proj.id);
    setEditProjectName(proj.label);
  }

  function submitRenameProject(e: React.FormEvent, projectId: string) {
    e.preventDefault();
    const trimmed = editProjectName.trim();
    if (!trimmed) return;
    setEditingProjectId(null);
    onRenameProject(projectId, trimmed);
  }

  return (
    <div className="mx-auto max-w-4xl space-y-5">
      {/* Section 1: Workspaces */}
      <section className="sg-border sg-card rounded-lg border p-5">
        <div className="mb-4 flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 className="sg-text-strong flex items-center gap-2 text-base font-semibold">
              <Layers className="h-4 w-4 text-[var(--sg-accent)]" />
              Workspaces
            </h2>
            <p className="sg-text-muted mt-0.5 text-xs">
              Keep work, client, and personal repositories separate with their own scan roots,
              projects, and author identity. Your active workspace is remembered across restarts.
            </p>
          </div>
          <span className="sg-badge font-mono-tabular rounded-full px-2.5 py-0.5 text-[11px] font-medium">
            {snapshot.workspaces.length} workspace{snapshot.workspaces.length === 1 ? "" : "s"}
          </span>
        </div>

        {/* Create workspace form */}
        <form
          onSubmit={submitCreateWorkspace}
          className="sg-border sg-canvas mb-4 grid grid-cols-1 gap-2.5 rounded-md border p-3 sm:grid-cols-[1fr_1fr_auto]"
        >
          <input
            aria-label="New workspace name"
            value={newWsName}
            onChange={(e) => {
              setNewWsName(e.currentTarget.value);
              if (wsFormError) setWsFormError(null);
            }}
            placeholder="Workspace name (e.g. Work, Personal)"
            className="sg-border-strong sg-card sg-text-strong rounded border px-2.5 py-1.5 text-xs placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
          />
          <input
            aria-label="New workspace author identity"
            value={newWsIdentity}
            onChange={(e) => setNewWsIdentity(e.currentTarget.value)}
            placeholder="Author identity (optional, e.g. dev@work.com)"
            className="sg-border-strong sg-card sg-text-strong rounded border px-2.5 py-1.5 text-xs placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
          />
          <button
            type="submit"
            disabled={isBusy}
            className="sg-btn-primary inline-flex cursor-pointer items-center justify-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition disabled:opacity-50"
          >
            <Plus className="h-3.5 w-3.5" />
            Create &amp; switch
          </button>
          {wsFormError && (
            <p role="alert" className="text-[11px] text-red-500 sm:col-span-3">
              {wsFormError}
            </p>
          )}
        </form>

        {/* Workspace cards */}
        <ul className="space-y-2.5">
          {snapshot.workspaces.map((ws) => {
            const isActive = ws.id === snapshot.activeWorkspaceId;
            const isEditing = editingWsId === ws.id;
            const isConfirmingDelete = confirmDeleteWsId === ws.id;

            return (
              <li
                key={ws.id}
                className={`sg-canvas rounded-md border p-3.5 transition ${
                  isActive ? "border-[var(--sg-accent)]/60" : "sg-border"
                }`}
              >
                {isEditing ? (
                  <form
                    onSubmit={(e) => submitEditWorkspace(e, ws.id)}
                    className="grid grid-cols-1 gap-2 sm:grid-cols-[1fr_1fr_auto]"
                  >
                    <input
                      aria-label={`Edit name for ${ws.label}`}
                      value={editWsName}
                      onChange={(e) => setEditWsName(e.currentTarget.value)}
                      placeholder="Workspace name"
                      className="sg-border-strong sg-card sg-text-strong rounded border px-2.5 py-1.5 text-xs focus:border-[var(--sg-accent)] focus:outline-none"
                    />
                    <input
                      aria-label={`Edit identity for ${ws.label}`}
                      value={editWsIdentity}
                      onChange={(e) => setEditWsIdentity(e.currentTarget.value)}
                      placeholder="Author identity (optional)"
                      className="sg-border-strong sg-card sg-text-strong rounded border px-2.5 py-1.5 text-xs focus:border-[var(--sg-accent)] focus:outline-none"
                    />
                    <div className="flex items-center gap-1.5">
                      <button
                        type="submit"
                        disabled={isBusy || !editWsName.trim()}
                        className="sg-btn-primary inline-flex cursor-pointer items-center gap-1 rounded px-2.5 py-1.5 text-xs font-semibold disabled:opacity-50"
                      >
                        <Check className="h-3.5 w-3.5" />
                        Save
                      </button>
                      <button
                        type="button"
                        onClick={() => setEditingWsId(null)}
                        className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1 rounded border px-2.5 py-1.5 text-xs"
                      >
                        <X className="h-3.5 w-3.5" />
                        Cancel
                      </button>
                    </div>
                  </form>
                ) : (
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded bg-[var(--sg-accent)]/20 text-[11px] font-bold text-[var(--sg-accent)]">
                          {ws.label.slice(0, 1).toUpperCase()}
                        </span>
                        <span className="sg-text-strong truncate text-sm font-semibold">
                          {ws.label}
                        </span>
                        {isActive && (
                          <span className="rounded-full bg-[var(--sg-accent)]/15 px-2 py-0.5 text-[10px] font-semibold text-[var(--sg-accent)]">
                            Active
                          </span>
                        )}
                      </div>
                      <div className="sg-text-muted mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px]">
                        <span className="inline-flex items-center gap-1">
                          <User className="h-3 w-3 shrink-0" />
                          {ws.identityRef ? ws.identityRef : "Fallback to Git config"}
                        </span>
                        <span className="font-mono-tabular">
                          {ws.rootCount} root{ws.rootCount === 1 ? "" : "s"} · {ws.itemCount} item
                          {ws.itemCount === 1 ? "" : "s"} · {ws.projectCount} project
                          {ws.projectCount === 1 ? "" : "s"}
                        </span>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-1.5">
                      {!isActive && (
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => onSwitchWorkspace(ws.id)}
                          className="sg-btn-primary inline-flex cursor-pointer items-center gap-1 rounded-md px-2.5 py-1.5 text-xs font-semibold transition disabled:opacity-50"
                        >
                          <ArrowLeftRight className="h-3 w-3" />
                          Switch
                        </button>
                      )}
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() => beginEditWorkspace(ws)}
                        className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1 rounded-md border px-2.5 py-1.5 text-xs transition disabled:opacity-50"
                      >
                        <Pencil className="h-3 w-3" />
                        Edit
                      </button>
                      <button
                        type="button"
                        disabled={isBusy || !canDeleteWorkspace}
                        title={
                          canDeleteWorkspace
                            ? `Delete ${ws.label}`
                            : "Cannot delete the last remaining workspace"
                        }
                        onClick={() => {
                          setEditingWsId(null);
                          setConfirmDeleteWsId(ws.id);
                        }}
                        className="sg-border-strong sg-text-muted inline-flex cursor-pointer items-center gap-1 rounded-md border px-2.5 py-1.5 text-xs transition hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-600 disabled:cursor-not-allowed disabled:opacity-40 dark:hover:text-red-300"
                      >
                        <Trash2 className="h-3 w-3" />
                        Delete
                      </button>
                    </div>
                  </div>
                )}

                {isConfirmingDelete && (
                  <div
                    role="alertdialog"
                    aria-label={`Confirm delete ${ws.label}`}
                    className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-md border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs"
                  >
                    <p className="text-red-700 dark:text-red-200">
                      Delete <strong>{ws.label}</strong> from the catalog? This removes its roots,
                      projects, and notes from Rhiza only — files on disk are never touched.
                    </p>
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        disabled={isBusy}
                        onClick={() => {
                          setConfirmDeleteWsId(null);
                          onDeleteWorkspace(ws.id);
                        }}
                        className="cursor-pointer rounded bg-red-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-red-500 disabled:opacity-50"
                      >
                        Confirm delete
                      </button>
                      <button
                        type="button"
                        onClick={() => setConfirmDeleteWsId(null)}
                        className="sg-btn-secondary cursor-pointer rounded border px-2.5 py-1 text-xs"
                      >
                        Cancel
                      </button>
                    </div>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      </section>

      {/* Section 2: Scan Roots in Active Workspace */}
      <section className="sg-border sg-card rounded-lg border p-5">
        <div className="mb-3 flex items-center justify-between gap-2">
          <div>
            <h3 className="sg-text-strong flex items-center gap-2 text-sm font-semibold">
              <HardDrive className="h-4 w-4 text-[var(--sg-accent)]" />
              Scan roots in {activeWorkspace?.label ?? "Active Workspace"}
            </h3>
            <p className="sg-text-muted mt-0.5 text-xs">
              Reassign a registered root to move its discovered repositories into another workspace
              without touching files on disk.
            </p>
          </div>
        </div>

        {snapshot.roots.length === 0 ? (
          <p className="sg-text-faint sg-border sg-canvas rounded-md border px-3.5 py-4 text-xs">
            No scan roots registered in this workspace yet. Add a folder from the toolbar or
            Settings.
          </p>
        ) : (
          <ul className="space-y-2">
            {snapshot.roots.map((root) => {
              const selectedTarget = moveTargets[root.id] ?? otherWorkspaces[0]?.id ?? "";
              return (
                <li
                  key={root.id}
                  className="sg-border sg-canvas flex flex-wrap items-center justify-between gap-3 rounded-md border px-3.5 py-2.5"
                >
                  <div className="min-w-0">
                    <bdi className="font-mono-tabular sg-text-strong block truncate text-xs font-medium">
                      {root.displayPath}
                    </bdi>
                    <p className="sg-text-muted mt-0.5 text-[11px]">
                      Depth {root.depth} · {root.itemCount} item{root.itemCount === 1 ? "" : "s"}
                    </p>
                  </div>

                  {otherWorkspaces.length > 0 ? (
                    <div className="flex items-center gap-2">
                      <select
                        aria-label={`Target workspace for ${root.displayPath}`}
                        value={selectedTarget}
                        onChange={(e) => {
                          const val = e.currentTarget.value;
                          setMoveTargets((prev) => ({ ...prev, [root.id]: val }));
                        }}
                        className="sg-border-strong sg-card sg-text-strong rounded border px-2 py-1 text-xs focus:border-[var(--sg-accent)] focus:outline-none"
                      >
                        {otherWorkspaces.map((ws) => (
                          <option key={ws.id} value={ws.id}>
                            {ws.label}
                          </option>
                        ))}
                      </select>
                      <button
                        type="button"
                        disabled={isBusy || !selectedTarget}
                        onClick={() => onMoveRoot(root.id, selectedTarget)}
                        className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1 rounded-md border px-2.5 py-1 text-xs font-medium transition disabled:opacity-50"
                      >
                        <ArrowLeftRight className="h-3 w-3" />
                        Move root
                      </button>
                    </div>
                  ) : (
                    <span className="sg-text-faint text-[11px]">
                      Create another workspace to move roots
                    </span>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </section>

      {/* Section 3: Projects (Product Grouping) in Active Workspace */}
      <section className="sg-border sg-card rounded-lg border p-5">
        <div className="mb-3 flex flex-wrap items-start justify-between gap-2">
          <div>
            <h3 className="sg-text-strong flex items-center gap-2 text-sm font-semibold">
              <FolderKanban className="h-4 w-4 text-[var(--sg-accent)]" />
              Projects in {activeWorkspace?.label ?? "Active Workspace"}
            </h3>
            <p className="sg-text-muted mt-0.5 text-xs">
              Group related repositories and plain folders under one product while keeping their Git
              states independent.
            </p>
          </div>
          <span className="sg-text-faint font-mono-tabular text-[11px]">
            {unassignedCount} unassigned item{unassignedCount === 1 ? "" : "s"}
          </span>
        </div>

        <form
          onSubmit={submitCreateProject}
          className="sg-border sg-canvas mb-4 flex flex-wrap items-center gap-2 rounded-md border p-3"
        >
          <input
            aria-label="New project name"
            value={newProjectName}
            onChange={(e) => {
              setNewProjectName(e.currentTarget.value);
              if (projectFormError) setProjectFormError(null);
            }}
            placeholder="Project name (e.g. Flagship App, Internal Tools)"
            className="sg-border-strong sg-card sg-text-strong min-w-[200px] flex-1 rounded border px-2.5 py-1.5 text-xs placeholder-zinc-500 focus:border-[var(--sg-accent)] focus:outline-none"
          />
          <button
            type="submit"
            disabled={isBusy}
            className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition disabled:opacity-50"
          >
            <Plus className="h-3.5 w-3.5" />
            Create project
          </button>
          {projectFormError && (
            <p role="alert" className="w-full text-[11px] text-red-500">
              {projectFormError}
            </p>
          )}
        </form>

        {snapshot.projects.length === 0 ? (
          <p className="sg-text-faint sg-border sg-canvas rounded-md border px-3.5 py-4 text-xs">
            No projects in this workspace yet. Create a project above to group repositories
            together.
          </p>
        ) : (
          <ul className="space-y-2.5">
            {snapshot.projects.map((proj) => {
              const isRenaming = editingProjectId === proj.id;
              const isExpanded = expandedProjectId === proj.id;

              return (
                <li key={proj.id} className="sg-border sg-canvas rounded-md border p-3.5">
                  {isRenaming ? (
                    <form
                      onSubmit={(e) => submitRenameProject(e, proj.id)}
                      className="flex flex-wrap items-center gap-2"
                    >
                      <input
                        aria-label={`Rename project ${proj.label}`}
                        value={editProjectName}
                        onChange={(e) => setEditProjectName(e.currentTarget.value)}
                        className="sg-border-strong sg-card sg-text-strong min-w-[180px] flex-1 rounded border px-2.5 py-1.5 text-xs focus:border-[var(--sg-accent)] focus:outline-none"
                      />
                      <button
                        type="submit"
                        disabled={isBusy || !editProjectName.trim()}
                        className="sg-btn-primary inline-flex cursor-pointer items-center gap-1 rounded px-2.5 py-1.5 text-xs font-semibold disabled:opacity-50"
                      >
                        <Check className="h-3.5 w-3.5" />
                        Save
                      </button>
                      <button
                        type="button"
                        onClick={() => setEditingProjectId(null)}
                        className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1 rounded border px-2.5 py-1.5 text-xs"
                      >
                        <X className="h-3.5 w-3.5" />
                        Cancel
                      </button>
                    </form>
                  ) : (
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="sg-text-strong text-sm font-semibold">{proj.label}</span>
                        <span className="sg-badge font-mono-tabular rounded-full px-2 py-0.5 text-[10px]">
                          {proj.itemCount} item{proj.itemCount === 1 ? "" : "s"}
                        </span>
                        {proj.archived && (
                          <span className="sg-border sg-text-muted rounded-full border px-2 py-0.5 text-[10px]">
                            Archived
                          </span>
                        )}
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5">
                        <button
                          type="button"
                          onClick={() => setExpandedProjectId(isExpanded ? null : proj.id)}
                          className="sg-btn-secondary cursor-pointer rounded-md border px-2.5 py-1 text-xs transition"
                        >
                          {isExpanded ? "Hide items" : "Assign items"}
                        </button>
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => beginRenameProject(proj)}
                          className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1 rounded-md border px-2.5 py-1 text-xs transition disabled:opacity-50"
                        >
                          <Pencil className="h-3 w-3" />
                          Rename
                        </button>
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => onSetProjectArchived(proj.id, !proj.archived)}
                          className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1 rounded-md border px-2.5 py-1 text-xs transition disabled:opacity-50"
                        >
                          {proj.archived ? (
                            <>
                              <ArchiveRestore className="h-3 w-3" />
                              Restore
                            </>
                          ) : (
                            <>
                              <Archive className="h-3 w-3" />
                              Archive
                            </>
                          )}
                        </button>
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => onDeleteProject(proj.id)}
                          className="sg-border-strong sg-text-muted inline-flex cursor-pointer items-center gap-1 rounded-md border px-2.5 py-1 text-xs transition hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-600 disabled:opacity-50 dark:hover:text-red-300"
                        >
                          <Trash2 className="h-3 w-3" />
                          Delete
                        </button>
                      </div>
                    </div>
                  )}

                  {isExpanded && (
                    <div className="sg-border mt-3 border-t pt-3">
                      {snapshot.rows.length === 0 ? (
                        <p className="sg-text-faint text-xs">
                          No repositories or folders in this workspace yet.
                        </p>
                      ) : (
                        <ul className="max-h-56 space-y-1 overflow-y-auto pr-1">
                          {snapshot.rows.map((row) => {
                            const assignedHere = row.projectId === proj.id;
                            const otherProject =
                              row.projectId && !assignedHere
                                ? snapshot.projects.find((p) => p.id === row.projectId)
                                : undefined;

                            return (
                              <li
                                key={row.id}
                                className="sg-card sg-border flex items-center justify-between gap-2 rounded border px-2.5 py-1.5 text-xs"
                              >
                                <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-2">
                                  <input
                                    type="checkbox"
                                    disabled={isBusy}
                                    checked={assignedHere}
                                    onChange={() =>
                                      onAssignItemToProject(row.id, assignedHere ? null : proj.id)
                                    }
                                    className="h-3.5 w-3.5 accent-[var(--sg-accent)]"
                                  />
                                  <span className="sg-text-strong truncate font-medium">
                                    <bdi>{row.name}</bdi>
                                  </span>
                                  <span className="sg-text-faint truncate text-[11px]">
                                    <bdi>{row.displayPath}</bdi>
                                  </span>
                                </label>
                                {otherProject && (
                                  <span className="sg-text-muted shrink-0 text-[10px]">
                                    in {otherProject.label}
                                  </span>
                                )}
                              </li>
                            );
                          })}
                        </ul>
                      )}
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </section>
    </div>
  );
}
