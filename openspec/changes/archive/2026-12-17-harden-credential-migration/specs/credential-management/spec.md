# Spec Delta

## ADDED Requirements

### Requirement: Migration writes before deleting legacy credentials
The CLI SHALL successfully store a replacement credential before attempting to delete its legacy source, and SHALL retain a usable copy after every failed migration step.

#### Scenario: Replacement storage fails
- **WHEN** a legacy credential exists and writing its replacement fails
- **THEN** migration reports failure and leaves the legacy credential available for retry or manual recovery

#### Scenario: Replacement succeeds but legacy deletion fails
- **WHEN** the replacement credential is stored successfully but deleting the legacy source fails
- **THEN** migration reports successful migration with a deletion warning and preserves both identical copies

### Requirement: Legacy decoding preserves plain credential text
The CLI SHALL decode a legacy hex representation only when it round-trips and produces a credential valid for the account being migrated; other stored text SHALL remain unchanged.

#### Scenario: Plain text happens to contain hexadecimal characters
- **WHEN** a legacy value matches the hex shape but its decoded bytes are not a valid credential for that account
- **THEN** migration uses the original text without hex-decoding it

#### Scenario: Recognized legacy encoding contains a credential
- **WHEN** a legacy hex value round-trips to a valid credential for its account
- **THEN** migration recovers the decoded credential before storing it

## MODIFIED Requirements

### Requirement: Legacy migration reports each account outcome
The CLI SHALL report migrated, already-present, conflict, not-found, or failed outcomes for each legacy credential account, and dry-run SHALL leave both stores unchanged. A stored replacement whose legacy source cannot be deleted SHALL remain a successful migration with a warning, not a failed migration.

#### Scenario: Conflicting current and legacy values
- **WHEN** migration finds different current and legacy values for an account
- **THEN** it reports a conflict and preserves both values

#### Scenario: Migration is a dry-run
- **WHEN** a user requests migration with dry-run enabled
- **THEN** the CLI reports prospective outcomes without writing or deleting credentials

#### Scenario: Legacy deletion requires later cleanup
- **WHEN** a replacement is available but legacy deletion fails
- **THEN** the account remains migration-ready and the CLI warns that a duplicate legacy value remains
