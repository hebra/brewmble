# Spec Delta

## ADDED Requirements

### Requirement: Upgrade-task tracking survives mutex poisoning
The daemon SHALL recover access to its upgrade-task handle if the tracking mutex is poisoned and SHALL emit a diagnostic instead of silently losing the handle or skipping shutdown cleanup.

#### Scenario: Mutex is poisoned before task registration
- **WHEN** a new full-upgrade task is accepted after its tracking mutex has been poisoned
- **THEN** the daemon stores the task handle in the recovered state and logs a warning

#### Scenario: Mutex is poisoned during shutdown
- **WHEN** graceful daemon shutdown finds the upgrade-task tracking mutex poisoned
- **THEN** it recovers the recorded task handle and applies the normal bounded completion/abort procedure rather than silently ignoring the task
