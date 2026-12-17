# Design

## Context

See proposal.md - Why. Upgrade handles are stored and drained through `if let Ok` mutex access, so poison silently disables lifecycle management. Homebrew availability currently checks only process spawn success. The supported non-root Homebrew rule belongs to macOS; unrelated Unix package-manager discovery must not inherit that restriction.

## Goals / Non-Goals

**Goals:**

- Preserve upgrade-task ownership and existing bounded shutdown semantics after mutex poisoning.
- Make Homebrew availability reflect actual command success and supported privileges with deterministic unit tests.
- Keep diagnostics free of credential/package output and preserve current public interfaces.

**Non-Goals:**

- Change upgrade/reboot coordination, subprocess cancellation, or Linux APT availability.
- Add an interactive privilege prompt or attempt Homebrew operations as root.
- Force a live upgrade, reboot, or real-keychain operation during testing.

## Decisions

- Centralize upgrade-handle locking in small registration/shutdown helpers that recover with `PoisonError::into_inner` and log a warning once at each recovery point. Retain the existing 30-second shutdown wait followed by abort; only remove silent lock-loss behavior.
- On macOS, reject effective UID 0 before probing Homebrew, log the supported non-root requirement, and then require a successful `brew --version` exit status. On other platforms, retain ordinary Homebrew detection without the macOS UID rule.
- Use the platform's effective-UID API through a narrowly scoped macOS-only dependency/wrapper. Execute no extra `id` command; isolate UID evaluation behind a testable predicate using synthetic UIDs and mocked command results. Prefer direct status inspection over inferring root from locale-dependent Homebrew error text.
- Preserve cached package-manager availability decided at startup; this change does not introduce continuous privilege/package-manager rediscovery.

## Risks / Trade-offs

- An existing root-hosted macOS daemon will start reporting package-manager unavailability → Document the operational migration to a supported non-root service account; do not silently weaken the check.
- Generic unwrap-based poison recovery could hide a real defect elsewhere → Limit recovery to the two upgrade-handle paths, emit warnings, and add tests proving the task is retained rather than treating poison as normal operation.
- Forked/version-probe behavior may differ across Homebrew installations → Mock exit status in unit tests and report any unrun real Homebrew smoke test separately from macOS-independent coverage.

## Migration Plan

1. Add poison-recovery tests/helpers and then apply them to task registration and shutdown.
2. Add UID/status availability tests, then enable the production macOS checks and document non-root operation.
3. Operators currently running as root must move the daemon to a non-root service account and verify Homebrew access as that account before package endpoints become available again.
4. Roll back by restoring the previous daemon; no configuration, API, credential, or package-state migration is required.
