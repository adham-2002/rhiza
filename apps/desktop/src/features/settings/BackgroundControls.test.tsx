import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { BackgroundControls } from "./BackgroundControls.tsx";
import type { AppearanceBackground } from "../../lib/ipc.ts";

afterEach(() => {
  cleanup();
});

const defaultState: AppearanceBackground = {
  source: "image",
  imagePath: null,
  imageAvailable: false,
  usingDefaultImage: true,
  note: null,
};

function renderControls(overrides: Partial<AppearanceBackground> = {}) {
  const handlers = {
    onSelectSource: vi.fn(),
    onPickImage: vi.fn(),
    onUseDefault: vi.fn(),
  };
  render(
    <BackgroundControls
      state={{ ...defaultState, ...overrides }}
      imageUrl="/backgrounds/ribbon-default.png"
      {...handlers}
    />,
  );
  return handlers;
}

describe("BackgroundControls", () => {
  it("starts on the image source with the shipped default named", () => {
    renderControls();
    expect(screen.getByRole("radio", { name: /Image/i })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Shipped default")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Use default/i })).not.toBeInTheDocument();
  });

  it("switches the source without touching the list of controls", () => {
    const { onSelectSource } = renderControls();
    fireEvent.click(screen.getByRole("radio", { name: /Desktop/i }));
    expect(onSelectSource).toHaveBeenCalledWith("desktop");
  });

  it("offers the shipped default back once a picture is chosen", () => {
    const { onUseDefault } = renderControls({
      imagePath: "C:\\pics\\ribbon.png",
      imageAvailable: true,
      usingDefaultImage: false,
    });
    expect(screen.getByText("Your image")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Use default/i }));
    expect(onUseDefault).toHaveBeenCalled();
  });

  it("shows the backend's one-line note when the chosen picture is gone", () => {
    renderControls({
      imagePath: "C:\\pics\\gone.png",
      imageAvailable: false,
      usingDefaultImage: true,
      note: "The background image you chose is no longer at that path, so the default is showing. Choose another image to replace it.",
    });
    expect(screen.getByRole("status")).toHaveTextContent(/no longer at that path/i);
  });

  it("explains the desktop backdrop instead of offering a picture", () => {
    renderControls({ source: "desktop" });
    expect(screen.getByText(/Windows draws its own blurred acrylic material/i)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Choose image/i })).not.toBeInTheDocument();
  });
});
