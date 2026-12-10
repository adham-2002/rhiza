import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { SearchView } from "./SearchView.tsx";
import { cancelJob, onSearchCheckout, searchStream, type SearchResults } from "../../lib/ipc.ts";

vi.mock("../../lib/ipc.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../lib/ipc.ts")>();
  return {
    ...actual,
    searchStream: vi.fn(),
    onSearchCheckout: vi.fn(),
    cancelJob: vi.fn(),
  };
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const PARTIAL: SearchResults = {
  query: "function",
  matches: [
    {
      checkoutId: "checkout-1",
      checkoutLabel: "repo-a",
      path: "src/app.js",
      lineNumber: 7,
      lineText: "function app() {}",
    },
  ],
  truncated: false,
  searchedCheckouts: 1,
  unavailableCheckouts: [],
};

function renderSearch() {
  render(<SearchView onOpenInIde={() => {}} onOpenMatch={() => {}} />);
}

async function startSearch() {
  fireEvent.change(screen.getByPlaceholderText(/Search for a literal string or regex/), {
    target: { value: "function" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Search" }));
}

describe("Stopping a search", () => {
  it("offers Stop while the sweep runs and keeps what it found when stopped", async () => {
    let finish: (value: SearchResults) => void = () => {};
    vi.mocked(onSearchCheckout).mockResolvedValue(() => {});
    vi.mocked(cancelJob).mockResolvedValue(true);
    vi.mocked(searchStream).mockReturnValue(
      new Promise<SearchResults>((resolve) => {
        finish = resolve;
      }),
    );

    renderSearch();
    await startSearch();

    const stop = await screen.findByRole("button", { name: "Stop" });
    fireEvent.click(stop);
    await waitFor(() => expect(vi.mocked(cancelJob)).toHaveBeenCalledWith("search"));

    finish(PARTIAL);

    await screen.findByText(/search stopped early/);
    expect(screen.getByText("repo-a")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Search" })).toBeInTheDocument();
  });

  it("shows the plain result, with no stopped note, when the sweep finishes on its own", async () => {
    vi.mocked(onSearchCheckout).mockResolvedValue(() => {});
    vi.mocked(searchStream).mockResolvedValue(PARTIAL);

    renderSearch();
    await startSearch();

    await screen.findByText("repo-a");
    expect(screen.queryByText(/search stopped early/)).toBeNull();
    expect(vi.mocked(cancelJob)).not.toHaveBeenCalled();
  });
});
