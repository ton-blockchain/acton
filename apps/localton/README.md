# localton

localton runs an isolated TON development network across one or more computers.

One command starts a genesis validator, a local DHT server, and a liteserver. The masterchain produces blocks after the network is ready.

localton stores the network state between runs. `Ctrl-C` or `SIGTERM` stops all managed processes and releases their ports.

## Features

- The first run creates a new TON zerostate and all required keys.
- Later runs continue the same blockchain from the stored state.
- The bootstrap instance owns genesis; each joining instance owns one host-local node and its private keys.
- A node joins the network from public bootstrap data and can enter elections independently.
- Each instance reads TON state through a liteserver and signs only host-local node telemetry.
- The native CLI includes liteserver commands and an optional TON HTTP API V2 service.
- Docker Compose adds TON Center API V3, PostgreSQL, Redis, and an event classifier.
- A new zerostate can include active basechain accounts from another network.
- The repository contains no private keys, network state, or binary archives.

## Choose a run mode

If you need API V2 and indexed API V3, use Docker Compose. The image contains all required TON components.

If you need the node, liteserver, wallets, or API V2, use the native CLI. The native CLI does not start API V3.

## Start with Docker Compose

Docker Compose starts the complete service set. Docker automatically selects the `linux/amd64` or `linux/arm64` image.

Run the stack from this repository:

```bash
docker compose up -d
```

Show the service state:

```bash
docker compose ps
docker compose logs -f localton v3-account-scanner v3-worker v3-api
```

The first run can take several minutes. The node must create the network before the V3 worker can index blocks.

Make sure that API V2 and API V3 return data:

```bash
curl http://127.0.0.1:18002/api/v2/getMasterchainInfo
curl http://127.0.0.1:18003/api/v3/masterchainInfo
curl 'http://127.0.0.1:18003/api/v3/blocks?workchain=-1&limit=8&sort=desc'
```

### Docker services

| Service | Purpose |
| --- | --- |
| `localton` | Runs the local TON network, API V2, and the network dashboard. |
| `postgres` | Stores the indexed blockchain data. |
| `redis` | Stores data for API V3 and the event classifier. |
| `v3-migrations` | Creates the PostgreSQL schema. |
| `v3-account-scanner` | Indexes every account present in the initial network state. |
| `v3-worker` | Reads the validator database and indexes blocks. |
| `v3-api` | Serves TON Center API V3. |
| `v3-classifier` | Classifies indexed actions. |

Docker volumes store the blockchain, keys, PostgreSQL data, and V3 worker state. The image does not contain generated keys or network state.

### Docker ports

Compose publishes only these ports on the host:

| Host endpoint | Service |
| --- | --- |
| `http://127.0.0.1:18000` | Configuration, global config, and health HTTP API. |
| `http://127.0.0.1:18001` | Administrative HTTP API and faucet. |
| `http://127.0.0.1:18002/api/v2` | TON Center API V2. |
| `http://127.0.0.1:18003/api/v3` | TON Center API V3. |
| `http://127.0.0.1:18007` | Network dashboard and signed host-telemetry API. |
| `127.0.0.1:18004/tcp` | Primary liteserver. |

PostgreSQL, Redis, and DHT stay inside the Compose network. API V2 and API V3 include browser CORS and PNA headers.

The localton configuration and administrative APIs serve their generated contracts at `/openapi.json`:

```text
http://127.0.0.1:18000/openapi.json
http://127.0.0.1:18001/openapi.json
```

Set different host ports before you start Compose:

```bash
LOCALTON_CONFIG_API_PORT=28000 \
LOCALTON_ADMIN_API_PORT=28001 \
LOCALTON_V2_API_PORT=28002 \
LOCALTON_V3_API_PORT=28003 \
LOCALTON_OBSERVABILITY_PORT=28007 \
docker compose up -d
```

The liteserver stays on port `18004` because the generated global config contains this endpoint.

Run CLI commands inside the node container:

```bash
docker compose exec localton \
  localton status --state-dir /var/lib/localton
```

Stop the services and keep all data:

```bash
docker compose down
```

CAUTION: If you need the current network, do not run the next command. This command deletes all Compose volumes and local keys.

```bash
docker compose down --volumes
```

## Start the native CLI

Automatic installation supports macOS on Apple silicon and Linux on `arm64` and `x86_64`. On Intel Macs, use Docker, a compatible custom release, or `--ton-bin-dir`. The build requires a stable Rust toolchain.

Install localton from this repository:

```bash
cargo install --locked --path .
```

Make sure that `$HOME/.cargo/bin` is in `PATH`. Then bootstrap the network:

```bash
localton bootstrap
```

Download and verify the pinned official TON release without creating network state
or starting a node:

```bash
localton binaries install
```

The command prints the installed binary directory. It uses the shared cache described
below, so repeated runs reuse an already verified installation. Set
`LOCALTON_CACHE_DIR` to select a different cache root.

The default state directory is `.localton`. Use `--state-dir` to keep multiple independent networks:

```bash
localton bootstrap --state-dir ./networks/demo
```

The first run performs these operations:

1. It downloads the official TON `v2026.12` archive for the current platform.
2. It makes sure that the archive has the pinned SHA-256 digest.
3. It creates DHT, validator, console, liteserver, and wallet keys.
4. It creates the zerostate and the configuration for `validator-engine`.
5. It starts the local DHT server and the genesis validator.
6. It waits for two different masterchain sequence numbers.
7. It prints the liteserver endpoint, public key, and global configuration path.

Ready output has this form:

```text
Liteserver endpoint: 127.0.0.1:18004
Liteserver public key: <base64 ed25519 public key>
Global config: /absolute/path/to/.localton/global.config.json
```

Keep the bootstrap instance active while you use the network. Press `Ctrl-C` to stop the network.

New networks use global version 19 in configuration parameter 8. To test an earlier protocol, set `global_version = 18` in `genesis.toml` and pass `--genesis genesis.toml` on the first run.

The next run uses the same state and continues the same chain. To try a different TON release, use a new `--state-dir`. Keep the original directory for use with its matching Localton binary.

### Use an existing TON installation

Pass a directory that contains the required official TON binaries:

```bash
localton bootstrap --ton-bin-dir /path/to/ton
```

You can set the same path through the environment:

```bash
TON_BIN_DIR=/path/to/ton localton bootstrap
```

The bootstrap workflow stores this path in `manifest.json`. Later commands use the stored path.

### Install binaries from a custom GitHub release

Select a repository and an exact release tag:

```bash
ton_bin_dir=$(localton binaries install --repository my-org/ton --release v2026.12-custom)
localton bootstrap --ton-bin-dir "$ton_bin_dir"
```

For a private repository, set `GITHUB_TOKEN` before the install command.
A fine-grained token needs **Contents: read** permission for that repository.
The command also accepts `--github-token`.
Localton does not store the token in its cache or network state.

The default asset name matches the current platform:

| Platform | ZIP asset |
| --- | --- |
| macOS arm64 | `ton-mac-arm64.zip` |
| macOS x86_64 | `ton-mac-x86-64.zip` |
| Linux arm64 | `ton-linux-arm64.zip` |
| Linux x86_64 | `ton-linux-x86_64.zip` |

Use `--asset custom-build.zip` to select a different ZIP asset.
The ZIP root must contain `create-state`, `dht-server`, `fift`, `generate-random-id`,
`lite-client`, `validator-engine`, and `validator-engine-console`.
It must also contain the `lib/` and `smartcont/` directories.

Localton verifies custom archives against the SHA-256 digest from GitHub.
If GitHub provides no digest, supply the expected checksum through `--sha256`.
An explicit checksum takes precedence over the GitHub digest.
Without `--sha256`, each install command reads the release metadata, even when the archive is cached.
With `--sha256`, a complete cached installation also works offline.

Custom installations use `<cache-root>/ton/github/<source-hash>/<platform>/`.
The source hash includes the repository, tag, asset name, and checksum.
Different builds therefore keep separate directories.
The default `localton binaries install` command still uses the pinned official release and its built-in checksum.

### Shared TON binary cache

Without `--ton-bin-dir`, localton downloads each pinned TON release once per user and
reuses it across all state directories. The default cache is:

- macOS: `~/Library/Caches/localton/ton/<version>/<platform>/`
- Linux: `${XDG_CACHE_HOME:-~/.cache}/localton/ton/<version>/<platform>/`

Set `LOCALTON_CACHE_DIR` to replace the `localton` cache root. An explicit
`--ton-bin-dir` or `TON_BIN_DIR` still has the highest priority.

## Join a full node

The distributed topology starts with one genesis validator and an independent node on another host. Like mytonctrl, the join workflow needs a standard TON global config URL. The bootstrap instance exposes that file and a development faucet for convenience, but neither service participates in consensus. The joined node can remain a full node or enter validator elections.

On the first host, advertise an address reachable by the second host and expose the global config to the private network:

```bash
localton bootstrap \
  --state-dir .localton-bootstrap \
  --advertise-ip 10.0.0.1 \
  --config-http-bind 0.0.0.0
```

On the second host, join with its own empty state directory:

```bash
localton join http://10.0.0.1:18000/config \
  --state-dir .localton-node2 \
  --advertise-ip 10.0.0.2
```

On first start, `join` downloads only `global.config.json`. The file contains the network identity, zerostate hashes, DHT entry points, and public liteserver data. The workflow then creates an independent database, console keys, liteserver keys, and full-node ADNL identity on the second host. `validator-engine` obtains blockchain state through the TON network, just as a regular node does. After the local liteserver starts, local CLI and election operations use `127.0.0.1`; they no longer depend on the first host's liteserver. Unless `--node` sets an explicit alias, Localton derives a stable `node-<id>` name from the state directory and reuses its local state on later starts.

`GLOBAL_CONFIG_URL` can point to the bootstrap instance's `/config` route or to the same JSON file on any static HTTP server. No Localton-specific bootstrap document is required.

### Start a full node from a database dump

The dump contains public validator-engine database files, but not the
machine's node configuration or private keys. Pass it to `join`; Localton creates
those host-owned files first, imports the chain data without replacing them, then
starts a disk-backed full node and its liteserver:

```bash
brew install lzip

localton join <GLOBAL_CONFIG_URL> \
  --state-dir .localton-node \
  --advertise-ip <ADVERTISED_IPV4> \
  --dump /path/to/ton_dump.tar.lz \
  --startup-timeout 1800
```

On Debian or Ubuntu, install `plzip` instead. Keep the archive outside the state
directory. The import streams decompressed tar data into a staging directory, so it
does not require a second copy of the extracted database. The node manifest is
written only after import completes; an interrupted import is discarded and retried
on the next invocation. Once initialized, later starts do not require `--dump`.

Forward the selected ADNL UDP port to the advertised public IPv4 address. The
liteserver listens on the port saved in `.localton-node/settings.json`; it does
not need to be exposed publicly when only local clients use it.

Add `--validator` to make the remote node enter elections:

```bash
localton join http://10.0.0.1:18000/config \
  --validator \
  --state-dir .localton-node2 \
  --faucet http://10.0.0.1:18000/faucet \
  --advertise-ip 10.0.0.2
```

The validator workflow creates a V4R2 wallet plus permanent, temporary, and validator ADNL keys on the second host. It requests test coins for the wallet from the seed faucet, deploys the wallet, reads election state through the ordinary liteserver protocol, and sends its own stake and signed election message directly to Elector. It also recovers its own stake after the round. The bootstrap instance never receives the validator wallet key, validator keys, election signature, or election task.

The faucet is optional. Without `--faucet`, `join` prints its wallet address and waits for the operator to fund it. After the initial grant, validator participation uses only normal TON protocols and contracts. The HTTP API has no endpoint for registering a validator or submitting an election entry.

New networks use two-minute validator rounds. Elections are open from 90 to 30 seconds before the next round, and joining instances poll every five seconds. These values are embedded in the zerostate, so changing them requires creating a new state directory on every host.

Two equal-stake validators are not failure tolerant. If either validator stops, the remaining 50% cannot form the greater-than-two-thirds consensus quorum, so block production pauses until quorum returns. Use at least four equal-stake validators to keep producing blocks after one validator stops. For cold-start resilience, publish more than one DHT entry point as well; a local liteserver removes a client dependency but does not replace consensus quorum or peer discovery.

Allow TCP port `18000` while the second host downloads the config or uses the development faucet. Allow UDP port `6302` to the first DHT node and the joined node's configured ADNL UDP port, `4445` by default, when the hosts are separated by a firewall or NAT.

Inspect the joined node from the second host:

```bash
localton node stats --state-dir .localton-node2
```

Keep the joining instance active while the node runs. `Ctrl-C` or `SIGTERM` stops its validator-engine process. A process supervisor such as systemd can restart `localton join` with the same command and state directory.

## Observe network health across nodes

Every bootstrap or join instance reads chain heads, shard state, elections, validator
sets, and block production directly through a TON liteserver. Signed observations
contain only host-owned state such as process health, synchronization progress, and
validator intent; network facts are never copied into the signed payload.

The bootstrap instance collects host telemetry pushed by joined Localton instances
and combines it with its own TON reads. Collection is best effort: an unavailable
dashboard does not stop a joined node or its validator-engine process.

The dashboard maps globally routable advertised IPv4 addresses to countries with
the offline [DB-IP Country Lite](https://db-ip.com/db/lite.php) database. Localton
downloads the pinned database once into `<localton-cache>/geoip/`; individual node
addresses are never sent to DB-IP or a map provider. Private and loopback addresses
remain labeled as private network locations. If the database cannot be downloaded,
the rest of the observability API and dashboard remain available.

Open the bootstrap dashboard at `http://127.0.0.1:18007`. Its API is available at:

```text
http://127.0.0.1:18007/api/v1/openapi.json
http://127.0.0.1:18007/api/v1/network
http://127.0.0.1:18007/api/v1/observation
```

When `join` downloads its global config from a Localton configuration service, it
also discovers that instance as its telemetry collector. A standard TON global config
host does not provide a Localton collector. The local dashboard still reads the network
and shows its own node.

Joining instances reserve the observability port together with the five persistent
node ports. The first join starts at `19000` by default, then reuses the saved range.
Use `--port-base` to select a different first candidate.

Use `--observability-bind` to choose the listener address. Disable network reads,
telemetry publication, collection, and the dashboard with `--no-observability`.

## Native ports

The native network uses these ports by default:

| Endpoint | Purpose |
| --- | --- |
| `127.0.0.1:4441/tcp` | Console for the genesis validator. |
| `127.0.0.1:4442/udp` | ADNL for the genesis validator. |
| `127.0.0.1:18004/tcp` | First-host liteserver. |
| `127.0.0.1:6302/udp` | Local DHT server. |
| `http://127.0.0.1:18000` | Network manifest, global configuration, and health endpoints. |
| `http://127.0.0.1:18001` | Administrative HTTP API and faucet. |
| `http://127.0.0.1:18002/api/v2` | Optional public API V2 proxy. |
| `http://127.0.0.1:18005/api/v2` | Optional internal API V2 backend. |
| `http://127.0.0.1:18006` | Optional API V2 monitor. |
| `http://127.0.0.1:18007` | Network dashboard and signed host-telemetry API. |

## TON HTTP API V2

The Docker image already contains API V2. A native installation requires one separate build.

Install the build task from this repository:

```bash
cargo install --locked --path xtask
```

Build API V2 into the selected state directory:

```bash
xtask build-ton-http-api-v2 --state-dir .localton --jobs 8
```

Then start the network with API V2:

```bash
localton bootstrap --ton-http-api
```

Make sure that the API returns the current masterchain block:

```bash
curl http://127.0.0.1:18002/api/v2/getMasterchainInfo
```

The build uses the pinned API V2 source and the same TON release as the node.
Sources and build files stay under `.localton/tools/ton-http-api-v2`; installed
artifacts go into its `install` directory. Use `--install-dir` to choose another
installation directory:

```bash
xtask build-ton-http-api-v2 --state-dir .localton --install-dir ./build/ton-http-api-v2 --jobs 8
```

With a custom installation directory, pass the installed binary and config to
`localton bootstrap` using `--ton-http-api-command` and
`--ton-http-api-static-config` alongside `--ton-http-api`.

Override the pinned API repository and commit with `--repository` and `--commit`,
or `TON_HTTP_API_REPOSITORY` and `TON_HTTP_API_COMMIT`. The corresponding Docker
build arguments are also available. The commit must be a full 40-character SHA;
the TON submodule remains pinned to the node-compatible version. Changing the
repository or commit invalidates the native build cache. Changing only the
installation directory reuses the compiled binary.

The native build requires these development components:

- CMake, Ninja, Clang, `clang-format`, and `pkg-config`.
- Boost, OpenSSL, ICU, libsodium, and `libmicrohttpd`.
- LZ4, fmt, hiredis, jemalloc, and c-ares.

## Build TON Center API V3

The Docker image builds API V3 through the same `xtask` executable as API V2.
The task checks out a pinned `toncenter/ton-indexer` commit, applies the bundled
Localton patches, and builds the worker, Go API, and Python event classifier:

```bash
xtask build-ton-http-api-v3 --state-dir .localton --jobs 8
```

Sources and build files stay under `.localton/tools/ton-http-api-v3`; installed
artifacts go into its `install` directory. Use `--install-dir` to choose another
installation directory. The installation contains `bin`, `lib`, `include`,
`venv`, `classifier`, and the upstream `LICENSE`.

Use `--component worker`, `--component api`, or `--component classifier` to build
one component. The API builds the worker's native libraries if they have not
been installed for the selected source version. Docker uses these component
options in separate stages to retain its C++, Go, and pip caches.

The task requires the build tools and development libraries installed by the
Dockerfile: Clang, CMake, Ninja, ccache, Go, Python with venv/pip, and the TON
Indexer C++ dependencies. It uses the current user's build directories and
does not install headers or libraries into system directories. The worker
uses portable CPU settings, and the Go API links against its installed marker
libraries.

The default repository and commit are pinned in `xtask`. Override them with
`--repository` and `--commit`, or `TON_INDEXER_REPOSITORY` and
`TON_INDEXER_COMMIT`. The corresponding Docker build arguments remain available.
Changing the commit or bundled patches invalidates the prepared source and
native build directory. This command builds V3; use Docker Compose to run its
services with PostgreSQL and Redis.

## Network configuration

Create `settings.json` without starting the network:

```bash
localton config init
```

Show the persistent configuration:

```bash
localton config show
```

Make sure that the persistent configuration is valid:

```bash
localton config validate
```

The bootstrap workflow creates only the genesis validator. Join every additional full node
or validator through the `join` command so nodes on the same host and remote hosts
follow the same initialization and synchronization path:

```bash
localton join http://127.0.0.1:18000/config \
  --state-dir .localton-validator-a \
  --advertise-ip 127.0.0.1 \
  --node validator-a \
  --validator
```

On its first run, a joining instance reserves one contiguous range containing five
ports for its node. It starts at port `19000` and advances one port at a time until the
complete range is available. Use `--port-base` to choose the first candidate:

```bash
localton join http://127.0.0.1:18000/config \
  --state-dir .localton-validator-b \
  --advertise-ip 127.0.0.1 \
  --port-base 20000 \
  --validator
```

The allocation is saved in the joining instance's `settings.json`. Restarts reuse those exact
ports and never move the node because another process temporarily occupies one.

## Import accounts into the zerostate

`--add-account` adds an active basechain account to a new zerostate. The value is a hex-encoded, single-root `ShardAccount` BoC.

Repeat the option to add more accounts:

```bash
localton bootstrap \
  --state-dir .localton-imported \
  --add-account <SHARD_ACCOUNT_HEX> \
  --add-account <ANOTHER_SHARD_ACCOUNT_HEX>
```

The bootstrap workflow reads the address, TON balance, code, data, and private libraries from each `ShardAccount`.

The import accepts only active accounts from workchain `0`. It rejects duplicate addresses and unsupported account features.

Unsupported features include these items:

- Extra currencies.
- Frozen or uninitialized accounts.
- Anycast addresses and split depth.
- Public basechain libraries.

The bootstrap workflow resets historical transaction fields and storage statistics for the new chain. A `ShardAccount` does not include external global libraries.

The option applies only to a new state directory. Use a new state directory to change the zerostate account set.

## Status and liteserver commands

Show the stored and live network state:

```bash
localton status
localton status --json
```

Use the built-in liteserver client for common queries:

```bash
localton lite last
localton lite account <ADDRESS>
localton lite run-method <ADDRESS> <METHOD>
localton lite shards
localton lite config 15 17 32 34 36
```

Send an external message BoC:

```bash
localton lite send ./message.boc
```

Run a raw official `lite-client` command:

```bash
localton lite exec last
```

## Wallets and local funds

The CLI supports wallet V1, V2, V3, V4R2, V5R1, and Highload V2.

Create and fund a wallet:

```bash
localton wallet create alice --version v4r2
localton wallet fund alice 100
localton wallet info alice
```

Send TON from a managed wallet:

```bash
localton wallet send \
  --from alice \
  --to <ADDRESS_OR_WALLET_NAME> \
  --amount 1.25 \
  --comment hello
```

List managed wallets:

```bash
localton wallet list
```

The CLI does not print private keys. It stores wallet directories with mode `0700` and private key files with mode `0600`.

### Administrative faucet

The administrative API can fund any valid TON address. The `amount` field contains nanoTON as an integer.

This example sends 100 TON:

```bash
curl --request POST http://127.0.0.1:18001/acton_fundAccount \
  --header 'content-type: application/json' \
  --data '{"address":"<ADDRESS>","amount":100000000000}'
```

The request returns after API V2 finds the transfer transaction. Therefore, the faucet requires API V2.

## Nodes and validators

Inspect the node owned by the current Localton state directory:

```bash
localton node stats --state-dir .localton-validator-a
```

Create every additional full node through `join`. Add `--validator` when the
node must participate in elections:

```bash
localton join http://127.0.0.1:18000/config \
  --state-dir .localton-validator-a \
  --advertise-ip 127.0.0.1 \
  --validator
```

Show elections and validator sets:

```bash
localton validator status
```

Enable or disable participation in future elections without stopping the full node:

```bash
localton validator enable --state-dir .localton-validator-a
localton validator disable --state-dir .localton-validator-a
```

Disabling validator mode does not remove the node from the active validator set. It finishes the current round, stops submitting entries for later rounds, remains synchronized as a full node, and continues recovering unfrozen stakes.

Submit an election request or recover an unfrozen stake:

```bash
localton validator participate
localton validator reap
```

Validators with election participation enabled automatically create election keys and submit stakes. Every Localton instance reloads this mode from `settings.json` on every poll, so mode changes do not require a restart. They also recover available stakes and rewards.

## Hardfork configuration

Create a hardfork configuration from the latest block of the genesis node:

```bash
localton hardfork
```

Include an external message and select the output path:

```bash
localton hardfork \
  --external-message ./message.boc \
  --output ./hardfork.global.config.json
```

The command prints the output path and the block identifier that anchors the fork.

## HTTP services

The bootstrap instance starts the configuration API, administrative API, and network dashboard by default.
Configuration and administration bind to `127.0.0.1`. The dashboard accepts host telemetry on all IPv4 interfaces.

The configuration API on port `18000` provides these routes:

- `GET /openapi.json` returns its generated OpenAPI document.
- `GET /` returns the network manifest and service endpoints.
- `GET /localhost.global.config.json` returns the global configuration for host clients.
- `GET /config` returns the global configuration advertised to joining nodes.
- `POST /faucet` sends one development grant to a node-owned wallet.
- `GET /livez` and `GET /healthz` return liveness data.

If Docker forwards LiteServer TCP port `18004` to another host port, set
`LOCALTON_HOST_LITESERVER_PORT` to that host port. The local config response uses
that port and loopback address. Internal node configuration and `/config` retain
their original endpoints. The environment variable applies to one run.
Acton allocates the host port and sets this variable automatically.

The administrative API on port `18001` provides these routes:

- `GET /openapi.json` returns its generated OpenAPI document.
- `GET /v1/status` returns the network state.
- `GET /v1/settings` returns the persistent configuration.
- `GET /v1/wallets` returns public wallet data.
- `GET /v1/processes` returns managed process data.
- `POST /acton_fundAccount` funds an account from the genesis wallet.

Disable either service for one run:

```bash
localton bootstrap --no-config-http
localton bootstrap --no-admin-http
localton bootstrap --no-observability
```

The API V2 proxy preserves methods, paths, queries, bodies, statuses, and end-to-end headers. It also adds browser CORS and PNA headers.

## State and process lifecycle

localton stores network-specific persistent data under the selected state directory.
Downloaded official TON binaries live in the shared per-user cache described above.
The important state files are:

| Path | Content |
| --- | --- |
| `manifest.json` | Network identity, zerostate hashes, liteserver key, and TON binary path. |
| `settings.json` | Persistent network and service configuration. |
| `runtime.json` | Current process identifiers, service endpoints, and the latest observed block. |
| `global.config.json` | Connection data for the local DHT and liteserver. |
| `genesis/` | Validator database, keys, certificates, and node data. |
| `wallets/` | Managed wallet keys and deployment messages. |
| `logs/` | Standard output and error logs for managed processes. |
| `tools/` | Native API V2 source and build artifacts. |

Each Localton instance locks its state directory while it runs. A second instance cannot use the same state directory at the same time.

All long-lived child processes belong to one process registry. Normal exit, signals, startup errors, and child failures use the same cleanup path.

If the first genesis build stops early, the next run removes only incomplete genesis artifacts. It keeps the downloaded TON archive cache.

## Security

All keys are generated inside the state directory during the first run. The repository and container image contain no generated private keys.

The default HTTP bind addresses are local-only. Docker Compose also publishes its ports on `127.0.0.1` only.

The administrative API has no authentication. Do not expose its bind address to an untrusted network.

The local [`.gitignore`](.gitignore) file excludes state directories, keyrings, certificates, wallet keys, binaries, and archives.

## Build the container image

Build the complete image from the repository root:

```bash
docker build -f apps/localton/Dockerfile -t localton:dev .
LOCALTON_IMAGE=localton:dev docker compose -f apps/localton/compose.yaml up -d
```

For Localton development from the repository root, reuse the native TON and indexer files from the published image. This command builds the Rust workspace and replaces only the `localton` binary:

```bash
just build-localton-dev-image
ACTON_LOCALNET_IMAGE=localton:dev cargo run -- studio
```

Set `LOCALTON_BASE_IMAGE` to use another base image. Set `ACTON_STUDIO_LOCALTON_IMAGE` when running the build recipe to select another local tag, then pass that tag in `ACTON_LOCALNET_IMAGE` when starting Studio. Existing environments keep the image recorded in their runtime configuration.

GitHub Actions publishes `ghcr.io/ton-blockchain/localton` for `linux/amd64` and `linux/arm64`. The workflow publishes `latest`, branch, tag, semantic-version, and commit tags.

## Development checks

Run all source checks from `apps/localton` before you submit a change:

```bash
just check
```

## Scope

localton creates a development network. It does not connect the local validator set to TON mainnet or testnet.

The project does not include an explorer or contract editor. Use API V2, API V3, or the liteserver from another tool.

## References

- [TON documentation](https://docs.ton.org/)
- [TON source repository](https://github.com/ton-blockchain/ton)
- [TON Center indexer](https://github.com/toncenter/ton-indexer)
- [Container package](https://github.com/orgs/ton-blockchain/packages/container/package/localton)

## License

Localton is licensed under either the MIT License or the Apache License, Version 2.0, at your option. See [NOTICE.md](NOTICE.md) for third-party notices.
