# xidl-json-schema

Generate [JSON Schema Draft 2020-12](https://json-schema.org/draft/2020-12/json-schema-core) documents from XIDL. Each input unit produces a file for every selected version. Choose a type by referencing its entry in `$defs`.

## Install

Use `xidlc` 0.117.x. The conformance suite runs against 0.117.0. Install the plugin and put both executables on `PATH`.

```sh
cargo install --locked --git https://github.com/xidl/xidl-community xidl-json-schema
xidlc gen -o out json-schema doc.idl
```

For the [sample contract](tests/doc.idl), this writes `doc.v1.schema.json` and `doc.v2.schema.json`. The unversioned form is `doc.schema.json`. A consumer can validate a document against the second version with this schema in the same directory.

```json
{ "$ref": "doc.v2.schema.json#/$defs/Document" }
```

The generated file itself defines a collection of types. Validating against the whole file does not select a root type.

## Document identifiers

By default files omit `$id`. Set `XIDL_JSON_SCHEMA_ID` on the compiler process to supply a URI reference. The external compiler interface accepts compiler options before the plugin name and passes the remaining arguments as inputs.

```sh
XIDL_JSON_SCHEMA_ID='https://schemas.example.com/doc/{version}' \
  xidlc gen -o out --api-version v2 json-schema doc.idl
```

The file name uses the enum member `v2`. The identifier uses its wire value `2`, giving `https://schemas.example.com/doc/2`. The wire value is percent-encoded as a single URI component. A versioned contract requires the `{version}` placeholder even when selecting one version. An unversioned contract takes a literal URI reference. Empty strings, unknown placeholders and nonempty URI fragments fail generation.

A single identifier template cannot name multiple input units or imports. Leave the variable unset for those compilations. Keep the generated files together so references such as `models.current.schema.json#/$defs/demo.Item` resolve locally.

## Wire behavior

The plugin requests compilation-wide HTTP HIR through the [stdio codegen protocol](https://github.com/xidl/xidl/blob/v0.117.0/xidlc/src/jsonrpc/ipc.idl) and reuses the compiler's public `OpenApiProjection`. It moves component schemas into `$defs`, rewrites references and removes OpenAPI-only keywords at schema positions.

The published 0.117.0 projection omits some wire information. The plugin preserves optional members that accept an explicit JSON null, arbitrary JSON values for `any` and Unicode scalar bounds for `string<N>`. Both 0.117.0 decoders accept `"😀ab"` for `string<2>` even though it has three scalars. The generated schema rejects it. The conformance test checks this specific difference and fails on any other disagreement.

A flattened map checks the values of undeclared keys with `unevaluatedProperties`, after inherited and flattened fields have been evaluated. A map size bound cannot be applied to the enclosing object because that would count the named fields too. Cross-file references stay external, so a flattened imported map alias can still apply its constraints to named fields.

## Verify

From the repository root, with Rust, Node.js, npm, Python and `xidlc` 0.117.0 installed, run the following commands. Use a Python virtual environment for the validator.

```sh
cargo test --locked -p xidl-json-schema
cargo build --locked -p xidl-json-schema
python3 -m pip install jsonschema==4.26.0 referencing==0.37.0
PATH="$PWD/target/debug:$PATH" python3 plugins/xidl-json-schema/tests/conformance.py
```

The suite checks schema validity, offline reference resolution, version selection and identifier errors. It generates Rust and Zod decoders in a temporary directory and feeds the original JSON files to each decoder to preserve integer tokens.
