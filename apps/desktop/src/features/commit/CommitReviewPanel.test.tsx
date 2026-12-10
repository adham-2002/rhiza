import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CommitReviewPanel } from "./CommitReviewPanel.tsx";

afterEach(() => {
  cleanup();
});

describe("CommitReviewPanel", () => {
  it("shows the diff it was given and confirms only when clicked", () => {
    const onConfirm = vi.fn();
    render(
      <CommitReviewPanel
        paths={["a.txt", "b.txt"]}
        diff={"@@ -1 +1 @@\n-old line\n+new line\n"}
        truncated={false}
        busy={false}
        onConfirm={onConfirm}
      />,
    );

    expect(screen.getByText("Reviewing 2 files before commit")).toBeInTheDocument();
    expect(screen.getByText("+new line")).toBeInTheDocument();
    expect(screen.getByText("-old line")).toBeInTheDocument();
    expect(screen.queryByText("diff truncated")).toBeNull();
    expect(onConfirm).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: /Confirm commit/i }));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it("says so when the diff was cut short and cannot be confirmed while busy", () => {
    const onConfirm = vi.fn();
    render(
      <CommitReviewPanel
        paths={["only.txt"]}
        diff={"+partial\n"}
        truncated
        busy
        onConfirm={onConfirm}
      />,
    );

    expect(screen.getByText("Reviewing 1 file before commit")).toBeInTheDocument();
    expect(screen.getByText("diff truncated")).toBeInTheDocument();
    const button = screen.getByRole("button", { name: /Confirm commit/i });
    expect(button).toBeDisabled();
    fireEvent.click(button);
    expect(onConfirm).not.toHaveBeenCalled();
  });
});
