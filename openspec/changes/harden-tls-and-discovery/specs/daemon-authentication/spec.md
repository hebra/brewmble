# Spec Delta

## ADDED Requirements

### Requirement: Client trust uses the complete CA bundle
The daemon SHALL add every valid certificate in the configured CA PEM bundle to the client trust store and SHALL reject startup when no usable trust anchor can be loaded.

#### Scenario: Bundle contains current and rollover CAs
- **WHEN** the CA bundle contains two valid certificates and a client presents a valid certificate signed by either one
- **THEN** the daemon accepts the certificate chain for fingerprint and role authorization

#### Scenario: Bundle has no usable certificate
- **WHEN** the configured CA PEM contains no certificates or none can be added as trust anchors
- **THEN** daemon startup fails with a clear configuration error instead of silently accepting clients or ignoring the remaining bundle

#### Scenario: Single-CA configuration is unchanged
- **WHEN** the CA bundle contains one valid cluster CA certificate
- **THEN** client verification behaves the same as before the complete-bundle change
