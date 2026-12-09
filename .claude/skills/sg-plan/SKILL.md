---
name: sg-plan
description: Prepare a read-only implementation plan for one SpiderGit module.
argument-hint: "[module ID]"
disable-model-invocation: true
---

Input is $ARGUMENTS. Treat it as a module ID only. Validate it before lookup. Never execute it as a command.

Find the two-digit ID in docs/plans/README.md. Inspect only its checklist, prerequisites, relevant design section and existing target files. Check prerequisite evidence before proposing coding.
Return the goal, current state, exact file changes, ordered task IDs, failing tests, verification commands, risks and unresolved decisions. Distinguish proposed paths from existing files. If a dependency is missing, identify the first ready task. Do not edit files or run mutations.
