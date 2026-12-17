# Tasks

## 1. Loss-safe credential replacement

- [x] 1.1 Verify `openspec show "credential-management" --type spec` exposes the archived baseline before applying this delta, then add injectable current-store write and legacy-delete failure cases to the migration test harness
- [x] 1.2 Store the replacement before deleting legacy data, retain existing conflict/dry-run/already-present behavior, and verify with `cargo test migrate` from `cli/` that write failure preserves the source value and successful migration removes it
- [x] 1.3 Attach non-fatal deletion warnings to migration entries, preserve CA readiness, and verify with focused CLI tests that delete failure leaves identical current/legacy values and reports success with a warning

## 2. Strict legacy decoding

- [x] 2.1 Add account-aware PEM validation and case-insensitive round-trip checks to legacy hex recovery, then run focused CLI tests proving valid certificate/key encodings recover correctly for every account kind
- [x] 2.2 Preserve non-credential plaintext, malformed encodings, non-UTF-8 decodes, and non-matching credential kinds unchanged, verifying each case independently with `cargo test legacy` from `cli/`

## 3. Operator guidance and platform verification

- [x] 3.1 Update the CLI credential-migration documentation with write-before-delete recovery and duplicate-cleanup warnings, then verify the documented retry/recovery steps match the implemented report output
- [x] 3.2 On an authorized macOS test account using isolated test credentials, manually verify real-keychain migration and deletion-failure reporting without deleting production CA/client material; record results or an explicit not-run platform limitation
  - Not run on 2026-12-17: no authorized isolated macOS test account was provided, so no real-keychain credential operations were performed. Migration and deletion-failure reporting were verified with in-memory stores only; no production CA/client material was accessed or deleted.

## 4. Integration checks

- [x] 4.1 Run `cargo fmt --check` and the complete `cargo test` suite from `cli/`, then run `openspec validate "harden-credential-migration" --strict` and `git diff --check`
