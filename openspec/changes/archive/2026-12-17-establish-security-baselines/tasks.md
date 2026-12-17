# Tasks

## 1. Current-state inventory

- [x] 1.1 Map shipped CLI, daemon, REST, keyring, package-manager, and discovery behavior into six coherent capabilities and verify `openspec list --specs` initially showed no conflicting capability paths
- [x] 1.2 Document authentication, credential, pinning, package, coordination, and discovery behavior in delta specs and verify `openspec validate "establish-security-baselines" --strict` passes

## 2. Baseline review and verification

- [x] 2.1 Review each baseline requirement against current source and operational documentation, correcting only factual mismatches while leaving known defects to their dedicated remediation deltas
- [x] 2.2 Run `cargo test` independently from `cli/`, `daemon/`, and `rest/`, record results with this change, and explicitly distinguish unverified Linux/APT and macOS/Homebrew/manual keyring behavior from automated coverage
- [x] 2.3 Run `openspec validate "establish-security-baselines" --strict` after review and verify `git diff --check` reports no whitespace errors

### Evidence

**2.1 Review findings**
- Reviewed all six delta specs against source (`cli/src`, `daemon/src`, `rest/src`) and operational documentation (`AGENTS.md`, `ARCHITECTURE.md`, `README.md`).
- One factual mismatch corrected in `specs/credential-management/spec.md`: added the macOS-only limitation to legacy credential detection (`cli/src/ca.rs:84-92`). On non-macOS platforms the legacy store is a no-op, so every account is reported as `not found`.
- Known defects listed in `design.md` (delete-before-write migration, first-label mDNS collisions, dry-run lock bypass) were left to their dedicated remediation deltas; no spec changes were made for them.
- Cross-cutting note (not corrected in this baseline): `AGENTS.md` and `ARCHITECTURE.md` state that hostname verification is disabled, but `cli/src/pin.rs` uses `WebPkiServerVerifier`, which enforces SAN/server-name matching. The secure-cli-connectivity spec does not repeat the incorrect claim, so it remains accurate as written. This operational-doc discrepancy can be addressed separately.

**2.2 Test results**
Tests run on macOS (`darwin`) with `cargo test --locked` in each crate:
- `cli/`: 115 passed, 0 failed
- `daemon/`: 111 passed, 0 failed, 1 ignored (`test_full_upgrade_flow` — intentionally skipped real host upgrade)
- `rest/`: 9 passed, 0 failed

Platform/behavior distinction:
- Linux/APT paths are exercised through unit tests with mock command runners in `daemon/src/package_manager/apt.rs`; they were not verified against a live `apt-get`/`sudo` stack.
- macOS/Homebrew paths are exercised through unit tests with mock command runners in `daemon/src/package_manager/brew.rs`; they were not verified against a live `brew` installation.
- Manual keyring operations (real OS keychain access, `brewmble ca migrate` against legacy entries, export/import passphrase entry) were not executed; tests use in-memory stores or mock credentials.
- No package upgrades, reboots, sudo commands, or other destructive/host-changing actions were run.

**2.3 Validation and diff check**
- `openspec validate "establish-security-baselines" --strict` → valid
- `git diff --check` → no whitespace errors

## Workflow follow-up

- Archive this documentation-only baseline after review; no runtime deployment or persisted-state migration is required.
- Run `openspec list --specs` and verify all six main capabilities exist before applying or archiving dependent remediation changes.
