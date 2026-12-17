# Credential Management Specification

## Purpose

Defines how the CLI protects cluster credentials, migrates legacy keyring entries, and transfers profiles and credentials between installations.

## Requirements

### Requirement: Cluster credentials use protected local storage
The CLI SHALL keep the cluster CA certificate/key and client certificate/key in the OS keyring and use the supported platform keychain API for each platform.

#### Scenario: Certificate material is required
- **WHEN** the CLI initializes a CA, issues a client certificate, or connects to a daemon
- **THEN** it reads the required values from protected credential storage rather than plaintext profile configuration

#### Scenario: Required credential is missing
- **WHEN** an operation needs a credential that is unavailable or unreadable
- **THEN** the operation fails with a remediation message instead of attempting an unauthenticated connection

### Requirement: Legacy migration reports each account outcome
The CLI SHALL report migrated, already-present, conflict, not-found, or failed outcomes for each legacy credential account. Legacy credential detection is implemented only on macOS; on other platforms every account is reported as not found. Dry-run SHALL leave both stores unchanged.

#### Scenario: Conflicting current and legacy values
- **WHEN** migration finds different current and legacy values for an account
- **THEN** it reports a conflict and preserves both values

#### Scenario: Migration is a dry-run
- **WHEN** a user requests migration with dry-run enabled
- **THEN** the CLI reports prospective outcomes without writing or deleting credentials

### Requirement: Portable exports are encrypted and validated
CLI exports SHALL contain profiles, node pins, and all global credentials in a passphrase-encrypted versioned file, and imports SHALL validate its structure and certificate relationships before changing local state.

#### Scenario: Invalid or wrongly encrypted export
- **WHEN** import cannot decrypt the export or validation finds an unsupported format, mismatched key pair, invalid CA, or incorrect certificate signature
- **THEN** import fails without replacing local configuration or credentials

#### Scenario: Valid non-dry-run import
- **WHEN** import validates an export and the user confirms replacement
- **THEN** imported profiles, pins, and credentials replace corresponding local state rather than merge with it

### Requirement: Secret-bearing files have restricted permissions
The CLI SHALL restrict newly written exported private keys and encrypted export files to owner read/write access on Unix, including pre-existing files before truncation.

#### Scenario: Existing output has broad permissions
- **WHEN** an authorized overwrite targets an existing secret-bearing file
- **THEN** the CLI applies owner-only permissions before exposing new secret contents
