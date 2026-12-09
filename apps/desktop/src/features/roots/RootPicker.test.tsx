import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { RootPicker } from "./RootPicker.tsx";

afterEach(() => {
  cleanup();
});

describe("RootPicker", () => {
  it("prevents overlapping roots and registers valid roots with default depth 3", () => {
    const onRegister = vi.fn();
    render(<RootPicker existingRoots={["C:\\Work"]} onRegister={onRegister} />);

    fireEvent.change(screen.getByLabelText("Root folder"), {
      target: { value: "c:\\work\\nested" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Register root" }));

    expect(screen.getByRole("alert")).toHaveTextContent(/overlaps/i);
    expect(onRegister).not.toHaveBeenCalled();

    fireEvent.change(screen.getByLabelText("Root folder"), {
      target: { value: "D:\\Personal" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Register root" }));

    expect(onRegister).toHaveBeenCalledWith(
      expect.objectContaining({ path: "D:\\Personal", depth: 3 }),
    );
  });
});
