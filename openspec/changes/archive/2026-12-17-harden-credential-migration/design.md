# Design

## Context

See proposal.md - Why. All four migratable accounts contain PEM certificates or private keys. The macOS legacy store returns text that may be a hex representation produced by the older keychain read path; the current store and export contracts already use PEM strings.

## Goals / Non-Goals

**Goals:**

- Make every failure ordering preserve a usable credential.
- Reuse existing per-account migration output and CA-readiness semantics.
- Restrict legacy hex recovery to values that can be validated as the intended credential kind.

**Non-Goals:**

- Change keyring account names, export encryption, CA issuance, or certificate pinning.
- Add a new persistent encoding marker to current keyring values.
- Run destructive migration tests against a developer's real keychain.

## Decisions

- Reverse only the write/delete ordering: set the current credential, return failure on a set error, then delete the legacy value. A post-write delete error is non-fatal because a usable current value exists.
- Preserve the existing migration status vocabulary. Attach an optional warning to the per-account migration entry and print it with the report; CA readiness continues to treat the account as migrated. A new `Failed` status would incorrectly imply that no usable replacement exists.
- Keep legacy hex decoding local to the legacy read path. For a candidate, decode bytes, require UTF-8, verify hex round-tripping case-insensitively, and validate exactly one PEM credential of the appropriate certificate/private-key kind for that account. Otherwise return the original text.
- Do not add a persistent format marker. It cannot disambiguate entries already in the legacy store and would expand the migration format without helping current PEM-based current-store values.
- Extend the in-memory store test doubles with independently controllable set/delete failures. Test recovery without OS keyring access.

## Risks / Trade-offs

- Account-specific validation could leave an invalid legacy value hex-encoded → Preserve the original rather than corrupt it; subsequent validation or conflict reporting exposes the invalid value without data loss.
- A successful write followed by failed deletion leaves duplicate secret material → Return success with an explicit cleanup warning and never automatically retry deletion during unrelated commands.
- A crash between write and delete leaves duplicates → Same safe outcome as delete failure; the next migration reports `already present` rather than losing either copy.

## Migration Plan

1. Deploy the CLI change without modifying stored account names or values.
2. Re-run `brewmble ca migrate`; interruption may leave identical duplicate entries, which are safe and reported.
3. Manually remove a warned legacy duplicate only after verifying the current credential works.
4. Roll back the CLI binary if needed. Any already-migrated current credential remains valid and the legacy copy is never removed before it exists.
