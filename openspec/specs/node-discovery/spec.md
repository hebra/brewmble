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
The daemon SHALL derive stable mDNS instance and local host names from the complete configured hostname, replacing DNS label separators with hyphens; the legacy first-label form SHALL remain unchanged for single-label hostnames.

#### Scenario: Configured hostname contains multiple labels
- **WHEN** the configured hostname is `node.example.test`
- **THEN** the daemon advertises instance `brewmbled-node-example-test` while preserving `node.example.test` in the `id` TXT property

#### Scenario: Hosts share only the first DNS label
- **WHEN** two daemons use hostnames `node.one.test` and `node.two.test`
- **THEN** they advertise distinct instance names derived from their complete hostnames

#### Scenario: Configured hostname is a single label
- **WHEN** the configured hostname has no DNS label separator
- **THEN** its advertised instance name remains `brewmbled-{hostname}` and existing discovery names continue to work

#### Scenario: Client saved a legacy multi-label discovery name
- **WHEN** an existing profile references the former first-label instance after the daemon starts advertising its full-hostname identity
- **THEN** rediscovery reconciles the node by its full `id` TXT property, or the operator updates the stale profile entry before certificate authentication proceeds

### Requirement: Discovery data is not an authentication boundary
The CLI SHALL treat discovered names, addresses, ports, and TXT values as untrusted connection metadata and SHALL authenticate nodes through mTLS and certificate pinning.

#### Scenario: Discovery returns terminal-control characters
- **WHEN** discovered metadata contains ANSI or control characters that would be displayed
- **THEN** the CLI sanitizes it before output

#### Scenario: Discovery returns duplicate services
- **WHEN** multiple browse results describe the same full service name
- **THEN** the CLI processes one logical discovery result rather than duplicate targets
