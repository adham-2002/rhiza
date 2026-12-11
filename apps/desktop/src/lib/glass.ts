// The Clear theme sits on a Windows 11 acrylic backdrop, or on the picture the user chose. These
// two controls adjust what the app paints on top of it: how much tint, and how much extra frost.
//
// The defaults keep the picture visible without letting it sit at full brightness under text: a
// 55% scrim over the wallpaper and 4px of frost. Both sliders stay movable, so anyone who wants a
// sharper picture or a heavier wash can have it.

export interface GlassSettings {
  /** 0-100: opacity of the theme's tint over the OS backdrop. */
  tint: number;
  /** 0-32: extra blur, in pixels, applied to cards and panels. */
  frost: number;
}

export const GLASS_STORAGE_KEY = "spidergit-glass-v3";
export const DEFAULT_GLASS: GlassSettings = { tint: 25, frost: 8 };

function clamp(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.min(max, Math.max(min, Math.round(value)));
}

export function normalizeGlass(value: Partial<GlassSettings> | null | undefined): GlassSettings {
  return {
    tint: clamp(value?.tint ?? DEFAULT_GLASS.tint, 0, 100),
    frost: clamp(value?.frost ?? DEFAULT_GLASS.frost, 0, 32),
  };
}

export function loadGlass(): GlassSettings {
  try {
    const raw = window.localStorage.getItem(GLASS_STORAGE_KEY);
    if (raw) return normalizeGlass(JSON.parse(raw) as Partial<GlassSettings>);
  } catch {
    // Ignore storage errors in tests.
  }
  return { ...DEFAULT_GLASS };
}

export function saveGlass(settings: GlassSettings): GlassSettings {
  const next = normalizeGlass(settings);
  try {
    window.localStorage.setItem(GLASS_STORAGE_KEY, JSON.stringify(next));
  } catch {
    // Ignore storage errors.
  }
  return next;
}

/** Paint the two values as CSS variables; the stylesheet does the rest. */
export function applyGlass(settings: GlassSettings, root?: HTMLElement | null): void {
  const target = root ?? (typeof document === "undefined" ? null : document.documentElement);
  if (!target) return;
  const next = normalizeGlass(settings);
  target.style.setProperty("--sg-glass-tint", String(next.tint / 100));
  target.style.setProperty("--sg-glass-frost", `${next.frost}px`);
  // Over a see-through window Frost cannot blur the desktop, so it becomes a white haze: 0px is
  // none, the 32px maximum is a 60% haze.
  target.style.setProperty("--sg-glass-haze", String((next.frost / 32) * 0.6));
}
