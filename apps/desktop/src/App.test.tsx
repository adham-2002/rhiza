import { StrictMode } from "react";
import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App.tsx";
import { HEALTH_SCHEMA_VERSION, checkHealth, type HealthResponse } from "./lib/ipc.ts";

afterEach(() => {
  cleanup();
});

describe("App health boundary", () => {
  it("renders a valid health response once even under StrictMode", async () => {
    const validResponse: HealthResponse = {
      schemaVersion: HEALTH_SCHEMA_VERSION,
      appVersion: "0.1.0",
      platform: "windows",
      git: {
        available: true,
        version: "git version 2.55.0.windows.3",
        diagnostic: null,
      },
      checkedAt: "epoch:1765196000",
    };

    const loader = vi.fn(async () => validResponse);

    render(
      <StrictMode>
        <App healthLoader={loader} />
      </StrictMode>,
    );

    expect(await screen.findByText("git version 2.55.0.windows.3")).toBeInTheDocument();
    expect(screen.getByText("0.1.0")).toBeInTheDocument();
    expect(loader).toHaveBeenCalledTimes(1);
  });

  it("shows a readable diagnostic when Git is missing and recovers on retry", async () => {
    const missingGit: HealthResponse = {
      schemaVersion: HEALTH_SCHEMA_VERSION,
      appVersion: "0.1.0",
      platform: "windows",
      git: {
        available: false,
        version: null,
        diagnostic: "Git was not found on PATH. Install Git for Windows, then select Retry.",
      },
      checkedAt: "epoch:1765196000",
    };

    const installedGit: HealthResponse = {
      ...missingGit,
      git: {
        available: true,
        version: "git version 2.55.0.windows.3",
        diagnostic: null,
      },
    };

    const loader = vi
      .fn<() => Promise<HealthResponse>>()
      .mockResolvedValueOnce(missingGit)
      .mockResolvedValueOnce(installedGit);

    render(<App healthLoader={loader} />);

    expect(await screen.findByText(/Git was not found on PATH/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Retry Git detection/i }));

    expect(await screen.findByText("git version 2.55.0.windows.3")).toBeInTheDocument();
    expect(loader).toHaveBeenCalledTimes(2);
  });

  it("rejects a malformed payload and surfaces a typed error without stack trace or raw path", async () => {
    const malformedLoader = () =>
      checkHealth(async () => ({
        schemaVersion: 999,
        badPath: "C:\\Users\\owner\\secret\\repo",
      }));

    render(<App healthLoader={malformedLoader} />);

    await waitFor(() => {
      expect(screen.getByRole("alert")).toBeInTheDocument();
    });

    const alertText = screen.getByRole("alert").textContent ?? "";
    expect(alertText).toContain("corrupt");
    expect(alertText).not.toContain("C:\\Users");
    expect(alertText).not.toContain("at checkHealth");
  });
});
