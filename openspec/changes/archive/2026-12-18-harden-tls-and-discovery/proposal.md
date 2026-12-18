# Proposal

## Why

The daemon currently trusts only the first certificate in a CA bundle, which can reject otherwise valid clients during CA rotation or when multiple trust anchors are configured. mDNS names based only on the first hostname label can also collide, causing unreliable node identity and selection.

## What Changes

- Load every valid certificate from the configured CA bundle into the daemon's client trust store and fail clearly when no usable trust anchor exists.
- Derive stable, distinct mDNS instance and host names from the full configured hostname while keeping a valid service name and preserving the full hostname in TXT metadata.
- Provide deterministic behavior for existing single-CA configurations and single-label hostnames.
- Document discovery-name compatibility and the operator recovery path for clients that saved legacy instance names.

## Capabilities

### New Capabilities

None; these behaviors extend existing authentication and discovery capabilities.

### Modified Capabilities

- `daemon-authentication`: All configured CA trust anchors are honored for client-certificate verification.
- `node-discovery`: Full hostnames produce collision-resistant mDNS identities without weakening the subsequent mTLS and certificate-pin checks.

## Impact

Daemon TLS configuration, mDNS advertisements, CLI discovery results, and saved node identity/address information are affected. Existing CA certificates remain valid. Multi-label hostnames may produce new advertised names, so clients using persisted legacy names may require rediscovery or profile reconciliation; mDNS remains unauthenticated metadata and never bypasses mTLS. This proposal depends on `establish-security-baselines` for the canonical capability paths.
