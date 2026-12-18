# Proposal

## Why

Multi-target `brewmble node` and `brewmble version` commands currently wait for each node before contacting the next, so one slow or unreachable node delays the entire fleet operation. Parallel execution will reduce fleet-wide latency while preserving the CLI's security, output, and operational contracts.

## What Changes

- Execute `brewmble version` requests and multi-target `brewmble node` upgrade, dry-run, and reboot requests concurrently with bounded concurrency.
- Keep output deterministic by rendering results in target-selection order rather than network completion order.
- Attempt every selected node, isolate connection and request failures to the affected result, and return an unsuccessful command result after all work finishes if any target fails.
- Collect newly learned certificate fingerprints from workers and persist them through a serialized configuration update without concurrent writes or implicit replacement of existing pins.
- Preserve existing command arguments, request payloads, REST routes, mTLS verification, daemon-side upgrade/reboot coordination, and local `node --list` behavior.
- Document the parallel behavior, result ordering, failure reporting, and configuration-save failure recovery.

## Capabilities

### New Capabilities

- `cli-fleet-operations`: Defines bounded parallel execution, deterministic result reporting, failure aggregation, and certificate-pin persistence for CLI operations across selected nodes.

### Modified Capabilities

None.

## Impact

The CLI's multi-node request orchestration and result rendering are affected, along with its tests and user documentation. The existing Rayon dependency can provide bounded workers; no new runtime component is required.

The REST crate, daemon behavior, discovery metadata, and configuration schema remain unchanged. Existing profiles and pins require no migration. Concurrent workers must retain CA verification and saved-pin enforcement, and only newly learned pins may be staged for persistence. If the final configuration update fails, the command must report that pins were not saved so the operator can correct the configuration problem and retry without losing previously persisted state.
