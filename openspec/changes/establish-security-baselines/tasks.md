# Tasks

## 1. Current-state inventory

- [x] 1.1 Map shipped CLI, daemon, REST, keyring, package-manager, and discovery behavior into six coherent capabilities and verify `openspec list --specs` initially showed no conflicting capability paths
- [x] 1.2 Document authentication, credential, pinning, package, coordination, and discovery behavior in delta specs and verify `openspec validate "establish-security-baselines" --strict` passes

## 2. Baseline review and verification

- [ ] 2.1 Review each baseline requirement against current source and operational documentation, correcting only factual mismatches while leaving known defects to their dedicated remediation deltas
- [ ] 2.2 Run `cargo test` independently from `cli/`, `daemon/`, and `rest/`, record results with this change, and explicitly distinguish unverified Linux/APT and macOS/Homebrew/manual keyring behavior from automated coverage
- [ ] 2.3 Run `openspec validate "establish-security-baselines" --strict` after review and verify `git diff --check` reports no whitespace errors

## Workflow follow-up

- Archive this documentation-only baseline after review; no runtime deployment or persisted-state migration is required.
- Run `openspec list --specs` and verify all six main capabilities exist before applying or archiving dependent remediation changes.
