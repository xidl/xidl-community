# xidl-typescript-rest-adapters

External [XIDL](https://github.com/xidl/xidl) codegen plugin that generates
TypeScript REST API version adapters (`<stem>.adapters.ts`) from versioned HTTP
IDL contracts.

## Installation

Download a prebuilt binary from [GitHub Releases](https://github.com/xidl/xidl-community/releases)
and place `xidl-typescript-rest-adapters` on your `PATH`, or install from source:

```sh
cargo install --git https://github.com/xidl/xidl-community xidl-typescript-rest-adapters
```

## Usage

Once `xidl-typescript-rest-adapters` is on your `PATH`, invoke it through `xidlc`:

```sh
xidlc gen -o gen typescript-rest --client --server api.idl
xidlc gen -o gen typescript-rest-adapters api.idl
```

Import the generated `api.adapters.ts` alongside the generated TypeScript REST
models and server bindings (`xidl-typescript-server >= 0.118.0`, `xidl-typescript-codec >= 0.118.0`).
For contracts declaring HTTP interfaces, `api.adapters.ts` also exports
`VersionProjectionError`, `BoundInterface`, `createAdaptedRouter`, and
`createVersionedAdapterRouter` built on `xidl-typescript-server`'s generic router primitives.
