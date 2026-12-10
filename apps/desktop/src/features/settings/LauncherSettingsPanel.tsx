import { useEffect, useState } from "react";
import { AlertCircle, Check, RotateCcw, Terminal } from "lucide-react";
import {
  getLauncherSettings,
  saveLauncherSettings,
  normalizeIpcError,
  type IpcError,
} from "../../lib/ipc.ts";

const DEFAULT_IDE_TEMPLATE = "code.cmd {path}";
const DEFAULT_TERMINAL_TEMPLATE = "wt.exe -d {path}";
const DEFAULT_EXPLORER_TEMPLATE = "explorer.exe {path}";
const DEFAULT_IDE_GOTO_TEMPLATE = "code.cmd --goto {file}:{line}";

interface FieldSpec {
  readonly key: "ide" | "terminal" | "explorer" | "ideGoto";
  readonly label: string;
  readonly placeholder: string;
  readonly defaultValue: string;
}

const FIELDS: readonly FieldSpec[] = [
  {
    key: "ide",
    label: "IDE / editor",
    placeholder: "cursor {path}  or  code-insiders.cmd {path}  or  subl {path}",
    defaultValue: DEFAULT_IDE_TEMPLATE,
  },
  {
    key: "terminal",
    label: "Terminal",
    placeholder: "wt.exe -d {path}",
    defaultValue: DEFAULT_TERMINAL_TEMPLATE,
  },
  {
    key: "explorer",
    label: "File explorer",
    placeholder: "explorer.exe {path}",
    defaultValue: DEFAULT_EXPLORER_TEMPLATE,
  },
  {
    key: "ideGoto",
    label: "Editor: open at line",
    placeholder: "code.cmd --goto {file}:{line}  or  subl {file}:{line}",
    defaultValue: DEFAULT_IDE_GOTO_TEMPLATE,
  },
];

export function LauncherSettingsPanel() {
  const [values, setValues] = useState<Record<FieldSpec["key"], string> | null>(null);
  const [saveState, setSaveState] = useState<"idle" | "saving" | "saved" | "error">("idle");
  const [error, setError] = useState<IpcError | null>(null);

  useEffect(() => {
    let mounted = true;
    getLauncherSettings()
      .then((settings) => {
        if (!mounted) return;
        setValues({
          ide: settings.ideTemplate,
          terminal: settings.terminalTemplate,
          explorer: settings.explorerTemplate,
          ideGoto: settings.ideGotoTemplate,
        });
      })
      .catch((err: unknown) => {
        if (mounted) setError(normalizeIpcError(err));
      });
    return () => {
      mounted = false;
    };
  }, []);

  function updateField(key: FieldSpec["key"], value: string) {
    setValues((prev) => (prev ? { ...prev, [key]: value } : prev));
    setSaveState("idle");
  }

  function resetField(key: FieldSpec["key"], defaultValue: string) {
    updateField(key, defaultValue);
  }

  async function handleSave() {
    if (!values) return;
    setSaveState("saving");
    setError(null);
    try {
      const saved = await saveLauncherSettings(
        values.ide,
        values.terminal,
        values.explorer,
        values.ideGoto,
      );
      setValues({
        ide: saved.ideTemplate,
        terminal: saved.terminalTemplate,
        explorer: saved.explorerTemplate,
        ideGoto: saved.ideGotoTemplate,
      });
      setSaveState("saved");
      setTimeout(() => setSaveState("idle"), 1800);
    } catch (err) {
      setError(normalizeIpcError(err));
      setSaveState("error");
    }
  }

  return (
    <section aria-label="Launcher commands" className="sg-card rounded-lg border p-6">
      <div className="mb-5 flex items-start gap-3">
        <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-[var(--sg-accent)]/15 text-[var(--sg-accent)] ring-1 ring-[var(--sg-accent)]/30">
          <Terminal className="h-5 w-5" />
        </div>
        <div>
          <h2 className="sg-text-strong text-base font-semibold">Launcher commands</h2>
          <p className="sg-text-muted mt-0.5 text-sm">
            Choose what opens when you launch a project. The first three templates must include{" "}
            <code className="font-mono-tabular">{"{path}"}</code>, replaced with the project folder.
            The open-at-line template must include{" "}
            <code className="font-mono-tabular">{"{file}"}</code> and{" "}
            <code className="font-mono-tabular">{"{line}"}</code>, replaced when you click a search
            result. No shell is involved, so quote a token if it needs spaces.
          </p>
        </div>
      </div>

      {!values ? (
        <p className="sg-text-muted text-sm">Loading…</p>
      ) : (
        <div className="space-y-4">
          {FIELDS.map((field) => (
            <div key={field.key}>
              <label
                htmlFor={`launcher-${field.key}`}
                className="sg-text-muted mb-1.5 block text-xs font-medium"
              >
                {field.label}
              </label>
              <div className="flex gap-2">
                <input
                  id={`launcher-${field.key}`}
                  value={values[field.key]}
                  onChange={(e) => updateField(field.key, e.currentTarget.value)}
                  placeholder={field.placeholder}
                  className="font-mono-tabular sg-input w-full rounded-md border px-3 py-2 text-sm transition focus:border-[var(--sg-accent)] focus:ring-2 focus:ring-[var(--sg-accent)]/25 focus:outline-none"
                />
                <button
                  type="button"
                  title="Reset to default"
                  aria-label={`Reset ${field.label} to default`}
                  onClick={() => resetField(field.key, field.defaultValue)}
                  className="sg-btn-secondary inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-md border px-3 py-2 text-xs font-medium transition"
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>
          ))}

          {error && (
            <p className="flex items-center gap-1.5 text-xs text-red-600 dark:text-red-300">
              <AlertCircle className="h-3.5 w-3.5" />
              {error.safeMessage}
            </p>
          )}

          <div className="flex items-center gap-3">
            <button
              type="button"
              disabled={saveState === "saving"}
              onClick={() => {
                void handleSave();
              }}
              className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3.5 py-2 text-xs font-semibold transition disabled:opacity-50"
            >
              {saveState === "saved" ? (
                <>
                  <Check className="h-3.5 w-3.5" />
                  Saved
                </>
              ) : (
                <>{saveState === "saving" ? "Saving…" : "Save launcher commands"}</>
              )}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
