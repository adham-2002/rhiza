# 02 · Storage and identity

**Goal** Keep organization data independent of disposable Git and provider caches.

**Requires** [01](01-foundation.md)

**Read** [Design contract](../design/catalog.md) · [Checks](../qa/verification.md) · [Board](README.md)

**Proposed files** `crates/storage/src/{lib.rs,migrate.rs,backup.rs}, crates/storage/migrations/001_catalog.sql, crates/domain/src/identity.rs`

**Focused suite** `pnpm verify:plan 02` after the bootstrap scripts exist. Register this ID with its TS, Rust or integration targets before use. A missing or empty suite must fail.

## 02.1 · Catalog

- [x] **Reproduce** Attempt to insert two copies of one repo and two providers sharing numeric ID 17. Capture the failing assertion or baseline observation.
- [x] Implement the entity and uniqueness rules in the catalog design.
- [x] Create IDs before resolving remotes.
- [x] Enable foreign keys on every connection, WAL and a bounded busy timeout.
- [x] Version migrations transactionally.
- [x] **Verify** Both copies remain addressable. Repeated import is idempotent. Invalid links fail.
- [x] Record the test name, command, result and remaining manual checks for 02.1.

## 02.2 · Cache ownership

- [x] **Reproduce** Simulate an older scan finishing after a newer success and a disconnected drive on startup. Capture the failing assertion or baseline observation.
- [x] Persist latest successful observations separately from errors.
- [x] Compare generation numbers transactionally.
- [x] Mark unseen entries only after a complete scoped enumeration.
- [x] Store notes, pins and identity preferences outside snapshots.
- [x] **Verify** Old results cannot replace new data. Clearing every cache leaves organization, manual links and notes intact.
- [x] Record the test name, command, result and remaining manual checks for 02.2.

## 02.3 · Recovery

- [x] **Reproduce** Inject a migration failure after creating a table and open the DB from a second reader. Capture the failing assertion or baseline observation.
- [x] Use SQLite online backup before upgrades.
- [x] Restore into a new file, check integrity, schema and foreign keys, close handles before swapping.
- [x] Support metadata export with a version and previewed import conflicts.
- [x] **Verify** Interrupted upgrade preserves the previous DB. A future schema opens diagnostics only. Recover notes and tags from the backup.
- [x] Record the test name, command, result and remaining manual checks for 02.3.

## Exit gate

- [x] Run the focused suite and applicable [merge gates](../qa/verification.md). Review the diff for unintended scope and data exposure.
- [x] Demonstrate the goal from a clean fixture. Save evidence under `docs/evidence/02.md` using the [template](../qa/evidence.md).
- [x] Update the board only after all required checks pass. If blocked, record the precise failure and the next unchecked task.

**Unlocks** [04](04-discovery.md) · [06](06-dashboard.md) · [08](08-providers.md).
