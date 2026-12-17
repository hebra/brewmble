# Proposal

## Why

Daemon shutdown and upgrade tracking can silently stop working when their mutex is poisoned, obscuring task lifecycle failures. Homebrew availability also treats any spawned process as usable even when it exits unsuccessfully, including the unsupported root execution case.

## What Changes

- Recover upgrade-task tracking and shutdown cleanup from a poisoned mutex instead of silently dropping the task handle, with an appropriate diagnostic.
- Consider Homebrew available only when its version probe executes successfully and the daemon is not running as root on macOS.
- Preserve current reboot behavior and ensure an unavailable package manager produces the documented precondition failure rather than a misleading success path.
- Keep changes internal and compatible with existing API models and supported non-root Homebrew installations.

## Capabilities

### New Capabilities

None; these behaviors belong to package operations and upgrade coordination.

### Modified Capabilities

- `package-manager-operations`: Homebrew availability reflects executable exit status and supported execution privileges.
- `upgrade-reboot-coordination`: Upgrade-task lifecycle tracking remains available for graceful shutdown after a mutex-poisoning event.

## Impact

The daemon on macOS and graceful daemon shutdown are affected. Root-hosted Homebrew daemons will become unavailable by design and must move to a supported non-root service account; no credential or package migration is required. Linux APT behavior remains unchanged except for shared lifecycle diagnostics where applicable. This proposal depends on `establish-security-baselines` for the canonical capability paths.
