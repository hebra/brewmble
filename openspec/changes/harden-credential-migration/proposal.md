# Proposal

## Why

Legacy credential migration currently deletes the source credential before confirming that the replacement was stored, so a failed write can cause unrecoverable loss. Legacy hex detection also remains heuristic and can transform a valid plaintext credential during migration.

## What Changes

- Require successful replacement-credential storage before deleting the legacy credential.
- Preserve both copies with an explicit warning/report outcome if legacy deletion fails after a successful write.
- Make legacy encoding detection unambiguous without silently changing plaintext credentials, while retaining recovery for existing encodings.
- Preserve existing migration statuses, command-line compatibility, dry-run behavior, conflict handling, and unrelated keyring contents.

## Capabilities

### New Capabilities

None; the behavior belongs to the baseline credential-management capability.

### Modified Capabilities

- `credential-management`: Legacy migration becomes loss-safe and legacy values are decoded without ambiguous plaintext conversion.

## Impact

The CLI and OS keyrings are affected. Existing stored credentials and migration recovery behavior are compatibility boundaries: users must retain a usable source credential after every failed migration and must not need to recreate CA/client material. No REST or daemon API changes are expected. This proposal depends on `establish-security-baselines` for the canonical capability path.
