import { useState } from "react";
import {
  Check,
  Database,
  Download,
  FileCheck2,
  HardDriveDownload,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import {
  backupCatalog,
  clearDisposableCaches,
  exportCatalogMetadata,
  importCatalogMetadataPreview,
  normalizeIpcError,
  pickOpenFile,
  pickSaveFile,
  verifyCatalogBackup,
  type DashboardSnapshot,
} from "../../lib/ipc.ts";

export interface DataRecoveryPanelProps {
  onSnapshotUpdated: (snapshot: DashboardSnapshot) => void;
}

export function DataRecoveryPanel({ onSnapshotUpdated }: DataRecoveryPanelProps) {
  const [busy, setBusy] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function handleBackup() {
    const dest = await pickSaveFile(
      "Save Verified Catalog Backup",
      "rhiza-backup.sqlite",
      "sqlite",
    );
    if (!dest) return;
    setBusy("Backing up…");
    setNotice(null);
    setError(null);
    try {
      const saved = await backupCatalog(dest);
      setNotice(`Verified SQLite backup saved to ${saved}`);
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setBusy(null);
    }
  }

  async function handleExportMetadata() {
    const dest = await pickSaveFile("Export Catalog Metadata", "rhiza-metadata.json", "json");
    if (!dest) return;
    setBusy("Exporting…");
    setNotice(null);
    setError(null);
    try {
      const saved = await exportCatalogMetadata(dest);
      setNotice(`Metadata JSON exported to ${saved}`);
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setBusy(null);
    }
  }

  async function handleClearCaches() {
    setBusy("Clearing caches…");
    setNotice(null);
    setError(null);
    try {
      const updated = await clearDisposableCaches();
      onSnapshotUpdated(updated);
      setNotice(
        "Cleared disposable Git status caches. Workspaces, projects, tags, notes, and pins were preserved.",
      );
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setBusy(null);
    }
  }

  async function handleVerifyBackup() {
    const src = await pickOpenFile("Select SQLite Backup to Verify", "sqlite");
    if (!src) return;
    setBusy("Verifying backup…");
    setNotice(null);
    setError(null);
    try {
      const summary = await verifyCatalogBackup(src);
      setNotice(summary);
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setBusy(null);
    }
  }

  async function handlePreviewMetadataImport() {
    const src = await pickOpenFile("Select Metadata JSON Export to Preview", "json");
    if (!src) return;
    setBusy("Previewing import…");
    setNotice(null);
    setError(null);
    try {
      const summary = await importCatalogMetadataPreview(src);
      setNotice(summary);
    } catch (err) {
      setError(normalizeIpcError(err).safeMessage);
    } finally {
      setBusy(null);
    }
  }

  return (
    <section aria-label="Data and recovery" className="sg-border sg-card rounded-lg border p-5">
      <h3 className="sg-text-strong mb-1 flex items-center gap-2 text-sm font-semibold">
        <Database className="h-4 w-4 text-[var(--sg-accent)]" />
        Data, backup &amp; caches
      </h3>
      <p className="sg-text-muted mb-4 text-xs">
        Create verified SQLite backups, export organization metadata (notes, pins, tags), or reset
        disposable Git status caches without touching files on disk.
      </p>

      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          disabled={busy !== null}
          onClick={() => void handleBackup()}
          className="sg-btn-primary inline-flex cursor-pointer items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-semibold transition disabled:opacity-50"
        >
          <HardDriveDownload className="h-3.5 w-3.5" />
          Backup catalog (.sqlite)
        </button>

        <button
          type="button"
          disabled={busy !== null}
          onClick={() => void handleExportMetadata()}
          className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-medium transition disabled:opacity-50"
        >
          <Download className="h-3.5 w-3.5" />
          Export metadata (.json)
        </button>

        <button
          type="button"
          disabled={busy !== null}
          onClick={() => void handleVerifyBackup()}
          className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-medium transition disabled:opacity-50"
        >
          <ShieldCheck className="h-3.5 w-3.5" />
          Verify backup
        </button>

        <button
          type="button"
          disabled={busy !== null}
          onClick={() => void handlePreviewMetadataImport()}
          className="sg-btn-secondary inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-medium transition disabled:opacity-50"
        >
          <FileCheck2 className="h-3.5 w-3.5" />
          Preview metadata import
        </button>

        <button
          type="button"
          disabled={busy !== null}
          onClick={() => void handleClearCaches()}
          className="sg-border-strong sg-text-muted inline-flex cursor-pointer items-center gap-1.5 rounded-md border px-3 py-1.5 text-xs font-medium transition hover:border-amber-500/40 hover:bg-amber-500/10 hover:text-amber-600 disabled:opacity-50 dark:hover:text-amber-300"
        >
          <Trash2 className="h-3.5 w-3.5" />
          Clear status caches
        </button>

        {busy && <span className="sg-text-muted text-xs">{busy}</span>}
      </div>

      {notice && (
        <p className="mt-3 flex items-center gap-1.5 text-xs text-emerald-600 dark:text-emerald-400">
          <Check className="h-3.5 w-3.5 shrink-0" />
          <span className="break-all">{notice}</span>
        </p>
      )}
      {error && (
        <p role="alert" className="mt-3 text-xs text-red-500">
          {error}
        </p>
      )}
    </section>
  );
}
