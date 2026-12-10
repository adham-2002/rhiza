import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ThemePicker } from "./ThemePicker.tsx";
import { DEFAULT_THEME_ID, THEMES } from "../../lib/themes.ts";

afterEach(() => {
  cleanup();
});

describe("ThemePicker", () => {
  it("lists every registered theme as a selectable tile", () => {
    render(<ThemePicker activeId={DEFAULT_THEME_ID} onSelect={() => {}} />);

    expect(screen.getAllByRole("button")).toHaveLength(THEMES.length);
    for (const theme of THEMES) {
      expect(screen.getByRole("button", { name: new RegExp(theme.name) })).toBeInTheDocument();
    }
  });

  it("marks the active theme and reports the pick", () => {
    const onSelect = vi.fn();
    render(<ThemePicker activeId="07-terminal" onSelect={onSelect} />);

    expect(screen.getByRole("button", { name: /Terminal/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    const other = THEMES.find((theme) => theme.id !== "07-terminal");
    expect(screen.getByRole("button", { name: new RegExp(other?.name ?? "") })).toHaveAttribute(
      "aria-pressed",
      "false",
    );

    fireEvent.click(screen.getByRole("button", { name: /Paper/ }));
    expect(onSelect).toHaveBeenCalledWith("01-paper");
  });

  it("names the active theme and describes it", () => {
    render(<ThemePicker activeId="01-paper" onSelect={() => {}} />);

    const summary = screen.getByTestId("theme-picker-summary");
    expect(summary).toHaveTextContent("Paper");
    expect(summary).toHaveTextContent(String(THEMES.length));
  });
});
