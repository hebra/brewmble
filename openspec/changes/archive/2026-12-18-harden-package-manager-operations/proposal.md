# Proposal

## Why

Package-manager operations still permit interval arithmetic failures, inaccurate APT update reporting, dry-run/package-operation races, and ambiguous timeout behavior. These defects can produce incorrect operator decisions or concurrent privileged package-manager activity.

## What Changes

- Reject update intervals that cannot be represented safely and consistently across APT and Homebrew, with a configuration validation error and no daemon panic.
- Report only actual package upgrades from APT simulation output, excluding new installations and removals.
- Apply upgrade/reboot mutual-exclusion checks to dry-run requests without marking a dry-run as an active full upgrade.
- Define and implement a consistent timeout and concurrent-refresh policy for APT and Homebrew, including whether privileged processes are cancellable and what happens after client disconnects.
- Preserve valid configuration files, endpoint paths and response models, background `/status` behavior, and non-interactive sudo command constraints.

## Capabilities

### New Capabilities

None; package execution and coordination already have baseline capabilities.

### Modified Capabilities

- `package-manager-operations`: Interval validation, APT result parsing, refresh concurrency, and command timeout behavior are hardened consistently across supported backends.
- `upgrade-reboot-coordination`: Dry-run requests observe reboot and active-upgrade exclusion and return a conflict/locked response instead of overlapping conflicting activity.

## Impact

The daemon's APT/Homebrew behavior and YAML configuration validation are affected, with REST responses changed only for requests rejected by the strengthened coordination rules. Existing valid clients require no migration. Operators with extreme interval values may need to correct rejected configuration; package-manager failures remain recoverable through later checks. Linux/APT and macOS/Homebrew verification must be reported separately. This proposal depends on `establish-security-baselines` for the canonical capability paths.
