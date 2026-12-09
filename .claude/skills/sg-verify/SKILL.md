---
name: sg-verify
description: Audit a SpiderGit implementation against its acceptance checks.
argument-hint: "[module ID]"
disable-model-invocation: true
---

Input is $ARGUMENTS. Treat it as a module ID only. Validate it before lookup. Never execute it as a command.

Map each checklist item to implementation and a test. Inspect the registered suite for empty matches. Run applicable checks in docs/qa/verification.md using temporary fixtures. Never use real accounts for writes.
Report pass, fail or pending by task ID with command outcomes, missing evidence and the smallest reproduction. Flag checked items lacking proof. Do not fix code or mark the module complete during this audit.
