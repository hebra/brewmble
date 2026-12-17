# Design

## Context

See proposal.md - Why. APT already has detached watch-channel single-flight behavior, while Homebrew does not. Real upgrade admission uses an atomic flag and reboot mutex, but dry-run returns before either check. Package constructors accept raw intervals, and central background scheduling alone cannot protect their cache arithmetic.

## Goals / Non-Goals

**Goals:**

- Validate intervals before backend construction and use one safe conversion.
- Prevent overlapping control-plane package operations without misreporting dry-run as a full upgrade.
- Give both backends equivalent detached refresh behavior while preserving existing command execution.

**Non-Goals:**

- Guarantee cancellation of privileged package-manager processes.
- Add a new REST field, endpoint, or public package-manager command.
- Serialize independent nodes or replace APT/Homebrew locking provided by the host.

## Decisions

- Define a single maximum interval of 525600 minutes (one year), validate it with the existing minimum, and construct cache durations through a shared checked conversion. This is a deliberate operational bound, not merely an architecture-dependent integer limit; ordinary existing configurations remain compatible.
- Parse APT `Inst` records only when the old installed version is present in brackets. Keep parsing line-oriented and add realistic mixed fixtures instead of switching to `apt list`, which would change the command and sudoers contract.
- Extract the existing APT detached single-flight mechanics into a small shared package-manager helper used by APT and Homebrew. Continue using blocking command runners inside Tokio blocking tasks; share results through a channel and record refresh time only after successful metadata updates.
- **Accept non-cancellable subprocesses as the timeout policy.** An HTTP timeout affects the caller, not the child; detached checks finish for later consumers. Migrating to `tokio::process::Command` with `kill_on_drop(true)` was considered but rejected because killing/signal propagation across an unprivileged daemon, sudo, apt/dpkg, and Homebrew children is not reliable and could interrupt a real upgrade mid-transaction.
- Add a shared async package-operation guard for control-plane dry-runs, real upgrades, and scheduled reboot execution. Use non-blocking acquisition at admission: real upgrades still set `is_upgrading`, dry-runs do not, and conflicts return the existing locked response. Transfer the accepted real-upgrade guard into its spawned task; hold a dry-run guard only for its request.
- Check pending reboot state before acquiring the operation guard and keep that admission order consistent to avoid lock inversion. A scheduled reboot that cannot acquire the guard at expiry skips and returns to idle, matching existing active-upgrade behavior. Background status refreshes remain outside this control-plane guard and rely on backend single-flight behavior.

## Risks / Trade-offs

- Accepted requests can outlive their callers and continue privileged work → Preserve documented timeout behavior; only reject real upgrades/dry-runs/reboots through explicit coordination and never report client timeout as process failure.
- A one-year upper bound rejects previously accepted extreme values → Emit a configuration validation error explaining the allowed range and require a smaller interval rather than silently clamping it.
- The operation guard changes timing and conflict paths → Use deterministic gated tests for dry-run versus real-upgrade/reboot races, holding each guard across the exact operation lifetime.
- Sharing refresh machinery could regress APT behavior → Keep the existing APT concurrency tests as acceptance tests and add equivalent Homebrew tests before removing duplication.

## Migration Plan

1. Introduce validation and shared helpers with backend unit tests, retaining current command arguments and response models.
2. Enable the operation guard, then update daemon configuration and timeout/concurrency documentation.
3. Existing configurations within one year require no changes; operators with invalid extreme values must lower the configured interval before restart.
4. Roll back by reverting the daemon build. No API schema or persisted-state migration is involved; any already-running subprocess follows the host package manager's own recovery semantics.
