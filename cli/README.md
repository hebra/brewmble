# Brewmble CLI

The Brewmble CLI (`brewmble`) is a command-line interface for managing Brewmble daemons across your network. It uses mDNS for automatic discovery and interacts with daemons via their REST API.

## Table of Contents

- [Installation](#installation)
- [Usage](#usage)
  - [Discovery](#discovery)
  - [Status](#status)
  - [Node Management](#node-management)
  - [Certificate Management](#certificate-management)
  - [Profile Management](#profile-management)
  - [Export and Import](#export-and-import)
  - [Version Information](#version-information)
- [Security](#security)
- [Configuration](#configuration)
  - [Configuration File](#configuration-file)
  - [Environment Variables](#environment-variables)
- [Development](#development)

## Installation

To build the CLI:

```bash
cargo build --release
```

The binary will be located at `target/release/brewmble`.

## Usage

### Discovery

Discover all Brewmble daemons on the local network:

```bash
brewmble discover [--timeout <seconds>] [--update-config]
```

The scan waits up to `--timeout` (or `-t`) seconds for responses (default: `5`). Use `--update-config` (or `-u`) to save discovered daemons to your configuration file.

Daemon instances use `brewmbled-{full-hostname-with-hyphens}` and retain the complete hostname in the `id` TXT property. For example, `node.example.test` is advertised as `brewmbled-node-example-test`. Single-label hostnames retain their existing instance names. The `_brewmble._tcp.local.` service type and `id=<hostname>` / `tls=mtls` TXT properties are unchanged.

Profile reconciliation uses the full `id` before the address. Changing only the advertised instance name therefore does not duplicate a saved node or clear its certificate pin. If an older profile instead contains a legacy first-label name and a different address, rediscovery does not guess that it is the same node; correct that profile entry explicitly. Discovery metadata remains unauthenticated, and mTLS plus certificate pinning still authenticate every connection.

### Status

Check the status of one or more daemons:

```bash
# Check all daemons from the configuration file
brewmble status

# Check all discovered daemons
brewmble status --all

# Check specific daemons (host:port, or a name from the active profile)
brewmble status <target> [<target> ...]
```

Targets are resolved against the active profile by name or address, and the output ends with a summary of outdated and unreachable nodes.

### Node Management

Trigger a full system upgrade, reboot target nodes, or list nodes configured in the active profile. The `node` command is also available under the alias `packages`:

```bash
# List all nodes configured in the active profile
brewmble node --list
# or: brewmble node -l

# Upgrade all nodes from the active profile
brewmble node --full-upgrade
# or: brewmble packages -u

# Preview what would be upgraded without executing
brewmble node --full-upgrade --dry-run <node>

# Upgrade specific nodes by name
brewmble node --full-upgrade <node> [<node> ...]

# Reboot a node (only if the daemon has allow_reboot enabled)
brewmble node --reboot <node>
# or: brewmble node -r <node>
```

`node --list` only prints the selected node names and never contacts the network.

Multi-target upgrades, dry-runs, and reboots are dispatched concurrently using bounded Rayon workers. The CLI attempts every selected node, even after other nodes fail. Output is rendered in target-selection order, so results stay deterministic even when nodes respond out of order. If any node fails certificate verification, connection, HTTP-status, or response decoding, the command exits unsuccessfully after all attempts finish. Remote operations cannot be rolled back once sent; a failure on one node does not undo changes on another.

Newly learned certificate pins are collected and persisted in one serialized configuration update after all workers finish. If that save fails, the CLI reports that pins were not saved and leaves the previously persisted configuration intact. Daemon-side coordination, such as upgrade exclusion and reboot permissions, remains unchanged.

### Certificate Management

Initialize the cluster CA and issue certificates for daemons and this CLI:

```bash
# Create the cluster CA in the system keyring (use --force to overwrite an existing CA)
brewmble ca init

# Show the CA certificate and fingerprint
brewmble ca show

# Issue a daemon certificate (run on a workstation, then provision the PEMs)
brewmble cert issue --kind daemon --cn <hostname> --out-dir <dir>

# Issue this CLI's client certificate and store it in the keyring
brewmble cert issue --kind client
# Re-issue an existing client certificate
brewmble cert issue --kind client --force
# Issue a read-only (health/status) client certificate to files for another host or tool
brewmble cert issue --kind client --role read --cn monitor --out-dir ./monitor-certs

# Preview legacy keyring credential migration (macOS only)
brewmble ca migrate --dry-run
# Migrate legacy CA and client credentials
brewmble ca migrate
```

Migration stores each replacement before deleting its legacy source. If a replacement write fails, the account reports `failed: ...` and the source remains available; resolve the keychain error and rerun `brewmble ca migrate`. Dry runs leave both stores unchanged, and conflicting current and legacy values are preserved.

If legacy deletion fails after a successful write, the account still reports `migrated`, followed by `warning: legacy delete failed: ...; duplicate legacy value remains`. The current credential is usable and both copies are identical. Verify the current CA with `brewmble ca show`, or verify a client certificate by connecting to a trusted daemon, then remove only the leftover legacy entry. On macOS, the legacy entry for the reported account can be removed explicitly:

```bash
security delete-generic-password -s brewmble-cli -a <account>
```

Do not delete the current keyring credential. Rerunning migration after this warning reports `already present` and does not retry legacy deletion.

Client certificates carry a role: `operator` (default; may also upgrade and reboot) or `read` (`/health` and `/status` only). The command prints the certificate's SHA-256 fingerprint; add it to `tls.allowed_clients` on each daemon that should accept it, and reload the daemon.

### Profile Management

Manage configuration profiles:

```bash
# List all profiles
brewmble profile list

# Create a new profile
brewmble profile create <name>

# Switch to a profile
brewmble profile use <name>

# Delete a profile (cannot delete the default or active profile)
brewmble profile delete <name>

# Open the configuration file in $EDITOR
brewmble profile edit
```

### Export and Import

Migrate all profiles, node certificate pins, and the cluster CA and client credentials to another machine using one passphrase-encrypted [age](https://age-encryption.org/) file:

```bash
# Export the CLI state; prompts for a passphrase and confirmation
brewmble export --output brewmble-backup.age

# Validate the backup and preview its non-sensitive contents without writing
brewmble import --input brewmble-backup.age --dry-run

# Restore onto a machine with no existing Brewmble configuration or credentials
brewmble import --input brewmble-backup.age

# Explicitly replace existing configuration and keyring credentials
brewmble import --input brewmble-backup.age --force

# Preview a replacement when state already exists
brewmble import --input brewmble-backup.age --force --dry-run
```

The export preserves all profiles and the active profile, together with the cluster CA certificate and private key and the client certificate and private key. This retains both the existing mTLS identity and the ability to issue future daemon and client certificates. The input and output paths must differ from the configuration path; `--config` works with both commands.

Exports are binary age files created with mode `0600` on Unix. Existing export files are not overwritten without `--force`. Imports validate the archive version, certificate validity and usage, matching certificate/key pairs, and the client's CA signature before writing any state. Existing configuration and credentials are never merged with the imported state.

The backup contains highly sensitive private keys. Use a strong passphrase, protect the file during transfer and storage, and delete the backup when it is no longer needed.

### Version Information

Show the CLI version together with the daemon versions of the nodes in the active profile:

```bash
brewmble version
```

The local CLI entry is always printed first. Daemon requests are dispatched concurrently using bounded Rayon workers, and version rows follow active-profile node order regardless of response order. Connection errors, HTTP errors, malformed responses, and certificate-pin mismatches are reported per node and cause an unsuccessful exit after all nodes finish. Successfully learned pins are saved together; if the configuration update fails, the CLI reports that pins were not saved and preserves the prior file.

## Security

Brewmble CLI communicates with daemons exclusively over HTTPS using mutual TLS (mTLS). The CLI stores the cluster CA and its own client certificate in the OS keyring. Daemon hostnames are not verified; only the cluster CA chain is checked. See the [main Security section](../README.md#security) for details.

## Configuration

The CLI can be configured via a YAML configuration file (`.brewmble.yaml`) and environment variables.

### Configuration File

The CLI searches for a configuration file in the following order:
1.  Path specified via the `--config` (or `-c`) flag.
2.  Path specified via the `BREWMBLE_CONFIG` environment variable.
3.  The home directory (`~/.brewmble.yaml`).
4.  The current working directory (`./.brewmble.yaml`).

#### Structure

```yaml
active_profile: default
profiles:
  default:
    nodes:
      - name: production-1
        address: 192.168.1.10:4712
      - name: raspberry-pi
        address: 192.168.1.50:4712
```

A legacy top-level `nodes:` list from older versions is automatically migrated into the `default` profile when the file is loaded. Per-node `api_key` fields from older versions are silently ignored; authentication is now performed with mTLS client certificates managed via `brewmble cert`.

### Environment Variables

- `BREWMBLE_TIMEOUT`: Timeout for HTTP requests (full seconds or [humantime](https://docs.rs/humantime) values such as `1m` or `30s`; default `60s`) and the default discovery scan duration (whole seconds; default `5s`).
- `BREWMBLE_CONFIG`: Path to the configuration file.
- `BREWMBLE_NATIVE_PROGRESS`: Emit native terminal progress sequences (`OSC 9;4`) during `status`. Unset or `1` enables them (the default); set to `0` to disable and fall back to in-terminal progress bars.
- `EDITOR`: Editor used by `brewmble profile edit` (default: `vi`).

## Development

### Running Tests

```bash
cargo test
```
