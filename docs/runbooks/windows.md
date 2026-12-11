# Rhiza Windows Operations & Recovery Runbook

## 1. Installation & Offline Startup
- Run `Rhiza_<version>_x64-setup.exe` (NSIS installer).
- WebView2 Runtime is required (pre-installed on modern Windows 10/11).
- If Git CLI is missing on `PATH`, Rhiza still launches and shows an actionable diagnostic with a **Retry Git detection** button.
- Local catalog database location: `%LOCALAPPDATA%\Rhiza\catalog.sqlite` (SQLite WAL mode).

## 2. Standalone Rust MCP Configuration (Claude Code)
Rhiza ships a standalone read-only Rust MCP executable (`spidergit-mcp.exe`) with **zero Node.js runtime dependency**. It works even while the desktop app is closed.

```json
{
  "mcpServers": {
    "spidergit": {
      "command": "C:/Tools/Rhiza/spidergit-mcp.exe",
      "args": [],
      "env": {
        "SPIDERGIT_MCP_WORKSPACES": "<workspace-uuid>"
      }
    }
  }
}
```

- Default-deny: no workspace is accessible until explicitly listed in `SPIDERGIT_MCP_WORKSPACES`.
- Strictly read-only at compile time (`writes` and `providers` features are excluded from `spidergit-mcp`).

## 3. Upgrade & Backup Recovery Drill
1. Before schema upgrades, Rhiza creates a consistent online SQLite backup (`crates/storage::backup::online_backup`).
2. Failed migrations roll back transactionally, leaving the prior schema intact.
3. If an upgrade fails or a future schema is detected, restore via `restore_verified_backup` (which verifies `PRAGMA integrity_check`, schema version, and `PRAGMA foreign_key_check` on a temporary sibling file before swapping).
4. Uninstalling Rhiza preserves user catalog data and private notes under `%LOCALAPPDATA%\Rhiza\`.
