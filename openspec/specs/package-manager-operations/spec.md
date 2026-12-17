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
The HTTP timeout SHALL return a timeout response without guaranteeing cancellation of the underlying package-manager subprocess.

#### Scenario: APT caller times out during refresh
- **WHEN** an APT update-check caller is dropped by the HTTP timeout
- **THEN** the detached check continues and a concurrent or later APT caller joins the same in-flight result

#### Scenario: Timed-out Homebrew operation is running
- **WHEN** an HTTP request waiting on Homebrew exceeds the request timeout
- **THEN** the request returns a timeout while command completion is not guaranteed to stop

### Requirement: Unsupported package operations fail explicitly
The daemon SHALL return HTTP 412 for status or package upgrades when no supported package manager is available on the host.

#### Scenario: Node has no usable package manager
- **WHEN** a client requests status or a full upgrade on a node without a supported package manager
- **THEN** the daemon returns HTTP 412 and does not claim that an operation started
