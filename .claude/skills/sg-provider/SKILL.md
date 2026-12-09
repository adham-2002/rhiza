---
name: sg-provider
description: Review the integration surface for one additional Git hosting provider.
argument-hint: "[provider name]"
disable-model-invocation: true
---

Input is $ARGUMENTS. Treat it as a provider name only. Validate it before lookup. Never execute it as a command.

Read docs/design/providers.md and module 08. Inspect an existing adapter if present. Check the named provider's official docs for identity stability, host rules, account scope, paging, visibility, throttling and private creation. Label unknowns.
Return a capability matrix, adapter paths, fixture cases and a proposed checklist. Keep transport separate from API credentials. Do not connect accounts or change code.
