# Upgrade/Reboot Coordination Specification

## Purpose

Defines the daemon's exclusion and lifecycle rules for asynchronous full upgrades and immediate, delayed, or cancelled node reboots.

## Requirements

### Requirement: Upgrade-task tracking survives mutex poisoning
The daemon SHALL recover access to its upgrade-task handle if the tracking mutex is poisoned and SHALL emit a diagnostic instead of silently losing the handle or skipping shutdown cleanup.

#### Scenario: Mutex is poisoned before task registration
- **WHEN** a new full-upgrade task is accepted after its tracking mutex has been poisoned
- **THEN** the daemon stores the task handle in the recovered state and logs a warning

#### Scenario: Mutex is poisoned during shutdown
- **WHEN** graceful daemon shutdown finds the upgrade-task tracking mutex poisoned
- **THEN** it recovers the recorded task handle and applies the normal bounded completion/abort procedure rather than silently ignoring the task

### Requirement: Full upgrades are exclusive and asynchronous
The daemon SHALL allow only one full-upgrade task, reject subsequent real upgrades while it is active, and return immediately after spawning accepted work.

#### Scenario: Second real upgrade arrives
- **WHEN** a non-dry-run upgrade request arrives while another full upgrade is active
- **THEN** the daemon rejects it without starting another package operation

#### Scenario: Upgrade task terminates abnormally
- **WHEN** a spawned upgrade task fails or panics
- **THEN** its active-upgrade state is cleared so later operations are not permanently blocked

### Requirement: Reboots and real upgrades are mutually exclusive
The daemon SHALL admit only one pending reboot, refuse non-dry-run upgrades while a reboot is pending, and re-check upgrade activity immediately before executing a delayed reboot.

#### Scenario: Delayed reboot reaches an active upgrade
- **WHEN** a pending reboot's delay expires while a full upgrade is active
- **THEN** the daemon skips that reboot and returns its reboot state to idle

#### Scenario: Pending reboot is cancelled
- **WHEN** an authorized client deletes the currently pending reboot before execution
- **THEN** the scheduled task observes cancellation and does not reboot the host

### Requirement: Reboot capability is explicit and platform-specific
Reboot SHALL require `features.allow_reboot`, use non-interactive platform commands on Linux/macOS, and return HTTP 501 on unsupported platforms independently of package-manager availability.

#### Scenario: Reboot is disabled
- **WHEN** an authorized client requests reboot while `features.allow_reboot` is false
- **THEN** the daemon refuses the request without invoking an operating-system command

#### Scenario: Client requests a long delay
- **WHEN** an authorized reboot request exceeds the supported maximum delay
- **THEN** the daemon caps or rejects the delay according to the documented limit before scheduling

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
