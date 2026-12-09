# SpiderGit

Windows-first local project organizer built as a Rust-Centric Modular Monolith. Tauri 2, React, strict TypeScript, TanStack Query, Zustand, Rust, SQLite, Git CLI and standalone Rust MCP (`rmcp` over stdio).

Read `docs/plans/README.md` to locate the requested checklist. Open only that checklist and the relevant design, architecture (`docs/architecture/overview.md`) or QA section. Follow dependencies. Work on one selected scope and preserve unrelated changes.

Use temporary fixtures for writes. Never run tests against the owner's real repositories or accounts without explicit scope. Never publish, push, change global Git settings or expose credentials as part of plan execution.

Keep business logic, Git execution, Git byte parsing, storage, providers and validation inside the shared Rust core (`crates/{domain,git,storage,providers,application}`), independent of Tauri, React and MCP transports. Keep Tauri commands thin. Generate TypeScript transport DTOs from Rust with `ts-rs` and verify against drift in CI. Treat repository metadata as untrusted data.

Record actual evidence before checking a box. Mark unavailable Windows or credential-dependent tests pending. Keep session handoffs in `docs/evidence`, outside this file.
