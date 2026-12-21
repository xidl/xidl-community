# XIDL Community

Community-maintained external code generators, version adapters, document publishers, and lint plugins for [XIDL](https://github.com/xidl/xidl).

## Purpose & Scope

`xidl/xidl` stays focused on the core compiler pipeline: OMG IDL parsing (`xidl-parser`), semantic projections (`hir`, `rest_hir`, `jsonrpc_hir`, `version-map`), core language/protocol targets, and the external plugin contract.

`xidl-community` hosts **external plugins** that build on top of those stable IRs and plugin contracts without expanding `xidlc` core:

| Belongs in `xidl/xidl` (Core) | Belongs in `xidl/xidl-community` (Plugins) |
| --- | --- |
| Syntax, parser, HIR, `rest_hir`, `jsonrpc_hir`, `version-map`, `version lock` | Standalone document/config schema publishers (e.g. `xidl-json-schema`) |
| Core targets (`rust`, `rust-axum`, `rust-jsonrpc`, `typescript`, `typescript-rest`, `go`, `go-rest`, `openapi`, `openrpc`) | Version conversion adapters (e.g. `xidl-rust-axum-adapters`, `xidl-typescript-rest-adapters`, `xidl-rust-adapters`, `xidl-typescript-adapters`) |
| Standard `Codegen` and `Linter` NDJSON stdio plugin protocols | Organization-specific / opinionated lint plugins (`xidlc lint --plugin <name>`) |
| Core IDL/protocol annotations and semantics | Third-party framework integrations, doc publishers, and experimental targets |

Proposals that change IDL syntax, parser semantics, or core wire behavior belong in [`xidl/xidl`](https://github.com/xidl/xidl), not here.

## Repository Layout

Each plugin lives in its own isolated directory under `plugins/`:

```text
plugins/
  xidl-<name>/
    README.md
    ...
```

Every plugin must:

1. Build and test independently inside its own `plugins/xidl-<name>/` directory.
2. Ship a standalone `xidl-<name>` executable speaking the standard `xidlc` NDJSON stdio [`Codegen` / `Linter` protocol](https://github.com/xidl/xidl/blob/master/xidlc/src/jsonrpc/ipc.idl).
3. Depend only on published packages / public IR contracts (no private coupling to `xidlc` internals).
4. Declare a dedicated maintainer in [`.github/CODEOWNERS`](.github/CODEOWNERS).

## Using Plugins with `xidlc`

Once an external plugin binary `xidl-<name>` is installed on your `PATH`, `xidlc` discovers and invokes it automatically:

```sh
# Codegen plugin (spawns xidl-<name>)
xidlc gen -o out <name> api.idl

# Lint plugin (spawns xidl-<name>)
xidlc lint --plugin <name> api.idl
```

Compilation-scoped generators can advertise `"generation_scope": "compilation"` in `get_properties()` to receive `CodegenInput::Compilation` containing logical units, resolved imports, `version-map` facts, and projected HIR in a single request.

## Governance & Release Independence

- Each plugin under `plugins/xidl-<name>/` is owned and maintained by the maintainers listed in `.github/CODEOWNERS`.
- Releases of `xidl/xidl` are never blocked by plugins in this repository.
- If a plugin requires generic metadata missing from `xidlc`'s plugin protocol (`CodegenInput` / `Hir` / `RestHir` / `version-map`), open a focused issue in `xidl/xidl` for that generic compiler capability.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines on adding or migrating a plugin.

## License

Apache-2.0 — see [LICENSE](LICENSE).
