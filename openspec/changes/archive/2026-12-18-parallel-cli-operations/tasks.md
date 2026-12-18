# Tasks

## 1. Parallel orchestration and pin persistence

- [x] 1.1 Add a reusable indexed Rayon execution path that returns one owned outcome per selected node, and verify with delayed mocked work in a small local pool that requests overlap, active work never exceeds the pool size, queued work drains, and collected results retain selection order
- [x] 1.2 Generalize the latest-configuration learned-pin merge for `status`, `version`, and `node`; add unit tests proving multiple learned pins are persisted together in target order, existing pins and unrelated latest-profile changes survive, absent profiles do not create data, and save failures return an explicit unsaved-pins error without replacing the prior configuration
- [x] 1.3 Add concurrent verification regression tests using existing local TLS helpers to prove saved-pin mismatches and untrusted certificates fail independently without receiving a request or changing persisted pins, then run the focused CLI pin and configuration tests

## 2. Parallel version queries

- [x] 2.1 Convert `version` network work to indexed parallel execution with owned outcomes and deterministic rendering after collection; use delayed local HTTP/TLS fixtures to verify reverse-order completion still prints the local CLI entry first and daemon rows in active-profile order
- [x] 2.2 Aggregate version connection, HTTP-status, and response-decoding failures only after all targets finish, retain successful rows, collect learned pins for the shared single-save path, and verify mixed success/failure, all-success, all-pin-failed, and save-failure outcomes with focused CLI tests
- [x] 2.3 Document parallel `version` requests, deterministic output, aggregate failure exits, and unsaved-pin recovery in `cli/README.md`, then verify the documentation matches the implemented behavior without adding new command arguments

## 3. Parallel node operations

- [x] 3.1 Convert full-upgrade, dry-run, and reboot network work to the shared parallel execution pattern while preserving each endpoint, method, and JSON payload; use local request-recording fixtures to verify every reachable selected target receives exactly one intended request and no retries occur
- [x] 3.2 Render node results in selection order and aggregate certificate, connection, HTTP-status, and response-decoding failures after all attempts, retaining successful details and existing all-pin-failed handling; add focused tests for out-of-order completion, partial failure, success, malformed responses, and unchanged `node --list` behavior
- [x] 3.3 Route node-operation learned pins through the shared single-save path and test multiple successful learners, preservation of existing pins, and an unsuccessful result with a clear error when the collected pins cannot be saved
- [x] 3.4 Document that multi-target upgrades, dry-runs, and reboots are dispatched concurrently with bounded workers and results are ordered, including the absence of rollback after a later failure; verify the CLI README accurately describes failure exits and unchanged daemon-side exclusion

## 4. Integration verification

- [x] 4.1 Run `cargo fmt --check` and the complete `cargo test` suite from `cli/`, including the concurrency, output-ordering, request-contract, failure-aggregation, and certificate-pin regressions; do not execute live upgrades, reboots, sudo commands, or credential operations, and record any live-node verification left unrun
- [x] 4.2 Run `openspec validate "parallel-cli-operations" --strict` and `git diff --check`, then confirm no REST models, daemon behavior, CLI argument definitions, or configuration schema changed unexpectedly
