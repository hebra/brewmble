# Design

## Context

See proposal.md for motivation. `run_version` and `run_node` use blocking HTTPS clients sequentially, while `run_status` already shares `PinnedClients` across Rayon workers. Configuration writes use an atomic temporary-file replacement. The existing status-pin helper reloads the latest configuration and fills only nodes whose fingerprints are still absent, preventing a completed command from overwriting a pin learned elsewhere.

The CLI contract and daemon REST models are compatibility boundaries. Certificate learning and configuration persistence are security boundaries; worker code must not mutate shared configuration or weaken verification.

## Goals / Non-Goals

**Goals:**
- Introduce one reusable, testable parallel pattern for blocking per-node work.
- Separate network execution from deterministic rendering and configuration persistence.
- Make target and persistence failures observable without enabling retries.
- Reuse the existing credential-loading, verification, and atomic-save behavior.

**Non-Goals:**
- Change `status`, discovery, daemon APIs, or daemon-side operation coordination.
- Add concurrency flags, profile syntax, retry policy, or asynchronous CLI networking.
- Refactor unrelated CLI commands or configuration migration.
- Execute real package upgrades or reboots in automated verification.

## Decisions

### Execute indexed target work with Rayon
Use an indexed parallel iterator over the resolved `Vec<NodeConfig>` and collect one owned result per target. The Rayon pool supplies bounded concurrency, and indexed collection preserves selection order. A single-target operation naturally uses one work item.

A thread per node was rejected because fleet size would control resource use. An async rewrite was rejected because the CLI otherwise uses blocking Reqwest and the change does not warrant a second networking model. Sharing `PinnedClients` follows the existing `status` pattern; its atomics already track attempted and successful verification across threads.

### Return owned per-node outcomes from workers
Extract the version query and node-request bodies into focused operations that return structured outcomes containing the rendered fields, a failure flag, and an optional learned fingerprint. Keep the existing URL resolution, endpoints, JSON bodies, and response field handling inside those operations. Do not write output or configuration from workers.

A shared output formatter was rejected because version rows and upgrade/reboot reports have different shapes. Only orchestration and failure/pin metadata need a common pattern. `node --list` returns before constructing clients or workers.

### Render and aggregate after collection
Render the collected outcomes in vector order so response timing cannot scramble rows or multi-line details. Preserve the local CLI version header and existing table layouts. Mark non-success HTTP statuses and malformed responses as target failures; preserve the existing display text where practical. Do not retry either successful or failed requests.

After rendering, retain the existing all-pin-verification failure from `PinnedClients::finish()`. Otherwise, return a command error when any outcome failed, but only after all workers and result output are complete. This avoids changing the useful per-node errors into one early failure.

### Reuse one latest-configuration pin merge for all commands
Generalize the status-pin persistence helper for `status`, `version`, and `node`: pass learned pins in target order, reload the latest configuration once, match nodes by active-profile name and address, and fill only absent fingerprints. Save once only when at least one fingerprint was actually added.

Reusing the stale in-memory configuration was rejected because it could overwrite unrelated changes made while requests were running. Locking configuration inside every worker was rejected because it would interleave output and persistence with network timing. Empty or unwritable save outcomes retain the atomic writer's error path; adding an error message that explicitly identifies unsaved learned pins provides the recovery signal required by the specification.

### Test orchestration separately from live node behavior
Use local temporary directories, delayed local HTTPS test servers, and injected small Rayon pools where deterministic concurrency limits are needed. Existing TLS helpers can prove that mismatched or untrusted certificates never receive operation requests; plain mocked operations can cover ordering, failure aggregation, and exact request-count logic without real package-manager or reboot activity.

## Risks / Trade-offs

- [Concurrent upgrades or reboots reach several nodes together] → This is the requested CLI behavior; preserve explicit target selection, existing payloads, and each daemon's own exclusion rules, and document the change clearly.
- [Rayon can be configured with one worker] → Preserve bounded execution and deterministic behavior; throughput scales with the available pool rather than forcing extra threads per node.
- [A delayed endpoint still delays final output because results are ordered] → Concurrent requests reduce total wait, and buffering avoids nondeterministic interleaved output; no streaming output is introduced.
- [A configuration save fails after remote operations finish] → Remote actions cannot be rolled back safely; report unsaved pins and preserve prior persisted configuration so a retry can re-learn them.
- [More nuanced aggregate failures could hide the existing all-pin-failed diagnostic] → Check `PinnedClients::finish()` before returning the generic partial-failure error while retaining all per-node output.

## Migration Plan

No persisted-data or configuration migration is required. Deploy the CLI as a normal replacement; existing profiles, pins, certificates, and daemon versions remain compatible. Roll back to the previous CLI binary to restore sequential behavior without migration or daemon changes. Operators should use the existing request timeout and worker-pool settings if they need to limit command duration or concurrency.
