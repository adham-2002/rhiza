import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { BatchActionBar } from "./BatchActionBar.tsx";
import type { BulkPreviewRow } from "../../lib/ipc.ts";

afterEach(() => {
  cleanup();
});

describe("BatchActionBar", () => {
  it("requires a preview before Run becomes available, and Run is called with the previewed op", async () => {
    const previewRows: BulkPreviewRow[] = [
      { checkoutId: "a", disposition: "Eligible", detail: null },
      { checkoutId: "b", disposition: { Blocked: "diverged from upstream" }, detail: null },
    ];
    const onPreview = vi.fn().mockResolvedValue(previewRows);
    const onExecute = vi.fn().mockResolvedValue({
      batchId: "b1",
      total: 1,
      succeeded: 1,
      failed: 0,
      skipped: 0,
      results: [],
    });
    const onClear = vi.fn();

    render(
      <BatchActionBar
        selectedIds={["a", "b"]}
        onClear={onClear}
        onPreview={onPreview}
        onExecute={onExecute}
      />,
    );

    expect(screen.queryByRole("button", { name: "Run" })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Preview" }));
    await waitFor(() => expect(onPreview).toHaveBeenCalledWith("refresh", ["a", "b"]));

    expect(await screen.findByText(/1 of 2 eligible/i)).toBeInTheDocument();
    expect(screen.getByText(/diverged from upstream/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    await waitFor(() => expect(onExecute).toHaveBeenCalledWith("refresh", ["a", "b"]));
    expect(await screen.findByText(/1 succeeded, 0 failed, 0 skipped/i)).toBeInTheDocument();
  });

  it("resets to idle (hiding Run) when the operation is changed after a preview", async () => {
    const onPreview = vi
      .fn()
      .mockResolvedValue([{ checkoutId: "a", disposition: "Eligible", detail: null }]);
    render(
      <BatchActionBar
        selectedIds={["a"]}
        onClear={vi.fn()}
        onPreview={onPreview}
        onExecute={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Preview" }));
    await screen.findByText(/1 of 1 eligible/i);

    fireEvent.change(screen.getByRole("combobox"), { target: { value: "fetch" } });
    expect(screen.queryByRole("button", { name: "Run" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Preview" })).toBeInTheDocument();
  });

  it("calls onClear when Clear is clicked", () => {
    const onClear = vi.fn();
    render(
      <BatchActionBar
        selectedIds={["a"]}
        onClear={onClear}
        onPreview={vi.fn()}
        onExecute={vi.fn()}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(onClear).toHaveBeenCalled();
  });

  it("shows live counts while the batch is still running", async () => {
    const onPreview = vi
      .fn()
      .mockResolvedValue([{ checkoutId: "a", disposition: "Eligible", detail: null }]);
    const onExecute = vi.fn().mockImplementation(() => new Promise(() => {}));
    const onProgress = vi.fn().mockResolvedValue({
      operation: "batch_refresh",
      total: 3,
      queued: 1,
      running: 1,
      succeeded: 1,
      failed: 0,
      finished: false,
    });

    render(
      <BatchActionBar
        selectedIds={["a"]}
        onClear={vi.fn()}
        onPreview={onPreview}
        onExecute={onExecute}
        onProgress={onProgress}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Preview" }));
    fireEvent.click(await screen.findByRole("button", { name: "Run" }));

    expect(await screen.findByText("1 of 3 done, 1 running, 1 queued")).toBeInTheDocument();
    expect(onProgress).toHaveBeenCalled();
  });

  it("assigns a note and a pin in bulk, showing the change before it is written", async () => {
    const onPreview = vi.fn().mockResolvedValue([
      {
        checkoutId: "a",
        disposition: "Eligible",
        detail: 'note: (empty) -> "review me"; pin: false -> true',
      },
      {
        checkoutId: "b",
        disposition: { Skipped: "Note and pin already match" },
        detail: null,
      },
    ]);
    const onExecute = vi.fn().mockResolvedValue({
      batchId: "b1",
      total: 1,
      succeeded: 1,
      failed: 0,
      skipped: 0,
      results: [],
    });

    render(
      <BatchActionBar
        selectedIds={["a", "b"]}
        onClear={vi.fn()}
        onPreview={onPreview}
        onExecute={onExecute}
      />,
    );

    fireEvent.change(screen.getByLabelText("Operation"), {
      target: { value: "metadata_assign" },
    });
    fireEvent.change(screen.getByLabelText("Note to assign"), {
      target: { value: "review me" },
    });
    fireEvent.change(screen.getByLabelText("Pin to assign"), { target: { value: "pin" } });

    fireEvent.click(screen.getByRole("button", { name: "Preview" }));
    await waitFor(() =>
      expect(onPreview).toHaveBeenCalledWith("metadata_assign", ["a", "b"], {
        note: "review me",
        pinned: true,
      }),
    );

    expect(await screen.findByText(/note: \(empty\)/)).toBeInTheDocument();
    expect(screen.getByText(/already match/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Run" }));
    await waitFor(() =>
      expect(onExecute).toHaveBeenCalledWith("metadata_assign", ["a", "b"], {
        note: "review me",
        pinned: true,
      }),
    );
  });
});
