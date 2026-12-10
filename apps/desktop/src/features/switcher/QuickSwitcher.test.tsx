import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { QuickSwitcher } from "./QuickSwitcher.tsx";

afterEach(cleanup);

function renderSwitcher(open: boolean) {
  return render(
    <QuickSwitcher
      open={open}
      rows={[]}
      onClose={() => {}}
      onSelect={() => {}}
      onLaunch={() => {}}
      onFetch={() => {}}
    />,
  );
}

describe("Quick switcher", () => {
  it("opens empty again after a previous visit left a filter behind", () => {
    const { rerender } = renderSwitcher(true);
    const input = screen.getByPlaceholderText(/Jump to repo/) as HTMLInputElement;
    fireEvent.change(input, { target: { value: "sett" } });
    expect(input.value).toBe("sett");

    rerender(
      <QuickSwitcher
        open={false}
        rows={[]}
        onClose={() => {}}
        onSelect={() => {}}
        onLaunch={() => {}}
        onFetch={() => {}}
      />,
    );
    renderSwitcher(true);

    const reopened = screen.getByPlaceholderText(/Jump to repo/) as HTMLInputElement;
    expect(reopened.value).toBe("");
  });
});
