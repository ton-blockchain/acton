# acton-localnet(1)

## Name

acton-localnet --- Run and manage a local TON network with real validators

## Synopsis

`acton localnet` [_options_] _command_

## Description

Available since Acton 1.2.

Localnet runs TON validators, consensus, elections, and a TON Center
v2/v3 API stack in Docker. Use it to develop contracts and applications that
depend on full-node behavior or indexed chain data.

Each named network has its own blockchain, ports, nodes, and snapshots.
Acton manages the Docker containers and a local control service. The CLI
works independently of Acton Studio.

The network starts with a genesis validator. You can add full nodes and
validators while it runs. Local funds are measured in GRAM.

Use `acton simulator` for fast local execution, public-network
forks, or manual control of blocks and time. Localnet uses real TON
block production and requires more CPU, memory, disk space, and startup time.

## Quick Start

Install Docker Desktop or Docker Engine with Compose v2. Start the engine
and check that these commands succeed:

```bash
docker info
docker compose version
```

Start a network in the current project:

```bash
acton localnet start dev
```

Acton creates the network, downloads missing images, starts the containers,
and waits for the node and APIs to become ready. The first start can take
several minutes. The command prints the network ID and endpoint URLs.

Keep this terminal open while you work. Press Ctrl-C to stop the network
gracefully. To run it in the background instead, use:

```bash
acton localnet start dev --detach
acton localnet status dev
acton localnet stop dev
```

Run `acton localnet start dev` again to resume the saved blockchain.

## Selecting a Network

Most subcommands accept a network name or ID. Names are scoped to the state
directory. Use `acton localnet list` to find saved networks.

When you omit the network, Acton selects the only saved network. If several
networks exist, an interactive terminal shows a selector. Non-interactive
commands and `--json` require an explicit name or ID when selection is ambiguous.

If no networks exist, `start` without a name creates one named `localnet`.
An unused name passed to `start` creates a separate network.

For node and snapshot commands, put the network before the nested action:

```bash
acton localnet node dev add worker
acton localnet snapshot dev list
```

The `operation` command selects its network with `--network`:

```bash
acton localnet operation <OPERATION_ID> --network dev
```

## Options

{{#options command="acton localnet"}}

{{#option "`--state-dir` _path_" }}
Directory containing network definitions, control-service records, and logs.
The default is `.acton-localnet` inside the resolved project root.

Use the same directory for subsequent commands that manage these networks.
Blockchain databases and snapshot archives are stored in Docker volumes.
{{/option}}

{{#option "`--json`" }}
Print machine-readable results and disable interactive progress and selection.
This option does not make operations asynchronous. Use `start --detach` when
a script must continue after startup.

Network records include `id`, `name`, `status`, `endpoints`, `nodes`,
`operation`, `snapshotOperation`, and `error`. Inspect `status` to determine
whether a saved network is running.
{{/option}}

{{/options}}

## Subcommands

### acton localnet start

Create or resume a network and wait for its APIs.

#### Synopsis

`acton localnet start` [_name_] [_options_]

If this command launches the control service, it stays in the foreground
until shutdown. Ctrl-C stops the service and network gracefully. If a service
already manages the network, `start` returns when the network is ready.

Creation options apply only to a new network. To restart an existing network,
pass its name without those options. To change its initial accounts, ports,
or genesis timing, create a network with a different name.

#### Options

{{#options command="acton localnet start"}}

{{#option "`--detach`" }}
Leave a newly started control service and network running in the background
after readiness checks finish. Use `stop` to shut them down later.
{{/option}}

{{#option "`--port-base` _port_" }}
First of six consecutive host ports for Config, Admin, API v2, API v3,
the observability dashboard, and LiteServer, in that order.
Available since Acton 1.3.

Acton automatically selects an available range starting at 19000 when omitted.
Saved networks reserve their assigned ports even while stopped.
{{/option}}

{{#option "`--block-time-ms` _ms_" }}
Target interval between blocks, in milliseconds. The value must be greater
than zero. The bundled Localton image defaults to 1000 ms.

Actual block timing depends on consensus and available resources. This option
sets the target in the initial network configuration.
{{/option}}

{{#option "`--genesis` _genesis.toml_" }}
Available since Acton 1.3.

Read genesis parameters from a TOML file when creating a network.
`ACTON_LOCALNET_GENESIS` can supply the file path instead. Explicit timing
flags override the corresponding file values. See **Genesis Configuration**.
{{/option}}

{{#option "`--election-time-seconds` _seconds_" }}
Validator round duration, in seconds. The minimum is 4 seconds. The bundled
Localton image defaults to 120 seconds.

This value also sets the initial election windows and stake freeze period.
With 120 seconds, elections open 90 seconds before the validator set changes
and close 30 seconds before the change.
{{/option}}

{{#option "`--accounts` _name_[,_name_...]_" }}
Project wallets to initialize and fund with 100 GRAM each. Defaults to
`[localnet].accounts` in `Acton.toml`. An explicit list replaces the configuration
list. See **Startup Accounts** for wallet setup and persistence.
{{/option}}

{{#option "`--accounts-file` _path_" }}
JSON file containing an array of hexadecimal `ShardAccount` BoCs to import
into the initial blockchain state. See **Account Imports** for the format.
{{/option}}

{{/options}}

### acton localnet create

Save a stopped network definition without starting Docker containers.
Use this when you want to reserve the name, ports, and genesis inputs before
the first start.

#### Synopsis

`acton localnet create` [_name_] [_options_]

Accepts the creation options documented under `start`: `--genesis`, `--port-base`,
`--block-time-ms`, `--election-time-seconds`, `--accounts`, and `--accounts-file`.
The default name is `localnet`. Wallets and import files are read when the
definition is created.

```bash
acton localnet create staging --port-base 19100
acton localnet start staging --detach
```

### acton localnet list

List saved network definitions as a JSON array. This command works while
Docker is stopped and does not start any services.

#### Synopsis

`acton localnet list`

Use `status` to check a network's current runtime state.

### acton localnet status

Show network status, endpoint URLs, and state location. With `--json`, the
record also includes nodes, operations, configuration, and diagnostic details.

#### Synopsis

`acton localnet status` [_network_]

This command can inspect a network while its control service is stopped.
It does not start the network. Endpoint URLs remain in the record while
the corresponding services are stopped.

### acton localnet stop

Stop the selected network and its control service gracefully. Blockchain
data and snapshots remain available for the next start.

#### Synopsis

`acton localnet stop` [_network_]

### acton localnet shutdown

Shut down the selected network and its control service. Like `stop`, this
command preserves persistent data and waits for shutdown to finish.

#### Synopsis

`acton localnet shutdown` [_network_]

### acton localnet delete

Delete the network's containers, blockchain volumes, and snapshot archives.
This removes the network from the list of available networks.

#### Synopsis

`acton localnet delete` [_network_] [`--yes`]

The command asks for confirmation in an interactive terminal. Pass `--yes`
to confirm deletion in a script. Use `stop` when you intend to resume the
network later.

### acton localnet logs

Show the last lines of the saved network operation log. This command reads
the log once and exits. It also works when the control service is stopped.

#### Synopsis

`acton localnet logs` [_network_] [`--tail` _lines_]

`--tail` defaults to 100 lines. With `--json`, the result is an object with
a `logs` string.

```bash
acton localnet logs dev --tail 200
```

### acton localnet node

Manage additional full nodes and validator participation. Start the network
before managing its nodes. Use `status --json` to find node IDs. The genesis
validator belongs to the network and cannot be removed with `node remove`.

#### Synopsis

`acton localnet node` [_network_] _command_

#### Subcommands

- `add <name> [--validator] [--copy-state]` joins a new full node and prints its ID. With
  `--validator`, the node also participates in validator elections.
- `enter-validation <id>` enables election participation for an existing node.
- `leave-validation <id>` disables future election participation. The node
  continues its duties until it leaves the elected validator sets.
- `remove <id> --yes [--force]` deletes an additional node and its state.
  Normally, a validator must first leave validation and exit both the current
  and next elected sets. `--force` bypasses this check and can disrupt consensus.

Election changes take effect through TON election rounds. Completion of
`enter-validation` does not mean the node has already become an elected validator.
Use the observability dashboard to inspect election membership.

`--copy-state` copies genesis blockchain data before the new node joins.

Available since Acton 1.3.

The network stops while copying and restarts afterward.
The new node generates independent keys and synchronizes remaining blocks.
Without this flag, it synchronizes over the network while existing nodes keep running.

```bash
acton localnet node dev add validator-b --validator
acton localnet status dev --json
acton localnet node dev leave-validation <NODE_ID>
```

After the node leaves both elected sets, remove it:

```bash
acton localnet node dev remove <NODE_ID> --yes
```

### acton localnet snapshot

Save and restore the blockchain state and node topology. Localnet
snapshots are compressed archives of node databases stored in Docker volumes.

#### Synopsis

`acton localnet snapshot` [_network_] _command_

#### Subcommands

- `list` prints saved snapshots with their IDs, names, creation times, block
  information, and sizes.
- `create [name]` saves a snapshot. If the network is running, Acton stops
  its nodes, creates the archives, then starts it again. If already stopped,
  it remains stopped. The optional name labels the saved state.
- `restore <id> --yes` replaces the current blockchain state and node topology
  with the saved state. Acton stops the network, restores the archives,
  resets the indexer, and waits for startup and API readiness.
- `delete <id> --yes` removes one saved snapshot's archives and metadata.

Use the snapshot ID returned by `create` or `list` for restore and delete.
The display name is a label, not an identifier.

Snapshot commands also work when the control service is stopped. Acton
starts a temporary service and closes it when the command finishes.
After a restore through this temporary service, the network is stopped again.
Run `start` to continue working with it.

Creation and restoration can take several minutes. Allow disk space for
the current databases, compressed archives, and temporary restore backups.
Restoration rebuilds indexed data from the saved blockchain.

```bash
acton localnet snapshot dev create before-upgrade
acton localnet snapshot dev list
acton localnet snapshot dev restore <SNAPSHOT_ID> --yes
```

### acton localnet operation

Inspect a saved operation or wait for it to finish. Operations record
progress phases, timing, results, and errors for network changes.

#### Synopsis

`acton localnet operation` _id_ [`--network` _network_] [`--wait`]

Without `--wait`, this command prints the saved operation record as JSON.
With `--wait`, it waits for a running operation and exits with an error if
the operation fails. Waiting requires the operation's control service to be running.

Find operation IDs in JSON command results or the network's JSON status.
Startup, node changes, and snapshot commands already wait for their operations.

```bash
acton localnet operation <OPERATION_ID> --network dev --wait
```

## Genesis Configuration

Available since Acton 1.3.

Create `genesis.toml` with the values that your test network needs:

```toml
global_id = -42
simplex_target_rate_ms = 500

[storage]
cell_price = 1000

[block_limits.bytes]
underload = 262144
soft = 1048576
hard = 4194304
```

Pass the file when creating a network:

```bash
acton localnet create dev --genesis genesis.toml
acton localnet start dev --detach
```

Missing values use local development defaults. Unknown keys, invalid integer
widths, and inconsistent limits are rejected before Docker starts. Partial
masterchain sections retain masterchain defaults.

Acton saves all resolved values in the network record and a `genesis.toml`
inside its state directory. Editing the source file does not change a saved
network. Resume it without creation options. Unset `ACTON_LOCALNET_GENESIS`
before resuming if you used that variable to select the file.

In Studio, select **Localnet** when creating an environment. Open
**Genesis configuration** to import a file, edit individual fields, export
the complete file, or reset to defaults.

The configuration includes:

| Fields or tables | Purpose |
| --- | --- |
| `global_id`, `global_version`, `global_capabilities` | Network identity and protocol features |
| `workchain_enabled`, `[workchain]` | Enable workchain 0 and set shard split bounds |
| `initial_balance`, `validator_wallet_balance`, `faucet_balance`, `elector_balance`, `config_balance` | Built-in account balances in GRAM |
| `validator_stake`, validator counts and stake limits | Election participation and genesis validator funding |
| Election timing fields | Validator rounds, election windows, and stake freezing |
| `simplex_*`, `[catchain]` | Block interval, leader windows, timeouts, and validator rotation |
| `gas_price`, `gas_price_masterchain`, `[gas]`, `[gas_masterchain]` | Execution prices, limits, and account debt thresholds |
| `[storage]` | Storage prices per bit and cell |
| `cell_price`, `cell_price_masterchain`, `[forwarding]`, `[forwarding_masterchain]` | Message forwarding charges |
| `[block_limits]`, `[masterchain_block_limits]` | Block byte, gas, and logical-time thresholds |
| `[voting]`, `[critical_voting]` | Configuration proposal rules and storage charges |

Balances and stakes use whole GRAM. Flat fees and account debt thresholds use
nanograms. Gas prices, forwarding bit/cell prices, and storage prices use
nanograms scaled by 65,536. Storage prices apply per second. Forwarding
fractions and `ihr_factor` also use that scale. `max_stake_factor` is an
unscaled integer. 1 GRAM = 1,000,000,000 nanograms.

Genesis starts with one validator and an unsplit workchain state. Increasing
`min_validators` requires more validators before elections can succeed.
`validator_wallet_balance` must cover `validator_stake` and a fee reserve.
Startup wallets and account imports require `workchain_enabled = true`.

Native Localton accepts the same file with `localton bootstrap --genesis
genesis.toml`. Its `LOCALTON_GENESIS` variable supplies the file path.

## Startup Accounts

Create a development wallet, then select it when you create the network:

```bash
acton wallet new --name deployer --local
acton localnet start dev --accounts deployer --detach
```

For several wallets, use a comma-separated list:

```bash
acton localnet start wallets --accounts deployer,alice,bob --detach
```

You can set the default CLI selection in `Acton.toml`:

```toml
[localnet]
accounts = ["deployer", "alice", "bob"]
```

Wallets must exist in Acton's wallet configuration. Acton resolves their
initial state and gives each selected wallet 100 GRAM in the zerostate.
This is the blockchain's initial state, before block production begins.

Restarts use the saved state. They do not replenish spent balances or reread
the account selection. Use a snapshot to restore a prepared test balance,
or create a new network for a different initial selection.

The `[localnet].accounts` default applies to CLI creation. Studio uses the
wallet selection submitted in its creation form. Localnet timing and
ports come from the creation flags above, rather than other `[localnet]` settings.

## Account Imports

Use `--accounts-file` to include existing contract states in the zerostate.
The file must contain a JSON array of strings. Each string is a complete
hexadecimal `ShardAccount` BoC, including the account's code, data, and balance.

An address, a base64 string, or a contract data cell alone is not a
`ShardAccount` import. Supply active basechain accounts with distinct addresses.
Imported accounts and startup wallets share the same initial address space.

```bash
acton localnet start imported --accounts-file accounts.json --detach
```

Imports copy account state into a new local blockchain. They do not load
public-network transaction history or fetch later changes from that network.
Imported balances come from the supplied account state.

## Connecting Scripts and Applications

Read the endpoint URLs from `start` or `status`. With `--port-base 19000`,
Acton assigns these endpoints:

- Config: `http://127.0.0.1:19000` for network configuration and the faucet.
- Admin: `http://127.0.0.1:19001` for Localton administration.
- API v2: `http://127.0.0.1:19002/api/v2` for TON Center v2 queries and message
  submission.
- API v3: `http://127.0.0.1:19003/api/v3` for indexed transactions and account data.
- Dashboard: `http://127.0.0.1:19004` for node health, synchronization, and elections.
- LiteServer: `tcp://127.0.0.1:19005` for direct authenticated queries.

Available since Acton 1.3.

Download `<config endpoint>/localhost.global.config.json` to connect a LiteServer
client from the host. This file contains the host port and server public key.
Networks created with Acton 1.2.1 keep their five ports when restarted or
restored from a snapshot. Create a new network for direct LiteServer access
from the host.
Available since Acton 1.3.

The ports bind to loopback. Use a local Docker engine so Acton can reach
these endpoints. Port assignments belong to the saved network, so use its
reported URLs when several networks exist.

To target this network with Acton scripts, add its API URLs to `Acton.toml`:

```toml
[networks.localnet]
api.v2 = "http://127.0.0.1:19002/api/v2"
api.v3 = "http://127.0.0.1:19003/api/v3"
```

Then run your deployment script with the local network selected:

```bash
acton script --net localnet scripts/deploy.tolk
```

For an additional named connection, use `[networks.dev]` with the same fields
and select it with `--net custom:dev`. The network global ID is `-3`, which
is also Acton's default for custom networks.

You can check the APIs directly:

```bash
curl --fail http://127.0.0.1:19002/api/v2/getMasterchainInfo
curl --fail http://127.0.0.1:19003/api/v3/masterchainInfo
```

## Persistence and Docker

Acton stores network definitions and logs under `.acton-localnet/networks/`
in the project. `--state-dir` selects another catalog. Each network directory
contains its configuration, service records, operation records, and startup logs.

Docker volumes hold the live blockchain databases, indexer data, and snapshot
archives. Copying `.acton-localnet` alone does not back up the network.
Use the snapshot commands for local restore points.

The Docker target is selected from `DOCKER_CONTEXT`, then `DOCKER_HOST`, then
the active Docker context. Acton saves the target and image when it prepares
the deployment. Restarts reuse that identity to find the correct containers
and volumes. Changing the active context does not move an existing network.

`ACTON_LOCALNET_IMAGE` selects a custom Localton image for a new deployment.
It must provide the Localton commands and APIs expected by this Acton version.
The default is the versioned Localton image bundled with Acton.

## Automation

Use an explicit name, a separate state directory, `--json`, and `--detach`
for automated jobs. Wait for `start` to succeed before sending API requests.

```bash
acton localnet --state-dir /tmp/acton-ci --json \
  start ci --port-base 19200 --detach
acton localnet --state-dir /tmp/acton-ci --json status ci
acton localnet --state-dir /tmp/acton-ci stop ci
```

For a fresh blockchain per job, choose a unique network name and delete
that network during job cleanup:

```bash
acton localnet --state-dir /tmp/acton-ci delete ci --yes
```

Successful `start` output is a network record. Mutating commands return an
operation record in JSON mode. Progress and diagnostics go to stderr.
Check the exit status before using a result as a successful operation.

## Troubleshooting

### Docker or image startup fails

Check `docker info`, `docker compose version`, and `docker context ls`.
Verify that the selected engine is running and accessible to your user.
For an image download failure, check the registry and connection details in
the reported error. The first start needs access to download missing images.

After fixing Docker or the connection, retry `start` with the existing name.
Keep its creation options out of the restart command.

### A port range is unavailable

Another process or saved network already uses the requested range. Choose
six free consecutive ports with `--port-base` when creating a new network.
For an existing network, stop the conflicting process before restarting it.

### Genesis options are rejected

The name identifies an existing network. Run `start <name>` to resume it,
or use a new name to apply different initial accounts or timing.

### Startup or restore is taking too long

Inspect status and the operation log:

```bash
acton localnet status dev --json
acton localnet logs dev --tail 200
```

Check available Docker disk space and memory. Startup includes readiness
checks for the TON node and APIs. Restore also rebuilds the indexer.
Use the dashboard URL from `status` to inspect synchronization progress.

### The control service stopped unexpectedly

Use `status` and `logs` to inspect the saved network. Startup errors include
the full log path. The network directory also contains `service.log` and
launcher logs for failures before node startup.

Retry `start <name>` after resolving the reported problem. If snapshot
recovery fails, preserve the reported files and logs for diagnosis. Acton
blocks startup while an incomplete restore could leave inconsistent node data.

## Exit Status

- `0`: The command completed successfully. For `status`, a stopped network
  is a valid result. Inspect the JSON `status` field to check readiness.
- Nonzero: Argument parsing, network selection, startup, or an operation failed.
  `operation --wait` also fails when the saved operation has failed.

## Display Options

{{> options-display }}

## Project Options

{{> options-project-resolved }}

## See Also

acton(1), acton-simulator(1), acton-wallet(1), acton-script(1), acton-rpc(1)
