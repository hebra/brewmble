# Package Manager Operations Specification

## Purpose

Defines how the daemon discovers updates and performs package operations through APT on Debian-based Linux and Homebrew on macOS.

## Requirements

### Requirement: Status reads use background refresh results
The daemon SHALL refresh update metadata at startup, on the configured interval, and after full upgrades; `GET /status` SHALL return the latest result without invoking the package manager.

#### Scenario: Initial refresh is incomplete
- **WHEN** `/status` is requested before the first background refresh completes
- **THEN** the daemon returns HTTP 200 with `checking` set to true and an empty update list

#### Scenario: Background refresh fails
- **WHEN** the latest background update check fails
- **THEN** `/status` reports the refresh error without starting another privileged operation in the request path

#### Scenario: Full upgrade completes
- **WHEN** a background full upgrade finishes successfully or unsuccessfully
- **THEN** the daemon requests an update-cache refresh outside the status request path

### Requirement: Privileged commands remain non-interactive and constrained
APT operations SHALL use the documented sudo commands and exact full-upgrade arguments, without relying on environment variables stripped by sudo; Homebrew SHALL run as the daemon service user.

#### Scenario: Full APT upgrade is requested
- **WHEN** an actual full upgrade starts on a supported Linux node
- **THEN** the daemon invokes only the documented non-interactive `apt-get dist-upgrade` command and configured cleanup commands

#### Scenario: Package command exits unsuccessfully
- **WHEN** an invoked package-manager command returns a non-success exit status
- **THEN** the operation reports an error and does not record a successful metadata refresh

### Requirement: Timed-out requests do not cancel package activity
The HTTP timeout SHALL return a timeout response without guaranteeing cancellation of the underlying package-manager subprocess. Update checks SHALL run independently of request callers so one abandoned request cannot cancel shared work.

#### Scenario: APT caller times out during refresh
- **WHEN** an APT update-check caller is dropped by the HTTP timeout
- **THEN** the detached check continues and a concurrent or later APT caller joins the same in-flight result

#### Scenario: Timed-out Homebrew operation is running
- **WHEN** an HTTP request waiting on Homebrew exceeds the request timeout
- **THEN** the request returns a timeout while command completion is not guaranteed to stop

#### Scenario: Homebrew callers overlap or time out
- **WHEN** Homebrew update-check callers overlap or their requests are dropped by the HTTP timeout
- **THEN** they share one detached in-flight result and no duplicate Homebrew metadata refresh starts

#### Scenario: A completed check is outlived by its callers
- **WHEN** every caller disappears before a background or requested update check completes
- **THEN** the check records its genuine success or failure for later consumers without treating client cancellation as command failure

### Requirement: Homebrew availability requires a supported execution environment
The daemon SHALL consider Homebrew available only when its version probe exits successfully and the daemon is not running as root on macOS.

#### Scenario: Homebrew version probe exits unsuccessfully
- **WHEN** the Homebrew executable starts but returns a non-success exit status
- **THEN** the daemon marks the package manager unavailable and package requests fail with HTTP 412

#### Scenario: macOS daemon runs as root
- **WHEN** the daemon is running as UID 0 even if Homebrew can be found and executed
- **THEN** it marks Homebrew unavailable and directs operators to run the daemon under a supported non-root account

#### Scenario: Supported non-root Homebrew is installed
- **WHEN** a non-root macOS daemon successfully executes Homebrew's version probe with a success exit status
- **THEN** existing package-manager behavior remains available

### Requirement: Unsupported package operations fail explicitly
The daemon SHALL return HTTP 412 for status or package upgrades when no supported package manager is available on the host.

#### Scenario: Node has no usable package manager
- **WHEN** a client requests status or a full upgrade on a node without a supported package manager
- **THEN** the daemon returns HTTP 412 and does not claim that an operation started

### Requirement: Update intervals have a validated safe range
The daemon SHALL accept `package_manager.update_interval_mins` only from 1 through 525600 minutes (one year) and use the same interval conversion for APT, Homebrew, and background scheduling.

#### Scenario: Interval exceeds the supported maximum
- **WHEN** configuration loading or validation encounters an interval of zero or greater than 525600
- **THEN** it reports a configuration error before package operations begin and does not panic or wrap the interval arithmetic

#### Scenario: Existing ordinary interval remains configured
- **WHEN** configuration specifies an interval within the supported range
- **THEN** all package backends and the background scheduler apply the same minutes-to-seconds conversion

### Requirement: APT simulation reports upgrades only
The daemon SHALL include only simulated APT entries that replace an installed package version in the available-update list, excluding new installations, removals, and other simulation lines.

#### Scenario: Simulation mixes upgrades and new installations
- **WHEN** APT output contains an upgrade entry with an old-version bracket and a new-install entry without one
- **THEN** the daemon reports only the package with the old-version bracket

#### Scenario: Simulation contains removals or unrelated output
- **WHEN** APT output contains removal entries or non-install simulation lines
- **THEN** the daemon excludes them from both update names and update counts
