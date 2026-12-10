import { Check } from "lucide-react";
import { THEMES, getTheme, themeSwatches, type ThemeDefinition } from "../../lib/themes.ts";

export interface ThemePickerProps {
  activeId: string;
  onSelect: (id: string) => void;
}

/** Every theme in the registry as a pickable tile. Selection applies at once and is saved. */
export function ThemePicker({ activeId, onSelect }: ThemePickerProps) {
  const active = getTheme(activeId);
  const groups: Array<{ label: string; themes: ThemeDefinition[] }> = [
    { label: "Dark", themes: THEMES.filter((theme) => theme.mode === "dark") },
    { label: "Light", themes: THEMES.filter((theme) => theme.mode === "light") },
  ];

  return (
    <div className="space-y-4">
      <p className="sg-text-muted text-xs" data-testid="theme-picker-summary">
        {THEMES.length} themes. Picking one applies it right away and saves it on this machine.
        Selected: <span className="sg-text-strong">{active.name}</span> - {active.description}
      </p>
      {groups.map((group) => (
        <div key={group.label}>
          <h4 className="sg-text-faint mb-2 text-[11px] font-semibold tracking-wide uppercase">
            {group.label} ({group.themes.length})
          </h4>
          <ul className="grid grid-cols-2 gap-2 sm:grid-cols-3">
            {group.themes.map((theme) => {
              const isActive = theme.id === activeId;
              return (
                <li key={theme.id}>
                  <button
                    type="button"
                    aria-pressed={isActive}
                    data-theme-id={theme.id}
                    onClick={() => onSelect(theme.id)}
                    className={`w-full cursor-pointer rounded-md border px-2.5 py-2 text-left transition ${
                      isActive ? "sg-border-strong sg-badge" : "sg-border sg-row"
                    }`}
                  >
                    <span className="flex items-center justify-between gap-1">
                      <span className="sg-text-strong truncate text-xs font-semibold">
                        {theme.name}
                      </span>
                      {isActive ? (
                        <Check className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                      ) : null}
                    </span>
                    <span className="mt-1.5 flex items-center gap-1">
                      {themeSwatches(theme).map((color, index) => (
                        <span
                          key={index}
                          aria-hidden="true"
                          className="h-3 w-3 rounded-sm ring-1 ring-black/10"
                          style={{ backgroundColor: color }}
                        />
                      ))}
                      <span className="sg-text-faint ml-1 text-[10px]">{theme.shape.density}</span>
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </div>
      ))}
    </div>
  );
}
