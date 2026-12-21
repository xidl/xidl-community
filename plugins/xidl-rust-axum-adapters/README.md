# xidl-rust-axum-adapters

External [XIDL](https://github.com/xidl/xidl) codegen plugin that generates
Rust Axum API version adapters (`<stem>.adapters.rs`) from versioned HTTP IDL
contracts.

## Installation

Download a prebuilt binary from [GitHub Releases](https://github.com/xidl/xidl-community/releases)
and place `xidl-rust-axum-adapters` on your `PATH`, or install from source:

```sh
cargo install --git https://github.com/xidl/xidl-community xidl-rust-axum-adapters
```

## Usage

Once `xidl-rust-axum-adapters` is on your `PATH`, invoke it through `xidlc`:

```sh
xidlc gen -o gen rust-axum --client --server api.idl
xidlc gen -o gen rust-axum-adapters api.idl
```

Include the generated `api.rs` and `api.adapters.rs` in the same Rust module
and implement the generated `VersionAdapters` trait.
