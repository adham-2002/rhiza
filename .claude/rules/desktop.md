---
paths:
  - "apps/desktop/src/**"
---

Keep invoke in lib/ipc.ts and consume ts-rs generated bindings without duplicating Rust types. Keep authoritative business logic out of React; use TanStack Query for IPC cache and Zustand for UI state. Preserve selection by checkout ID. Show stale and unknown values, keyboard focus and isolated paths. Consult docs/design/interfaces.md for screen behavior.
