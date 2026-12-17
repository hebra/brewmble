# Tasks

## 1. Safe interval configuration

- [ ] 1.1 Verify the archived `package-manager-operations` and `upgrade-reboot-coordination` baseline specs exist, then introduce the shared 1..=525600 validation/conversion rule with unit tests for zero, boundaries, maximum-plus-one, and `u64::MAX`
- [ ] 1.2 Apply checked interval conversion to both package backends and background scheduling, update the configuration-template comments, and run config/backend tests proving invalid values fail without panic or wrapped durations

## 2. Correct APT simulation parsing

- [ ] 2.1 Parse only APT `Inst` records containing an installed old-version bracket and add focused fixtures for upgrades, new installs, removals, held packages, architecture suffixes, and unrelated output
- [ ] 2.2 Replace fixtures that incorrectly model new installs as upgrades and run `cargo test apt` from `daemon/` to verify exact package names and counts without changing sudo command arguments

## 3. Cross-backend detached refresh

- [ ] 3.1 Extract the APT detached single-flight mechanism into a shared backend helper while preserving current APT concurrency tests as regression coverage
- [ ] 3.2 Add the shared behavior to Homebrew and verify with gated tests that overlapping/dropped callers share one refresh, duplicate commands do not start, failures remain retryable, and successful refreshes alone update cache timestamps
- [ ] 3.3 Document that the 300-second HTTP timeout affects callers rather than package subprocesses and verify the documentation does not claim kill-on-drop or cancellation guarantees

## 4. Dry-run and reboot exclusion

- [ ] 4.1 Introduce the shared non-blocking package-operation guard for real upgrades, dry-runs, and scheduled reboot execution, preserving immediate fire-and-forget responses and the real-upgrade-only `is_upgrading` state
- [ ] 4.2 Add deterministic handler/scheduler tests for dry-run during real upgrade, real upgrade during dry-run, dry-run during pending reboot, reboot expiry during dry-run, successful cleanup, and guard release after failure
- [ ] 4.3 Update daemon operational documentation with dry-run conflict responses and the accepted reboot-skip behavior, verifying existing REST request/response models and Linux/macOS reboot command selection remain unchanged

## 5. Platform and integration verification

- [ ] 5.1 With explicit operator approval on isolated Debian and macOS test nodes, perform non-destructive package-refresh/dry-run checks and record Linux/APT versus macOS/Homebrew evidence separately; do not execute real upgrades or reboots as verification
- [ ] 5.2 Run `cargo fmt --check` and the complete `cargo test` suite from `daemon/`, run `openspec validate "harden-package-manager-operations" --strict` after the baseline is archived, and run `git diff --check`
