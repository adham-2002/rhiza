import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { PublishFormModal } from "./PublishFormModal.tsx";
import type { InventoryRow } from "../../lib/ipc.ts";

afterEach(() => {
  cleanup();
});

const plainFolderRow: InventoryRow = {
  id: "item-1",
  rootId: "root-1",
  projectId: null,
  tagIds: [],
  name: "my-folder",
  displayPath: "C:\\Work\\my-folder",
  kind: "plain_folder",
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
};

const account = {
  id: "acc-1",
  provider: "github" as const,
  instanceKey: "github.com",
  label: "Personal",
  lastSuccessAt: null,
};

describe("PublishFormModal", () => {
  it("shows a connect-provider prompt when no account is connected", () => {
    const onGoToProviders = vi.fn();
    render(
      <PublishFormModal
        row={plainFolderRow}
        providerAccounts={[]}
        busy={false}
        onPublish={vi.fn()}
        onClose={vi.fn()}
        onGoToProviders={onGoToProviders}
      />,
    );
    expect(screen.getByText(/no provider account is connected/i)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Go to Providers" }));
    expect(onGoToProviders).toHaveBeenCalled();
  });

  it("shows the manifest picker for a plain folder and passes the chosen manifest to onPublish", async () => {
    const onPublish = vi.fn().mockResolvedValue(undefined);
    render(
      <PublishFormModal
        row={plainFolderRow}
        providerAccounts={[account]}
        busy={false}
        onPublish={onPublish}
        onClose={vi.fn()}
        onGoToProviders={vi.fn()}
      />,
    );

    fireEvent.change(screen.getByLabelText(/project type/i), { target: { value: "rust" } });
    fireEvent.change(screen.getByLabelText(/owner/i), { target: { value: "acme" } });
    fireEvent.click(screen.getByRole("button", { name: "Publish" }));

    await waitFor(() =>
      expect(onPublish).toHaveBeenCalledWith("item-1", "acc-1", "acme", "my-folder", "rust"),
    );
  });

  it("does not show the manifest picker for an already-initialized checkout and passes null manifest", async () => {
    const checkoutRow: InventoryRow = { ...plainFolderRow, kind: "checkout" };
    const onPublish = vi.fn().mockResolvedValue(undefined);
    render(
      <PublishFormModal
        row={checkoutRow}
        providerAccounts={[account]}
        busy={false}
        onPublish={onPublish}
        onClose={vi.fn()}
        onGoToProviders={vi.fn()}
      />,
    );

    expect(screen.queryByLabelText(/project type/i)).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText(/owner/i), { target: { value: "acme" } });
    fireEvent.click(screen.getByRole("button", { name: "Publish" }));

    await waitFor(() =>
      expect(onPublish).toHaveBeenCalledWith("item-1", "acc-1", "acme", "my-folder", null),
    );
  });

  it("shows a rejected publish's error without closing the modal", async () => {
    const onPublish = vi
      .fn()
      .mockRejectedValue(new Error("Commit at least one file before publishing"));
    const onClose = vi.fn();
    render(
      <PublishFormModal
        row={{ ...plainFolderRow, kind: "checkout" }}
        providerAccounts={[account]}
        busy={false}
        onPublish={onPublish}
        onClose={onClose}
        onGoToProviders={vi.fn()}
      />,
    );

    fireEvent.change(screen.getByLabelText(/owner/i), { target: { value: "acme" } });
    fireEvent.click(screen.getByRole("button", { name: "Publish" }));

    expect(await screen.findByText(/commit at least one file/i)).toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
  });
});
