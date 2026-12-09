---
paths:
  - "crates/storage/**"
---

Keep user metadata separate from observations. Test foreign keys, failed migration recovery, last-success preservation and simultaneous readers (including read-only MCP mode). See docs/design/catalog.md.
