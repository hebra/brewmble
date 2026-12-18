# Daemon Authentication Specification

## Purpose

Defines how managed nodes authenticate and authorize remote clients using cluster-issued certificates, explicit allow-lists, and route roles.

## Requirements

### Requirement: Mutual TLS authenticates every client
The daemon SHALL require a currently valid client certificate signed by the configured cluster CA before accepting an HTTP request.

#### Scenario: Client certificate is absent or untrusted
- **WHEN** a client connects without a certificate or with a certificate outside the configured trust chain
- **THEN** the TLS handshake fails before the request reaches an API handler

#### Scenario: Trusted client connects
- **WHEN** a client presents a valid certificate signed by the configured cluster CA
- **THEN** the daemon evaluates its fingerprint and role for the requested route

### Requirement: Client allow-list fails closed
The daemon SHALL reject clients not present in `tls.allowed_clients`; an unset or empty list SHALL reject every client, and only `"*"` SHALL allow every CA-signed client with a warning.

#### Scenario: Allow-list is unset or empty
- **WHEN** a CA-signed client requests an endpoint while the allow-list is unset or empty
- **THEN** the daemon denies the request even when the certificate role would otherwise permit it

#### Scenario: Allow-list reload fails
- **WHEN** a SIGHUP reload cannot load or validate the new configuration
- **THEN** the daemon keeps the previous allow-list and logs an error

#### Scenario: Wildcard access is enabled
- **WHEN** the configuration explicitly sets `tls.allowed_clients: "*"`
- **THEN** the daemon admits any CA-signed certificate subject to route authorization and logs a warning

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

### Requirement: Certificate roles restrict operations
The daemon SHALL require `read` for health/status and `operator` for upgrade/reboot. A missing or invalid role SHALL be treated as `read`.

#### Scenario: Read-only client requests control operation
- **WHEN** an allowed certificate with an absent, invalid, or `read` role requests upgrade or reboot
- **THEN** the daemon returns an authorization error without performing the operation

#### Scenario: Operator client requests control operation
- **WHEN** an allowed certificate with the `operator` role requests upgrade or reboot
- **THEN** the daemon authorizes the request for subsequent validation and execution
