# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Build Artifacts

- Building Acton and its applications from source requires Rust 1.100.0 or later.

- Update transitive dependencies in the JavaScript workspace, documentation,
  and app templates to resolve npm security advisories, including those
  affecting `js-yaml` and `ws`.

- `cargo xtask sync-artifacts` downloads artifacts from `ton-blockchain/acton`, regardless of the local Git remote.

### Verifier

- Verification statistics show the total beside the page title and compiler versions as a share of the registry without a language breakdown.

### Explorer

- Transaction links now accept external message hashes, including normalized
  hashes from wallets, and open the root transaction of the matching trace.
- From December 15 through January 7, snow rests on ActonScan panels and scrolls with them. Roll snowballs and stack three to build a snowman. Your browser remembers where you place it. Double-click to remove it. On Elections, snow piles up ahead of NOW and spills onto the phase below. Click the large snowman on the home page to launch fireworks.
- The Blocks page fits recent transactions and block lists on mobile screens, and network TPS values animate between refreshes.
- Transaction pages show breadcrumb-shaped loading placeholders immediately while the trace loads.
- Mobile transaction summaries place the favorite action immediately after the status and message-route actions above the route. Transaction detail section labels match field labels on desktop and mobile.
- Mobile navigation opens a two-column bottom sheet with text-only destinations and concise descriptions, a theme dropdown, animated swipe-down and backdrop dismissal, and mobile pages use narrower side gutters. Mobile search opens promptly without rerendering the current page and uses a short entrance animation.
- Mobile account actions and loading placeholders align amounts with action names and dates with addresses while allowing long names to wrap.
- Mobile account history dates align vertically with addresses in the second row.
- NFT labels without artwork use even horizontal spacing and subtler corners in account history.
- Mobile search panels have corners that match the inset search field.
- Mobile token balances keep the amount and symbol together while secondary token links move to the next line when needed.
- Mobile account QR buttons keep the same top and right inset with or without a context card.
- Address QR codes appear larger in account panels and popovers, follow the page theme, and retain the address payload and Telegram Wallet-inspired styling.
- Favorited account stars keep the same yellow fill as other saved items.
- Address QR codes use the same encoder and visual style as Telegram Wallet cards.
- Explorer pages give mobile breadcrumbs and account or transaction content consistent side spacing, and the mobile navigation keeps its appearance control inside the scrollable menu.
- Mobile account and transaction action rows keep full action names visible, while transaction trees indicate horizontal scrolling and the home page uses a shorter top offset.
- The rename action aligns vertically with account names on mobile.
- NFT purchases and sale listings show the payment and specific NFT on one line with a directional separator in account history. Purchase prices are neutral on NFT item pages and signed on buyer or seller pages.
- Account overview panels have subtle borders around their surfaces.
- DNS domain item accounts show one contract type when the generic DNS interface is also present.
- Account action history rows use compact NFT chips and vertical spacing.
- Token table headers and rows align with the history table's left edge.
- Jetton overview cards animate into a narrower layout with a softly textured token background and show an inactive chart when price data is unavailable.
- NFT overview cards fill the height beside the account summary, animate into view, show a softly textured artwork background with a subtle border, and link the collection name when metadata provides one.
- Known NFT item contracts avoid repeating the NFT item interface in account summaries.
- Telegram Wallet accounts show a blue wallet card with their GRAM balance, QR code, and available USD value, and one Telegram Wallet contract label.
- TON DNS item account summaries show renewal, expiry, and the linked wallet.
- Account tabs smoothly move the active highlight between sections, respecting
  reduced-motion preferences.
- Transaction traces present their action summary as Action overview.
- NFT chips leave more space between artwork and the label.
- Failed account actions show red icons and labels in history.
- Account history filters slide into view as a single panel and
  respect reduced-motion preferences.
- History view and sort selectors smoothly move their active highlight.
- Time format selection moves its accent outline between the available formats.
- Loaded account history rows fade in together.
- The Time header aligns with the dates in account history.
- Empty wallet plugin tables use the same empty-state styling as Studio tables.
- Signature authorization status has more space between its indicator and a smaller label.
- Contract data tabs use a thin, contained keyboard focus outline.
- Contract ABI content expands to its full height without an inner scroll area.
- Get-method loading placeholders match the height of a single-line result and shimmer while running.
- Empty decoded maps show their type and `{}` on one line in parsed values and state diffs.
- Parsed addresses outside transaction details show the full address without an identity letter and align with other field values.
- Populated parsed maps end after their last value without extra bottom spacing.
- Storage diffs show newly present values directly without an empty-value transition, using compact corners and filled highlights without outlines.
- TON DNS domain-deployment messages show a copyable .ton name linked to its resolved wallet address, and message bounce flags are labeled "Can bounce".
- TON DNS collection storage shows decoded off-chain metadata URLs as copyable links instead of raw payload slices.
- Parsed field names align with the first line of nested values in account storage and transaction state changes.
- Contract references show an address only once when no separate name is available.
- Contract references open without an extra hover tooltip.
- Contract references reveal their copy action over the trailing address with a leftward background fade and rounded corners, without shifting the chip or leaving the action visible after pointer focus.

### Rust libraries

- Update Rust dependencies across the workspace and applications to resolve
  RustSec advisories in `serde_json`, `maxminddb`, `curve25519-dalek`, and
  `tokio` and replace versions withdrawn from crates.io.

- `rston::liteclient` provides checked block downloads, authenticated headers,
  block lookup by sequence number or time, and configurable block-proof modes.

- TVM stack types and their cell codec are available in `rston::models::vm`.
  Import stack types directly from this module. Replace `tvm_ffi::serde` codec calls with
  `Load`, `Store`, or `CellBuilder::build_from`; TON Center entry conversions
  use functions in `tvm_ffi::json_stack`.

### CLI

- `acton fmt --range` preserves blank lines outside the selected range.

- `acton fmt` and `acton fmt --check` report the path and exit with an error
  if they cannot scan a selected directory.

- `acton wrapper --go` generates Go types, cell codecs, and getter stack codecs
  for one contract, an entire project, or an ABI catalog using
  `tolk-abi-to-go` v0.2.0.

- `acton disasm` decodes `GETEXTRABALANCE` (`F880`) and the surrounding
  instructions in the same cell.

- `acton disasm` preserves library references and other exotic cells in
  `PUSHSLICE_REFS`, `PUSHSLICE_LONG`, and `STSLICECONST` operands.

- JUnit reports include a `skipped` count for each test suite and the entire report.

- Update Markdown and compression dependencies to address RustSec advisories
  RUSTSEC-2026-0414, RUSTSEC-2026-0418, and RUSTSEC-2026-0433.

- `acton up --rollback` restores the previous version from the local backup
  that `acton up` creates before replacing the binary. The rollback is
  offline, picks the most recently modified backup, and is a no-op once the
  restored version is current.

### Linting

- New app templates use their own Biome configuration for formatting and
  linting. `npm run lint` fails on warnings as well as errors.

- The S008 (`negated-is-type-can-use-not-is`) fix keeps the parentheses where
  `a !is T` would parse differently: under another unary operator and before
  `?`, `|`, or `<`.

### Testing

- `acton test --coverage` counts lines and branches executed by external
  messages rejected before `acceptExternalMessage()`.

- `acton test --mutate` passes compiled contracts to child processes through a
  temporary file so large dependent contracts no longer exceed the operating
  system's command-line length limit.

### Simulator

- Repeated requests to `/api/v3/accountStates` for deployed contracts no longer
  leak memory while the simulator checks for token and NFT interfaces.

### Localnet

- Optionally add a node from a local copy of genesis blockchain data with
  `acton localnet node add --copy-state` or the Studio checkbox. The network stops
  while copying and resumes afterward; the new node keeps its own keys and
  synchronizes the remaining blocks.
- Add a MyLocalTon migration guide covering Studio capabilities, genesis parameter
  conversions, wallet identity, account imports, client connections, node management,
  snapshots, and troubleshooting.
- Create networks with a validated `genesis.toml` file through `acton localnet`
  or Studio, including fees, block limits, validators, elections, and consensus.
  A generated JSON Schema provides editor completion and validation for partial files.
  Explicit timing flags override file values before the final configuration is validated.
  Custom network identifiers apply to startup wallets and Studio wallet operations.
  Studio highlights invalid and related genesis fields with explanations before creation,
  and keeps import errors visible until the settings are corrected or reset.
- Localton uses TON `v2026.10` binaries, supports their generated engine
  configuration, and builds HTTP API v2 with matching TON sources.

- Install Localton's TON binaries from custom GitHub releases, including private
  repositories with token authentication, SHA-256 verification, and isolated caches.

- Register genesis ADNL identities before activating the validator, preventing
  a bootstrap crash when consensus starts during console configuration.

- LiteAPI clients share the pure Rust ADNL/TCP transport from `rston`, with
  bounded connection and request deadlines.

- Publish each network's LiteServer port on loopback and include the assigned
  host port in the local global config. New networks reserve six host ports.

## [1.2.1] - 05.10.2026

### Breaking changes

- `acton compile --json` now returns source diagnostics in an `errors` array,
  including source ranges, function context, and related locations.
  Input, configuration, and fatal compiler failures still use the `error`
  string. Consumers must handle both response shapes.

### Compiler and build cache

- Support bodyless `get fun` declarations in ABI interfaces for precompiled
  contracts, runtime builds, RPC ABI sources, and native IDE diagnostics.
- Expose Tolk's `allowEmptyGetFun` option in the Rust compiler API.
- Key Tolk build caches by the linked compiler version and commit, compilation
  settings, and requested artifacts. Existing cache entries are rebuilt.
- Use the bundled Tolk version by default when requesting source verification.
- Remove the obsolete optimization level from the Rust Tolk compiler API.
- Preserve compiler function context and related source locations in check
  output and IDE diagnostics.

### IDE

- Select custom serializers by receiver type when estimating serialized size,
  including generic specializations and alias chains. Ambiguous serializers
  have an unpredictable size.
- Describe `@inline` eligibility and supported early returns in annotation hover.
- Match Tolk 1.5 alias equality and method selection, including alias chains,
  generic receivers, and methods on declared types after smart casts.
- Match Tolk 1.5 smart casts after branch merges, including alias restoration,
  tensor unions, and the types of both ternary branches.
- Track `break` and `continue` paths when inferring loop types, including
  subsequent iterations, loop exits, and nested loops.
- Match Tolk 1.5 by using `bitsN` for fixed-size bit strings and resolving
  explicitly declared `bytesN` aliases as user-defined types.
- Complete `break` and `continue` inside loop bodies, respecting function and
  `try`/`catch` boundaries in Tolk 1.5.
- Offer `@pure` only for `asm` and `builtin` functions and describe its scope in hover.

### Linting

- Preserve diagnostic order in JSON reports, including related compiler locations.
- Follow `break` and `continue` through nested loops and match arms in dataflow
  checks, excluding unreachable statements and evaluating `repeat` counts once.
- Clarify E006 (`pure-function-call-unused`): an unused result may be intentional
  because a `@pure` call can validate input and throw an exception.

### Debugger

- Keep the DAP connection open while the debugger is idle or executing a long step.
- Close lexical scopes by their source ranges after `break`, `continue`, and
  inline returns, keeping outer variables visible when a scope is closed again.

### Studio

- Keep completed test reports and statistics for Studio-started runs when the
  Studio server does not respond within the discovery timeout.

### Dependencies

- Reject unexpected shared-library dependencies in macOS binary checks.
- Validate the shared-library dependency set in Linux release binary checks.
- Use `brace-expansion` version `5.0.12` in generated dApps.
- Allow the CC0-1.0 dependencies used by BIP39 wallet support in dependency checks.
- Remove Localton's `ton` dependency. Get-method stacks use `tvm-ffi` and `rston`,
  and block monitoring uses `rston` block models.
- Remove the direct `ton` dependency from the main Acton workspace. Debugger
  test helpers use `rston` cells and account state.
- Replace yanked `chacha20` versions in Faucet and Localton with version `0.10.2`.
- Limit Faucet's direct SQLx dependency to its SQLite runtime features.
- Reject RSA dependencies in Faucet builds while excluding the unused SQLx MySQL
  driver's RSA advisory from lockfile audits.

### Actonscan

- Fix Docker image builds for the Actonscan backend.
- Fix compilation of the Actonscan backend against the shared `LiteServer` client.
- Show testnet TPS from its dedicated public backend, with the latest indexed block time
  and partial-window indicators.
- Download P2P shard blocks from competing peers so an unresponsive peer does not
  hold up indexing until its request times out.

### Wallets

- Support TG Wallet rev00 and explicit mnemonic schemes: `ton` (default),
  `bip39` for 12 or 24 words, and `rotation` for separate anchor and signing keys.
  Configure `mnemonic-scheme` in `wallets.toml`, pass `--mnemonic-scheme` when
  importing, or select the scheme interactively.
- Support an optional `wallet-id` in wallet configuration. An explicit ID is
  used on every network; omitting it keeps the version- and network-specific default.
- Store wallet workchains as `i8` in `WalletConfig`, matching standard TON addresses.
  Configuration values outside `-128..=127` are rejected during parsing.
- Remove the redundant `input` encoding field from `acton wallet sign --json`.
  The signed body remains hex encoded.

### Testing

- Accept an `exitCode` predicate in `toHaveFailedTx`, matching the predicate
  against actual transaction exit codes while still requiring a failed transaction.
- Mutation testing limits each mutant to 60 seconds by default, including compilation and tests.
  Set `--mutation-timeout` or `[test.mutation] timeout` to change the limit.
  Timed-out mutants appear as `TIMED OUT`, remain outside the mutation score,
  and do not stop the remaining mutants. The final exit code is 1 if any mutant times out.
- Mutation testing no longer hangs when a child process fills its stdout or stderr buffer.

## [1.2.0] - 16.09.2026

This release introduces **Acton Studio**, a browser workspace for testing,
deploying, and debugging TON applications. **Simulator** provides lightweight
local execution and network forks, while **localnet** runs real TON validators
in Docker. **Actonscan** and the new source verifier bring transaction inspection,
verified contract code, and browser-based debugging into the same workflow.

Everyday development gains typed RPC calls, source-level gas profiles, and
get-method execution metadata. The native language server powers editor tooling,
and formatter fixes address cases where formatting lost code or broke syntax.

### Upgrade Notes

#### Generated code and standard library

- Regenerate wrappers after upgrading. Wrapper type names and default filenames
  now use the PascalCase contract ID from `Acton.toml`, independent of the source
  filename and `display-name`. Update imports and type references where these
  names differ.
- Currency names in output and documentation now use GRAM and nanogram.
  Use `grams(...)`, `reserveGramsOnBalance(...)`, and `{:gram}` or `{:grams}`.
  The old `ton(...)`, `reserveToncoinsOnBalance(...)`, and `{:ton}` aliases remain
  supported. Serialized action failures use `not_enough_grams_to_send` and
  `cannot_reserve_grams`.
- `crypto.getFastRandomBytes(bytes)` now consumes the VM random state and no
  longer accepts a seed. For repeatable results, set the seed with
  `testing.setRandomSeed(seed)` or `random.setSeed(seed)` before generating bytes.
- Local tests and scripts start with the current wall-clock time. Forks with an explicit block number use the
  selected block timestamp; latest forks use the current wall-clock time. Set `testing.setNow(...)` explicitly when a test
  requires a fixed time.
- After a real-network broadcast, `ExternalSendResult.isAccepted()` reports an
  error because submission does not prove acceptance. Use
  `waitForFirstTransaction()` or `waitForTrace()` to inspect execution.
  `acceptanceKnown` indicates whether acceptance is known.

#### Local development commands

- Use `acton simulator` for the lightweight environment previously exposed as
  `acton localnet`. Its configuration remains in `[localnet]`.
  `acton localnet` now manages real TON validators in Docker.

#### Wallets and verification

- TON Connect uses native wallet selection, QR codes, and deep links.
  The local browser bridge and `--tonconnect-port` option were removed.
- Custom networks default to global ID `-3` for Wallet V5 address derivation.
  Set `networks.<name>.global-id = -239` for custom endpoints that use mainnet
  wallet addresses.
- `acton verify` uses the new source verifier and requires a testnet payment
  for each new public verification attempt. The payment is bound to the compiled
  code hash. See [verification](docs/content/docs/verify.mdx) for the workflow.

### Acton Studio

[Acton Studio](docs/content/docs/studio.mdx) is a local browser workspace
for an Acton project. Start it with `acton studio` at `127.0.0.1:3015`.

- Run tests and inspect saved results, logs, traces, coverage, gas profiles,
  and mutation reports.
- Manage simulator and localnet environments alongside mainnet and testnet.
  Inspect contracts, deploy with project wallets, and review network API calls.
- Control local environments from one workspace, with snapshots, wallet
  funding, configuration editing, and operation progress.

### Simulator

[Acton simulator](docs/content/docs/environments/simulator/overview.mdx) runs a lightweight TON
simulation with `acton simulator`. It supports local development and forks of
mainnet or testnet state without running validators.

- Control mining and virtual time, fund wallets and Jettons, and edit account
  state or blockchain configuration for repeatable scenarios.
- Keep state in SQLite and save, restore, import, or export snapshots.
  Snapshots include queued messages and virtual time.
- Connect dApps through TON Center v2/v3, emulation, and streaming APIs.
  An optional LiteAPI supports clients that can operate without full proof
  verification. A bundled explorer provides account and transaction inspection.

### Localnet

[Localnet](docs/content/docs/commands/localnet.mdx) runs a real TON network in
Docker, managed through `acton localnet` or Studio. The `localton` runtime supplies
validators, a liteserver, TON Center v2/v3 APIs, and indexers.

- Manage named networks and nodes, validator elections, block and election
  timing, logs, and operation progress. Nodes can join from separate hosts.
- Import accounts, fund project wallets, and save or restore cold snapshots.
  Administrative account edits use coordinated hardforks with recovery snapshots.
- Inspect topology, validator performance, stakes, block timing, transaction
  throughput, and pending queues. Studio includes a configurable activity
  generator for transfers, Jettons, and NFTs.

### Actonscan

[Actonscan](https://actonscan.com/) is a standalone explorer for mainnet, testnet,
and custom TON Center networks. Custom network links can be shared without API
keys.

#### Accounts and networks

- Display and copy account addresses with indexed bounceability and the selected
  network flag, consistently with address QR codes.
- Blur NFT images outside recognized ecosystem collections by default. Reveal
  one image temporarily, remember an NFT, or allow its whole collection in the
  browser. NFT pages, history thumbnails, and account previews share these
  preferences. Account previews show ecosystem NFTs first.
- Inspect accounts, token and NFT holdings, staking pools, multisigs, vesting
  contracts, and lockers. Search accepts addresses, names, tokens, and pasted
  explorer links.
- Follow transaction trees, actions, value flow, state changes, and message flow
  across shards. Large traces load in parts and identify omitted segments.
- Browse blocks, historical network configuration, TL-B schemas, validators,
  and election timelines. Save addresses, transactions, and blocks as favorites.

#### Contract tools

- Browse verified sources and ABIs, import local build artifacts, and call get
  methods with typed arguments and decoded results.
- Inspect BoCs with Cell Inspector using ABI, TL-B, DNS, or Jetton metadata
  parsers. Inspect cells, disassemble code, and convert address formats.
- Emulate internal or external messages with account, time, and signature
  overrides. Inspect traces, debug Tolk code in the browser, and share emulations.
  Wallet V4 and V5 messages have dedicated editors.

### Source Verification

The new source verifier recompiles Tolk, FunC, and Tact contracts and checks the
resulting code hash. Verified source bundles, compiler details, ABIs, and available
source maps can be retrieved by code hash or contract address.

- The verifier service supports testnet and mainnet payments and resolves
  contract code hashes across both networks.
- `acton verify` handles Tolk source uploads and testnet payments.
  Already verified code succeeds without another payment. Use
  `--payment-tx-hash` to resume an eligible paid attempt.
- Published bundles preserve the exact source bytes used by the compiler.
  Publication and payment state survive interrupted writes and service restarts.
- Service operators can configure upload limits, compiler timeouts and
  concurrency, API-key access, and read-only mode. Verification status includes
  compilation queue progress.

### Testnet Faucet

The testnet faucet funds wallets through `acton wallet airdrop`, Studio, and
Actonscan. Clients solve a proof-of-work challenge before submitting a claim.

- Claim limits account for destinations, devices, and GitHub identity tiers.
- Persistent jobs track payouts across service restarts. Operators can inspect
  service health and pause new claims during maintenance.

### Build Artifacts

- `build("Contract")` updates generated dependency code before compilation, so
  scripts use current sources after edits or branch changes without a separate
  `acton build`.
- `acton build --output-sources <DIR>` and `[build].output-sources` export
  `<contract>.source.json` bundles for source and ABI import into Explorer.
  Bundles include compiler and debug metadata. Precompiled BoC contracts do not
  produce source bundles.
- `acton build --output-boc <DIR>` and `[build].output-boc` export compiled and
  precompiled contracts as `<contract-name>.boc`. Each contract's configured
  output path remains available.
- `build("...", "<...>.types.tolk")` accepts interface files without an
  entrypoint.

### Wrapper Generation

- Per-contract Tolk and TypeScript settings under
  `[contracts.<name>.wrappers.*]` inherit individual fields from project defaults.
  CLI options take priority.
- Tolk wrappers accept union aliases as storage types. Generated test stubs
  use the corresponding storage types and imports.
- Tolk `fromStorage(...)` accepts an optional workchain, defaulting to
  `BASECHAIN`. Deployments preserve the selected workchain and shard settings.
- Generation checks invalid names and name collisions before writing files,
  including collisions after PascalCase conversion.

### Project Setup and Scripts

- Cancelling a script prompt stops execution. Ctrl+C exits with code `130`;
  Escape and terminal I/O errors exit with code `1` instead of accepting a default.
- Commands load `.env` from the project selected by `--project-root` or
  `--manifest-path`, including RPC commands with an explicit project selection.
- `acton new` and `acton hooks new` support `pre-push` and `pre-commit` checks.
  New scaffolds default to `pre-push`. Hook errors explain how to make Acton
  available in Git and WSL environments.
- Nested `runGetMethod` assertion failures now make scripts exit with a failing
  status.
- `waitForFirstTransaction()` and `waitForTrace()` ignore earlier executions
  when the same external message is sent again in a new script run.
- Script traces use the script ABI when contract metadata is unavailable.
  Missing-library, unreachable-endpoint, and broadcast failures have clearer
  diagnostics. Script links use Actonscan by default.

### RPC and ABI Lookup

- `acton rpc call <address> <method> [args...]` calls get methods by name or ID,
  parses Tolk arguments, and decodes results. Raw TON Center stacks and structured
  JSON errors are also supported.
- `rpc call` and `rpc info` accept `--block-number` for historical state and
  `--abi <path>` for ABI JSON or Tolk interfaces. `rpc call --with-comments`
  includes ABI field descriptions in text and JSON output.
- `rpc info` decodes union and nested storage, Jetton metadata and balances,
  and multisig participants and thresholds. The bundled ABI catalog recognizes
  more contracts and message opcodes.
- Transaction trees preserve all branches when transactions in different accounts
  share the same logical time, including in `acton rpc trace`.
- `acton doc abi <contract-or-code-hash>` prints ABI JSON from the project,
  bundled catalog, or verifier. RPC commands also use verified ABIs when local
  metadata is unavailable.
- RPC reuses compiled `.types.tolk` interfaces and caches verifier ABIs on disk.
  Verifier caches are separate for each endpoint and provide cached data during
  outages.

### Test Runner

- `acton test` accepts multiple files and directories and runs overlapping
  selections once. This applies to coverage, profiling, gas, and mutation runs.
- `--no-capture` streams test stdout and stderr while retaining output for
  JUnit reports and Test UI.
- Test runs report to Studio when it is running for the same project.
  Reporting does not affect test success. Disable it with
  `--no-studio-reporting` or `[test].studio-reporting = false`.
- Fuzz tests pass generated `address` parameters as slices, fixing failures
  caused by incorrectly typed arguments.

### Testing Helpers

- `SendResultList.getUsedGas<Msg>(params)` returns the gas used by the first matching
  transaction. If none matches, the error shows the search parameters and transaction tree.
- `testing.createExternalTraceIterationCursor()` executes an external-in
  message and its descendants step by step.
- `testing.treasury(name, workchain)` can create treasuries outside the basechain,
  including the masterchain. The default is `BASECHAIN`.
- `testing.setRandomSeed(seed?)` controls random state, and
  `testing.setChecksigIgnore(bool)` controls signature checks during emulation.
- `ExternalSendResult.hideTraceFromUi()` and `SendResultList.hideTraceFromUi()`
  hide setup traces in saved reports without changing transactions available
  to tests.
- Added inclusive `toBeInRange` and `lisp_list<T>` containment, emptiness,
  and length matchers.
- `toBeApproxEqRel` accepts `maxDeltaDenominator` for finer relative precision.
  The default is `100` for percentages. Use `1_000_000` for millionths.

### Gas Profiling and Benchmarks

- Source-level gas profiles are available through `--gas-profile`, with
  `cpuprofile` and `collapsed` export formats. `--gas-profile-include-tests`
  includes test functions. Test UI shows flamegraphs and per-frame instruction
  tables with source locations and gas costs.
- `bench.measure(...)` from `testing/bench` returns the callback result, gas usage,
  instruction statistics, and TASM. `bench.format` and `bench.formatDiff`
  display profiles and comparisons.
- Gas profiles resolve ABI message names even when messages have no opcode
  prefix.

### Emulation and Forks

- Forked tests and scripts resolve accounts, configuration, libraries,
  and previous-block context from one pinned masterchain snapshot. Explicit
  historical forks also use the block timestamp; latest forks use wall-clock time.
  Caches for the selected block are reused across runs.
- Remote contracts that use on-chain libraries trigger automatic library
  discovery and registration during emulation and contract inspection.
- Get methods see the account's actual balance during emulation.
- `BlockchainConfigMap` supports signed 32-bit parameter IDs, so
  `setParamRaw` and `getParamRaw` can access negative configuration parameters.

### Retrace and Diagnostics

- Retrace supports tick-tock transactions, localnet, and custom networks through
  configured TON Center endpoints. Replay loads previous masterchain blocks
  and checks account-history continuity.
- Failure backtraces filter internal `__` helper frames from call-site lists.

### Test UI

- Transaction details show decoded storage, storage diffs, final account
  balances, actions, and gas and fee summaries.
- Transaction details in Test UI and Studio tests link to the selected
  transaction's logs. The Logs tab scrolls to the transaction and expands its
  VM or executor log.
- Trace overviews show value flow across accounts. Treasury deployment traces
  can be collapsed.

### Get-Method Results

- `net.runGetMethodExt<Ret>()` returns `GetMethodResult<Ret>` with
  `meta.gasUsed` and `meta.exitCode`, including failed VM executions.
- `isSuccess()` recognizes successful exit codes `0` and `1`. `unwrap()`
  checks success and decodes the saved stack. `toHaveExitCode()` checks an
  expected exit code without decoding the result.

### Standard Library and Value Rendering

- Updated the bundled compiler to Tolk 1.4.2.
- `crypto.rawSignSlice(privateKey, data)` signs byte-aligned slice data with
  Ed25519 for `CHKSIGNS` and `isSliceSignatureValid`.
- `boc.encode` converts cells or unread slice data into raw BoC bytes with an
  optional CRC32C checksum. `boc.decode` reads single-root BoCs with or without
  an index or checksum.
- `format` and `println` support binary output, hexadecimal prefixes, width,
  fill, alignment, and sign-aware zero padding. ANSI escapes do not affect
  padding width.
- `BigArray<T>` values display as flat arrays with their element type instead
  of exposing internal chunks. Arrays stored as elements remain nested.
- `parseInt` and `promptInt` accept decimal, hexadecimal (`0x`), and binary
  (`0b`) values with signs and underscore separators. Prompt defaults use the
  same parser.
- Rich bounced messages (`0xfffffffe`) expose the original payload in printing,
  RPC traces, message matchers, profiling, and indexing. Legacy bounce bodies
  (`0xffffffff`) remain supported.
- Dynamic packing and unpacking support `bitsN`. Value rendering handles
  bit-string map keys, `addr_none`, generic containers, and large integers.
  Legacy empty TON Center lists decode as null values.

### Formatter

#### Source preservation

- Incomplete functions and methods, lambda parameter defaults, and comment-only
  files retain their contents. Multiline strings preserve whitespace-only lines.
- Consecutive unary signs stay separate, preserving valid expressions such as
  `- -x` and `+ +x`.
- Comments between annotations and declarations, in empty lists, generic
  arguments, tuples, and control-flow branches are preserved.
- ASM instructions, assert delimiters, and parenthesized type delimiters stay
  outside preceding `//` comments. Union variants remain part of the type.
- `fmt-ignore` preserves separators between list items, keeping argument lists,
  parameters, tuples, and generic arguments valid.

#### Syntax and layout

- Supports bodyless get-method declarations, empty tuple types, and enum members
  separated by semicolons.
- Parses statements directly in match arms, escaped quotes in triple strings,
  and `(| int)` types.
- Method chains after multiline struct literals align consistently.
  Binary continuations use the surrounding expression or condition indentation.
- Parenthesized types with line comments put their contents on separate
  indented lines.

### Linter and Type Analysis

- `S009`, `prefer-grams`, recommends `grams()` instead of standard-library `ton()`.
  `acton check --fix` replaces calls when no local binding shadows `grams`.
- `E031`, `unnecessary-not-null-assertion`, detects redundant `!` operators
  and provides an automatic fix.
- `acton check` tracks mutations through generic method receivers, preventing
  incorrect suggestions to make mutated variables immutable.
- Type inference handles generic receivers, overloads, and narrowing more
  accurately. Incremental analysis refreshes changed files, their importers,
  and scoped generic parameters.

### Language Server and VS Code

`acton ls` and the official VS Code extension share a native language server for
Tolk, Fift, TASM, TL-B, and `Acton.toml`. A WASM build supports browser integrations.

- Tolk tooling includes type-aware completion, auto-imports, navigation,
  references, rename, signature help, inlay hints, and formatting.
  File renames update imports. Call hierarchy and selection ranges help navigate
  code.
  Compiler errors and linter findings include quick fixes where available.
- Language-specific tooling includes Fift and TL-B navigation, TASM instruction
  documentation, and `Acton.toml` file references, linter-rule descriptions,
  and toolchain version hints.
- Runtime settings control hints, completion, and diagnostics without restarting
  the server. VS Code supports multiline script commands and clearer setup
  diagnostics.
- The server starts when `.acton/tolk-stdlib` is missing and handles positions
  in source files with non-ASCII characters correctly.
- Custom integrations should use standard LSP methods and the documented
  `tolk.getTypeAtPosition`, `ton/profile`, and `ton/disassemble` requests.
  See the [protocol reference](docs/content/docs/ide-support/language-server-protocol.mdx).

### Distribution and Contributors

- Linux network clients use rustls, avoiding OpenSSL symbol conflicts with
  bundled TON code.
- Compressed UI assets, templates, and lazily loaded instruction data reduce
  the release binary size.
- Building from source requires Rust 1.97.1. Frontend development uses Bun 1.4
  and TypeScript 7.0. Git LFS is required for documentation images and visual
  snapshots.
- Shared frontend packages live under `packages/`, with reusable Explorer,
  transaction, faucet, and UI components. Frontend checks use Biome.
- Dependency security updates, hardened package installation, vulnerability
  checks, and release attestations cover the workspace and project templates.

## [1.1.0] - 22.05.2026

Acton 1.1.0 is the first feature release after `v1.0.0`. It focuses on
external-message testing, transaction matcher precision, BoC contract support,
library publishing safeguards, formatter/debugger ergonomics, Tolk 1.4.1
update, and a broad documentation refresh.

### Breaking Changes and Migration

- Regenerate generated wrappers after upgrading. External incoming message
  wrapper methods now return `ExternalSendResult` from `net.sendExternal(...)`,
  so checked-in Tolk wrappers should be refreshed with `acton wrapper <contract>`
  to expose accepted/rejected metadata and the new external-in helpers and
  matchers.

### CLI and Tooling

- `acton fmt` now supports `--stdin`, allowing editor integrations to format
  Tolk source from standard input without creating a temporary file. Invalid
  `--stdin`/path combinations now fail with normal clap diagnostics.
- `acton script` now reports missing generated dependency helpers with a more
  direct error. Missing files such as `@gen/JettonWallet.code.tolk` are
  highlighted in the error output, and script execution stops immediately after
  the build failure.
- `[test].ui` in `Acton.toml` is now applied correctly as if `--ui` had been
  passed on the command line.
- `acton up` now correctly supports the bare `trunk` version alias.
- Generated command docs, man pages, and help snapshots were refreshed around
  formatter, testing, trace, verification, wrapper, localnet, and retrace
  behavior.

### Libraries

- `acton library publish` now checks local `libraries.toml` and global
  `global.libraries.toml` for an exact hash and network match before publishing.
  When a match exists, Acton warns that top-up is usually cheaper than creating a
  new masterchain library account.
- In interactive mode, publishing a tracked library can top up an existing local
  or global library entry instead of publishing a duplicate. If several tracked
  entries match, Acton lets the user choose the exact entry and updates that
  entry's `last_topup_timestamp` after a successful top-up.
- Before sending a publish transaction, Acton now performs a warning-only
  on-chain library lookup by hash. If the library already exists on-chain, Acton
  prints a warning and still continues publication. Lookup errors are ignored so
  the publish flow is not blocked by temporary RPC failures.

### Build, Wrappers, and Contracts

- Added initial support for contracts represented by an explicit BoC plus an
  ABI-like Tolk type file. Build, wrapper generation, script execution, RPC
  info, and tests now cover runtime code loaded from BoC sources.
- `acton wrapper --all` now handles BoC contracts consistently: it includes BoC
  contracts with valid type metadata and skips or reports actionable errors for
  BoC contracts without usable type information.
- Template scripts and wrappers were cleaned up for Jetton, NFT, and W5
  extension projects, including common helper updates and regenerated wrapper
  output.
- Template project READMEs now describe generated project structure and
  validation commands more consistently across contract-only and app templates.

### Testing, Matchers, and Emulation

- Added first-class test-runner support for external-in messages.
  `net.sendExternal(...)` now returns `ExternalSendResult`, a wrapper that keeps
  the produced `SendResultList` when the message is accepted and preserves
  emulator failure metadata when the external-in message is rejected before an
  accepted transaction trace is produced.
- `ExternalSendResult` exposes the accepted trace through `transactions` and the
  rejected-send metadata through `error`, including the emulator message,
  whether the message was not accepted, the VM exit code when available, and an
  internal diagnostic id used by Acton to retrieve richer emulator details.
- Added external-in helpers for tests:
  `ExternalSendResult.isAccepted()`, `unwrap()`, `at()`, `giveName()`,
  `waitForFirstTransaction()`, `waitForTrace()`, and
  `findExternalOutMessage()`.
- Added external-in matchers:
  `expect(result).toBeAccepted()`,
  `expect(result).toBeNotAccepted()`, and
  `expect(result).toHaveExternalVmExitCode(...)`. Failed checks now render the
  external status, emulator reason, compute/action failure details, known TVM
  exit-code descriptions or ABI error names, source location, and
  `onExternalMessage` backtrace details with `--backtrace full`.
- External-in diagnostics now cover rejected messages without
  `acceptExternalMessage()`, missing or invalid account state, mismatched
  `StateInit`, missing libraries, explicit VM throws before acceptance, accepted
  compute/action failures, and external send failures before any transaction
  trace is produced.
- Transaction search parameters now support `sendMode`, so
  `findTransaction(...)`, `toHaveTx(...)`, `toNotHaveTx(...)`,
  `toHaveSuccessfulTx(...)`, `toHaveFailedTx(...)`, and `executeTill(...)` can
  filter child transactions by the parent `SEND_MODE_*` action that produced
  them. Mismatch diagnostics render expected send modes as named constants.
- Local emulation now honors Param 45 precompiled contract entries by contract
  code hash for transaction execution and get-method C7 state, matching the
  fixed gas and zero-step transaction shape used by the network.
- Gas profiling and transaction formatting now resolve message names from both
  destination and source contract ABIs, improving diagnostics when the message
  was sent to an unexpected contract.
- Coverage output tables were tightened for more compact CLI display.
- Snapshot write failures now fail tests instead of being silently ignored.
- `acton test --save-test-trace` and Test UI trace metadata now better preserve
  contract display names separately from stable contract ids/names, including
  path-like display names.
- Trace saving and UI reporting now log missing emulation results to test
  stderr, making trace/report mismatches easier to diagnose.

### Debugging, Runtime Rendering, and Test UI

- Debugger rendering now treats Tolk `map<K, V>` values as first-class `MapKV`
  values instead of generic structs. Empty maps display as `{}`, non-empty maps
  show their entry count in DAP variable summaries, and map entries still expand
  as child variables.
- Empty extra-currency maps in the runtime `InMessage.valueExtra` field now
  display as `map<int32, varuint32> = {}` instead of a confusing `()` or raw
  empty cell.
- The debugger no longer recompiles all project contracts when resolving the
  known treasury code hash, avoiding unnecessary work for treasury frames.
- Debugger expression evaluation keeps map entries accessible through field
  paths, including backticked numeric keys.
- Debugger stepping and TxCursor support were improved, including better
  filtering for step-in and new integration coverage for cursor-based traces.
- Test UI now uses contract display names from trace metadata when available
  while keeping stable contract ids for file lookup.
- Contract metadata files in saved traces now include richer display-name
  information, making UI labels more accurate for generated or path-like
  contract names.
- Potential trace-loading, missing-emulation, and contract-metadata issues now
  have clearer diagnostics in the UI/backend path instead of silently producing
  `0 transactions`.

### Standard Library, Formatter, and Linter

- Updated the bundled Tolk compiler to Tolk v1.4.1.
- Added `parseCellFromBase64` to the standard library.
- Improved TON and nanoton formatting for large values and edge cases.
- Numeric diff output now better explains mismatches between different integer
  types.
- Linter rule documentation and implementation were refreshed for compiler
  errors, imports in contracts, bounce handlers, naming rules, documented throw
  values, and unauthorized access.
- Tolk linter internals gained consistency fixes around per-root settings and
  rule diagnostics.

### Documentation and Website

- The CI setup page was rewritten and corrected for GitHub Actions and GitLab
  CI, including frontend validation guidance and clearer Acton setup examples.
- Testing documentation was expanded across built-in matchers, coverage, gas
  profiling, trace bundles, configuration, fork testing, cookbook examples, and
  custom matchers.
- Build-system, wrapper, CLI command, linter, standard-library, scripting,
  deployment, verification, project-management, walkthrough, and tutorial pages
  received broad factual and wording improvements.
- The docs site gained OS-specific install tabs, no-copy controls for selected
  snippets, richer file-tree rendering, Mermaid diagrams, gas-report
  highlighting, Acton CLI grammar improvements, dotted Tolk annotation
  highlighting, and an `Acton.toml` file icon.
- Landing and installation pages were refreshed with updated assets, corrected
  universal links, dynamic `tonconnect-manifest.json`, better light-theme
  styling, fixed play-button styling, corrected redirects, and updated Open
  Graph metadata.

### Localnet preview

> Warning: the localnet features listed in this section are still preview work
> and are not available to end users yet. They are documented here so the
> release notes capture the repository changes, but they should not be treated
> as a stable or supported 1.1.0 feature surface.

- Added localnet status reporting and initial admin/control state endpoints.
- Renamed localnet control/admin endpoints to the `acton_*` namespace and added
  `acton_setShardAccount`, `acton_sendInternalMessage`, state dump/load, and
  snapshot-oriented flows.
- Added an initial OpenAPI description for the localnet control API and docs
  generation support for that API.
- Localnet now uses `127.0.0.1` instead of `localhost` for generated endpoints.
- Internal messages sent through TON Center-compatible endpoints are now
  rejected, with raw internal-message flows moved to the Acton-specific
  endpoint.
- Added work-in-progress wallet support, faucet simplification, explorer
  dashboard pages, search, wallet and token/NFT views, trace transaction APIs,
  and improved fork-mode badges in the localnet UI.
- Added localnet support for `@ton/ton` stack formatting and USDT-like jettons
  with library wallets and off-chain metadata.
- Fixed localnet emulation endpoint behavior and simplified obsolete state
  source endpoints by removing `acton_setStateSource` and
  `acton_getStateSource`.

## [1.0.0] - 11.05.2026

Acton 1.0 is the first stable release available to everyone. It marks the
result of six months of work, thousands of engineering hours, and hundreds of
thousands of lines of code.

Acton rethinks smart-contract development on TON: fast tests, straightforward
testnet and mainnet deployment, local and production debugging, AI-assisted
workflows, and many other tools that finally make smart-contract development
productive and approachable.

Learn more about Acton on the official website:

https://ton-blockchain.github.io/acton/

## [0.5.0] - 10.05.2026

Acton 0.5.0 is a focused public-release follow-up to 0.4.0, adding TON Connect
support for verification approval transactions, improving typed cell and
cell-tree formatting, making mutation testing and coverage work for dependent
contracts, expanding wrapper generation and starter templates, refreshing the
Tolk compiler and TON executor config, and tightening documentation, release
CI, debugger snapshots, and UI inspection flows.

### Breaking Changes and Migration

- `acton up` now reads release metadata only from the public
  `ton-blockchain/acton` repository. The temporary fallback repository used
  during the public-release transition is no longer queried, so mirrors or
  tooling that depended on fallback release metadata should switch to the
  primary repository.
- Compiler ABI JSON now uses `client_ty_idx` on struct fields that have
  `@abi.clientType(...)` after the Tolk compiler update. Direct ABI consumers
  should read the indexed client type from `unique_types` instead of relying on
  the previous field shape.
- The Acton linter no longer ships the `E023`
  `incoming-messages-duplicate-opcode` rule because duplicate incoming-message
  opcodes are now handled by the Tolk compiler. Configurations that explicitly
  enable, disable, or explain `E023` should remove that rule reference.

### CLI, Wallets, and Verification

- Added `acton verify --tonconnect` and `--tonconnect-port` so contract
  verification can be approved through a TON Connect wallet instead of a stored
  Acton wallet.
- Added `acton library publish --tonconnect` and
  `acton library topup --tonconnect`, with `--tonconnect-port`, so library
  publication and top-up transactions can also be approved through TON Connect.
- `acton up` now targets the public Acton release repository, keeps a hidden
  `--yes` flag for JetBrains plugin compatibility, and reports release lookup
  and release-list failures with clearer GitHub/network diagnostics.
- Wallet airdrops now use the new faucet endpoint and wait for airdrop
  completion more reliably.
- Wallet airdrop challenge handling now validates the challenge version before
  using the response.
- Wallet airdrop challenge requests now use the faucet's JSON `POST` flow with
  the target address and TON airdrop type, matching the current faucet API.
- `acton script` now gives a clearer error when `waitForTrace()` cannot find a
  trace, including the timeout path used by scripts that print the result.
- `acton verify`, `acton up`, and related generated man/help output were
  regenerated around the new flags and release repository behavior.

### Project Templates and Wrappers

- Tolk wrapper generation now supports external incoming messages, including
  contracts that expose both internal and external message surfaces.
- The bundled Tolk compiler/TON objects and TypeScript wrapper generator were
  updated to the Tolk 1.4.
- Starter templates and app scaffolds were normalized across Counter, Empty,
  Jetton, NFT, and W5 Extension projects: app templates gained `.env.example`
  files, generated project metadata became more consistent, and the empty-app
  and W5 app templates now include project-specific `AGENTS.md` guidance.
- Generated GitHub Actions workflows in starter templates are now split into
  contract and dApp checks where appropriate, cover both `main` and `master`,
  use least-privilege permissions and concurrency cancellation, and pin the
  refreshed `setup-acton` action.
- App template `npm run test` scripts now succeed without requiring an Acton
  project, so generated dApp-only workflows can run independently from contract
  checks.
- `acton new --templates` now returns richer machine-readable template
  metadata, and generated help/man output was refreshed around the updated
  template list and app scaffolds.
- Generated contract headers now use the local Git user name when available,
  falling back to `Acton User` when it is missing.
- Jetton, NFT, and W5 Extension templates received consistency fixes, including
  unified author metadata, kebab-case NFT script names, refreshed W5 wrapper
  helpers, and regenerated TypeScript wrappers.
- The W5 Extension starter template was finalized with refreshed message
  definitions, generated Tolk wrappers, and TypeScript wrappers.
- Template opcode and hex literal casing is now normalized to lowercase in the
  built-in templates.

### Stdlib, Formatting, and ABI Decoding

- Added the `{:cell-tree}` formatter for `format()` and `println()` so
  cells, slices, builders, and typed `Cell<T>` values can be rendered as a tree
  of cell references.
- Typed `Cell<T>` values now display decoded data when the compiler ABI can
  parse the cell, improving `println`, formatted output, and debugger/type
  views.
- `Expectation<SendResultList>.toEmitExternalMessage<T>()` now reports a much
  more actionable failure, including the searched message type/opcode and the
  transaction list context.
- Exit-code formatting now distinguishes compute-phase and action-phase exit
  codes, so known codes are shown in the correct phase-specific context.
- Small opcodes such as `0x1` are formatted more consistently in transaction
  and message output.
- `tolk-fmt` handles `!` chains more predictably and no longer breaks
  single-argument generic type syntax such as `<T>` in common chains.

### Testing, Mutation, Coverage, and Debugging

- Mutation testing now supports contracts that depend on the mutated contract,
  including embedded and library-ref dependencies such as Jetton minter/wallet
  setups. Dependent contracts are rebuilt with the mutated dependency override
  before child test runs.
- Targeted `acton build <contract>` runs now refresh generated dependency-code
  helpers for parent contracts that embed or reference the rebuilt contract,
  preventing stale `library_ref` and embedded-code helper files.
- Test trace snapshot paths now normalize test names, which makes generated
  trace artifacts more stable and filesystem-friendly.
- Debug rendering now prints empty cells, slices, and builders as explicit
  `empty cell`, `empty slice`, and `empty builder` values, and storage decoding
  is more reliable in debugger snapshots.
- Coverage now works for library-reference-based contracts such as Wallet W5.
- Coverage now also resolves project contracts deployed from generated
  dependency-code helpers such as `gen/*.code.tolk`, which fixes coverage for
  dependent-contract flows like Jetton minter/wallet setups.
- W5 debugging no longer emits an unnecessary warning and handles the W5 flow
  correctly.

### UI and Trace Inspection

- Test UI now warns when the connection to the runner is lost.
- Parsed cell/slice views can parse values even when remaining bits are present,
  which is useful for W5 and other partially decoded payloads.
- Parsed cell, slice, and builder values now include a button for copying the
  full hex BoC.
- UI packages were updated alongside the compiler ABI refresh and typed-cell
  decoding changes.
- Shared UI transaction rendering was refined for the updated tutorial and
  inspection flows, including clearer account details, disassembly, action
  summaries, transaction tree entries, and exit-code chips.

### Docs, Release CI, and Internal Polish

- Documentation gained wallet-management, verification, and deployment how-to
  guides, a refreshed quickstart/walkthrough, a full tutorial flow, agent-skills
  pages, and style corrections across Acton.toml, debugging, testing, IDE
  support, installation, libraries, and welcome pages.
- JetBrains and VS Code documentation was expanded with reorganized screenshot
  assets, new extension feature coverage, terminal/action/test-runner views, and
  updated demo media.
- Documentation gained new dApp development and project-management guides,
  including TypeScript wrapper workflows and expanded library, scripting,
  walkthrough, and IDE-support coverage.
- The documentation site now redirects `/docs` to `/docs/welcome` locally and
  supports richer file-tree visualization in docs pages.
- Documentation gained a reusable `Callout` component and stricter external
  link validation around redirects.
- Release CI now generates cargo-dist manifest checksums for release binaries,
  links the released `acton-installer.sh`, and removes obsolete mirroring
  workflows for trunk, objects, and release artifacts.
- Documentation deployment and labeler workflows now skip draft pull requests.
- Dockerfile links were updated to match the current public-release layout.
- `ton-objs` archive checksum mismatch diagnostics now mention
  `TON_OBJS_DISABLE_ARCHIVE_SHA_VERIFY` for environments that intentionally
  bypass archive verification.
- Tree-sitter dependencies were refreshed, including the `ip-address` update,
  and the TON executor config was updated.

## [0.4.2] - 08.05.2026

Test release.

## [0.4.1] - 08.05.2026

Test release with public repository.

## [0.4.0] - 04.05.2026

Acton 0.4.0 is a broad follow-up to 0.3.0. It stabilizes the dApp and wrapper
surface, adds project-level toolchain pinning, expands RPC, retrace, debugger,
Test UI, and localnet inspection workflows, and tightens testing, coverage,
linter, formatter, docs, templates, and editor integrations.

### Breaking Changes and Migration

- The short `-v` verbosity flag was removed from `acton test`,
  `acton script`, and `acton retrace`. Use the long `--verbose` flag for
  executor logs and retrace detail output.

  ```bash
  # before
  acton test -v
  acton script scripts/deploy.tolk -v

  # after
  acton test --verbose
  acton script scripts/deploy.tolk --verbose
  ```

  Root `acton -v` remains the version shortcut, so downstream wrappers should
  avoid assuming that `-v` means command-local verbosity.

- `SendResultList.wait()` was renamed to
  `SendResultList.waitForFirstTransaction()` and now returns `SendResult?`
  instead of `bool`. This makes the confirmed on-chain root transaction
  available to scripts instead of only reporting whether it was found.

  ```tolk
  // before
  val ok = txs.wait();
  if (!ok) {
      return;
  }

  // after
  val applied = txs.waitForFirstTransaction();
  if (applied == null) {
      return;
  }
  println("applied at lt {}", applied!.lt);
  ```

- `acton build` now writes Tolk compiler ABI JSON files to `build/abi/` by
  default. If custom tooling reads ABI artifacts from the main build output
  directory, update it to read `build/abi/<contract>.json` or pin the old-style
  location explicitly:

  ```toml
  [build]
  output-abi = "build"
  ```

  The CLI override is `acton build --output-abi <DIR>`.

- The TypeScript wrapper directory spelling was normalized from
  `wrapper-ts/` to `wrappers-ts/`. Update `Acton.toml`,
  frontend imports, generated-project checks, and documentation snippets that
  still reference the singular form.

  ```toml
  # before
  [wrappers.typescript]
  output-dir = "app/src/wrapper-ts"

  # after
  [wrappers.typescript]
  output-dir = "app/src/wrappers-ts"
  ```

- Acton HTTP clients now ignore `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, and
  system proxy settings by default to avoid macOS sandbox proxy autodetection
  crashes. Set `ACTON_USE_PROXY=1` or `ACTON_USE_PROXY=true` when your
  environment requires those proxy settings.

- Several linter diagnostics were reclassified from error-style `E...` codes
  to style `S...` codes, and the linter docs were regenerated around the new
  numbering. Update `Acton.toml` lint configuration, CI filters, snapshot
  expectations, and inline suppressions if they reference numeric rule codes
  directly.

- Compiler ABI JSON now stores canonical types in `unique_types` and references
  them by `ty_idx`, including monomorphic struct and alias instantiations.
  Tooling that reads ABI JSON directly should stop expecting inline `ty`,
  `target_ty`, `body_ty`, `return_ty`, or `prefix_str` fields and use the new
  indexed fields instead. The reflection helpers
  `reflect.typeAbiJsonOf*()` were replaced with `reflect.typeUniqueIdxOf*()`.

### CLI, Project, and Network Workflows

- Added project-level toolchain pinning through `[toolchain] acton = "..."`
  in `Acton.toml`. Project commands check the configured Acton version before
  running, while `acton up` remains available from the same directory so users
  can install the expected version.
- New projects and templates now pin the current Acton version, include clearer
  `.env.example` guidance, and document proxy and TON Center API-key behavior
  more explicitly.
- Added `acton init --stdlib-only` for refreshing `.acton/` without reading or
  patching `Acton.toml`.
- `acton wallet list` no longer requires an `Acton.toml`, which makes wallet
  inventory commands usable outside an initialized project.
- `acton script` now supports TON Connect flows, ABI-driven argument parsing,
  clearer trailing argument forwarding with `--`, better non-interactive
  wallet errors, and remote-state cache invalidation after broadcasting.
- Testnet wallet airdrop requests now include a stable non-empty
  `x-device-uid` header derived from the local machine identifier, while
  keeping the device value out of the JSON claim payload.
- Added `acton rpc trace` for rendering TON Center v3 traces as stable decoded
  transaction trees, plus `acton rpc block` and `acton rpc block-number` for
  latest masterchain block inspection.
- Added Nushell support to `acton completions`, while the completion generator
  and root help now share the same base command metadata, including version
  flag aliases.
- Remote account-state loading now uses `/api/v2/getShardAccountCell` where
  available, and localnet implements the same endpoint for compatibility with
  the emulator and tracing stack.
- `acton compile` now exits with code `1` for missing files and reports
  conflicting stdout/file output choices more clearly.
- Acton HTTP calls now send a versioned `acton/<version>` `User-Agent` across
  update, doctor, wallet, verifier, localnet, and API-client workflows.
- `acton up` no longer special-cases Homebrew-style installation paths.
- CLI help, command descriptions, color handling, wallet setup hints, and
  non-interactive `acton new` errors were tightened across the command surface.

### Wrappers, Templates, and dApps

- Added Vite-based dApp scaffolding through `acton init --create-dapp`,
  including standalone empty-app support and generated TypeScript wrapper usage
  in Counter, Jetton, NFT, and wallet-extension flows.
- Added the Wallet W5 Extension template and aligned it with the Counter,
  Jetton, NFT, and empty-app template families.
- Templates now share more app components and styles, use Acton's TON Connect
  manifest, display full traces in scripts, pin Acton versions, and include
  stronger README, script, ESLint, wrapper, and byte-for-byte consistency
  checks.
- App templates now inject normalized npm package names while preserving
  `package.json` and `package-lock.json` field order, avoiding unnecessary
  lockfile churn in generated projects.
- Counter, Jetton, NFT, empty-app, and wallet-extension templates were refined
  with owner checks, cleaner tests, better TON Center key handling, Tolk
  metadata strings, fewer unnecessary casts, and more consistent generated app
  wiring.
- Jetton, NFT, and wallet-extension template tests now use more consistent
  import grouping, helper placement, and `test <domain>:` name prefixes, and
  Jetton scripts now point their default metadata image at the Acton logo
  instead of the broken TON symbol URL.
- Added `acton wrapper --all` for regenerating wrappers across configured
  contracts.
- Generated wrappers now integrate typed `@abi.clientType(...)` declarations,
  use `.gen` filenames, avoid unused imports, include explicit return types,
  and no longer suppress formatter and linter checks by default.
- TypeScript wrapper generation was updated and template commands now expose a
  clearer wrapper-regeneration path for projects that include generated app
  code.

### Testing, Coverage, and Stdlib

- Added `@test.skip("description")`. Skip and TODO reasons now appear in
  console output, Test UI, JUnit, and TeamCity reports.
- `acton test` now fails when no tests are selected, validates custom networks
  earlier, reports missing wallets with better setup guidance, and correctly
  merges CLI flags with `Acton.toml` settings.
- Fork-mode tests now preserve remote last-transaction LT/hash metadata from
  TON Center, and additional fork-mode coverage was added for scripts and
  test-runner flows.
- Mutation testing now checks that the baseline test run is green before
  mutating and gives clearer output when filtering selects no baseline tests.
- JUnit and TeamCity reports now include richer captured stdout/stderr,
  location hints, skip/TODO details, and failure context.
- The dot reporter prints clearer runtime and failure details, avoids gas
  snapshot noise when tests fail, and benefits from faster message processing.
- Test runner filesystem helpers and snapshot APIs now reject absolute paths,
  parent-directory escapes, and symlink escapes outside the project root.
- Coverage excludes `.test.tolk` files by default, handles very large VM logs
  better, and keeps the branch-coverage work from 0.3.0 available in the normal
  reporting flow.
- Stdlib gained `SendResultList.waitForTrace()`, interactive `promptInt` and
  `promptAddress`, better non-interactive prompt fallbacks, array `.map()`,
  `.filter()`, and `.each()`, `BASECHAIN`, state-init search parameters, and
  external-in transaction body/message decoding.
- `expect().toEqual()` and `expect().not.toEqual()` now compare typed
  values instead of raw tuple layouts, which fixes nullable struct and union
  equality and produces clearer diffs for nested structs, arrays, and top-level
  union cases.
- Fixed `Expectation<map<K, V>>.toHaveLength` value ordering and improved
  `net.isDeployed`, matcher behavior, bounce opcode handling, empty-data
  opcode loading, and typed mismatch rendering for `env.slice()` values.

### Debugging, Tracing, and UI

- Console transaction trees, retrace, Test UI, and localnet explorer views now
  cover external-in, tick-tock, reserve, send-message, `setCode`, and
  `changeLibrary` actions with richer ABI-decoded bodies, opcode chips, mode
  descriptions, source locations, failure context, and fallback rendering.
- On-demand disassembly is available for `setCode` and embedded
  `changeLibrary` actions, and `acton disasm --json` can emit machine-readable
  disassembly with source-map ranges.
- `acton disasm` is more tolerant of malformed or partial code slices: invalid
  opcodes and undecompilable inline/ref code are emitted as `embed x{...}`
  slices, dictionary decompilation falls back to raw cells when needed, slice
  output uses stable uppercase hex, and real-world TASM reference fixtures were
  added for regression coverage.
- Localnet v3 trace lookup now supports `msg_hash`-based discovery and
  `sendBocReturnHash` normalization, which also powers
  `SendResultList.waitForTrace()`.
- Storage diffs, parsed maps, state-init views, tree tooltips, trace selectors,
  and large trace handling were made more readable and less layout-sensitive.
- Transaction tree formatting now handles contracts created with `fromAddress`
  more clearly, and script debugging works with those contracts.
- Debugger stepping and rendering were improved for child VMs, stop requests,
  parent-frame locals, invalid-message stops, union type display, and
  Compiler-ABI-based decoding.
- Retrace output now handles transactions with skipped compute phases and
  transactions without message bodies more reliably.
- The UI stack was moved to the Compiler ABI model, gained clearer action code
  readability, fixed optional coverage loading, restored missing theme
  behavior, and addressed security audit findings.

### Tolk, Formatting, Linting, and Build

- Acton now relies on compiler ABI metadata for contract ABI, `println`, and
  `format` handling instead of the deprecated tree-sitter-based `ContractAbi`
  path.
- Tree-sitter, resolver, formatter, and wrapper generation now understand
  annotated struct fields and typed `@abi.clientType(...)` declarations.
- `tolk-fmt` now preserves user-authored line breaks in function calls,
  function parameter lists, and union type aliases, and handles file header
  comments, single-string annotations, struct field annotations, simple literal
  calls, and type instantiation formatting more predictably.
- `acton fmt` now supports `--range startLine:startChar-endLine:endChar` for
  editor integrations that need to format only a selected UTF-8 byte range in a
  single `.tolk` file, and range formatting keeps surrounding nodes and import
  order untouched.
- `tolk-fmt` no longer rewrites explicit struct literal fields like `foo: foo`
  into shorthand `foo`; the linter remains responsible for suggesting that
  style change when appropriate.
- Added and refined `acton check` inspections for explicit `.toCell()` inside
  `createMessage({ body: ... })`, documented enum values used in `throw ...`
  paths, dict-type usage, unsafe send/reserve patterns, and related
  style/error classifications.
- Send-mode and reserve-mode literal autofixes now emit bitwise `|`
  expressions, and existing numeric `|` expressions are normalized to named
  mode constants when all bits are recognized.
- `acton meta get-schema` now exposes schemas for custom mutation rules and
  linter JSON reports.
- Linter JSON, GitLab, and SARIF output include richer fix applicability and
  rule metadata, and the documentation generator now records source paths for
  generated linter rule pages.
- Build output now separates compiler ABI artifacts into `build/abi/`, supports
  `[build].output-abi` and `--output-abi`, and can skip automatic `.acton/`
  stdlib installation with `ACTON_DISABLE_AUTO_STDLIB`.

### JetBrains Plugin

The separate TON plugin for JetBrains IDEs also moved during the
`0.3.0 -> 0.4.0` window.

- Acton setup in the IDE is more self-contained: the plugin can discover Acton
  from the default `~/.acton` install location, warns when an Acton project has
  no usable executable, offers installer/configuration/docs actions, and can
  set up a missing project stdlib through `acton init --stdlib-only` or the
  first `acton build`.
- Acton actions now work better in monorepos. File-based features resolve the
  nearest `Acton.toml`, Tolk stdlib detection is context-aware for nested Acton
  projects, contract/script/run/test/retrace completions use that context, and
  Windows paths and test-location parsing were tightened.
- Contract gutters, `Acton.toml` gutters, and `Acton.toml` context actions
  gained direct paths for building contracts, disassembling contract code,
  regenerating all Tolk or TypeScript wrappers, and initializing a dApp with
  `acton init --create-dapp`.
- The assembly preview was rebuilt around `acton compile --source-map` and
  `acton disasm --json`, with a dedicated read-only assembly editor, source to
  assembly block mapping, refresh states, and clearer failure rendering.
- `acton fmt` integration now supports fragment/range formatting using the
  same zero-based UTF-8 byte range format as the CLI.
- Debug and test ergonomics improved with declaration-hover value evaluation,
  rerun-selected-test support in the test tree, Tolk file path console links,
  and cleaner parameter hints for noisy helpers such as `format`, `send`,
  `expect`, `println`, `address`, and `ton`.
- Tolk language support now understands annotated struct fields, dotted
  `@abi.*` annotations, type arguments inside `@abi.clientType(...)`, the
  newer contract header fields, alias-field completion, enum value inlay hints,
  shorter import-mapping paths, and improved TLB reference resolving.

### VS Code Extension

The official TON extension for VS Code also moved during the same
`0.3.0 -> 0.4.0` window.

- Acton setup became more automatic: the extension detects project
  `Acton.toml` files, resolves Acton from the default `~/.acton/bin/acton`
  location before falling back to `PATH`, prompts for install/configuration/docs
  when Acton is missing, and records the configured path after a successful
  install.
- Tolk contract code lenses now expose build, Tolk wrapper generation, and
  TypeScript wrapper generation actions, while `Acton.toml` wrapper sections
  gained code lenses for regenerating all configured Tolk or TypeScript
  wrappers.
- VS Code formatting now passes selected ranges through to `acton fmt --range`
  with zero-based UTF-8 byte columns instead of refusing range formatting.
- BoC and sandbox disassembly now goes through `acton disasm` instead of the
  bundled `ton-assembly` package, aligning VS Code output with the CLI and the
  new disassembler behavior.
- Acton quick-fixes now save the files they edit and rerun checks for the active
  document, while the language server handles external file creates, updates,
  deletes, stale duplicate events, and encoded `@` paths more reliably.
- Tolk language support caught up with the latest surface: annotated struct
  fields, dotted annotations, type-valued annotation arguments, the
  `@abi.clientType(...)` shape, removal of `symbolsNamespace` contract-header
  completion, a quick action for generating 32-bit struct opcodes, less noisy
  parameter hints, and more robust completion in incomplete expressions and
  import-mapping-heavy projects.

### Documentation, CI, and Internal Polish

- Documentation gained a refreshed landing page, video previews, linter error
  previews, how-to guides for formatting and linting, updated CI setup docs,
  all testing articles, 404 handling, `robots.txt`, `llms.txt` pages, and
  updated install URLs.
- The docs site now generates framework-native `robots` and `sitemap` routes,
  includes `sitemap.xml` in robots output, requires page descriptions, and
  filters hidden pages out of the sitemap.
- Docs validation now checks navigation, external links, typos, formatting, and
  generated command/rule references more aggressively.
- The docs site received refreshed styling, footer and navigation updates,
  theme fixes, OG image updates, PR preview support, and fewer hidden or stale
  pages.
- Project logging now rotates logs, suppresses unnecessary debug-log warnings
  when the default log path is unavailable, and reports relevant proxy and
  stdlib environment variables through `acton doctor`.
- Internal crate names were normalized, native objects and dependencies were
  refreshed, stricter clippy rules were enabled, and CI/cache behavior was
  tightened around docs, generated artifacts, checksums, security updates, and
  template consistency.
- The JetBrains and VS Code editor repositories added or tightened Zizmor-based
  GitHub Actions security checks during the same release window.

## [0.3.2] - 27.04.2026

Acton 0.3.2 expands project scaffolding, wrapper generation, disassembly,
script argument handling, and stdlib test APIs while tightening formatter,
linter, debugger, localnet, and reporting behavior. It also refreshes the
documentation site and fixes several wrapper, template, logging, and UI issues
found after 0.3.1.

### Added

- Added `acton init --create-dapp` for scaffolding Vite-based TypeScript apps,
  along with app templates and generated TypeScript wrappers for Counter,
  Jetton, and NFT projects.
- Added `acton meta get-schema` support for the custom mutation rules schema
  and the lint JSON report schema.
- Added `SendResultList.waitForTrace()` and localnet v3 trace lookup support,
  including `msg_hash`-based trace discovery.
- Added stdlib support for interactive `promptInt` and `promptAddress`, array
  `.map()`, `.filter()`, and `.each()`, `BASECHAIN`, external-in transaction
  body/message decoding, and state-init search parameters.
- Added a linter inspection for documenting enum values used in `throw ...`
  paths. The inspection is available but allowed by default.
- Added `acton disasm --json`, which returns machine-readable disassembly with
  optional source-to-assembly mapping ranges from `--source-map`.
- Added ABI-driven parsing and validation for `acton script` arguments, with
  clearer support and error reporting for arrays, nullable values, addresses,
  strings, cells, and other CLI-passed types.
- Added tree-sitter support for annotated struct fields and typed
  `@abi.clientType(...)` declarations.

### Changed

- Generated wrappers now use `.gen` filenames, avoid unused imports, include
  explicit return types, and stop suppressing linter and formatter checks by
  default.
- Counter, Jetton, and NFT templates were refined with unified contract
  sources, `.env.example`-based setup, clearer wrapper regeneration flows,
  prettier README/tests/scripts, app flows, owner checks, and consistency
  checks for generated wrappers.
- The dot reporter now prints richer failure/runtime details, supports more
  cases with colors, and benefits from faster message processing.
- Coverage and VM log handling now scale better for very large VM logs.
- `tolk-fmt` now handles file header comments, single string annotations,
  simple literal function calls, and type instantiation formatting more
  predictably.
- Debugger stepping and rendering were improved for child VMs, stop requests,
  parent-frame locals, invalid-message stops, and union type display.
- Documentation gained a refreshed landing page, video previews, linter error
  previews, link validation, PR previews, and updated install URLs.
- Internal crate names were normalized to the current kebab-case naming style.
- `state_init` now uses `Cell<StateInit?>` to match the latest Tolk 1.4
  expectations.

### Fixed

- Fixed wrapper generation around unused imports and shard address calculation.
- Fixed NFT and Jetton template issues, including TON Center key handling in app
  templates.
- Fixed the Counter app template by aligning wallet flows with TonConnect UI.
- Fixed `net.isDeployed` and related matcher logic for prefunded and
  deterministic deploy paths.
- Fixed empty-data handling in `TlbMessageRelaxedGeneric.loadOpcode` and
  improved bounced opcode matching for the new prefix format.
- Fixed logging setup and addressed a UI security audit finding.
- Fixed docs cache and missing documentation pages in CI.

## [0.3.1] - 23.04.2026

Acton 0.3.1 is a focused follow-up to 0.3.0. It improves the test runner and
both UI surfaces, expands transaction and action inspection in the Test UI and
localnet explorer, and smooths a handful of scripting, formatting, and docs
rough edges.

### Added

- Added support for `@test.skip("description")` in the test runner. Skip and
  TODO reasons now flow through console output, the Test UI, JUnit, and
  TeamCity reporting.
- Added Nushell support to `acton completions`.
- Added a new lint inspection that warns about explicit `.toCell()` inside
  `createMessage({ body: ... })`, where the extra conversion is usually
  unnecessary.
- Added on-demand disassembly for `setCode` and embedded `changeLibrary`
  actions in the Test UI and localnet explorer.

### Changed

- Expanded Test UI and localnet explorer transaction views for
  `external-in` and `tick-tock` flows, including better root visualization,
  richer phase and action details, and better handling of large traces.
- Send-message actions now show ABI-decoded bodies, opcode chips, clearer
  send-mode descriptions, and better fallback handling for raw and bounced
  payloads.
- `reserve`, `setCode`, and `changeLibrary` actions now render with clearer
  mode details, failure context, and code/library inspection.
- Parsed maps and storage diffs are now rendered more readably in transaction
  details and tree tooltips, and oversized trace selectors/tooltips are now
  scrollable instead of stretching the layout.
- `tolk-fmt` now preserves user-authored line breaks in function calls,
  function parameter lists, and union type aliases.
- `acton up` no longer special-cases Homebrew-style installation paths.

### Fixed

- Fixed `net.sendExternal()` on real networks and cleaned up the surrounding
  wait-for-transaction flows used by templates and scripts.
- Fixed a `404` on optional coverage loading in the Test UI.
- Fixed several broken docs links and generated documentation references.

## [0.3.0] - 20.04.2026

Acton 0.3.0 focuses on cleaning up and consolidating the surface introduced in
0.2.0. It renames several CLI and manifest concepts around broadcasting,
local execution, wrappers, and imports; reorganizes the Acton stdlib; and adds
a richer localnet explorer, much stronger debugger output, better coverage and
test-runner performance, Tolk 1.4 support, and a new NFT starter template.

### Breaking Changes and Migration

- `acton script` no longer uses `--broadcast`. Passing `--net <network>` now
  both selects the live network and enables real broadcasting. Local emulation
  is still the default when `--net` is omitted.

  ```bash
  # before
  acton script scripts/deploy.tolk --broadcast --net testnet

  # after
  acton script scripts/deploy.tolk --net testnet
  ```

  If you previously used `--broadcast` in project scripts, README snippets, CI
  jobs, or shell aliases, remove it everywhere. If you still want local
  execution against remote state, keep using `--fork-net` without `--net`.

- TON Center authentication is now environment-only and split by network.
  User-facing `--api-key` flags and the `[test].api-key` config field were
  removed. Use `TONCENTER_TESTNET_API_KEY` for testnet flows and
  `TONCENTER_MAINNET_API_KEY` for mainnet flows.

  ```bash
  # before
  acton test --fork-net testnet --api-key YOUR_API_KEY
  acton script scripts/deploy.tolk --net mainnet --api-key YOUR_API_KEY

  # after
  TONCENTER_TESTNET_API_KEY=YOUR_API_KEY acton test --fork-net testnet
  TONCENTER_MAINNET_API_KEY=YOUR_API_KEY acton script scripts/deploy.tolk --net mainnet
  ```

  Built-in `mainnet`/`testnet` commands now pick the matching env var
  automatically. For `custom:<name>`, Acton reads
  `<NORMALIZED_NAME>_API_KEY` instead, for example `custom:foo-bar` ->
  `FOO_BAR_API_KEY`. The old shared `TONCENTER_API_KEY` fallback is gone.

- `acton litenode` was renamed to `acton simulated-localnet`, and the manifest section
  `[litenode]` was renamed to `[localnet]`. The network name stays `localnet`,
  so `--net localnet` and `[networks.localnet]` do not change.

  ```toml
  # before
  [litenode]
  port = 3010
  fork-net = "testnet"

  # after
  [localnet]
  port = 3010
  fork-net = "testnet"
  ```

  Update CLI commands, docs links, helper scripts, and config lookups that
  still refer to `litenode`.

- `Acton.toml` renamed `[mappings]` to `[import-mappings]`.

  ```toml
  # before
  [mappings]
  wrappers = "tests/wrappers"

  # after
  [import-mappings]
  wrappers = "wrappers"
  ```

  The old section name is not the canonical config surface anymore, so rename
  it instead of keeping compatibility shims in downstream tooling.

- Contract config field `name` was renamed to `display-name`. The
  `[contracts.<NAME>]` key is now the canonical contract name used for CLI
  selection, dependency naming, helper generation, and wrapper generation;
  `display-name` is an optional UI/log label only.

  ```toml
  # before
  [contracts.counter]
  name = "Counter"
  src = "contracts/counter.tolk"

  # after
  [contracts.Counter]
  display-name = "Counter"
  src = "contracts/Counter.tolk"
  ```

  New scaffolds now use PascalCase contract names and filenames for consistency,
  but the hard migration requirement for existing projects is the
  `name -> display-name` rename. If you keep older contract keys, helper file
  names and generated function names continue to follow those keys.

- Default generated Tolk wrapper locations moved from `tests/wrappers/` to
  `wrappers/` in standard layouts, and from `contracts/tests/wrappers/` to
  `contracts/wrappers/` in `--app` layouts. The default `@wrappers` mapping was
  updated accordingly.

  If your tests, scripts, editors, or CI still import or watch the old paths,
  either move the files or pin the legacy layout explicitly:

  ```toml
  [wrappers.tolk]
  output-dir = "tests/wrappers"
  test-output-dir = "tests"

  [import-mappings]
  wrappers = "tests/wrappers"
  ```

- Default generated TypeScript wrapper output moved from `wrappers/` to
  `wrappers-ts/`.

  If your frontend imports from the old directory, either update the import
  path or pin the old output directory:

  ```toml
  [wrappers.typescript]
  output-dir = "wrappers"
  ```

- Generated dependency helper files were renamed from
  `<dependency>_code.tolk` to `<dependency>.code.tolk`.

  ```text
  # before
  gen/jetton-wallet_code.tolk

  # after
  gen/JettonWallet.code.tolk
  ```

  Update any checked-in generated helpers, import statements, globs, and
  scripts that reference the old `_code` suffix.

- The test runner now recognizes only dotted `@test.*` annotations. Legacy
  object-style `@test({...})` forms are ignored.

  ```tolk
  // before
  @test({ skip: true })
  @test({ todo: "later" })
  @test({ fail_with: 42 })
  @test({ gas_limit: 1000 })
  @test({ fuzz: { runs: 64, seed: 42 } })

  // after
  @test.skip
  @test.todo("later")
  @test.fail_with(42)
  @test.gas_limit(1000)
  @test.fuzz({ runs: 64, seed: 42 })
  ```

  Update all existing test sources before relying on skip/todo/fail/fuzz
  behavior in 0.3.0.

- `acton test` and `acton script` no longer print low-level executor debug
  logs by default. If you relied on the old always-verbose behavior for CI,
  snapshots, troubleshooting, or `debug.dumpStack()` output, pass `-v` /
  `--verbose` explicitly.

  ```bash
  # before
  acton test
  acton script scripts/debug.tolk

  # after, to keep the old debug-log-heavy output
  acton test -v
  acton script scripts/debug.tolk --verbose
  ```

  Verbosity above one level is not supported yet, so use `-v` once instead of
  `-vv`.

- Lint suppression comments were renamed from
  `// acton-disable-next-line <rule>` to
  `// check-disable-next-line <rule>`.

  ```tolk
  // before
  // acton-disable-next-line unused-variable

  // after
  // check-disable-next-line unused-variable
  ```

- The Acton stdlib import surface was reorganized in
  [#849](https://github.com/ton-blockchain/acton/pull/849). Several top-level
  modules were flattened, several testing/emulation APIs moved into
  better-scoped modules, and a few legacy paths were removed.

  | Before                              | After                                                                                                            | Notes                                                                        |
  |-------------------------------------|------------------------------------------------------------------------------------------------------------------|------------------------------------------------------------------------------|
  | `@acton/build/build`                | `@acton/build`                                                                                                   | Flat import path                                                             |
  | `@acton/crypto/crypto`              | `@acton/crypto`                                                                                                  | Flat import path                                                             |
  | `@acton/ffi/ffi`                    | `@acton/ffi`                                                                                                     | Flat import path                                                             |
  | `@acton/promts/prompts`             | `@acton/prompts`                                                                                                 | Fixed typo and flattened path                                                |
  | `@acton/testing/transaction_expect` | `@acton/emulation/network` plus `@acton/testing/expect`                                                          | Transaction matchers now live with `SendResultList`                          |
  | `@acton/testing/outlist_expect`     | `@acton/types/out_actions` plus `@acton/testing/expect`                                                          | Out-action matchers now live with out-action types                           |
  | `@acton/emulation/tracing`          | `acton test --save-test-trace`, `SendResultList.giveName(...)`, and the saved-trace/Test UI workflows            | Trace export moved out of the old stdlib module                              |
  | `@acton/vm/vm`                      | use the specialized replacements in `@acton/emulation/testing`, `@acton/emulation/network`, and `@acton/types/*` | For example, `vm.registerLibrary(...)` became `testing.registerLibrary(...)` |

  If you maintain custom helper libraries or examples, search for the removed
  paths directly and rewrite imports rather than relying on transitive aliases.

- Build-owned generated artifacts now live under `build/` instead of `.acton/`.
  This affects shared compilation cache, saved traces, mutation sessions, and
  project-local logs:

  | Before                     | After                     |
  |----------------------------|---------------------------|
  | `.acton/cache`             | `build/cache`             |
  | `.acton/traces`            | `build/traces`            |
  | `.acton/mutation-sessions` | `build/mutation-sessions` |
  | `.acton/logs`              | `build/logs`              |

  `.acton/` still remains the home of the bundled Acton stdlib and other
  project-managed support files, so do not delete it. Update CI caches,
  cleanup scripts, editor integrations, and `.gitignore` rules that still
  assume build-owned artifacts live under `.acton/`.

- Raw Tolk compiler JSON now follows upstream `snake_case` field names instead
  of `camelCase`. This is primarily a breaking change for custom integrations
  that consume compiler ABI or source-map JSON directly. If you only use
  `acton build`, `acton wrapper`, or the bundled TypeScript generator, migrate
  your own tooling only where it reads the raw compiler payloads.

### Localnet, CLI, and project workflows

- Replaced the old `litenode` surface with `localnet` across the CLI, docs,
  config schema, manpages, and internal crates, making the terminology match
  the already-existing `localnet` network name.
- Added a bundled localnet explorer UI with better account pages, ABI-aware
  contract display, wallet support in `v3/accountStates`, account type
  reporting, opcode display, and broader TON Center v3 compatibility.
- Added state persistence controls for localnet startup and shutdown via JSON
  load/dump flows, plus clearer localnet wallet-airdrop guidance across CLI
  errors.
- Script and run flows now default explorer links to `tonscan`; pin
  `--explorer` explicitly if your docs, tooling, or operator workflow relied on
  a different explorer provider.
- Added `acton up --force` to reinstall the currently selected version even
  when it already matches the installed build.
- Added a new NFT template with collection, item, wrappers, tests, and
  deployment scripts, and simplified `acton new` with optional advanced setup
  prompts and a hidden `--templates` catalog mode for IDEs and tooling.
- New scaffolds now default to PascalCase contract names and filenames, and the
  generated project scripts and docs were updated to the new wrapper and
  broadcast conventions.
- Shell completion, path completion, and command reference generation were
  improved across `script`, `wrapper`, and top-level command help.
- Improved `acton script` exit-code failure output with clearer failure phases,
  descriptions, and actionable follow-up hints around backtraces and wallet or
  deployment setup issues.

### Testing, Coverage, and Stdlib

- Refactored the Acton stdlib into a clearer module layout, splitting
  emulation-heavy APIs across `@acton/emulation/network`,
  `@acton/emulation/testing`, and `@acton/emulation/scripts`, and moving
  matcher APIs closer to the types they operate on.
- Added branch coverage to the console coverage table and LCOV output, and
  significantly reduced coverage memory use on larger test suites.
- Build caching now excludes Fift output from default cache entries, reducing
  cache size and warm-load overhead while still generating Fift when explicitly
  requested.
- `acton test` now hides executor debug logs by default and exposes `-v` for
  low-level executor output when needed, reducing noisy output and memory use in
  normal runs.
- Added support for loading libraries from the emulated blockchain via
  `net.loadLibrary(...)`, and `net.getConfig()` now returns the real blockchain
  config in broadcast mode.
- Improved matcher ergonomics with support for function-valued matchers and
  faster search in larger send-result lists.
- Scripts can now use matcher helpers directly, and matcher evaluation now
  works correctly with FFI-backed helpers.
- Added universal `println` and `format` helpers across the scripting and
  testing surface, wallet helper APIs for exposing wallet key pairs and wallet
  IDs from open broadcast wallets, prompt-library improvements for
  non-interactive environments, and stronger `parse*` implementations in
  `fmt`.

### Debugging, Compiler, and Language Tooling

- Expanded the debugger with evaluate requests, conditional breakpoints,
  better JetBrains and VS Code behavior, raw-address display, TON-aware coin
  rendering, richer exception naming, and substantially improved rendering for
  typed storage, `Cell<T>`, maps, unions, enums, strings, slices, builders,
  out actions, and inbound messages.
- Debugging flows now better support custom network config, missing libraries,
  external inbound messages, and ABI-based decoding during replay.
- Added support for Tolk 1.4 closures, improved lambda formatting, fixed tuple
  and tensor parsing edge cases, added support for numeric separators like
  `1_000_000`, and aligned compiler JSON with upstream Tolk output.
- Debugger previews now do a better job with non-loaded lazy fields by
  deserializing slices when possible.
- Added `acton compile --allow-no-entrypoint` for compiler/debugging workflows
  that intentionally compile files without a contract entrypoint.
- Added new `acton check` inspections for dict-type usage and for preferring
  `throw Errors.ErrorName` over raw `throw CONST_NAME`, plus richer exported
  rule tags including `Deprecated`.
- Runtime error reporting now uses compiler ABI metadata to show source-level
  error names more consistently across tests, scripts, and debugger output.

### JetBrains Plugin

The separate TON plugin for JetBrains IDEs also moved materially during the
same `0.2.0 -> 0.3.0` window.

#### Compatibility and Scope

- Compatibility changed in a user-visible way: the plugin dropped Blueprint
  support and now targets JetBrains `2025.2+` IDE builds, with RustRover used
  as the base development platform.

- The Acton project wizard in the plugin now tracks the CLI more closely,
  including broader template/options coverage and loading templates from Acton
  itself to reduce drift between IDE-created and CLI-created projects.

#### Acton.toml and Editor Support

- The plugin was updated to understand the newer Acton surface: the latest
  `Acton.toml` schema, profiling-related config, the newer script broadcasting
  model based on `--net`, the updated `tonscan` default, dotted `@test.*`
  annotations, and newer Acton stdlib helper functions.

- `Acton.toml` editing became much stronger: schema coverage was refreshed,
  completion and reference resolution improved, script entries gained language
  injection, and the IDE now provides more useful gutters for `[fmt]`,
  `[lint]`, `[test]`, and contract build actions directly from source files or
  manifest entries.

- Tolk language support in the plugin also moved forward with the Tolk 1.4
  wave: dotted annotations, `void` type parameters, early lambda completion,
  highlighting for captured lambda variables, and parser fixes such as tensor
  types with trailing commas.

#### Run, Debug, and Test UX

- IDE run/debug flows expanded substantially. The plugin now supports DAP-based
  debugging for `acton script`, `acton test`, and `acton retrace`.

- Debug ergonomics improved too: the IDE can show debug values on variable or
  field hover, offers one-click rerun with `--backtrace full`, and surfaces
  clearer failed-test inspections with actual vs expected values.

- Test feedback became more robust: the plugin adds rerun-failed-tests support
  and keeps failed-test and failed-`expect` underlines stable after source
  edits instead of dropping the failure context too aggressively.

- Acton command execution inside the IDE now uses terminal-like console / PTY
  integration, which makes prompt-driven commands and interactive flows work
  much better from run configurations.

#### Coverage and Profiling

- Coverage became more IDE-native: the plugin now imports LCOV branch-hit data
  into the JetBrains coverage model and improves coverage report generation.

- Initial CPU profiling support also landed for `acton test` in IDEs where the
  JetBrains profiler APIs are available.

### VS Code Extension

The official TON extension for VS Code also moved noticeably during the same
`0.2.0 -> 0.3.0` window.

#### Acton and Project Awareness

- The extension was updated to understand the newer Acton surface: the latest
  `Acton.toml` changes, the switch to `--net`-based broadcasting, the `tonscan`
  default, and newer Acton stdlib helper names such as `scripts.wallet()`.

- It also now derives the displayed Tolk version from Acton itself when working
  inside an Acton project, which reduces confusion when the workspace toolchain
  differs from a separately installed global Tolk.

#### Run, Debug, and Retrace

- VS Code gained proper Acton debugging support for tests and scripts, instead
  of only basic run flows.

- A new retrace workflow was also added: the extension can now start source
  debugging for a real on-chain transaction by asking for the hash, network,
  and contract from `Acton.toml`, then launching `acton retrace --debug`.

- `Acton.toml` code lenses became more capable too, with direct actions for
  `[fmt]`, `[check]`, and `[test]`, including a dedicated test-UI run path from
  the manifest.

#### Test and Diagnostic UX

- Test failure reporting in the VS Code test explorer became much more useful:
  failures now preserve source locations better and can surface structured
  `expected` / `actual` output when Acton provides it through TeamCity-style
  test events.

- Acton linter integration was substantially hardened. The extension now does a
  better job canceling stale checks, avoiding diagnostics for dirty buffers,
  mapping related annotations, surfacing tags such as `Deprecated` /
  `Unnecessary`, and exposing Acton quick-fixes more reliably as VS Code code
  actions.

- The extension also removed one overlapping built-in call-argument inspection
  so that `acton check` is the primary source of truth for those diagnostics,
  which should reduce duplicate or contradictory warnings.

#### Tolk Language Support

- Tolk support in the language server kept pace with the same language wave:
  `void` type parameters from Tolk 1.4 are understood, completion hides
  internal `__*` symbols, and contracts stop surfacing `.acton` symbols or
  `.acton` import suggestions where they are just noise.

### Docs, Distribution, and Release Tooling

- Switched project and docs UI tooling from `yarn` toward `bun`, added Bun
  caching in CI, and added a dedicated VS Code extension build workflow.
- Added automatic documentation deployment and broader release-hardening checks,
  including installer validation and release security checks.
- Expanded documentation around debugging, build caching, localnet, wrapper
  generation, saved trace bundles, and the reorganized stdlib surface.

### Upgrade Checklist

- Rename `--broadcast` usages to `--net`.
- Rename `[litenode]` to `[localnet]`.
- Rename `[mappings]` to `[import-mappings]`.
- Rename contract `name` to `display-name`.
- Rewrite legacy `@test({...})` annotations to dotted `@test.*` forms.
- Add `-v` / `--verbose` anywhere your tests or scripts relied on raw executor
  logs or `debug.dumpStack()` output by default.
- Rewrite `acton-disable-next-line` comments to `check-disable-next-line`.
- Update wrapper paths, generated helper file names, and any `@wrappers`
  mappings or globs that still point at `tests/wrappers` or `_code.tolk`.
- Update stdlib imports for the flattened/reorganized 0.3.0 module layout.
- Update CI caches and cleanup scripts to use `build/cache`, `build/traces`,
  `build/mutation-sessions`, and `build/logs`.
- If you consume raw compiler JSON, update your field accessors from
  `camelCase` to `snake_case`.

## [0.2.0] - 06.04.2026

Acton 0.2.0 rolls up all user-facing work shipped after 0.1.0 into a much more
complete beta release. It expands installation and distribution options, adds
built-in manuals and remote inspection, makes wallet and network workflows
safer, upgrades the test runner with snapshots, source-level debugging,
coverage, fuzzing, and mutation testing, and substantially hardens
verification and release tooling.

### Distribution and Installation

- Bundled TON objs files in releases, added an official Docker image workflow,
  published Docker installation docs, and included a simple GitLab CI example
  for containerized usage.
- Added contributor helpers for native artifacts via `cargo xtask objs` and
  `just sync-artifacts`, simplifying local TON objs bootstrap and refresh
  workflows.
- TON objs archive validation now uses the checked-in
  `artifacts_manifest.toml`, with `TON_OBJS_DISABLE_ARCHIVE_SHA_VERIFY=1`
  available as an escape hatch for local archive refresh workflows.
- Linux TON objs builds no longer use `-march=native`, improving compatibility
  on older CPUs, and the checked-in TON objs plus artifact manifests were
  refreshed.
- Release and distribution workflows were hardened around published artifacts,
  attached TON objs files, binary compatibility checks, cross-architecture
  validation, and QEMU-based artifact verification.

### Docs, Templates, and CLI UX

- Added long-form built-in manuals via `acton help <command>`, plus bundled
  plain-text manual artifacts and generated manpages.
- Expanded and corrected user documentation across Docker, debugging,
  quickstart, wallet examples, and the test runner, including a dedicated
  step-by-step execution guide.
- Added `acton new --agents` with template-specific `AGENTS.md` files, a
  direct `Acton.toml` documentation link in generated templates, and updated
  the `jetton` starter template for the latest Tolk 1.3 syntax with a
  corrected generated `deploy.tolk` script.
- Starter `deploy.tolk` scripts now read back deployed state after deploy or
  mint flows, so generated projects verify post-deploy state immediately.
- Added richer CLI and script diagnostics, including better busy-port errors,
  explicit descriptions for exit code `0xFFFF`, script failure phases, and
  source backtraces when re-run with `--backtrace full`.
- Added `acton doctor` checks for common backend API availability, native `.a`
  library versions, embedded TON commit metadata, and cache-directory
  reporting; reachability checks now also degrade gracefully in restricted
  sandboxed environments instead of failing with opaque proxy-discovery
  panics.
- `acton up` now detects Unicode dashes pasted into flags, reducing copy-paste
  failures from Telegram and similar sources.
- Build, compile, and test commands now treat artifact write failures as hard
  errors instead of warnings.
- `acton check` now lints standalone script roots that define `main()`.
- Fixed `acton check --output-format json` to report the `success` field
  correctly.

### Wallets, RPC, and Network Workflows

- Added `acton rpc info` for remote account inspection, status and hash
  reporting, `code_hash` matching against local contracts, and decoded on-chain
  storage when local ABI metadata is available.
- Secure wallet storage now keeps per-scope mnemonic bundles in the native
  keychain, allowing multiple secure wallets in one scope to share a single
  keychain entry and be updated or removed independently.
- Interactive testnet airdrops in `acton wallet new` and
  `acton wallet airdrop` now wait briefly for balance confirmation by default,
  with `--no-wait-airdrop` available to skip the wait, and wallet creation and
  import output now includes clearer balance-check follow-ups.
- Broadcast and real-network send flows now poll more aggressively after
  submission, surface clearer failure diagnostics for missing wallet state,
  insufficient balance, stale `seqno`, expired messages, and Toncenter
  `send_boc` failures, and reject `net.treasury` in broadcast mode.
- `acton script --net <network>` now defaults remote state reads to the selected
  broadcast network when `--fork-net` is omitted, and rejects conflicting
  `--net` / `--fork-net` combinations.

### Testing, Coverage, and Mutation

- Added test-runner APIs `net.sendIter()` and `TxCursor` for stepwise
  execution, plus `net.saveSnapshot()` and `net.loadSnapshot()` for JSON
  world-state snapshots.
- Added opt-in fuzz testing for parameterized `.test.tolk` tests via
  `@test({ fuzz: ... })`, project defaults in `[test.fuzz]`,
  `acton test --fuzz-seed`, and `fuzz.assume(...)` / `fuzz.bound(...)`
  helpers.
- Added stronger coverage controls and reporting: a Test UI coverage view,
  project-level `[test.coverage]` settings, `--coverage-include-tests`,
  `--coverage-include-wrappers`, and `--coverage-minimum-percent` for CI
  gating.
- Added mutation-rule filtering, severity gating, and extensibility via
  `--mutation-levels`, `--mutation-minimum-percent`, custom JSON rules with
  `--mutation-rules-file`, additional built-in rules, changed-line scoping via
  `--mutation-diff` / `--mutation-diff-ref`, resumable sessions with
  `--mutation-session-id`, and targeted reruns with `--mutation-id`.
- Coverage collection is now much more precise, with better branch accounting,
  zero-hit files retained in reports, synthetic end-of-function lines excluded
  from executable counts, and wrappers excluded by default unless explicitly
  requested.
- Build caching now avoids long locks and eager data loading, improving
  repeated build and test workflows.
- Mutation testing now runs in parallel by default with isolated worker
  workspaces, substantially reducing runtime on larger suites;
  `--mutation-workers` can still cap concurrency.
- The mutation-rule disable flag was renamed from `--disable-rule` to
  `--mutation-disable-rules` for consistency with the rest of the mutation CLI
  surface.
- Fixed test-runner `isContractDeployed()` detection for missing and
  explicit-null account states.

### Debugging, Compiler, and Language Tooling

- Added a first-class source-level debugger built on a new debug engine and DAP
  server, with richer value rendering for strings, cells, slices, builders,
  maps, and addresses, runtime exception reporting, and JetBrains
  compatibility fixes.
- Added retrace-driven debugging and improved disassembly on top of new
  compiler source maps, refreshed Tolk 1.3 support, annotation names with
  dots, and Tolk file formatting support across the toolchain.
- Added standard-library improvements including `println2` through `println5`,
  `env()` support for `coins`, and automatic stdlib refreshes on trunk
  updates.

### Verification, Reliability, and Security

- Verification flows now retry transient backend failures, honor
  signer-backend overrides during signature collection, surface backend
  response bodies and parse errors, produce clearer dry-run and send output,
  print clearer success output when the verification proof is already
  deployed, and link more consistently to mainnet and testnet verifiers.
- Fixed verification edge cases around unsupported networks, backend error
  handling, and transaction-send failures, reducing opaque failures during
  real-network verification workflows.

### Upgrade Notes

- If you use secure wallets backed by the native keychain, re-import or
  recreate them after upgrading so Acton can rewrite the stored mnemonic data
  in the bundled format.
- If you store coverage settings in `Acton.toml`, move them under
  `[test.coverage]`.
- If you use mutation scripts or CI jobs, rename `--disable-rule` to
  `--mutation-disable-rules`.
- If you want reproducible fuzz runs in CI, set `[test.fuzz].seed` in
  `Acton.toml` or pass `acton test --fuzz-seed <SEED>` explicitly.
- If your CI uses the GitHub Action, update workflow references to
  `ton-blockchain/setup-acton`.

## [0.1.4] - 29.03.2026

Acton 0.1.4 adds remote account inspection and deeper test-runner control,
while improving wallet, broadcast, and diagnostics workflows around real-network
interactions.

### Added

- Added `acton rpc info` to inspect a remote account, print status and hash metadata, match local contracts by `code_hash`, and decode on-chain storage through local ABI metadata when available.
- Added iterative test-runner execution via `net.sendIter()` and `TxCursor` for partial transaction-chain execution, targeted stopping, and interleaving multiple message cascades against shared emulated state.
- Added world-state snapshot APIs `net.saveSnapshot()` and `net.loadSnapshot()` to persist local emulator state as JSON fixtures and restore it in later test runs.

### Changed

- Changed interactive testnet airdrops in `acton wallet new` and `acton wallet airdrop` to wait briefly for balance confirmation by default, with `--no-wait-airdrop` available to skip the wait.
- Changed broadcast-mode transaction waiting defaults to poll more frequently after submission, reducing unnecessary delay once the message is already on the network.
- Improved real-network send diagnostics across wallet-driven workflows to explain common failures such as missing wallet state, insufficient balance, stale seqno, expired messages, and the right `acton wallet airdrop` fix for testnet or localnet.
- Improved wallet creation and import output with a clearer follow-up hint for checking balances via `acton wallet list --balance`.

### Fixed

- Fixed `acton doctor` API reachability checks to degrade more gracefully in restricted sandboxed environments instead of failing with opaque proxy-discovery panics.
- Fixed test-runner `isContractDeployed()` detection for missing and explicit-null account states.

## [0.1.3] - 28.03.2026

Acton 0.1.3 expands built-in command manuals and diagnostics, improves Linux
binary compatibility on older CPUs, refreshes TON objs metadata, and hardens
CLI workflows with broader integration coverage.

### Added

- Added long-form built-in manuals for top-level commands via `acton help <command>`.
- Added bundled plain-text manual artifacts generated from the CLI definitions.
- Added bundled manpage artifacts generated from the CLI definitions.
- Added API reachability checks to `acton doctor` for common Acton backends.
- Added native `.a` library version reporting to `acton doctor`.
- Added embedded TON commit hash and date reporting for native libraries in `acton doctor`.

### Changed

- Changed Linux TON objs builds to avoid `-march=native`, improving compatibility on older CPUs.
- Refreshed the checked-in TON objs artifact manifest to the latest upstream snapshot.

### Fixed

- Fixed incorrect flag references in the quickstart and test-runner documentation.

## [0.1.2] - 27.03.2026

Acton 0.1.2 improves project scaffolding, script diagnostics, and secure wallet storage,
while tightening release maintenance workflows and TON objs artifact validation.

### Added

- Added `acton new --agents` to include template-specific `AGENTS.md` guidance for coding agents, with matching interactive prompts in project creation flows.
- Added richer `acton script` failure diagnostics, including exit code descriptions and phases, plus source backtraces when re-run with `--backtrace full`.

### Changed

- Changed secure wallet storage to keep per-scope mnemonic bundles in the native keychain, so multiple secure wallets in one local or global scope can share a single keychain entry and be updated or removed independently.
- Changed TON objs archive validation to use the checked-in `artifacts_manifest.toml`, with `TON_OBJS_DISABLE_ARCHIVE_SHA_VERIFY=1` available as an escape hatch for local archive refresh workflows.

### Fixed

- Fixed the `jetton` starter template for the latest Tolk 1.3 syntax and corrected its generated `deploy.tolk` script.
- Fixed a dependency security issue by bumping `tar` to `0.4.45`.

### Upgrade Notes

- If you use secure wallets backed by the native keychain, re-import or recreate them after upgrading so Acton can rewrite the stored mnemonic data in the new bundled format.
- If your CI uses the GitHub Action, update workflow references to `ton-blockchain/setup-acton`.

## [0.1.1] - 22.03.2026

Added TON objs files to releases.

## [0.1.0] - 22.03.2026

Acton 0.1.0 is the first semi-stable beta release with a complete installation and delivery story.
It makes the CLI easy to install from official artifacts while keeping the project on the beta release channel.

### Added

- Added an official shell installer (`acton-installer.sh`) for public beta releases.
- Added official release artifacts for four first-class platforms: macOS (ARM64, x86_64) and Linux GNU (ARM64, x86_64).
- Added a full CI and release pipeline around builds, release validation, artifact checks, public release mirroring, and dependency and security checks.
- Added broader developer tooling over the last few months, including `acton doctor`, `func2tolk`, `Acton.toml` schema generation, better starter templates, and improved TypeScript wrapper generation.

### Changed

- Promoted Acton to the `0.1.x` beta release line.
- Changed the recommended installation flow to use the public installer and official release artifacts.
- Improved `acton up`, templates, wrappers, localnet and network workflows, test reporting, and documentation across the project.

### Fixed

- Fixed numerous issues across CI, release automation, tests, documentation, wrappers, wallets, localnet integration, formatter output, and diagnostics.
- Fixed multiple flaky tests and platform-specific issues, especially around macOS and release workflows.
- Fixed many smaller bugs and polish issues accumulated over the last few months across the CLI, compiler-facing tooling, and project templates.

### Upgrade Notes

- Prefer installing or updating via `acton-installer.sh` or the official release archives.
- First-class public artifacts are available for macOS (ARM64, x86_64) and Linux GNU (ARM64, x86_64).
- If you use generated TypeScript wrappers, note that recent releases now emit them into `wrappers/` by default.

## [0.0.21] - 21.03.2026

### Added

- Added a `counter` starter template with a React + Vite app for `acton new`.
- Added `func2tolk --version`.

### Changed

- Changed generated TypeScript wrappers to go to `wrappers/` by default.

### Upgrade Notes

- If you rely on generated TypeScript wrappers, update any tooling that expected the previous default output location.
- Project references now use the `ton-blockchain/acton` repository path.

### Internal

- Added `cargo xtask schema` to generate the `Acton.toml` JSON schema.
- Added baseline maintainer and project docs, including release, support, security, and conduct policies.
- Improved CI and release automation reliability across release checks and macOS workflows.

## [0.0.20] - 18.03.2026

First version with completed CI.
