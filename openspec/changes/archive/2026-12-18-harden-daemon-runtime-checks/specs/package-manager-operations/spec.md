# Spec Delta

## ADDED Requirements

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
