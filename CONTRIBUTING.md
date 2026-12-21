# Contributing to XIDL Community

Thank you for contributing plugins to the XIDL ecosystem.

## Adding a New Plugin

Before opening a pull request to add a plugin under `plugins/xidl-<name>/`, make sure it satisfies these requirements:

1. **Naming**: The directory and executable follow `xidl-<name>` so `xidlc gen <name>` or `xidlc lint --plugin <name>` can invoke it directly.
2. **Protocol compliance**: Implement the external NDJSON stdio `Codegen` or `Linter` protocol defined in [`xidlc/src/jsonrpc/ipc.idl`](https://github.com/xidl/xidl/blob/master/xidlc/src/jsonrpc/ipc.idl).
3. **Isolation**: Keep dependencies, manifests, snapshots, and tests self-contained inside `plugins/xidl-<name>/`. Do not share private internal modules across unrelated plugins.
4. **Public contracts only**: Depend only on published `xidl-*` crates / public IR schemas, not unpublished local paths inside `xidl/xidl`.
5. **Documentation**: Include a `README.md` inside the plugin directory documenting installation, configuration (environment variables or config files), usage examples, and supported `xidlc` versions.
6. **Maintainer ownership**: Add a `plugins/xidl-<name>/` entry with at least one maintainer in `.github/CODEOWNERS`.

## Scope Boundary

- **In scope**: External codegen plugins (e.g., `xidl-json-schema`, version adapters, framework bindings, documentation generators) and external lint plugins.
- **Out of scope**: Changes to OMG IDL syntax, core parser semantics, or built-in `xidlc` targets. File those in [`xidl/xidl`](https://github.com/xidl/xidl).

## Reporting Missing Plugin Capabilities

If you cannot implement a plugin cleanly because `CodegenInput` (`RpcHir`, `RestHir`, `JsonRpcHir`, `Compilation`) or `Linter` lacks generic metadata, open an issue in [`xidl/xidl`](https://github.com/xidl/xidl/issues) describing the missing IR or protocol field rather than working around it with fragile source reparsing.
