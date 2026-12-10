import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { PushReviewPanel } from "./PushReviewPanel.tsx";

afterEach(() => {
  cleanup();
});

describe("PushReviewPanel", () => {
  it("lists what would be sent and pushes only when Confirm is clicked", () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    render(
      <PushReviewPanel
        remote="origin"
        remoteBranch="main"
        localBranch="main"
        sourceOid="abcdef1234567890"
        commits={["abc1234 first commit", "def5678 second commit"]}
        truncated={false}
        setsUpstream={false}
        busy={false}
        onConfirm={onConfirm}
        onCancel={onCancel}
      />,
    );

    expect(screen.getByText(/2 commits would be sent/i)).toBeInTheDocument();
    expect(screen.getByText("abc1234 first commit")).toBeInTheDocument();
    expect(onConfirm).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: /Confirm push/i }));
    expect(onConfirm).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: /Cancel/i }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("says so when nothing new would be sent, and when the list was cut short", () => {
    render(
      <PushReviewPanel
        remote="origin"
        remoteBranch="main"
        localBranch="main"
        sourceOid="abcdef1234567890"
        commits={[]}
        truncated
        setsUpstream
        busy
        onConfirm={vi.fn()}
        onCancel={vi.fn()}
      />,
    );

    expect(screen.getByText(/nothing new would be sent/i)).toBeInTheDocument();
    expect(screen.getByText(/Upstream tracking would be set/i)).toBeInTheDocument();
    expect(screen.getByText(/list truncated/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Confirm push/i })).toBeDisabled();
  });
});
