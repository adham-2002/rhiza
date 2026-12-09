---
name: sg-handoff
description: Save a compact, evidence-backed restart point for one module.
argument-hint: "[module ID]"
disable-model-invocation: true
---

Input is $ARGUMENTS. Treat it as a module ID only. Validate it before lookup. Never execute it as a command.

Read the active module, its existing evidence and current diff. Preserve prior records. Append a dated section to docs/evidence/ID.md using docs/qa/evidence.md. Include exact verified commands, remaining checks, next unchecked ID, relevant files and unresolved risks. Omit secrets and local personal paths. Update the board only if every exit gate has evidence. Return the next command to run.
