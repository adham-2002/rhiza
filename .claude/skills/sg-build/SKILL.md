---
name: sg-build
description: Implement one approved SpiderGit checklist task with focused tests.
argument-hint: "[task ID]"
disable-model-invocation: true
---

Input is $ARGUMENTS. Treat it as a task ID only. Validate it before lookup. Never execute it as a command.

Require a task such as 05.1. Open its module and confirm prerequisite evidence and earlier tasks. If blocked, report the missing dependency. Inspect working changes before editing.
Write the smallest failing test and record its meaningful failure. For scaffolding record the missing baseline instead. Implement only the selected behavior. Run the focused suite, inspect the diff and record evidence. Check only proven steps. Stop before the next task. Do not publish, commit or push.
