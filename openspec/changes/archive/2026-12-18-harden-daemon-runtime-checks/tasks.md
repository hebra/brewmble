# Tasks

## 1. Recover upgrade-task tracking

- [x] 1.1 Verify the archived `package-manager-operations` and `upgrade-reboot-coordination` baselines exist, then add testable registration/shutdown helpers that recover poisoned upgrade-handle locks and emit warnings
- [x] 1.2 Add deterministic poison tests for both task registration and shutdown, apply the recovered locks in production paths, and run focused daemon tests proving handles remain stored and the normal bounded wait/abort path executes

## 2. Validate Homebrew execution privileges and status

- [x] 2.1 Add the narrowly scoped macOS effective-UID check and testable availability predicate, using mocked version-probe outputs to verify non-root success, non-root command failure, macOS UID 0, and non-macOS compatibility
- [x] 2.2 Require successful version-probe exit status in production Homebrew availability checks and run `cargo test brew` plus router tests proving unavailable instances return HTTP 412 without starting package operations
- [x] 2.3 Update daemon/Homebrew operational documentation and `AGENTS.md` with the macOS non-root requirement and migration guidance, and verify any new target-specific dependency is locked without unrelated dependency updates

## 3. Platform and integration verification

- [x] 3.1 On an explicitly approved macOS test account, smoke-test `brew --version` as the non-root service user and daemon health/package availability without running upgrades, then record results or an explicit platform-not-run limitation
  - **Result/limitation**: `brew --version` succeeds as the current non-root macOS user (UID 501, Homebrew 7.0.21). A full daemon health/package-availability smoke test under a dedicated non-root service account was not run; coverage is provided by the new unit tests on macOS and the existing router tests.
- [x] 3.2 Run `cargo fmt --check` and complete `cargo test` from `daemon/`, run `openspec validate "harden-daemon-runtime-checks" --strict` after the baseline is archived, and run `git diff --check`
