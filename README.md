# SpiderGit · Claude Code planning kit

Find a project once, see every copy and remote, and understand what needs attention before changing anything. The first working build is a local dashboard. GitHub and GitLab add inventory to that same view.

**Start with the [implementation board](docs/plans/README.md).** This package contains design decisions, checklists and project-scoped Claude Code workflows. It contains no implementation or installed dependencies.

## Start in Claude Code

1. Extract the contents, including the hidden .claude directory, into a new project root. If the repository already has instructions, merge them manually. Keep its existing CLAUDE.md.
2. Open Claude Code at the root in Plan Mode. Run `/sg-plan 01` to compare the first checklist with the actual repository and prepare its file-level execution plan.
3. After reviewing the proposed changes, switch to an editing mode and run `/sg-build 01.1`. Use `/sg-verify 01` to audit the whole module and `/sg-handoff 01` to save a restart point.
4. When adding a provider, use `/sg-provider gitlab` or a new provider name for an adapter gap review. For a write flow, run `/sg-risk 14` before enabling the action.

If commands are unavailable, open the corresponding SKILL.md and follow the workflow manually. This is a project convention built around Claude Code Plan Mode, project skills and path-scoped rules. The checklist format is a custom choice.

## Product decisions

| Question                    | Proposed default                                                           | Why                                                                                                               |
| --------------------------- | -------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| What is a project?          | A product or initiative with zero or more repositories and folders         | One CRM can have separate web, API and Flutter codebases.                                                         |
| What is local?              | Catalog, notes, views, history cache and audit records stay on this device | Local search works offline. No SpiderGit account or hosted backend.                                               |
| Which providers?            | GitHub.com, GitLab.com and HTTPS self-managed GitLab in v1                 | Multiple accounts supported. Other Git URLs remain visible without provider inventory.                            |
| What changes automatically? | Cached display, focused local refresh and configured account inventory     | No automatic pull, push, folder moves, remote changes or agent writes.                                            |
| What ships first?           | Windows desktop with English UI and mixed-direction path support           | Keep platform-specific process and credential handling isolated. Full Arabic UI and other OS packages can follow. |

## Reference review

The original SpiderGit notes supplied the 27-project benchmark, desktop stack, Git operations, standalone MCP and release expectations. These decisions resolve conflicting recommendations in the notes.

- A generic command accepting arbitrary arguments bypasses operation policy. Start with the typed runner. The native layer owns filesystem traversal and process execution. Pure TS handles parsing, grouping and matching decisions.
- HEAD and index timestamps cannot establish worktree freshness. Cache for display, rescan for truth. Show unknown when tracking or provider data is missing.
- Keep untracked entries in normal list scans. A fast fallback that omits them must show incomplete status. Include stash count in the status call.
- Use paginated account inventories in place of a fixed 200-repository limit. Extend the original single-account scope to support separate work and personal access.
- Put the journal before remote operations and the reviewed commit path before folder publication. Reuse those same flows for first push.
- Distinguish offline MCP reads from agent writes. The v1 helper never migrates or updates the catalog.
- Verify actual package versions during bootstrap. The supplied version numbers, example imports and performance estimates are inputs to test.

## Reading map

| Document                                | Use it for                                                   |
| --------------------------------------- | ------------------------------------------------------------ |
| [Catalog](docs/design/catalog.md)       | IDs, relational constraints, freshness and porcelain parsing |
| [Providers](docs/design/providers.md)   | Account lifecycle, matching examples and adding another host |
| [Interfaces](docs/design/interfaces.md) | Screens, typed operations and read-only MCP contracts        |
| [Safety](docs/design/safety.md)         | Side effects, approvals, failures and recovery               |
| [Verification](docs/qa/verification.md) | Test commands, fixture lab, targets and release gates        |
| [Coverage](docs/qa/coverage.md)         | Original scope, additions and deferred choices               |
| [References](docs/design/references.md) | Official documentation to consult when implementing          |

## A realistic acceptance scenario

Create a Fair Direction workspace and a Personal workspace. Group the CRM web and API repositories on GitHub with a mobile GitLab project. Give the API a second local clone. Keep a separate Frameic project and a local prototype without Git. Mark one API copy dirty and leave the mobile repository remote-only. Searching CRM must show one product, three repositories and two independent API copies. Opening the dirty copy must never launch the clean one. Cloning mobile must add a checkout to the existing product. Disconnecting GitLab must preserve that checkout and its project notes.

These are synthetic examples. No real account, repository or filesystem inventory was inspected.
