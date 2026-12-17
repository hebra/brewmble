# Design

## Context

See proposal.md - Why. TLS setup already parses all PEM certificates but discards every entry except the first. mDNS naming has separate instance/host-name paths that both truncate at the first dot. CLI profiles store the full `id` TXT hostname and reconcile discovered nodes by that name before address.

## Goals / Non-Goals

**Goals:**

- Preserve every configured trust anchor through CA rollover.
- Produce deterministic names from complete hostnames and cover the compatibility path in both daemon and CLI tests.
- Keep the existing service type, TXT fields, and TLS trust/pin behavior.

**Non-Goals:**

- Authenticate mDNS itself or treat its metadata as proof of node identity.
- Introduce new CA bundle syntax, profile schema fields, or REST constants.
- Change single-label hostnames or daemon endpoint addresses independently of discovery results.

## Decisions

- Iterate through the complete parsed CA certificate list and add each certificate to the client root store. Fail before starting the server when parsing/addition fails or the list is empty; never continue with a partially loaded bundle.
- Centralize derivation of the mDNS instance and local host name. Trim only the already-supported trailing root dot, replace remaining DNS label separators with hyphens, and preserve the original complete hostname in `id`. Single-label input naturally retains the legacy instance format.
- Prefer readable full-hostname names over a hash suffix. They remain recognizable to operators and distinguish names that differ after the first label; a hash was considered unnecessarily opaque for the compatibility risk addressed here.
- Continue CLI reconciliation by the full `id` TXT property, then address. Add coverage for renaming the advertised instance without changing `id`; if an old profile contains only a legacy first-label name and a different address, require an explicit profile update rather than guessing that two nodes are identical.
- Preserve certificate pins unless existing address-change rules already require re-pinning. A changed mDNS instance alone is not certificate evidence and must neither clear nor replace a pin by itself.

## Risks / Trade-offs

- Normalizing dots to hyphens can make different unusual hostnames produce the same name → Keep full hostname `id` as the profile key and do not claim cryptographic uniqueness; operators must still resolve any residual mDNS naming conflicts through configuration.
- Existing users may select nodes differently after advertisement changes → Preserve `id`, document rediscovery/profile recovery, and keep single-label behavior unchanged.
- A mixed valid/invalid CA bundle fails startup rather than partially working → This is intentional fail-closed behavior; the startup error identifies the invalid bundle and requires correcting it.
- Network verification can collide with real services → Use unit/integration tests for naming and TLS and restrict live mDNS verification to isolated, explicitly approved nodes.

## Migration Plan

1. Deploy TLS bundle loading without changing existing single-CA files.
2. Deploy full-hostname advertisements, update daemon/CLI discovery documentation, and rediscover affected nodes.
3. Review profiles with custom legacy first-label names and update only entries that cannot be reconciled by full `id` or address.
4. Roll back by restoring the previous daemon/CLI builds and rediscovering. No certificate, keyring, API, or profile-format migration is necessary.
