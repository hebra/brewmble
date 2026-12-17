# Proposal

## Why

Brewmble has shipped several security boundaries without corresponding OpenSpec capability specifications. Establishing the current contracts gives future changes a reviewed behavioral baseline and avoids treating the historical remediation plan as the source of truth.

## What Changes

- Document the daemon's current mTLS authentication, certificate allow-list, and role authorization behavior, including fail-closed configuration reloads.
- Document CLI credential storage, migration reporting, encrypted export/import, and CA-authenticated certificate-pinning behavior.
- Document current APT and Homebrew operations, background update checks, subprocess timeout limitations, and supported-platform behavior.
- Document upgrade/reboot coordination and mDNS discovery contracts already exposed to operators and clients.
- Make no runtime behavior, API, configuration, or persisted-data changes.

## Capabilities

### New Capabilities

- `daemon-authentication`: Mutual TLS, client certificate authorization, and live allow-list reload behavior.
- `credential-management`: Cluster/client credentials, legacy migration, and encrypted CLI export/import.
- `secure-cli-connectivity`: CA validation and per-node certificate fingerprint pinning for control-plane requests.
- `package-manager-operations`: APT/Homebrew execution, update reporting, cache refresh, and platform limitations.
- `upgrade-reboot-coordination`: Mutual exclusion, asynchronous upgrades, and safe reboot scheduling/cancellation.
- `node-discovery`: Daemon mDNS advertisement and CLI discovery metadata.

### Modified Capabilities

None; this change establishes the initial current-state specifications.

## Impact

This affects OpenSpec documentation only. Existing CLI, daemon, REST, keyring, configuration, and discovery behavior remains unchanged. The baseline records current recovery and compatibility behavior; known defects are left for separate remediation changes rather than being promoted into desired contracts.
