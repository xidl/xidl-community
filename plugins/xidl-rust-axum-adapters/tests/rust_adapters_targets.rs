use std::collections::HashMap;
use xidl_parser::hir::ParserProperties;
use xidl_parser::parser::{FsIncludeResolver, parser_text_with_resolver};
use xidl_parser::pipeline::{CompileOptions, Pipeline, ProjectedHir};
use xidl_rust_axum_adapters::RustAxumAdaptersPlugin;
use xidlc::jsonrpc::{Artifact, Codegen, CodegenInput, GenerateParams, PluginClient};

fn strip_blank_line_whitespace(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    for chunk in content.split_inclusive('\n') {
        let (line, nl) = chunk.strip_suffix('\n').map_or((chunk, ""), |l| (l, "\n"));
        if line.bytes().all(|b| b == b' ' || b == b'\t' || b == b'\r') {
            if line.ends_with('\r') {
                out.push('\r');
            }
        } else {
            out.push_str(line);
        }
        out.push_str(nl);
    }
    out
}

fn compile_http_input(
    source: &str,
    path: &str,
    extra: ParserProperties,
) -> Result<(CodegenInput, ParserProperties), String> {
    let mut resolver = FsIncludeResolver;
    let typed = parser_text_with_resolver(source, Some(path), &mut resolver)
        .map_err(|err| err.to_string())?;
    let mut props = RustAxumAdaptersPlugin
        .get_properties()
        .map_err(|err| err.to_string())?;
    props.extend(extra);
    let options = CompileOptions::new(path, props.clone()).with_version_map(true);
    let compiled = Pipeline::compile_typed_ast(typed, options, &mut resolver)
        .map_err(|err| err.to_string())?;
    if let Some(version_map) = compiled.version_map {
        props.insert(
            "version_map".to_string(),
            serde_json::to_value(version_map).map_err(|err| err.to_string())?,
        );
    }
    let projection = compiled
        .projections
        .into_iter()
        .next()
        .ok_or_else(|| "expected one HTTP projection".to_string())?;
    let rest_hir = match projection.hir {
        ProjectedHir::Http(http) => http,
        _ => return Err("expected RestHir projection".to_string()),
    };
    Ok((CodegenInput::new_rest_hir(rest_hir), props))
}

fn try_render(
    source: &str,
    path: &str,
    extra: ParserProperties,
) -> Result<Vec<(String, String)>, String> {
    let (input, props) = compile_http_input(source, path, extra)?;
    let artifacts = RustAxumAdaptersPlugin
        .generate(input, path.to_string(), props)
        .map_err(|err| err.to_string())?;
    Ok(artifacts
        .into_iter()
        .filter_map(|artifact| match artifact {
            Artifact::File(file) => Some((file.path, strip_blank_line_whitespace(&file.content))),
            _ => None,
        })
        .collect())
}

fn render(source: &str) -> Vec<(String, String)> {
    try_render(source, "api.idl", HashMap::new()).expect("independent Rust adapter generation")
}

#[test]
fn stdio_plugin_binary_serves_codegen_protocol_end_to_end() {
    let source = r#"@version enum V { only };
        struct Item { string id; @optional string note; };
        @http(400) exception Invalid { string reason; };
        interface Store { @post(path="/items") Item save(@body Item item) raises(Invalid); };"#;
    let (input, props) = compile_http_input(source, "api.idl", HashMap::new()).unwrap();

    let mut client =
        PluginClient::spawn(env!("CARGO_BIN_EXE_xidl-rust-axum-adapters")).expect("spawn binary");
    let engine_version: String = client
        .call("get_engine_version", serde_json::Value::Null)
        .unwrap();
    assert_eq!(engine_version, "*");
    let plugin_props: ParserProperties = client
        .call("get_properties", serde_json::Value::Null)
        .unwrap();
    assert_eq!(
        plugin_props.get("hir_kind").and_then(|v| v.as_str()),
        Some("http")
    );
    let artifacts: Vec<Artifact> = client
        .call(
            "generate",
            serde_json::to_value(GenerateParams {
                input,
                path: "api.idl".to_string(),
                props,
            })
            .unwrap(),
        )
        .unwrap();
    client.shutdown();

    let files: Vec<(String, String)> = artifacts
        .into_iter()
        .filter_map(|artifact| match artifact {
            Artifact::File(file) => Some((file.path, strip_blank_line_whitespace(&file.content))),
            _ => None,
        })
        .collect();
    assert_eq!(files, render(source));
}

#[test]
fn rust_target_snapshots_recursive_wire_models_and_full_operation_chains() {
    let source = include_str!("fixtures/versioned_adapters_rust_business.idl");
    let files = render(source);
    assert_eq!(files, render(source));
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].0, "api.adapters.rs");
    insta::assert_snapshot!("independent_rust_business_adapters", &files[0].1);
}

#[test]
fn rust_transforms_target_snapshots_every_change_shape_of_the_catalogue() {
    let source = include_str!("fixtures/versioned_transforms_rust.idl");
    let files = render(source);
    assert_eq!(files, render(source));
    assert_eq!(files.len(), 1);
    assert!(
        files[0]
            .1
            .contains("route_protocol_downcast_to_v_2026_04_01")
    );
    assert!(files[0].1.contains("profile_upcast_from_v_2026_01_01"));
    insta::assert_snapshot!("independent_rust_transforms_adapters", &files[0].1);
}

#[test]
fn rust_events_target_snapshots_the_split_event_surface() {
    let source = include_str!("fixtures/versioned_events_rust.idl");
    let files = render(source);
    assert_eq!(files, render(source));
    assert_eq!(files.len(), 1);
    assert!(files[0].1.contains("event_kind_downcast_to_v_2026_04_01"));
    assert!(files[0].1.contains("event_kind_upcast_from_v_2026_04_01"));
    insta::assert_snapshot!("independent_rust_events_adapters", &files[0].1);
}

#[test]
fn rust_chain_target_snapshots_storage_backed_retirement() {
    let source = include_str!("fixtures/versioned_chain_rust.idl");
    let files = render(source);
    assert_eq!(files, render(source));
    assert_eq!(files.len(), 1);
    let binding = r#"@version(in = "header", name = "X-Booking-Version")"#;
    assert_eq!(source.matches(binding).count(), 1);
    for declaration in [
        r#"@version(in = "header", name = "X-Application-Version")"#,
        r#"@version(in = "query", name = "api_revision")"#,
        r#"@version(in = "cookie", name = "api_revision")"#,
    ] {
        let contract = source.replacen(binding, declaration, 1);
        assert_eq!(files, render(&contract), "{declaration}");
    }
    for policy in [
        "X-Booking-Version",
        "HeaderMap",
        "headers.get(",
        "resolve_version(",
    ] {
        assert!(!files[0].1.contains(policy), "application policy: {policy}");
    }
    let code = files[0].1.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(code.contains("pub fn decode_and_upcast_scheduler_book( version: Version,"));
    let dispatch = code
        .split("pub async fn dispatch_scheduler_book<")
        .nth(1)
        .expect("the booking dispatcher is generated");
    let (_, parameters) = dispatch.split_once(">(").expect("dispatcher parameters");
    assert!(parameters.starts_with(" version: Version,"));
    insta::assert_snapshot!("independent_rust_chain_adapters", &files[0].1);
}

#[test]
fn single_version_rust_target_keeps_typed_decoding_and_owned_identity_outcomes() {
    let files = render(
        r#"@version enum V { only };
        struct Item { string id; @optional string note; };
        @http(400) exception Invalid { string reason; };
        interface Store { @post(path="/items") Item save(@body Item item) raises(Invalid); };"#,
    );
    insta::assert_snapshot!("single_version_rust_adapters", &files[0].1);
}

#[test]
fn borrowed_sequence_responses_preserve_owned_results() {
    let files = render(include_str!("fixtures/borrowed_responses.idl"));
    insta::assert_snapshot!("borrowed_sequence_responses", &files[0].1);
}

#[test]
fn inherited_requests_and_responses_share_member_decisions_and_storage_needs() {
    let source = include_str!("fixtures/versioned_inheritance.idl");
    let files = render(source);
    assert_eq!(
        files,
        render(
            &source
                .replace("Identifier id", "geo::Identifier id")
                .replace("sequence<Anchor>", "sequence<geo::Anchor>")
        )
    );
    let output = &files[0].1;
    assert!(output.contains("source.base.base.delivery_reference"));
    assert!(output.contains("v1::geo::Identifier"));
    assert!(!output.contains("v1::shipping::Identifier"));
    insta::assert_snapshot!("inherited_rust_address_adapters", output);
}

#[test]
fn rust_target_rejects_public_layouts_without_an_explicit_construction_contract() {
    for source in [
        r#"@version enum V { only }; @derive(Ord, PartialOrd) enum Key { visible, @skip hidden }; typedef Key Alias; interface Store { @post(path="/values") string save(@body map<Alias,string> values); };"#,
        r#"@version enum V { only }; struct Item { @skip string hidden; }; interface Store { @get(path="/items") Item read(); };"#,
        r#"@version enum V { only }; struct Base { @skip string hidden; }; struct Item : Base { string id; }; interface Store { @get(path="/items") Item read(); };"#,
        r#"@version enum V { only }; enum State { visible, @skip hidden }; interface Store { @post(path="/state") State save(@body State state); };"#,
        r#"@version enum V { v1,v2 }; enum State { visible, @skip hidden }; interface Store { @post(path="/state") State save(@body State state); };"#,
        r#"@version enum V { only }; @http union U switch(ContentType) { case ContentType::Json: string visible; case ContentType::Text: @skip string hidden; }; interface Store { @post(path="/u") U save(@body U value); };"#,
        r#"@version enum V { v1,v2 }; @http union U switch(ContentType) { case ContentType::Json: string visible; case ContentType::Text: @skip string hidden; }; interface Store { @post(path="/u") U save(@body U value); };"#,
        r#"@version enum V { v1,v2 }; struct Item { @skip string hidden; }; interface Store { @added(V::v2) @get(path="/items") Item read(); };"#,
    ] {
        let error = try_render(source, "invalid-layout.idl", HashMap::new())
            .expect_err("skipped physical model fields must not disappear silently");
        assert!(error.contains("skipped model"), "{error}");
    }
    for (source, expected) in [
        (
            r#"@version enum V { v1,V1 }; interface Store { @get(path="/items") string read(); };"#,
            "ambiguous",
        ),
        ("struct Item { string id; };", "version_map"),
        (
            r#"@version enum V { v1,v2 }; interface Store { @removed(V::v2) @get(path="/old") string read(); };"#,
            "removed operations",
        ),
        (
            r#"@version enum V { only }; union U switch(long) { case 1: case 2: string value; }; interface Store { @post(path="/u") U save(@body U value); };"#,
            "multiple or default union",
        ),
        (
            r#"@version enum V { only }; union U switch(long) { default: string value; }; interface Store { @post(path="/u") U save(@body U value); };"#,
            "multiple or default union",
        ),
        (
            r#"@version enum V { only }; interface Store { @server_stream @get(path="/events") string events(); };"#,
            "stream and upgrade",
        ),
    ] {
        let error = try_render(source, "invalid.idl", HashMap::new())
            .expect_err("unsupported contracts must produce generation errors");
        assert!(error.contains(expected), "{expected}: {error}");
    }
}
