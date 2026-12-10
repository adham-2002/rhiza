import { describe, expect, it, beforeEach } from "vitest";
import {
  DEFAULT_THEME_ID,
  LIGHT_THEME_ID,
  THEMES,
  applyTheme,
  counterpartTheme,
  getTheme,
  themeCssVars,
} from "./themes.ts";

describe("theme registry", () => {
  it("registers the twenty designs plus the Clear theme, with unique ids", () => {
    expect(THEMES).toHaveLength(21);
    expect(new Set(THEMES.map((theme) => theme.id)).size).toBe(21);
  });

  it("keeps exactly one theme that asks the desktop for a backdrop", () => {
    const withBackdrop = THEMES.filter((theme) => theme.flags.backdrop === "acrylic");
    expect(withBackdrop.map((theme) => theme.id)).toEqual(["21-clear"]);
  });

  it("covers both modes and every density", () => {
    expect(THEMES.some((theme) => theme.mode === "dark")).toBe(true);
    expect(THEMES.some((theme) => theme.mode === "light")).toBe(true);
    expect(new Set(THEMES.map((theme) => theme.shape.density)).size).toBe(3);
  });

  it("gives every theme a full token set", () => {
    const required = Object.keys(themeCssVars(getTheme(DEFAULT_THEME_ID)));
    for (const theme of THEMES) {
      const vars = themeCssVars(theme);
      expect(Object.keys(vars)).toEqual(required);
      for (const [name, value] of Object.entries(vars)) {
        expect(value, `${theme.id} ${name}`).not.toBe("");
      }
    }
  });

  it("falls back to the default theme for an unknown id", () => {
    expect(getTheme("no-such-theme").id).toBe(DEFAULT_THEME_ID);
    expect(getTheme(null).id).toBe(DEFAULT_THEME_ID);
  });

  it("finds a counterpart in the other mode", () => {
    expect(counterpartTheme(DEFAULT_THEME_ID).mode).toBe("light");
    expect(counterpartTheme(LIGHT_THEME_ID).mode).toBe("dark");
  });
});

describe("applyTheme", () => {
  beforeEach(() => {
    document.documentElement.removeAttribute("style");
  });

  it("paints the mode attribute and the token variables", () => {
    const theme = getTheme("07-terminal");
    applyTheme(theme, document.documentElement);

    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    expect(document.documentElement.getAttribute("data-theme-id")).toBe("07-terminal");
    expect(document.documentElement.style.getPropertyValue("--sg-accent")).toBe(
      theme.tokens.accent,
    );
    expect(document.documentElement.style.getPropertyValue("--sg-radius")).toBe(
      `${theme.shape.radius}px`,
    );
    expect(document.documentElement.style.getPropertyValue("--sg-font-sans")).toBe(
      theme.shape.fontSans,
    );
  });

  it("switches the mode attribute when a light theme is applied", () => {
    applyTheme(getTheme("01-paper"), document.documentElement);
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    expect(document.documentElement.getAttribute("data-theme-upper")).toBe("true");
  });
});
