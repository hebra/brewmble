# Spec Delta

## ADDED Requirements

### Requirement: Dry-runs observe package-operation exclusion
The daemon SHALL serialize dry-runs with real upgrades and scheduled reboot execution, using the same conflict semantics as a real upgrade, without setting the active-full-upgrade state.

#### Scenario: Dry-run arrives during a full upgrade
- **WHEN** an upgrade request with `dry_run: true` arrives while a full upgrade is active
- **THEN** the daemon rejects the request and invokes no package-manager dry-run or refresh

#### Scenario: Real upgrade arrives during a dry-run
- **WHEN** a non-dry-run upgrade request arrives while a dry-run still holds the package-operation guard
- **THEN** the daemon rejects the real upgrade without waiting for or overlapping the dry-run

#### Scenario: Dry-run arrives with a pending reboot
- **WHEN** an upgrade request with `dry_run: true` arrives while a reboot is pending
- **THEN** the daemon rejects the request and leaves the reboot schedule unchanged

#### Scenario: Delayed reboot reaches a dry-run
- **WHEN** a pending reboot's delay expires while a dry-run holds the package-operation guard
- **THEN** the daemon skips that reboot and returns its reboot state to idle

#### Scenario: Dry-run is admitted
- **WHEN** a dry-run arrives while no full upgrade is active and no reboot is pending
- **THEN** the daemon performs the dry-run under the shared package-operation guard without claiming the full-upgrade state, and releases the guard after completion
