# AGENTS.md

IMPORTANT: Keep all agent guidance in this file. DO NOT CREATE ANY VENDOR- OR MODE-SPECIFIC FILES IF THEY NOT ALREADY EXIST.

This file provides guidance to agents when working with code in this repository.

## Build/Test Commands

- CLI: `cd cli && cargo build/test/run`
- Daemon: `cd daemon && cargo build/test/run`
- Container: `cd daemon && make container` (uses podman by default, override with `CONTAINER_TOOL=docker`)
- Run single test: `cargo test test_name` (from cli/ or daemon/ directory)

## Non-Obvious Project Patterns

- Daemon APT functionality requires Linux systems (Debian-based with apt)
- Uses mDNS service discovery with "_brewmble._tcp.local." service type for automatic daemon discovery
- YAML configuration file controls daemon settings (`~/.config/brewmble/brewmbled.yaml`, `/etc/brewmble/brewmbled.yaml`, `./brewmbled.yaml`, or `--config` / `-c`), manageable via `brewmbled config` subcommand suite
- BREWMBLE_TIMEOUT env var accepts both seconds (integer) or humantime format (e.g., "1m", "30s")
- BREWMBLE_NATIVE_PROGRESS env var controls native terminal progress bars (unset or 1 to enable, 0 to disable); enabled by default
- GET /status never runs the package manager: a background task (daemon/src/update_cache.rs) calls get_updates() at startup, every package_manager.update_interval_mins (default 360, minimum 1) and after each full upgrade; /status returns 200 with an empty list until the first check finishes
- Long-running package-manager subprocesses are wrapped in `tokio::task::spawn_blocking` and share an `Arc<dyn CommandRunner>` for testability
- The 300 s `TimeoutLayer` returns 408 but cannot cancel running commands (`sudo apt-get` children can't be killed by the unprivileged daemon); apt update checks run as a spawned task shared by the background check and dry-run requests (`Apt.in_flight`)
- `brewmbled config validate` checks TLS file presence, certificate/key pair-match, expiry, and required ExtendedKeyUsage (ServerAuth)
- CLI uses blocking HTTPS client (reqwest with blocking feature and rustls) while daemon uses async Axum framework over HTTPS
- Rust edition: uses 2024 across all crates
- Container builds use podman with ports 4712 (HTTPS) and 5353 (mDNS)
- Daemon auto-hunts for free port starting from 4712 if server.port is not configured (only past `AddrInUse`); an explicitly configured port that is in use is a startup error. The bound listener is kept and passed to `axum_server::from_tcp_rustls` (see `bind_listener`), so mDNS advertises the port actually held
- Daemon binds to `server.bind_address` (default 0.0.0.0) for both port probing and the HTTPS listener
- API authentication is performed via mutual TLS (mTLS); the X-API-Key header has been removed
- Client authorization: the daemon checks each request's client certificate against the `tls.allowed_clients` SHA-256 fingerprint list (reloaded on SIGHUP; missing or empty rejects every client, only `"*"` accepts any CA-signed client and logs a warning) and the role in its subject `OU=brewmble-role:read|operator` (see daemon/src/client_auth.rs); `read` covers /health and /status, `operator` also upgrade and reboot, and certificates without a role are `read`
- Cluster CA and client certificates are managed by the CLI (`brewmble ca` and `brewmble cert` subcommands) and stored in the OS keyring
- On macOS, keychain access uses the modern `SecItem*` API via `security-framework::item` (not the keyring crate's legacy `SecKeychain*` path, which is broken on macOS 27+); `brewmble ca migrate` re-stores legacy entries
- Daemon requires paths to the cluster CA cert, daemon cert, and daemon key via the `tls:` section in the configuration file
- CLI uses TOFU-style SHA-256 fingerprint pinning; the first successful connection to a node records its certificate fingerprint in `~/.brewmble.yaml`
- CLI migration uses top-level `brewmble export`/`import` commands with passphrase-encrypted age files containing all profiles, pins, and global keyring credentials; imports replace rather than merge state unless run with `--dry-run`
- Reboot feature invokes `/usr/bin/sudo -n /usr/bin/systemctl reboot` with fallback to `/usr/sbin/reboot` on Linux, and `/usr/bin/sudo -n /sbin/shutdown -r now` on macOS (`reboot_commands()`); other platforms get 501, and reboot does not depend on the package manager being available; configure a narrow sudoers rule for the daemon user
- Linux package management uses `apt-get` via `sudo`, including `dist-upgrade` for full upgrades; sudoers rules must match the documented absolute paths and exact arguments
- Do not pass environment variables to `sudo` commands: `env_reset` drops `Command::env` values, and `/usr/bin/env VAR=value ...` sudoers entries are bypassable. `DEBIAN_FRONTEND` is unnecessary because apt-get runs without a tty and debconf uses defaults (see daemon/README.md)
- The systemd unit must keep `NoNewPrivileges=false` and leave `CapabilityBoundingSet` unrestricted; restricting either prevents sudo elevation, and an empty capability set can make sudo-rs panic

## Project Coding Rules (Non-Obvious Only)

- Use mDNS service registration patterns from daemon/src/main.rs for service discovery
- Linux-specific conditional compilation with #[cfg(target_os = "linux")] for apt functionality
- CLI uses blocking HTTP client (reqwest with blocking feature) while daemon uses async
- Service discovery timeout handling with flume channels (see cli/src/main.rs discover_targets)
- TabWriter for formatted CLI output with custom padding (2 spaces)
- IPv6 addresses in URLs must be wrapped in brackets: `http://[::1]:4712` (see resolve_url function)
- mDNS instance names use `brewmbled-{full-hostname-with-hyphens}`: derive them from the complete hostname after removing a trailing root dot and replacing label separators with hyphens; use the same prefix plus `.local.` for the local host name, leave single-label names unchanged, and preserve the full hostname in the `id` TXT property
- Daemon uses AtomicBool for is_upgrading state to prevent concurrent upgrades
- Reboots go through `AppState.reboot` (`RebootState`: Idle/Pending/Rebooting): one pending reboot at a time, `delay_secs` capped at `MAX_REBOOT_DELAY_SECS`, upgrades refused unless Idle, and `run_scheduled_reboot` re-checks the upgrade lock after the delay; `DELETE /node/reboot` cancels
- Full upgrade spawns tokio task and returns immediately (fire-and-forget pattern)
- CLI `status` command emits ConEmu OSC 9;4 native progress sequences by default and hides the text progress bar; set BREWMBLE_NATIVE_PROGRESS=0 to disable
- On macOS, Homebrew availability requires a successful `brew --version` exit status and a non-root effective UID; run the daemon under a supported non-root service account
- Aim for at least 90% test coverage for all new code and major refactors

## Project Debug Rules (Non-Obvious Only)

- mDNS service registration failures logged with detailed error messages in daemon
- Linux-specific apt functionality debugging requires Debian-based system
- Container networking requires ports 4712 (HTTPS) and 5353 (mDNS) to be exposed
- Daemon status endpoint provides JSON response with update details
- Tests use #[cfg(target_os = "macos")] to handle platform-specific behavior
- CLI discover command uses HashSet to deduplicate services by fullname

## Project Documentation Rules (Non-Obvious Only)

- CLI discovers daemons via mDNS, daemon serves status via HTTP API
- Daemon runs on Linux (Debian-based systems with apt) and macOS (with Homebrew)
- YAML configuration file configures daemon networking and identity
- The web dashboard is planned but not yet implemented (the `web/` directory contains only a README and Makefile)
- Container builds require both HTTP (4712) and mDNS (5353) ports

## Project Architecture Rules (Non-Obvious Only)

- Multi-component system: CLI discovers via mDNS, daemon serves HTTP status API
- Daemon architecture supports Linux (Debian-based) for apt and macOS for Homebrew
- Declarative YAML configuration replaces CLI flags and environment variables
- mDNS service discovery enables automatic cluster discovery
- Container architecture requires both HTTP and mDNS networking
- Daemon uses mutual TLS (mTLS) for authentication; the auth_middleware and X-API-Key mechanism have been removed
- Status handler returns 412 PRECONDITION_FAILED on systems without a supported package manager

## Project Planning Rules (Non-Obvious Only)

- Save all implementation plans to the `plans/` folder at the repository root. Do not use hidden or vendor-specific plan directories.
