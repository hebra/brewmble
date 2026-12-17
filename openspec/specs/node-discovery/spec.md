# Node Discovery Specification

## Purpose

Defines the mDNS service identity and metadata that managed nodes advertise and the CLI uses to discover connection candidates.

## Requirements

### Requirement: Daemons advertise the shared Brewmble service contract
Enabled daemons SHALL register `_brewmble._tcp.local.` with `id` set to the configured hostname and `tls=mtls`, using the bound HTTPS port.

#### Scenario: Automatic port selection succeeds
- **WHEN** the daemon automatically selects a port and enables mDNS
- **THEN** the advertisement contains the port held by the HTTPS listener rather than a discarded probe port

### Requirement: mDNS instance names identify configured hosts
The daemon SHALL derive its instance name as `brewmbled-{first-label}` and its local host name from the first DNS label of the configured hostname.

#### Scenario: Configured hostname contains multiple labels
- **WHEN** the configured hostname is `node.example.test`
- **THEN** the daemon advertises instance `brewmbled-node` while preserving `node.example.test` in the `id` TXT property

### Requirement: Discovery data is not an authentication boundary
The CLI SHALL treat discovered names, addresses, ports, and TXT values as untrusted connection metadata and SHALL authenticate nodes through mTLS and certificate pinning.

#### Scenario: Discovery returns terminal-control characters
- **WHEN** discovered metadata contains ANSI or control characters that would be displayed
- **THEN** the CLI sanitizes it before output

#### Scenario: Discovery returns duplicate services
- **WHEN** multiple browse results describe the same full service name
- **THEN** the CLI processes one logical discovery result rather than duplicate targets
