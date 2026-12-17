# Design

## Context

The repository already contains the security behavior described by this change, while `openspec/specs/` is empty. The baseline must describe observable behavior verified in code and existing documentation without converting known remediation defects into permanent requirements.

## Goals / Non-Goals

**Goals:**

- Establish durable capability boundaries shared by the four queued remediation changes.
- Distinguish externally visible contracts from implementation details and known defects.
- Make platform limitations and failure behavior explicit.

**Non-Goals:**

- Implement or retroactively redesign historical pull requests.
- Verify Linux-only package operations from macOS.
- Archive the baseline before its requirements are reviewed.

## Decisions

- Use six behavior-oriented capabilities rather than one broad security capability. This lets credential, transport, package, coordination, and discovery changes evolve independently.
- Record this baseline as an OpenSpec change with ADDED requirements. Archiving it will create the main specs; editing the main specs directly would bypass the review lifecycle.
- Describe only behavior supported by current code and existing test/documentation evidence. Known defects such as delete-before-write migration, first-label mDNS collisions, and dry-run lock bypass remain exclusive to their remediation changes.
- Preserve the current non-cancellable package-command behavior in the baseline. Its future acceptance or replacement is decided in `harden-package-manager-operations`.

## Risks / Trade-offs

- Documented behavior could diverge from actual behavior → Require review against current code and tests before archiving, and identify checks that remain platform-limited.
- Simultaneous remediation deltas target capabilities that do not yet exist in main specs → Archive this baseline before applying or archiving dependent remediation changes; do not merge the baseline and remediation deltas.
- Excessive baseline detail could entrench accidental behavior → Specify stable operator/client contracts and leave implementation-specific defects out.

## Migration Plan

1. Review and validate the six capability deltas against the current CLI, daemon, REST, and operational documentation.
2. Archive this documentation-only change to establish main specs.
3. Apply each remediation change against those main specs, independently and in its reviewed order.
4. Roll back by removing the new main specs before archive; no runtime or persisted-state rollback is needed.
