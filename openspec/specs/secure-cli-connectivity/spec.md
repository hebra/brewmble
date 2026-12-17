# Secure CLI Connectivity Specification

## Purpose

Defines how the CLI authenticates daemon certificates and pins each managed node before issuing status or control-plane requests.

## Requirements

### Requirement: Certificate pinning is anchored to the cluster CA
The CLI SHALL verify a daemon's certificate chain against the cluster CA during the initial probe and every subsequent HTTPS connection, including when learning a new fingerprint.

#### Scenario: Unpinned daemon has a valid cluster certificate
- **WHEN** the CLI successfully probes an unpinned node with a CA-signed daemon certificate
- **THEN** it records that leaf certificate's SHA-256 fingerprint for subsequent authenticated connections

#### Scenario: Probe certificate is not trusted
- **WHEN** a probe presents a certificate that does not chain to the cluster CA
- **THEN** the CLI fails the probe and does not learn or replace a fingerprint

### Requirement: Saved pins cannot change implicitly
The CLI SHALL compare the presented leaf certificate to the saved per-node fingerprint and reject mismatches unless the operator explicitly requests re-pinning.

#### Scenario: Saved fingerprint does not match
- **WHEN** a daemon presents a CA-signed certificate whose fingerprint differs from the saved pin during an ordinary request
- **THEN** the CLI rejects the connection without sending the control-plane operation or updating the pin

### Requirement: Certificate failures cannot be silently skipped
The CLI SHALL return a failure when connection attempts were made but no target passed certificate verification, and missing global credentials SHALL fail before requests are attempted.

#### Scenario: Every selected target fails verification
- **WHEN** all attempted targets are skipped because of certificate, pin, or credential failures
- **THEN** the command exits unsuccessfully and reports that no target passed verification
