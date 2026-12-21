# XIDL Community

Community-maintained external code generators, version adapters, document publishers, and lint plugins for [XIDL](https://github.com/xidl/xidl).

## Included Plugins

| Plugin | Binary | Description |
| --- | --- | --- |
| [`plugins/xidl-http-docs`](plugins/xidl-http-docs/) | `xidl-http-docs` | Generates a Starlight versioned HTTP API documentation site |
| [`plugins/xidl-json-schema`](plugins/xidl-json-schema/) | `xidl-json-schema` | Generates JSON Schema Draft 2020-12 documents per unit and version |
| [`plugins/xidl-rust-axum-adapters`](plugins/xidl-rust-axum-adapters/) | `xidl-rust-axum-adapters` | Generates Rust Axum API version adapters (`<stem>.adapters.rs`) |
| [`plugins/xidl-typescript-rest-adapters`](plugins/xidl-typescript-rest-adapters/) | `xidl-typescript-rest-adapters` | Generates TypeScript REST API version adapters (`<stem>.adapters.ts`) |

Shared language-neutral planning logic lives in [`crates/xidl-adapter-core`](crates/xidl-adapter-core/).

## Purpose & Scope

`xidl/xidl` stays focused on the core compiler pipeline: OMG IDL parsing (`xidl-parser`), semantic projections (`hir`, `rest_hir`, `jsonrpc_hir`, `version-map`), core language/protocol targets, and the external plugin contract.

`xidl-community` hosts **external plugins** that build on top of those stable IRs and plugin contracts without expanding `xidlc` core:

| Belongs in `xidl/xidl` (Core) | Belongs in `xidl/xidl-community` (Plugins) |
| --- | --- |
| Syntax, parser, HIR, `rest_hir`, `jsonrpc_hir`, `version-map`, `version lock` | Standalone document/config schema publishers (e.g. `xidl-json-schema`) |
| Core targets (`rust`, `rust-axum`, `rust-jsonrpc`, `typescript`, `typescript-rest`, `go`, `go-rest`, `openapi`, `openrpc`) | Version conversion adapters (`xidl-rust-axum-adapters`, `xidl-typescript-rest-adapters`, data-layer adapters) |
| Standard `Codegen` and `Linter` NDJSON stdio plugin protocols | Organization-specific / opinionated lint plugins (`xidlc lint --plugin <name>`) |
| Core IDL/protocol annotations and semantics | Third-party framework integrations, doc publishers, and experimental targets |

Proposals that change IDL syntax, parser semantics, or core wire behavior belong in [`xidl/xidl`](https://github.com/xidl/xidl), not here.

## Installation & Usage

Download prebuilt binaries from [GitHub Releases](https://github.com/xidl/xidl-community/releases) (Linux `x86_64`/`aarch64` musl, macOS Intel/Apple Silicon, Windows `x86_64`/`aarch64`), extract them, and put the `xidl-<name>` executable on your `PATH`.

Or build from source:

```sh
cargo install --git https://github.com/xidl/xidl-community xidl-http-docs
cargo install --git https://github.com/xidl/xidl-community xidl-json-schema
cargo install --git https://github.com/xidl/xidl-community xidl-rust-axum-adapters
cargo install --git https://github.com/xidl/xidl-community xidl-typescript-rest-adapters
```

Once installed on your `PATH`, `xidlc` discovers and invokes external plugins automatically:

```sh
# Codegen plugin (spawns xidl-<name>)
xidlc gen -o docs http-docs xidl.toml
xidlc gen -o out json-schema api.idl
xidlc gen -o out rust-axum-adapters api.idl
xidlc gen -o out typescript-rest-adapters api.idl

# Lint plugin (spawns xidl-<name>)
xidlc lint --plugin <name> api.idl
```

## Releases

Version bumps and changelogs are managed by [`.github/workflows/release-please.yaml`](.github/workflows/release-please.yaml) (`release-please-config.json` + `.release-please-manifest.json`).

Merging a Release Please PR or pushing a version tag automatically triggers [`.github/workflows/publish-release.yml`](.github/workflows/publish-release.yml) to create/update the GitHub Release and compile prebuilt binaries with SHA256 checksums for all 6 platforms:

- **All plugins**: push a repo-wide tag matching `v*` (e.g. `git tag v0.1.0 && git push origin v0.1.0`).
- **Single plugin**: push a plugin-scoped tag matching `xidl-<name>-v*` (e.g. `git tag xidl-rust-axum-adapters-v0.1.0 && git push origin xidl-rust-axum-adapters-v0.1.0`).

Supported release targets:

- `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-musl`
- `x86_64-apple-darwin`
- `aarch64-apple-darwin`
- `x86_64-pc-windows-msvc`
- `aarch64-pc-windows-msvc`

## Governance & Release Independence

- Each plugin under `plugins/xidl-<name>/` is owned and maintained by the maintainers listed in [`.github/CODEOWNERS`](.github/CODEOWNERS).
- Releases of `xidl/xidl` are never blocked by plugins in this repository.
- If a plugin requires generic metadata missing from `xidlc`'s plugin protocol (`CodegenInput` / `Hir` / `RestHir` / `version-map`), open a focused issue in `xidl/xidl` for that generic compiler capability.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines on adding or migrating a plugin.

## License

Apache-2.0 — see [LICENSE](LICENSE).
