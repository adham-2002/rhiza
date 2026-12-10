import { Globe, Cloud } from "lucide-react";
import type { ProviderAccountIdentity, ProviderAccountSummary } from "../../lib/ipc";

export interface ProviderAccountRowProps {
  account: ProviderAccountSummary;
  /** Live identity read from the provider; null while it loads or when the read failed. */
  identity: ProviderAccountIdentity | null;
  onDisconnect: () => void;
}

/** Fallback mark when there is no avatar: the first letter of the account label. */
export function accountInitials(account: ProviderAccountSummary): string {
  const source = account.label.trim().replace(/^@/, "");
  const first = source.match(/[A-Za-z0-9]/);
  return (first?.[0] ?? "?").toUpperCase();
}

/**
 * One connected account: who it is on the provider (avatar, handle, display name) and the
 * disconnect action. The handle matters as much as the name, because two accounts can share a
 * display name.
 */
export function ProviderAccountRow({ account, identity, onDisconnect }: ProviderAccountRowProps) {
  const title = identity?.displayName?.trim() || account.label;
  return (
    <li className="flex items-center justify-between rounded-md border sg-border sg-canvas px-3.5 py-2.5 text-xs">
      <div className="flex min-w-0 items-center gap-2.5">
        {identity?.avatarDataUrl ? (
          <img
            src={identity.avatarDataUrl}
            alt=""
            className="h-9 w-9 shrink-0 rounded-full border sg-border object-cover"
          />
        ) : (
          <span
            aria-hidden="true"
            className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full border sg-border text-[11px] font-semibold sg-text-muted"
          >
            {accountInitials(account)}
          </span>
        )}
        <div className="min-w-0">
          <p className="truncate font-semibold sg-text-strong">{title}</p>
          <p className="font-mono-tabular flex items-center gap-1.5 truncate text-[11px] sg-text-muted">
            {account.provider === "github" ? (
              <Globe className="h-3 w-3 shrink-0 text-[var(--sg-accent)]" />
            ) : (
              <Cloud className="h-3 w-3 shrink-0 text-purple-400" />
            )}
            {identity ? <span className="sg-text">@{identity.login}</span> : null}
            <span>·</span>
            <span>{account.instanceKey}</span>
          </p>
        </div>
      </div>
      <button
        type="button"
        onClick={onDisconnect}
        className="cursor-pointer rounded border sg-border-strong px-2.5 py-1 sg-text-muted hover:border-red-500/40 hover:bg-red-500/10 hover:text-red-600 dark:hover:text-red-300"
      >
        Disconnect
      </button>
    </li>
  );
}
