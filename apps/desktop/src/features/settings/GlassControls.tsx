import { useEffect, useState } from "react";
import {
  DEFAULT_GLASS,
  applyGlass,
  loadGlass,
  saveGlass,
  type GlassSettings,
} from "../../lib/glass.ts";

export interface GlassControlsProps {
  /** Material the desktop runtime reported it can apply. */
  backdrop: "acrylic" | "mica" | "blur" | "none";
  /** Which backdrop is painted: the app's own picture, or the Windows material. */
  source?: "image" | "desktop";
  /** One line explaining why Windows is not showing anything behind the window. */
  withheldReason?: string | null;
  onChange?: (settings: GlassSettings) => void;
}

/** Two plain sliders over the OS backdrop: how much tint, and how much extra frost. */
export function GlassControls({
  backdrop,
  source = "desktop",
  onChange,
  withheldReason,
}: GlassControlsProps) {
  const [settings, setSettings] = useState<GlassSettings>(() => loadGlass());

  useEffect(() => {
    applyGlass(settings);
  }, [settings]);

  const update = (patch: Partial<GlassSettings>) => {
    const next = saveGlass({ ...settings, ...patch });
    setSettings(next);
    onChange?.(next);
  };

  return (
    <div className="space-y-3" data-testid="glass-controls">
      <p className="sg-text-muted text-xs">
        {source === "image"
          ? "Frost blurs the picture behind the window; Tint lays the theme colour over it."
          : backdrop === "none"
            ? "This window cannot take an OS backdrop here, so the Clear theme paints its own translucent tint."
            : `Windows draws the blurred backdrop behind the window (${backdrop}). These sliders change how much tint and extra frost the app lays on top of it.`}
      </p>
      {withheldReason ? (
        <p className="sg-text-muted text-xs" data-testid="glass-withheld">
          {withheldReason}
        </p>
      ) : null}
      <label className="block">
        <span className="sg-text-strong flex items-center justify-between text-xs font-medium">
          Tint
          <span className="font-mono-tabular sg-text-muted">{settings.tint}%</span>
        </span>
        <input
          type="range"
          min={0}
          max={100}
          step={1}
          value={settings.tint}
          aria-label="Backdrop tint"
          onChange={(event) => update({ tint: Number(event.currentTarget.value) })}
          className="mt-1 w-full cursor-pointer"
        />
      </label>
      <label className="block">
        <span className="sg-text-strong flex items-center justify-between text-xs font-medium">
          Frost
          <span className="font-mono-tabular sg-text-muted">{settings.frost}px</span>
        </span>
        <input
          type="range"
          min={0}
          max={32}
          step={1}
          value={settings.frost}
          aria-label="Backdrop frost"
          onChange={(event) => update({ frost: Number(event.currentTarget.value) })}
          className="mt-1 w-full cursor-pointer"
        />
      </label>
      <button
        type="button"
        className="sg-text-muted sg-row cursor-pointer rounded px-2 py-1 text-xs transition"
        onClick={() => update({ ...DEFAULT_GLASS })}
      >
        Reset to {DEFAULT_GLASS.tint}% tint and {DEFAULT_GLASS.frost}px frost
      </button>
    </div>
  );
}
