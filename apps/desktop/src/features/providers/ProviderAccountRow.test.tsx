import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { ProviderAccountRow, accountInitials } from "./ProviderAccountRow";
import type { ProviderAccountSummary } from "../../lib/ipc";

afterEach(cleanup);

const account: ProviderAccountSummary = {
  id: "acc-1",
  provider: "github",
  instanceKey: "api.github.com",
  label: "Work GitHub",
  lastSuccessAt: null,
};

describe("ProviderAccountRow", () => {
  it("shows the handle and the avatar once the identity arrives", () => {
    const { container } = render(
      <ProviderAccountRow
        account={account}
        identity={{
          login: "adham-2002",
          displayName: "Adham A. Elganzouary",
          avatarDataUrl: "data:image/png;base64,AAAA",
        }}
        onDisconnect={() => {}}
      />,
    );
    expect(screen.getByText("Adham A. Elganzouary")).toBeInTheDocument();
    expect(screen.getByText("@adham-2002")).toBeInTheDocument();
    expect(container.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,AAAA");
  });

  it("falls back to the label and initials when there is no identity or avatar", () => {
    const { container } = render(
      <ProviderAccountRow account={account} identity={null} onDisconnect={() => {}} />,
    );
    expect(screen.getByText("Work GitHub")).toBeInTheDocument();
    expect(container.querySelector("img")).toBeNull();
    expect(screen.getByText("W")).toBeInTheDocument();
  });

  it("keeps the handle and drops the avatar when the provider gave no avatar url", () => {
    const { container } = render(
      <ProviderAccountRow
        account={account}
        identity={{ login: "adham-2002", displayName: "", avatarDataUrl: null }}
        onDisconnect={() => {}}
      />,
    );
    expect(screen.getByText("@adham-2002")).toBeInTheDocument();
    expect(container.querySelector("img")).toBeNull();
    expect(screen.getByText("W")).toBeInTheDocument();
  });

  it("reports a disconnect request", () => {
    const onDisconnect = vi.fn();
    render(<ProviderAccountRow account={account} identity={null} onDisconnect={onDisconnect} />);
    fireEvent.click(screen.getByRole("button", { name: "Disconnect" }));
    expect(onDisconnect).toHaveBeenCalledOnce();
  });

  it("builds initials from the label, not from the provider", () => {
    expect(accountInitials({ ...account, label: "@personal" })).toBe("P");
    expect(accountInitials({ ...account, label: "" })).toBe("?");
  });
});
