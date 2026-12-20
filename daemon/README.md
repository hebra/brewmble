# Brewmble Daemon

The Brewmble Daemon (`brewmbled`) is a background service that runs on managed nodes. It provides a REST API for system status and package management, supporting multiple backends like APT (Linux) and Homebrew (macOS).

## Table of Contents

- [Features](#features)
- [Installation](#installation)
  - [Creating a Dedicated User (Linux)](#creating-a-dedicated-user-linux)
  - [Install Rust and Cargo](#install-rust-and-cargo)
  - Install brewmbled daemon
    - [From Remote Codeberg.org Repository](#from-remote-codebergorg-repository)
    - [From Local Source](#from-local-source)
  - [Initial Configuration](#initial-configuration)
    - [Create Configuration File](#create-configuration-file) 
    - [TLS Setup](#tls-setup)
    - [Running as a systemd service (Linux)](#running-as-a-systemd-service-linux)
    - [Running as a Launch Agent (macOS)](#running-as-a-launch-agent-macos)
    - [Sudo Configuration](#sudo-configuration)
- [Configuration](#configuration)
- [Security and Authentication](#security-and-authentication)
- [API Endpoints](#api-endpoints)
  - [`GET /health`](#get-health)
  - [`GET /status`](#get-status)
  - [`POST /packages/full-upgrade`](#post-packagesfull-upgrade)
  - [`POST /node/reboot`](#post-nodereboot)
  - [`DELETE /node/reboot`](#delete-nodereboot)
- [Development](#development)
  - [Running Tests](#running-tests)

## Features

- **mDNS Registration**: Automatically announces itself on the local network as `_brewmble._tcp.local.` with the instance name `brewmbled-{full-hostname-with-hyphens}` and TXT properties `id=<hostname>` and `tls=mtls`. For example, `node.example.test` is advertised as `brewmbled-node-example-test`. Single-label hostnames retain their existing instance names. Publishes A/AAAA records under a dedicated `brewmbled-{full-hostname-with-hyphens}.local` host label to avoid colliding with the system mDNS responder. Can be disabled with `server.mdns: false`.
- **Multi-backend Support**: Automatically detects and uses the available package manager (APT or Homebrew).
- **System Status**: Reports whether the system is up-to-date and lists available updates.
- **Package Management**: Can trigger a full system upgrade via the detected package manager.
- **Automatic Cleanup**: Optional `apt-get autoclean` / `brew cleanup` and `apt-get autoremove -y` / `brew autoremove` after successful upgrades.
- **Controlled Reboots**: Optional API-triggered system reboot, gated by a daemon configuration flag.
- **Authentication**: Secure access via mutual TLS (mTLS). The daemon requires a valid client certificate signed by the cluster CA.
- **Port Hunting**: Automatically finds an available port starting from 4712 if not specified.

## Installation

### Creating a Dedicated User (Linux)

To run the daemon securely as a dedicated service account on Linux:

```bash
sudo useradd -md /opt/brewmble -s /bin/bash brewmble
```

*Note: For Linux systems, you must also configure `sudo` to allow the `brewmble` user to run `apt` and reboot commands. See the [Sudo Configuration](#sudo-configuration) section for details.*

### Install basic build tools (Linux)

```bash
sudo apt update
sudo apt install build-essential
```

### Install Rust and Cargo

#### Switch to brewmble user

```bash
sudo su - brewmble
```

#### Install Rust toolchain

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source ~/.bashrc
```

### Install brewmbled daemon

#### From Remote Codeberg.org Repository

```bash
cargo install --git https://codeberg.org/heb/brewmble.git brewmbled
```

#### From Local Source

```bash
cargo build --release
```

The binary will be located at `target/release/brewmbled`.

### Initial Configuration

#### Create Configuration File

The brewmbled daemon uses a YAML file for environment-specific configuration.
To initialise the configuration with default values, run:

```bash
brewmbled config init
```
To edit the configuration using the default editor, run:

```bash
brewmbled config edit
```


#### TLS Setup

The daemon requires three PEM files from the cluster CA:

1. On a machine with the `brewmble` CLI installed, initialize the cluster CA:
   ```bash
   brewmble ca init
   ```
2. Issue a daemon certificate for the target host:
   ```bash
   brewmble cert issue --kind daemon --cn <hostname> --out-dir ./daemon-certs
   ```
3. Copy the three PEM files to the daemon host:
   ```bash
   scp ./daemon-certs/* root@<hostname>:/etc/brewmble/tls/
   ```
4. Initialize and configure the daemon configuration file with `brewmbled config init` and `brewmbled config edit`, specifying the certificate paths under the `tls:` section.

#### Running as a systemd service (Linux)

For Linux systems, a sample systemd service file is provided in the `docs` folder.

##### Setup

1. **Copy the service file**:
   ```bash
   sudo cp ../docs/brewmbled.service.sample /etc/systemd/system/brewmbled.service
   ```

2. **Configure the service**:
   Open the file in an editor to adjust the `ExecStart` path. All daemon settings (including TLS certificate paths) come from the YAML configuration file passed via `--config`:
   ```bash
   sudo nano /etc/systemd/system/brewmbled.service
   ```

   Keep `NoNewPrivileges=false` and do not set an empty `CapabilityBoundingSet=`.
   These restrictions prevent `sudo` from elevating privileges under systemd;
   with sudo-rs (the default on Ubuntu 25.10 and later), an empty capability
   bounding set can cause a `could not restore to saved user id` panic when
   handling a status request.

3. **Reload systemd**:
   ```bash
   sudo systemctl daemon-reload
   ```

##### Managing the Service

- **Start the daemon**:
  ```bash
  sudo systemctl start brewmbled
  ```

- **Stop the daemon**:
  ```bash
  sudo systemctl stop brewmbled
  ```

- **Enable auto-start on boot**:
  ```bash
  sudo systemctl enable brewmbled
  ```

- **Disable auto-start on boot**:
  ```bash
  sudo systemctl disable brewmbled
  ```

- **Check status**:
  ```bash
  sudo systemctl status brewmbled
  ```

- **View logs**:
  ```bash
  sudo journalctl -u brewmbled
  ```

#### Running as a Launch Agent (macOS)

For macOS, you can run `brewmbled` as a background service for the logged-in user using `launchd`. A sample plist file is provided in the `docs` folder.

> **Important**: Homebrew does not support running as root. The daemon treats Homebrew as unavailable when it runs with effective UID 0 on macOS, and package endpoints return `412 PRECONDITION_FAILED`. Always run the Launch Agent as a non-root user that owns the Homebrew installation and has permission to execute `brew`.

##### Setup

1. **Copy the plist file**:
   ```bash
   mkdir -p ~/Library/LaunchAgents
   cp ../docs/com.github.hebra.brewmble.brewmbled.plist.sample ~/Library/LaunchAgents/com.github.hebra.brewmble.brewmbled.plist
   ```

2. **Configure the service**:
   Open the file in an editor to adjust the `ProgramArguments` path and any environment variables:
   ```bash
   nano ~/Library/LaunchAgents/com.github.hebra.brewmble.brewmbled.plist
   ```

   > **Note**: You must update the path in `ProgramArguments` to point to your actual `brewmbled` binary (e.g., replace `USERNAME` in the sample path with your actual macOS username). You can also adjust the default values for the environment variables in the `EnvironmentVariables` section.

3. **Load the service**:
   ```bash
   launchctl load ~/Library/LaunchAgents/com.github.hebra.brewmble.brewmbled.plist
   ```

##### Managing the Service

- **Start the daemon**:
  ```bash
  launchctl start com.github.hebra.brewmble.brewmbled
  ```

- **Stop the daemon**:
  ```bash
  launchctl stop com.github.hebra.brewmble.brewmbled
  ```

- **Unload the service** (prevents auto-start):
  ```bash
  launchctl unload ~/Library/LaunchAgents/com.github.hebra.brewmble.brewmbled.plist
  ```

- **Check status**:
  ```bash
  launchctl list | grep brewmble
  ```

- **View logs**:
  ```bash
  tail -f ~/Library/Logs/brewmble/brewmbled.out
  tail -f ~/Library/Logs/brewmble/brewmbled.err
  ```

#### Sudo Configuration

The `brewmbled` daemon runs as the `brewmble` user but needs to perform package management operations that require root privileges. To enable this, you must configure `sudo` to allow the `brewmble` user to run `apt-get` commands without a password.

1. **Create a sudoers file**:
   It is recommended to create a separate file in `/etc/sudoers.d/`:
   The same rule is available as a template in `docs/brewmbled.sudoers.sample`:

   ```bash
   sudo install -o root -g root -m 440 docs/brewmbled.sudoers.sample /etc/sudoers.d/brewmble
   sudo visudo -cf /etc/sudoers.d/brewmble
   ```

   Or create the file manually:
   ```bash
   sudo nano /etc/sudoers.d/brewmble
   ```

2. **Add the following content**:
   ```text
   brewmble ALL=(root) NOPASSWD: /usr/bin/apt-get update, /usr/bin/apt-get -s dist-upgrade, /usr/bin/apt-get dist-upgrade -y -o Dpkg\:\:Options\:\:=--force-confdef -o Dpkg\:\:Options\:\:=--force-confold, /usr/bin/apt-get autoclean, /usr/bin/apt-get autoremove -y, /usr/bin/systemctl reboot, /usr/sbin/reboot
   ```

   On macOS, `features.allow_reboot` instead needs this rule for the user the
   Launch Agent runs as (replace `USERNAME`):
   ```text
   USERNAME ALL=(root) NOPASSWD: /sbin/shutdown -r now
   ```

   Sudoers matches the resolved binary path and arguments exactly; for example,
   `sudo apt update` is not covered by the `/usr/bin/apt-get update` entry.
   Adjust the paths to match your distribution if necessary. Use `visudo` to
   validate the file before saving. Existing deployments upgrading from a
   release that used `apt full-upgrade` must update this rule before triggering
   their next upgrade.

   The daemon does not set `DEBIAN_FRONTEND=noninteractive`: sudo's `env_reset`
   would drop it, and allowing it through a `/usr/bin/env DEBIAN_FRONTEND=...`
   sudoers entry is unsafe because sudo matches the joined argument string, so
   the daemon user could make `env` run another program as root. It is not
   needed: `apt-get` runs without a terminal and with stdin closed, so debconf
   falls back to its text frontend, reads end-of-input and uses each question's
   default. Do not add `SETENV` or `env_keep` for it.

3. **Set correct permissions**:
   The file must be owned by `root:root` and have strict permissions:
   ```bash
   sudo chown root:root /etc/sudoers.d/brewmble
   sudo chmod 440 /etc/sudoers.d/brewmble
   ```

## Configuration

`brewmbled` is configured via a YAML configuration file.

### Configuration Discovery

The daemon searches for configuration files in the following hierarchical order:

1. **Explicit Path**: Specified via `--config <path>` or `-c <path>`.
2. **User Config**: `~/.config/brewmble/brewmbled.yaml`
3. **System Config**: `/etc/brewmble/brewmbled.yaml`
4. **Current Directory**: `./brewmbled.yaml`

If no configuration file is found and no explicit path is passed, daemon startup fails with a diagnostic error directing you to run `brewmbled config init`.

### Configuration Management Commands

`brewmbled config` provides dedicated subcommands for managing daemon configuration:

- **Initialize template configuration**:
  ```bash
  brewmbled config init
  # Overwrite existing file:
  brewmbled config init --force
  # Custom path:
  brewmbled -c /path/to/brewmbled.yaml config init
  ```
- **Inspect active configuration**:
  ```bash
  brewmbled config show
  ```
- **Edit configuration in `$EDITOR`**:
  ```bash
  brewmbled config edit
  ```
  `$EDITOR` (default `vi`) may include arguments and follows shell quoting, e.g. `EDITOR='"/opt/My Editor/bin/edit" --wait'`. A path (containing `/`) to an existing file is used as the program even if it contains unquoted spaces; bare names are looked up on `PATH`, as in a shell.
- **Pre-flight validation** (verifies YAML syntax and TLS certificate/key presence):
  ```bash
  brewmbled config validate
  ```

### Configuration Schema

```yaml
# Server networking and mDNS settings
server:
  # Port to listen on. If omitted, the daemon hunts for a free port starting at 4712.
  # If set and already in use, the daemon fails to start instead of picking another port.
  port: 4712

  # Hostname for mDNS registration (default: system hostname).
  hostname: "node-1"

  # Explicit IP address for mDNS registration (default: auto-detected).
  ip: "192.168.1.10"

  # Enable mDNS service discovery (default: true).
  mdns: true

# TLS / mutual TLS certificates (required)
tls:
  # Path to the cluster CA certificate PEM file or concatenated CA bundle
  ca_cert: "/etc/brewmble/tls/ca.pem"

  # Path to the daemon certificate PEM file
  cert: "/etc/brewmble/tls/daemon.pem"

  # Path to the daemon private key PEM file
  key: "/etc/brewmble/tls/daemon-key.pem"

  # SHA-256 fingerprints of the client certificates allowed to call the API
  # (as printed by `brewmble cert issue --kind client`). If omitted or empty,
  # every client is rejected; set `allowed_clients: "*"` to accept any client
  # certificate signed by the cluster CA. Reload the daemon (SIGHUP) after editing.
  allowed_clients:
    - "ab:cd:...:ef"

# Daemon behavior flags
features:
  # Allow the daemon to reboot the host when requested via the API (default: false)
  allow_reboot: false

  # Automatically clean downloaded packages after upgrade (default: false)
  auto_clean: false

  # Automatically remove unused packages after upgrade (default: false)
  auto_remove: false

# Package manager backend caching
package_manager:
  # Minutes between background update checks; GET /status returns the latest result
  # (default: 360, minimum: 1)
  update_interval_mins: 360
```

## Security and Authentication

All API endpoints require a valid client certificate signed by the cluster CA. The daemon does not use API keys; TLS client-certificate verification is the sole authentication mechanism.

Each request is then authorized against the client certificate:

- **Allow-list**: Only certificates whose SHA-256 fingerprint is listed in `tls.allowed_clients` are accepted; others get `403 Forbidden`. If the key is missing or empty, every client is rejected. `allowed_clients: "*"` accepts any certificate signed by the cluster CA, and the daemon logs a warning when it loads that setting. Remove a fingerprint and reload the daemon (`systemctl reload brewmbled` or `kill -HUP <pid>`) to revoke that certificate; removing the whole key on reload rejects every client rather than opening access. If the reloaded file is invalid, the daemon logs an error and keeps the previous list.
- **Roles**: The role in the certificate subject (`OU=brewmble-role:<role>`, set by `brewmble cert issue --kind client --role <role>`) decides which endpoints it may call:

  | Endpoint | `read` | `operator` |
  |---|---|---|
  | `GET /health`, `GET /status` | yes | yes |
  | `POST /packages/full-upgrade`, `POST`/`DELETE /node/reboot` | no | yes |

  A certificate without a role (for example one issued by an older CLI) is treated as `read`.

Provision the daemon with three PEM files:

- `ca.pem` — cluster CA certificate, or current and rollover CA PEM certificates concatenated into one bundle
- `daemon.pem` — daemon leaf certificate (CN = hostname, no SANs)
- `daemon-key.pem` — daemon private key (PKCS#8)

Every certificate in `ca.pem` becomes a client trust anchor; a single-CA file behaves as before. Startup fails closed if the bundle is empty, cannot be parsed as PEM, or contains any certificate that cannot be added as a trust anchor, and never uses a partially loaded bundle. During rollover, clients signed by either CA can authenticate while both certificates are configured, without changing fingerprint allow-list or role authorization.

Configure their paths in your `brewmbled.yaml` under the `tls:` section, and verify permissions with:

```bash
brewmbled config validate
```

For more details, see the [main Security section](../README.md#security).

## API Endpoints

All endpoints are served over HTTPS and require a client certificate signed by the cluster CA. `/health` and `/status` need the `read` role; `/packages/full-upgrade` and `/node/reboot` (both methods) need `operator`. A client that is not on the allow-list or lacks the role gets `403 Forbidden` with a JSON `message`.

### `GET /health`

Returns liveness information about the daemon and its detected package manager.

```bash
curl --cert client.pem --key client-key.pem --cacert ca.pem \
  https://localhost:4712/health
```

**Response:**
```json
{
  "status": "ok",
  "package_manager": "apt",
  "package_manager_version": "2.6.1",
  "is_upgrading": false
}
```

### `GET /status`

Returns the current system status.

```bash
curl --cert client.pem --key client-key.pem --cacert ca.pem \
  https://localhost:4712/status
```

**Response:**
```json
{
  "message": "System has 2 outdated packages",
  "updates": ["libc6", "vim"],
  "is_upgrading": false,
  "daemon_version": "0.3.0",
  "allow_reboot": false,
  "auto_clean": true,
  "auto_remove": false,
  "checking": false
}
```

**Status codes:**

- `200 OK`: Status returned. Until the first background check after startup finishes, `checking` is `true`, `updates` is empty and `message` is `First update check is still running`; `brewmble status` lists such nodes separately instead of counting them as up to date.
- `412 PRECONDITION_FAILED`: The detected package manager is not available on this system (e.g., no `apt` or `brew` found, `brew --version` fails, or the daemon is running as root on macOS).
- `500 INTERNAL_SERVER_ERROR`: The latest background update check failed.

`GET /status` never runs the package manager. The daemon checks for updates in the background (`apt-get update` + `apt-get -s dist-upgrade`, or `brew update` + `brew outdated`) at startup, every `package_manager.update_interval_mins`, and after each full upgrade; `/status` returns the latest result. The post-upgrade check doesn't reset the interval schedule.

Requests that take longer than 300 seconds get `408 REQUEST_TIMEOUT`. The timeout affects the HTTP caller, not the underlying package-manager subprocess: the daemon does not guarantee cancellation of `sudo apt-get` or `brew` children, and a detached check continues so later callers can join its result. Dry-run requests and the background check share one running metadata refresh for both APT and Homebrew; a request that arrives while a check is running, including a retry after a 408, waits for that check instead of starting another one.

### `POST /packages/full-upgrade`

Triggers a full system upgrade (e.g., `apt-get dist-upgrade -y` or `brew upgrade`). This operation is asynchronous; the endpoint returns immediately while the upgrade runs in the background.

**Request body:**
```json
{
  "dry_run": false
}
```

With `dry_run: true`, the daemon simulates the upgrade and returns the list of packages that would be changed instead:

```json
{
  "message": "dry-run completed",
  "updates": ["libc6", "vim"]
}
```

**Response (non-dry-run):**
```json
{
  "message": "full upgrade triggered"
}
```

Only one package operation (dry-run or real upgrade) can run at a time. The `is_upgrading` flag in `GET /status` reports only whether a real upgrade is in progress; a dry-run does not claim it. Both dry-runs and real upgrades are rejected while another package operation is running or a reboot is pending.

**Status codes:**

- `200 OK`: Upgrade triggered (or dry-run completed).
- `412 PRECONDITION_FAILED`: The package manager is not available (including when Homebrew is unusable or the daemon runs as root on macOS), or a package operation (dry-run or real upgrade) is already running.
- `423 LOCKED`: A reboot is scheduled or in progress; cancel it first with `DELETE /node/reboot`.

### `POST /node/reboot`

Reboots the host: on Linux via `sudo -n /usr/bin/systemctl reboot`, falling back to `sudo -n /usr/sbin/reboot`; on macOS via `sudo -n /sbin/shutdown -r now`. Each needs a matching sudoers rule (see [Sudo Configuration](#sudo-configuration)). Only allowed if `features.allow_reboot` is enabled in the configuration, and rejected while a full upgrade is running. Other platforms get `501 NOT_IMPLEMENTED`.

**Request:**
```json
{
  "delay_secs": 300
}
```

`delay_secs` is optional (default `0`, at most `3600`). Only one reboot can be scheduled at a time, and package operations (dry-runs and real upgrades) are refused while it is pending. When the delay ends, the daemon checks again that no package operation is running before it reboots; if one is, the reboot is skipped and the schedule returns to idle.

**Response when allowed:**
```json
{
  "message": "reboot scheduled in 300s"
}
```

(`"reboot triggered"` when there is no delay.)

**Response when disabled:**
```json
{
  "message": "reboot is not enabled on this daemon"
}
```

**Status codes:**

- `200 OK`: Reboot triggered or scheduled.
- `400 BAD_REQUEST`: `delay_secs` is greater than `3600`.
- `403 FORBIDDEN`: Reboot is not enabled (`features.allow_reboot` is `false`).
- `409 CONFLICT`: A reboot is already scheduled or in progress.
- `423 LOCKED`: A full upgrade is currently running.
- `501 NOT_IMPLEMENTED`: Reboot is not supported on this platform (only Linux and macOS are).

### `DELETE /node/reboot`

Cancels a scheduled reboot.

**Status codes:**

- `200 OK`: The scheduled reboot was cancelled.
- `404 NOT_FOUND`: No reboot is scheduled.
- `409 CONFLICT`: The reboot has already started and can't be cancelled.

## Development

### Running Tests

```bash
cargo test
```

*Note: Some tests are platform-specific and may behave differently on non-Linux systems.*
