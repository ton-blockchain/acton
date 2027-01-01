# acton-up(1)

## Name

acton-up --- Update the Acton binary from published releases

## Synopsis

`acton up` [_options_] [_version_]

## Description

Download and install a published Acton release for the current target triple.

By default, stable builds update to the latest stable release. Trunk builds
stay on the trunk channel unless `--stable` is passed explicitly.

The updater fetches release metadata from GitHub, downloads the matching
archive and SHA256 checksum, verifies the checksum, and replaces the current
binary.

## Options

### Update Options

{{#options}}

{{#option "_version_" }}
Specific version tag to install.
{{/option}}

{{#option "`--trunk`" }}
Install the most recent trunk release.
{{/option}}

{{#option "`--stable`" }}
Install the latest stable release.
{{/option}}

{{#option "`--force`" }}
Install the selected release even if Acton is already up to date.
{{/option}}

{{#option "`--rollback`" }}
Roll back to the previous version from a local backup.

Available since Acton 1.3.
{{/option}}

{{#option "`--list`" }}
List available release tags and exit.
{{/option}}

{{/options}}

### Display Options

{{> options-display }}

### Project Options

{{> options-project-pass-through }}

## Release Source

Acton queries GitHub release metadata and assets from `ton-blockchain/acton`.

If `GITHUB_TOKEN` is set, Acton uses it for authenticated GitHub API requests.

## Installation Flow

When installing a release, Acton:

- selects the archive matching the current target triple
- downloads the archive and its `.sha256` file
- verifies the SHA256 digest
- unpacks the archive
- keeps a copy of the replaced binary next to it, named `acton-<version>`
- atomically replaces the current `acton` binary

`acton up --list` is read-only and skips download or replacement.

## Interactivity

- `--force` bypasses the usual up-to-date short-circuit for the selected release
- up-to-date checks and `--list` can succeed without making local changes

## Channel Selection

- `acton up` on a stable build updates to the latest stable release
- `acton up` on a trunk build stays on trunk
- `acton up --stable` switches a trunk build back to stable
- `acton up --trunk` switches to the trunk channel
- `acton up <version>` installs the explicit version even if it is older or
  newer than the current one

## Rollback

`acton up --rollback` restores the most recently modified Acton backup next
to the current binary. It works offline and leaves backups unchanged.
If the backup matches the current version, the command does nothing.
After a rollback, the restored version determines which options are available.

Available since Acton 1.3.

## Exit Status

- `0`: The requested release information was listed, Acton was already up to
  date, the selected version was installed successfully, or the previous
  version was rolled back.
- `1`: Release lookup failed, checksum verification failed, archive
  replacement failed, or no backup was available to roll back.

## Examples

1. Update to the latest stable release:

   ```bash
   acton up
   ```

2. Switch to the trunk channel:

   ```bash
   acton up --trunk
   ```

3. Install a specific version:

   ```bash
   acton up 1.0.0
   ```

4. List available releases:

   ```bash
   acton up --list
   ```

5. Reinstall the currently selected channel version:

   ```bash
   acton up --force
   ```

6. Update to the latest stable release explicitly:

   ```bash
   acton up --stable
   ```

7. Roll back to the previous version:

   ```bash
   acton up --rollback
   ```

## See Also

- [Installation guide](https://ton-blockchain.github.io/acton/docs/installation)
