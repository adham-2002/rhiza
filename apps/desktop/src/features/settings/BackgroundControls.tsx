import { Image as ImageIcon, Monitor, RotateCcw, Upload } from "lucide-react";
import type { AppearanceBackground, BackgroundSource } from "../../lib/ipc.ts";

export interface BackgroundControlsProps {
  /** The stored choice, already resolved against the file system by the backend. */
  state: AppearanceBackground;
  /** What the window will actually paint right now: the chosen picture, or the shipped default. */
  imageUrl: string;
  onSelectSource: (source: BackgroundSource) => void;
  onPickImage: () => void;
  onUseDefault: () => void;
  disabled?: boolean;
}

/**
 * Picks what sits behind the transparent window. Image mode paints a picture the app owns and the
 * Frost slider blurs it; Desktop mode hands the job back to Windows' own acrylic material. The
 * note under the preview is the backend's own line about a picture that moved or was deleted.
 */
export function BackgroundControls({
  state,
  imageUrl,
  onSelectSource,
  onPickImage,
  onUseDefault,
  disabled = false,
}: BackgroundControlsProps) {
  const sourceButton = (source: BackgroundSource, label: string, Icon: typeof ImageIcon) => {
    const active = state.source === source;
    return (
      <button
        type="button"
        role="radio"
        aria-checked={active}
        disabled={disabled}
        onClick={() => onSelectSource(source)}
        className={`inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-xs font-medium transition disabled:opacity-50 ${
          active ? "sg-btn-primary" : "sg-text-muted sg-border-strong hover:bg-[var(--sg-hover)]"
        }`}
      >
        <Icon className="h-3.5 w-3.5" />
        {label}
      </button>
    );
  };

  return (
    <div data-testid="background-controls" className="space-y-3">
      <p className="sg-text-muted text-xs">
        The Clear theme paints behind the whole window. Choose what sits there.
      </p>
      <div role="radiogroup" aria-label="Background source" className="flex flex-wrap gap-2">
        {sourceButton("image", "Image", ImageIcon)}
        {sourceButton("desktop", "Desktop", Monitor)}
      </div>

      {state.source === "image" ? (
        <div className="flex flex-wrap items-center gap-3">
          <img
            src={imageUrl}
            alt="Background preview"
            className="sg-border h-14 w-24 rounded-md border object-cover"
          />
          <div className="space-y-1.5">
            <p className="sg-text-strong text-xs font-medium">
              {state.imageAvailable ? "Your image" : "Shipped default"}
            </p>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                disabled={disabled}
                onClick={onPickImage}
                className="sg-text-muted sg-border-strong inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--sg-hover)] disabled:opacity-50"
              >
                <Upload className="h-3.5 w-3.5" />
                Choose image
              </button>
              {state.imageAvailable && (
                <button
                  type="button"
                  disabled={disabled}
                  onClick={onUseDefault}
                  className="sg-text-muted sg-border-strong inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-xs font-medium transition hover:bg-[var(--sg-hover)] disabled:opacity-50"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                  Use default
                </button>
              )}
            </div>
          </div>
        </div>
      ) : (
        <p className="sg-text-muted text-xs">
          Your desktop shows through the window. Tint darkens it, and Frost adds a soft white haze
          that hides detail behind the window.
        </p>
      )}

      {state.note && (
        <p role="status" className="text-xs text-amber-600 dark:text-amber-300">
          {state.note}
        </p>
      )}
    </div>
  );
}
