import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ClonePickerModal } from "./ClonePickerModal.tsx";

afterEach(() => {
  cleanup();
});

const roots = [
  { id: "root-1", workspaceId: "ws-1", displayPath: "C:\\Work", depth: 3, itemCount: 2 },
];

describe("ClonePickerModal", () => {
  it("blocks submission with empty folder name or URL and calls onClone with trimmed values", async () => {
    const onClone = vi.fn().mockResolvedValue(undefined);
    const onClose = vi.fn();
    render(<ClonePickerModal roots={roots} busy={false} onClone={onClone} onClose={onClose} />);

    fireEvent.click(screen.getByRole("button", { name: "Clone" }));
    expect(await screen.findByText(/destination folder name/i)).toBeInTheDocument();
    expect(onClone).not.toHaveBeenCalled();

    fireEvent.change(screen.getByLabelText("Folder name"), {
      target: { value: "  my-app  " },
    });
    fireEvent.click(screen.getByRole("button", { name: "Clone" }));
    expect(await screen.findByText(/enter a source url/i)).toBeInTheDocument();
    expect(onClone).not.toHaveBeenCalled();

    fireEvent.change(screen.getByLabelText("Source URL"), {
      target: { value: "  https://example.invalid/owner/repo.git  " },
    });
    fireEvent.click(screen.getByRole("button", { name: "Clone" }));

    await waitFor(() =>
      expect(onClone).toHaveBeenCalledWith(
        "root-1",
        "my-app",
        "https://example.invalid/owner/repo.git",
      ),
    );
  });

  it("shows the error from a rejected onClone instead of closing the modal", async () => {
    const onClone = vi.fn().mockRejectedValue(new Error("Clone failed: destination exists."));
    const onClose = vi.fn();
    render(<ClonePickerModal roots={roots} busy={false} onClone={onClone} onClose={onClose} />);

    fireEvent.change(screen.getByLabelText("Folder name"), { target: { value: "dup" } });
    fireEvent.change(screen.getByLabelText("Source URL"), {
      target: { value: "https://example.invalid/owner/dup.git" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Clone" }));

    expect(await screen.findByText(/destination exists/i)).toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
  });

  it("disables submission and shows guidance when no roots are registered", () => {
    render(<ClonePickerModal roots={[]} busy={false} onClone={vi.fn()} onClose={vi.fn()} />);
    expect(screen.getByText(/no roots registered yet/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Clone" })).toBeDisabled();
  });
});
