import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { GlassControls } from "./GlassControls.tsx";
import { DEFAULT_GLASS, loadGlass } from "../../lib/glass.ts";

afterEach(() => {
  cleanup();
});

beforeEach(() => {
  window.localStorage.clear();
  document.documentElement.removeAttribute("style");
});

describe("GlassControls", () => {
  it("starts from the saved values and writes both of them back", () => {
    render(<GlassControls backdrop="clear" />);

    fireEvent.change(screen.getByLabelText("Backdrop tint"), { target: { value: "62" } });
    fireEvent.change(screen.getByLabelText("Backdrop frost"), { target: { value: "20" } });

    expect(loadGlass()).toEqual({ tint: 62, frost: 20 });
    expect(document.documentElement.style.getPropertyValue("--sg-glass-tint")).toBe("0.62");
    expect(document.documentElement.style.getPropertyValue("--sg-glass-frost")).toBe("20px");
    // Frost drives the white haze over the see-through window: 20 of 32 is a 37.5% haze.
    expect(document.documentElement.style.getPropertyValue("--sg-glass-haze")).toBe("0.375");
  });

  it("says when the window is see-through", () => {
    render(<GlassControls backdrop="clear" />);
    expect(screen.getByTestId("glass-controls")).toHaveTextContent(/window is see-through/i);
  });

  it("says when the runtime could not make the window see-through", () => {
    render(<GlassControls backdrop="none" />);
    expect(screen.getByTestId("glass-controls")).toHaveTextContent(/cannot take an OS backdrop/i);
  });

  it("resets to the defaults", () => {
    render(<GlassControls backdrop="clear" />);
    fireEvent.change(screen.getByLabelText("Backdrop tint"), { target: { value: "5" } });
    fireEvent.click(screen.getByRole("button", { name: /Reset to/i }));
    expect(loadGlass()).toEqual(DEFAULT_GLASS);
  });
});
