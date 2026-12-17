# Tasks

## 1. Complete CA trust bundles

- [ ] 1.1 Verify the archived `daemon-authentication` and `node-discovery` baselines exist, then load every CA PEM entry into the client verifier with explicit empty/invalid-bundle failures and single-CA regression coverage
- [ ] 1.2 Add integration tests using two generated CAs and allowed clients signed by each, verify both complete mTLS authorization and fail-closed startup for unusable bundles, and update daemon TLS configuration documentation with multi-CA/rollover behavior

## 2. Full-hostname discovery identity

- [ ] 2.1 Centralize readable full-hostname instance/local-host derivation and add daemon tests for single-label compatibility, trailing root dots, multiple labels, and two hosts sharing the first label
- [ ] 2.2 Add CLI profile-reconciliation tests proving a changed instance with unchanged full `id` does not duplicate a node or clear its pin, while an ambiguous legacy name/address combination requires explicit operator correction
- [ ] 2.3 Update `ARCHITECTURE.md`, daemon/CLI discovery documentation, and `AGENTS.md` mDNS naming guidance; verify examples consistently show `brewmbled-{full-hostname-with-hyphens}` and unchanged service/TXT constants

## 3. Contract and live verification

- [ ] 3.1 Run `cargo fmt --check` and complete `cargo test` independently from `daemon/`, `cli/`, and `rest/` to verify both components and their shared discovery contract
- [ ] 3.2 On isolated explicitly approved nodes, smoke-test a CA-rollover bundle and two live mDNS advertisers sharing a first label, record rediscovery/profile compatibility results, and distinguish any unrun network checks from automated certificate/name tests
- [ ] 3.3 Run `openspec validate "harden-tls-and-discovery" --strict` after the baseline is archived and run `git diff --check`
