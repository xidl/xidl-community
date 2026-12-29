use super::*;
use serde_json::json;
use xidl_parser::parser::FsIncludeResolver;
use xidl_parser::pipeline::{CompileOptions, Pipeline, ProjectedHir};
use xidlc::jsonrpc::{CompilationInput, CompilationUnit, VersionInput};

fn generate(source: &str, identifier: Option<&str>) -> Result<Value, RpcError> {
    let plugin = JsonSchema {
        identifier: identifier.map(str::to_owned),
    };
    let props = plugin.get_properties()?;
    let options = CompileOptions::new("doc.idl", props.clone()).with_version_map(true);
    let compilation = Pipeline::compile_source(source, options, &mut FsIncludeResolver).unwrap();
    let unit = CompilationUnit {
        id: "doc".into(),
        is_root: true,
        imports: vec![],
        version_map: compilation.version_map,
        inputs: compilation
            .projections
            .into_iter()
            .map(|projection| {
                let ProjectedHir::Http(http) = projection.hir else {
                    panic!("expected HTTP HIR")
                };
                VersionInput {
                    version: projection.version.map(|v| v.ident),
                    input: CodegenInput::new_rest_hir(http),
                }
            })
            .collect(),
    };
    let input = CodegenInput::Compilation(Box::new(CompilationInput {
        format: COMPILATION_FORMAT,
        units: vec![unit],
    }));
    let mut documents = Map::new();
    for artifact in plugin.generate(input, "doc.idl".into(), props)? {
        let file = artifact.try_into_file()?;
        assert!(
            documents
                .insert(file.path, serde_json::from_str(&file.content)?)
                .is_none()
        );
    }
    Ok(Value::Object(documents))
}

#[test]
fn filenames_use_members_and_identifiers_use_wire_values() {
    let actual = generate(
        include_str!("../tests/doc.idl"),
        Some("https://schemas.example.com/doc/{version}"),
    )
    .unwrap();
    let expected: Value = serde_json::from_str(include_str!("../tests/doc.expected.json")).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn nested_map_covers_only_undeclared_keys_and_property_names_are_data() {
    let docs = generate(
        r#"
        typedef map<string, string<3> > Labels;
        struct Details { @flatten Labels labels; int32 id; };
        module v2 {
            struct Item {
                @flatten Details details;
                @rename("discriminator") sequence<any> values;
                @rename("x-trace") string trace;
            };
        };
    "#,
        None,
    )
    .unwrap();
    let document = &docs["doc.schema.json"];
    assert!(document.get("$id").is_none());
    let item = &document["$defs"]["v2.Item"];
    assert_eq!(
        item["unevaluatedProperties"],
        json!({"$ref": "#/$defs/Details/unevaluatedProperties"})
    );
    assert_eq!(
        document["$defs"]["Details"]["unevaluatedProperties"],
        json!({"$ref": "#/$defs/Labels/additionalProperties"})
    );
    assert_eq!(
        document["$defs"]["Labels"]["additionalProperties"],
        json!({"type": "string", "maxLength": 3})
    );
    let properties = &item["allOf"][0]["properties"];
    assert_eq!(properties["discriminator"]["items"], json!({}));
    assert_eq!(properties["x-trace"]["type"], "string");
}

#[test]
fn invalid_identifiers_explain_the_contract_violation() {
    let versioned = include_str!("../tests/doc.idl");
    let plain = "struct Item { string id; };";
    for (source, template, hint) in [
        (versioned, "https://example.org/doc", "requires {version}"),
        (plain, "https://example.org/{version}", "unversioned"),
        (
            versioned,
            "https://example.org/{unit}/{version}",
            "placeholder",
        ),
        (plain, "https://example.org/doc#type", "fragment"),
        (plain, "bad URI", "URI"),
        (plain, "", "empty"),
    ] {
        let error = generate(source, Some(template)).unwrap_err();
        assert!(error.message.contains(hint), "{template}: {error}");
    }
}
