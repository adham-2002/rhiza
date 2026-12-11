# Docs

Where to look, depending on what you are doing.

| If you want to | Read |
| --- | --- |
| Build and run the app | [../README.md](../README.md) and [../CONTRIBUTING.md](../CONTRIBUTING.md) |
| Understand how the pieces fit | [architecture/overview.md](architecture/overview.md) |
| See the contracts between the UI and Rust | [design/interfaces.md](design/interfaces.md) |
| Know why something is the way it is | [decisions/](decisions/) |
| Work on the app on Windows | [runbooks/windows.md](runbooks/windows.md) |
| Pick up planned work | [plans/](plans/) |
| See what was verified, and when | [evidence/](evidence/) |
| Check a quality pass | [qa/](qa/) |

## Folders

- `architecture/` - the shape of the system: crates, layering, data flow, where the boundaries are.
- `decisions/` - short records of choices that were not obvious, with the reasoning and what was rejected.
- `design/` - interface contracts and design references: command names, payloads, UI conventions.
- `plans/` - implementation boards and checklists. `plans/README.md` is the index.
- `qa/` - quality passes: contrast measurements, accessibility checks, test coverage notes.
- `runbooks/` - step-by-step procedures for a specific machine or a specific failure.
- `evidence/` - dated records of what was checked and what the result was. Historical: these are receipts, not current documentation, so they are not rewritten when things change.

## Writing docs here

- Write for the next person, not for the reviewer of your pull request.
- A doc that says how to check something beats a doc that says it works.
- When a decision changes, add a new entry in `decisions/` rather than editing history.
