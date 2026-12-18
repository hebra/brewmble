# cli-fleet-operations Specification

## Purpose

Defines how the CLI executes version queries and node operations across a selected fleet while preserving deterministic output, isolated failures, and certificate-pin security.

## Requirements

### Requirement: Multi-node requests execute with bounded concurrency
The CLI SHALL execute `version` and multi-target `node` upgrade, dry-run, and reboot requests concurrently using a bounded number of workers rather than waiting for each target before starting the next.

#### Scenario: Several selected nodes respond slowly
- **WHEN** a multi-target operation selects more nodes than available workers, the worker limit is greater than one, and each selected node delays its response
- **THEN** multiple requests are in flight concurrently, at most the worker limit are active, and queued targets run as workers become available

#### Scenario: Node list is requested
- **WHEN** the operator runs `node --list`
- **THEN** the CLI lists selected nodes without making remote requests or changing its existing output

### Requirement: Node operations retain their request contracts
The CLI SHALL preserve the existing endpoint, method, and request payload for each selected node and SHALL NOT add retries or duplicate an operation when requests complete out of order.

#### Scenario: Parallel dry-run upgrades are requested
- **WHEN** the operator requests a dry-run upgrade for multiple nodes
- **THEN** each reachable selected node receives exactly one existing dry-run upgrade request with no real-upgrade request

#### Scenario: Parallel reboots are requested
- **WHEN** the operator requests a reboot for multiple nodes
- **THEN** each reachable selected node receives exactly one existing reboot request with the existing default reboot payload

### Requirement: Results are rendered in target-selection order
The CLI SHALL collect per-node results and render normal command output in the original target-selection order, independently of request completion order, with exactly one result for each selected node.

#### Scenario: Later targets complete first
- **WHEN** selected nodes complete their operations in an order different from their selection order
- **THEN** their result rows and associated response details appear in selection order

#### Scenario: Daemon versions complete out of order
- **WHEN** `version` receives daemon responses out of order
- **THEN** the local CLI version remains the first entry and daemon version rows follow active-profile node order

### Requirement: Target failures are isolated and aggregated
The CLI SHALL attempt every selected target, retain successful results when other targets fail, and return an unsuccessful command result after outstanding work finishes if any target has a certificate, connection, HTTP-status, or response-decoding failure.

#### Scenario: One node fails among successful nodes
- **WHEN** at least one selected node fails and another succeeds
- **THEN** the CLI attempts all selected nodes, reports both successful and failed outcomes, and exits unsuccessfully only after all attempts finish

#### Scenario: Every selected node succeeds
- **WHEN** all selected nodes pass verification and return valid successful responses
- **THEN** the CLI reports the results and exits successfully

### Requirement: Concurrent certificate learning preserves pin integrity
The CLI SHALL apply existing cluster-CA and saved-fingerprint verification independently to every worker and SHALL NOT send an operation request or modify a saved pin when verification fails.

#### Scenario: A saved fingerprint does not match
- **WHEN** one selected node presents a CA-signed certificate whose fingerprint differs from its saved pin
- **THEN** that node fails without receiving the requested operation, its saved pin remains unchanged, and other selected nodes are still attempted

### Requirement: Learned pins are persisted without concurrent writes
The CLI SHALL collect newly learned fingerprints, apply them to their corresponding profile nodes after workers finish, and persist all collected pins through one serialized configuration update while leaving existing pins unchanged.

#### Scenario: Multiple unpinned nodes are contacted concurrently
- **WHEN** more than one selected node learns a valid new fingerprint during the same command
- **THEN** every learned fingerprint is recorded for the correct node and the configuration is saved once after collection

#### Scenario: The collected pins cannot be saved
- **WHEN** the serialized configuration update fails after workers finish
- **THEN** the command exits unsuccessfully, reports that learned pins were not persisted, and preserves the previously persisted configuration

#### Scenario: A new certificate is not trusted
- **WHEN** an unpinned node presents a certificate that does not chain to the cluster CA
- **THEN** no fingerprint is collected or persisted for that node and no operation request is sent to it
