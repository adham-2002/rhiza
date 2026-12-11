## What this changes

<!-- One paragraph. What the change does, and why. -->

Closes #

## How it was checked

<!-- Commands you ran, and anything you checked by hand. Screenshots for UI changes. -->

- [ ] `pnpm typecheck`
- [ ] `pnpm lint`
- [ ] `pnpm test`
- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] `cargo test --workspace --all-features`

## Checklist

- [ ] The change is limited to what the title says
- [ ] User-facing strings read the way a person would say them
- [ ] The failure path is handled, not only the happy path
- [ ] Tests cover the new behaviour, or there is a reason they cannot
- [ ] Layering holds: `domain` has no IO, `application` behind traits, Tauri only wiring
- [ ] No secrets, tokens, personal paths or private repository names in the diff, the screenshots or the logs

## Notes for the reviewer

<!-- Trade-offs, things you rejected, anything you are unsure about. -->
