# Upgrade/Reboot Coordination Specification

## Purpose

Defines the daemon's exclusion and lifecycle rules for asynchronous full upgrades and immediate, delayed, or cancelled node reboots.

## Requirements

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
