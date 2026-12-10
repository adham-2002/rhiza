import { Component, type ErrorInfo, type ReactNode } from "react";

/**
 * Keeps one broken component from taking the whole shell down. Without this, any render or update
 * error unmounts the React root and the window goes blank with no way back except a restart.
 */
export class ErrorBoundary extends Component<
  { children: ReactNode },
  { message: string | null; detail: string | null }
> {
  override state: { message: string | null; detail: string | null } = {
    message: null,
    detail: null,
  };

  static getDerivedStateFromError(error: unknown) {
    return {
      message: error instanceof Error ? error.message : String(error),
      detail:
        error instanceof Error && error.stack
          ? error.stack.split("\n").slice(0, 4).join("\n")
          : null,
    };
  }

  override componentDidCatch(error: unknown, info: ErrorInfo) {
    // Keep the component stack in the devtools console for whoever is debugging.
    console.error("SpiderGit view error", error, info.componentStack);
  }

  override render() {
    if (this.state.message === null) return this.props.children;
    return (
      <div className="sg-canvas flex h-screen w-screen items-center justify-center p-6">
        <div className="max-w-xl space-y-3 rounded-lg border sg-border sg-canvas p-5">
          <h1 className="text-sm font-semibold sg-text-strong">This screen stopped working</h1>
          <p className="text-xs sg-text-muted">
            SpiderGit caught an error instead of closing. Your repositories were not touched. The
            rest of the app is still running underneath; reloading the window brings the view back.
          </p>
          <p className="break-words rounded border sg-border p-2 font-mono-tabular text-[11px] sg-text-muted">
            {this.state.message}
          </p>
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => this.setState({ message: null, detail: null })}
              className="cursor-pointer rounded-md border sg-border-strong px-3 py-1.5 text-xs sg-text-muted"
            >
              Try again
            </button>
            <button
              type="button"
              onClick={() => window.location.reload()}
              className="cursor-pointer rounded-md sg-btn-primary px-3 py-1.5 text-xs font-semibold"
            >
              Reload window
            </button>
          </div>
        </div>
      </div>
    );
  }
}

/** Dev-only probe: throws on render so the boundary can be proven with ?boom=1. */
export function BoomProbe(): never {
  throw new Error("Boom probe: this component throws on purpose so the boundary can be shown.");
}
