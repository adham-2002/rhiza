---
paths:
  - "crates/domain/**"
  - "crates/application/**"
  - "crates/mcp/**"
---

Keep domain pure and independent of Tauri, MCP, SQLite and HTTP frameworks. Feature-gate ts-rs derives where practical and verify generated TS bindings for drift in CI. Keep application use cases testable and avoid unnecessary abstractions. MCP uses official rmcp over stdio, links application in read-only mode only, is opt-in, scoped by stable IDs, and keeps stdout protocol-only.
