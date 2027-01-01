# acton-wrapper(1)

## Name

acton-wrapper --- Generate Tolk, TypeScript, or Go wrappers for contracts

## Synopsis

`acton wrapper` [_options_] _contract-name_

`acton wrapper` [_options_] `--all`

`acton wrapper --catalog` _file_ `--go` [_options_]

## Description

Generate a wrapper for the contract identified by `_contract-name_` from
`Acton.toml`.

Use `--all` to generate wrappers for every contract defined in `Acton.toml`
without picking a single one.

Available since Acton 1.2.

For Tolk and TypeScript, the wrapper type and default file name use the contract ID from `Acton.toml`.
Acton converts the ID to PascalCase, treating spaces, underscores, and hyphens
as word separators. Neither `display-name` nor the source file name affects
the generated names.
For example, `[contracts.first_wallet]` with `display-name = "Friendly Wallet"`
produces `FirstWallet.gen.tolk` with a `FirstWallet` structure, or
`FirstWallet.gen.ts` with a `FirstWallet` class.
The resulting name must start with an ASCII letter and contain only ASCII letters
and digits. Acton reports an error if the name is invalid.

With `--all`, Acton checks for conflicting wrapper names before writing any files.
Names must remain distinct after PascalCase conversion, ignoring letter case.
This also prevents overwrites on case-insensitive filesystems.

Wrapper generation uses ABI emitted by the Tolk compiler from the contract source
or from a configured `types` interface file. In practice, the contract header is
the source of truth for typed storage accessors, incoming message helpers, and
generated get-method bindings.

The command can also generate a Tolk stub test file, a TypeScript wrapper for
frontend integrations, or Go types, cell codecs, and getter stack codecs.

Available since Acton 1.3.

With `--catalog FILE --go`, the command reads an existing ABI catalog without
compiling contract sources. This mode does not require `Acton.toml` or Tolk compilation.
All Go wrapper modes require a Go toolchain on `PATH`.
When a manifest is available, its project-level Go wrapper settings are used.

For `.tolk` contracts, `acton wrapper` compiles the selected source directly.
For precompiled `.boc` contracts, it reads code from the BoC and compiles the
configured `types` interface file. A prior `acton build` run is not required.

## Options

### Wrapper Options

{{#options}}

{{#option "_contract-name_" }}
Contract name from `Acton.toml` to generate the wrapper for. Required unless
`--all` or `--catalog` is given. These three selections are mutually exclusive.
{{/option}}

{{#option "`--all`" }}
Generate wrappers for every contract defined in `Acton.toml`.

Conflicts with _contract-name_, `--catalog`, `--output`, and `--test-output` (which
designate a single output file).
{{/option}}

{{#option "`-o`, `--output` _path_" }}
Write the generated wrapper to an exact path.

Conflicts with `--output-dir`, `--all`, and `--go`. Go generation writes multiple
files; use `--output-dir` instead.
{{/option}}

{{#option "`--output-dir` _dir_" }}
Write the generated wrapper to a directory and let Acton choose the file name.
For Go, write the generated package files to this directory.

Conflicts with `--output`.
{{/option}}

{{/options}}

### Test Stub Options

{{#options}}

{{#option "`-t`, `--test`" }}
Generate a stub test file together with the wrapper.
{{/option}}

{{#option "`--test-output` _path_" }}
Write the generated test file to an exact path.

Requires `--test`.

Conflicts with `--all`.
{{/option}}

{{#option "`--test-output-dir` _dir_" }}
Write the generated test file to a directory and let Acton choose the file
name.

Requires `--test`.

Conflicts with `--test-output`.
{{/option}}

{{/options}}

### TypeScript Options

{{#options}}

{{#option "`--ts`" }}
Generate a TypeScript wrapper through `@ton/tolk-abi-to-typescript@0.5.0`.

Conflicts with `--go` and test stub generation.
{{/option}}

{{/options}}

### Go Options

Available since Acton 1.3.

{{#options}}

{{#option "`--go`" }}
Generate Go types, cell codecs, and getter codecs using Acton's published generator
module. Requires a Go toolchain on `PATH`; no separate generator installation is
needed.

Conflicts with `--ts`, `--output`, `--test`, `--test-output`, and `--test-output-dir`.
Configured Tolk test-stub defaults do not apply to Go generation.
{{/option}}

{{#option "`--catalog` _file_" }}
Read a `schemaVersion: 1` ABI catalog instead of compiling project contracts.
Requires `--go`. Conflicts with _contract-name_ and `--all`.
{{/option}}

{{#option "`--go-package` _name_" }}
Override the Go package name. Defaults to `[wrappers.go].package`, or `wrappers`.
Requires `--go`.
{{/option}}

{{/options}}

### Display Options

{{> options-display }}

### Project Options

{{> options-project-resolved }}

## ABI Requirements

Wrapper generation depends on the contract ABI exposed by the Tolk compiler.
The following helpers describe Tolk and TypeScript wrappers; Go generates codecs
rather than deployment or RPC clients.

- `storage: ...` enables typed storage helpers such as `fromStorage`
- `incomingMessages: ...` enables `send{Message}` helpers
- `incomingExternal: ...` enables `sendExternal{Message}` and `sendAnyExternal` helpers
- declared get methods are emitted as wrapper methods

If `incomingMessages` is missing, only the generic `sendAny` internal-message
helper is generated. If
`storage` is missing, storage helpers fall back to an untyped initializer.

## TypeScript Generation

`acton wrapper --ts` shells out to `npx @ton/tolk-abi-to-typescript@0.5.0`.

- Node.js, npm, and `npx` must be available in `PATH`
- existing wrapper files at the target path are overwritten
- `--ts` cannot be combined with `--test`, `--test-output`, or
  `--test-output-dir`

## Configuration

Project-wide defaults can be configured in `Acton.toml`:

```acton-toml title="Acton.toml"
[wrappers.tolk]
output-dir = "wrappers"
generate-test = true
test-output-dir = "tests"

[wrappers.typescript]
output-dir = "wrappers-ts"
[wrappers.go]
output-dir = "wrappers-go"
package = "wrappers"
```

Available since Acton 1.2.

Each contract can override the same settings without changing the defaults for
other contracts:

```acton-toml title="Acton.toml"
[contracts.Counter.wrappers.tolk]
output-dir = "generated/counter"
generate-test = false
test-output-dir = "tests/generated/counter"
[contracts.Counter.wrappers.typescript]
output-dir = "app/src/wrappers/counter"
```

Settings are resolved field by field. CLI flags have the highest priority,
then `[contracts.<name>.wrappers.*]`, then `[wrappers.*]`, and finally the
wrapper command defaults. An omitted per-contract field inherits the
project-wide value. An explicit per-contract `generate-test = false` overrides
a project-wide `true`. With `--all`, Acton resolves these settings separately
for every contract for Tolk and TypeScript. Go `--all` produces one package and
uses only project-level settings and CLI overrides, not per-contract settings.
Single-contract Go runs also honor `[contracts.<name>.wrappers.go]` overrides.

Configured Go output directories are project-root-relative. CLI `--output-dir`
and `--catalog` paths are relative to the original current working directory.

Available since Acton 1.1.

For a precompiled `.boc` contract, configure `types` next to `src` so wrapper
generation can read ABI from the Tolk interface file:

```acton-toml title="Acton.toml"
[contracts.Precompiled]
src = "contracts/Precompiled.boc"
types = "contracts/Precompiled.types.tolk"
```

Do not put dependencies on the BoC contract itself: it is already compiled.
Instead, put `depends = ["Precompiled"]` on the `.tolk` contract that needs the
BoC code.

## Go Generation

Available since Acton 1.3.

Install Go 1.26.3 or later from https://go.dev/dl/ and ensure `go` is on `PATH`.
Go downloads the pinned generator module on first use.

For each invocation, Acton runs
`go run -mod=readonly -trimpath github.com/ton-blockchain/tolk-abi-to-go/cmd/tolk-abi-to-go@v0.2.0`
from an empty temporary directory with `CGO_ENABLED=0` and `GOWORK=off`. A pinned
`pkg@version` run ignores the `go.mod` of the current directory and every parent.
Caller `GOFLAGS`, including saved Go environment defaults, are ignored for this
run; proxy, cache, and toolchain settings are retained. The temporary directory is
removed afterward, including when Go fails. The Go toolchain uses its standard
module and build caches; first use downloads the generator and its pinned
dependencies, including `tonutils-go`. Offline use requires those dependencies and
a compatible Go toolchain to be cached already. `-trimpath` allows compiled
generator packages to be reused across temporary working directories.

Generated files import `github.com/ton-blockchain/tolk-abi-to-go` (package
`tolkabi`). This runtime does not require CGO or Toncenter modules. Add it at a
compatible pinned version to the consuming Go project. Acton does not read or
modify the caller's `go.mod`, `go.sum`, or Go workspace to run its generator.

Project generation passes one temporary catalog containing the selected contract
IDs, code hashes, and compiler ABIs to the generator. `--all` compiles every
eligible ABI before invoking it once, so one contract cannot overwrite another's
registry. Precompiled BoCs without `types` are skipped by `--all`; an explicitly
selected BoC requires `types`. An empty eligible selection is an error.

Treat the output directory as one generated package. To combine contracts, use
`--all` or a catalog rather than repeated single-contract runs into the same
directory. The generator owns filenames and replacement of generated artifacts.
Its stdout, stderr (including unsupported-codec diagnostics), and failures are
propagated. Unsupported ABI roots may remain metadata-only; inspect diagnostics.

## Exit Status

- `0`: Wrapper generation completed successfully.
- `1`: The contract could not be found or compiled, ABI data was missing, the
  generator could not run, or an output file could not be written.

## Examples

1. Generate the default Tolk wrapper:

   ```bash
   acton wrapper Counter
   ```

2. Generate a wrapper and stub test:

   ```bash
   acton wrapper Counter --test
   ```

3. Generate a TypeScript wrapper:

   ```bash
   acton wrapper Counter --ts
   ```

4. Generate into custom locations:

   ```bash
   acton wrapper Counter --output-dir tests/generated
   acton wrapper Counter --test --test-output-dir tests/generated
   acton wrapper Counter --ts --output-dir wrappers-ts
   ```

5. Generate a frontend-oriented TypeScript wrapper layout:

   ```bash
   acton wrapper Counter --ts --output-dir app/src/wrappers-ts
   ```

6. Generate wrappers for every contract in `Acton.toml`:

   ```bash
   acton wrapper --all
   acton wrapper --all --ts
   acton wrapper --all --output-dir wrappers/generated
   ```

7. Generate Go codecs for one contract or the entire project:

   ```bash
   acton wrapper Counter --go
   acton wrapper --all --go --output-dir internal/contracts --go-package contracts
   ```

8. Generate Go codecs from a catalog without an Acton project:

   ```bash
   acton wrapper --catalog data-abis.json --go --output-dir generated --go-package catalog
   ```

## See Also

- `acton help build`
- `acton help test`
- [Generating wrappers guide](https://ton-blockchain.github.io/acton/docs/testing/generating-wrappers)
