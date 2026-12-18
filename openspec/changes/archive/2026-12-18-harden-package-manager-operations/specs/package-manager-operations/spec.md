# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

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
