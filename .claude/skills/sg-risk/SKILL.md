---
name: sg-risk
description: Review a SpiderGit operation for unintended side effects and unsafe recovery.
argument-hint: "[module ID]"
disable-model-invocation: true
---

Input is $ARGUMENTS. Treat it as a module ID only. Validate it before lookup. Never execute it as a command.

Read docs/design/safety.md and the selected module. Trace one user action from UI through IPC, validation, Git or provider call, journal and reconciliation. Check target replacement, credential leakage, stale previews, cancellation and ambiguous success.
Return prioritized findings with file locations, failing fixture proposals and release blockers. For a plan-only repository label findings as design risks. Do not exercise live mutations.
