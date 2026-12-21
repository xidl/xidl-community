use std::collections::HashMap;
use xidl_parser::hir::ParserProperties;
use xidl_parser::parser::{FsIncludeResolver, parser_text_with_resolver};
use xidl_parser::pipeline::{CompileOptions, Pipeline, ProjectedHir};
use xidl_typescript_rest_adapters::TypescriptRestAdaptersPlugin;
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

#[path = "version_adapters/router.rs"]
mod router;
#[path = "version_adapters/unions.rs"]
mod unions;

fn compile_http_input(
    source: &str,
    path: &str,
    extra: ParserProperties,
) -> Result<(CodegenInput, ParserProperties), String> {
    let mut resolver = FsIncludeResolver;
    let typed = parser_text_with_resolver(source, Some(path), &mut resolver)
        .map_err(|err| err.to_string())?;
    let mut props = TypescriptRestAdaptersPlugin
        .get_properties()
        .map_err(|err| err.to_string())?;
    props.insert("xidlc_version".to_string(), "0.0.1".into());
    props.insert("xidlc_shorthash".to_string(), "snapshot".into());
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

pub(crate) fn try_render(
    source: &str,
    path: &str,
    extra: ParserProperties,
) -> Result<Vec<(String, String)>, String> {
    let (input, props) = compile_http_input(source, path, extra)?;
    let artifacts = TypescriptRestAdaptersPlugin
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

pub(crate) fn render(source: &str, name: &str) -> Vec<(String, String)> {
    try_render(source, name, HashMap::new()).expect("independent adapter generation")
}

#[test]
fn stdio_plugin_binary_serves_codegen_protocol_end_to_end() {
    let source = "@version enum V { only }; @http(400) exception Invalid { string reason; }; interface Store { @post(path=\"/items\") string save(@body string value) raises(Invalid); };";
    let (input, props) = compile_http_input(source, "single.idl", HashMap::new()).unwrap();

    let mut client = PluginClient::spawn(env!("CARGO_BIN_EXE_xidl-typescript-rest-adapters"))
        .expect("spawn binary");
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
                path: "single.idl".to_string(),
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
    assert_eq!(files, render(source, "single.idl"));
}

#[test]
fn independent_typescript_target_snapshots_wire_validation_and_business_decisions() {
    let source = include_str!("fixtures/versioned_adapters_business.idl");
    let files = render(source, "business.idl");
    assert_eq!(files, render(source, "business.idl"));
    assert!(files[0].1.contains("optionalChangeDowncastToV1"));
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].0, "business.adapters.ts");
    insta::assert_snapshot!("independent_typescript_business_adapters", &files[0].1);
}

#[test]
fn transforms_target_snapshots_every_change_shape_of_the_catalogue() {
    let source = include_str!("fixtures/versioned_transforms.idl");
    let files = render(source, "transforms.idl");
    assert_eq!(files, render(source, "transforms.idl"));
    assert_eq!(files.len(), 1);
    assert!(files[0].1.contains("routeProtocolDowncastToV20260401"));
    assert!(files[0].1.contains("profileUpcastFromV20260101"));
    insta::assert_snapshot!("independent_typescript_transforms_adapters", &files[0].1);
}

#[test]
fn events_target_snapshots_the_split_event_surface() {
    let source = include_str!("fixtures/versioned_events.idl");
    let files = render(source, "events.idl");
    assert_eq!(files, render(source, "events.idl"));
    assert_eq!(files.len(), 1);
    assert!(files[0].1.contains("eventKindDowncastToV20260401"));
    assert!(files[0].1.contains("eventKindUpcastFromV20260401"));
    insta::assert_snapshot!("independent_typescript_events_adapters", &files[0].1);
}

#[test]
fn chain_target_snapshots_the_retirement_surface_of_the_booking_corpus() {
    let source = include_str!("fixtures/versioned_chain.idl");
    let files = render(source, "chain.idl");
    assert_eq!(files, render(source, "chain.idl"));
    assert_eq!(files.len(), 1);
    let binding = r#"@version(in = "header", name = "X-Booking-Version")"#;
    assert_eq!(source.matches(binding).count(), 1);
    for declaration in [
        r#"@version(in = "header", name = "X-Application-Version")"#,
        r#"@version(in = "query", name = "api_revision")"#,
        r#"@version(in = "cookie", name = "api_revision")"#,
    ] {
        let contract = source.replacen(binding, declaration, 1);
        assert_eq!(files, render(&contract, "chain.idl"), "{declaration}");
    }
    for policy in [
        "X-Booking-Version",
        "request.headers",
        "headers.get(",
        "resolveVersion(",
    ] {
        assert!(!files[0].1.contains(policy), "application policy: {policy}");
    }
    let code = files[0].1.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(code.contains(
        "export async function dispatchSchedulerBook( version: \"v2026_06_01\" | \"v2026_10_01\" | \"v2027_01_01\","
    ));
    insta::assert_snapshot!("independent_typescript_chain_adapters", &files[0].1);
}

#[test]
fn single_version_target_has_valid_identity_entries_without_adjacent_conversions() {
    let files = render(
        "@version enum V { only }; @http(400) exception Invalid { string reason; }; interface Store { @post(path=\"/items\") string save(@body string value) raises(Invalid); };",
        "single.idl",
    );
    insta::assert_snapshot!("single_version_typescript_adapters", &files[0].1);
}

#[test]
fn changed_source_declarations_require_decisions_even_with_identical_wire_shapes() {
    let files = render(
        r#"
        @version enum V { v1, v2 };
        struct Item { @removed(V::v2) string value; @added(V::v2) string value; };
        interface Store { @post(path="/items") Item save(@body Item item); };
        "#,
        "replacement.idl",
    );
    assert!(files[0].1.contains("itemUpcastFromV1"));
    assert!(files[0].1.contains("ignored$value"));
    assert!(files[0].1.contains("itemDowncastToV1"));
    insta::assert_snapshot!("identical_declaration_typescript_adapters", &files[0].1);
}

#[test]
fn inherited_requests_and_responses_share_member_decisions_and_storage_needs() {
    let source = include_str!("fixtures/versioned_inheritance.idl");
    let files = render(source, "inheritance.idl");
    assert_eq!(
        files,
        render(
            &source
                .replace("Identifier id", "geo::Identifier id")
                .replace("sequence<Anchor>", "sequence<geo::Anchor>"),
            "inheritance.idl"
        )
    );
    insta::assert_snapshot!("inherited_typescript_address_adapters", &files[0].1);
}

#[test]
fn adapter_generation_rejects_unversioned_retired_and_incomplete_projected_inputs() {
    for (source, expected) in [
        ("struct Item { string id; };", "version_map"),
        (
            "@version enum V { v1,v2 }; interface Store { @removed(V::v2) @get(path=\"/retired\") string retired(); };",
            "removed operations",
        ),
        (
            "@version enum V { v1,v2 }; @removed(V::v2) interface Store { @get(path=\"/old\") string get(); }; @added(V::v2) interface Store { @get(path=\"/new\") string get(); };",
            "replaced operation",
        ),
        (
            "@version enum V { only }; interface Store { @server_stream @get(path=\"/events\") string events(); };",
            "stream and upgrade",
        ),
    ] {
        let error = try_render(source, "invalid.idl", HashMap::new())
            .expect_err("invalid adapter contract must fail");
        assert!(error.contains(expected), "{expected}: {error}");
    }
    let source =
        "@version enum V { v1,v2 }; interface Store { @get(path=\"/items\") string get(); };";
    let result = try_render(
        source,
        "selected.idl",
        HashMap::from([("api_version".into(), serde_json::json!("v1"))]),
    );
    assert!(
        result.is_err(),
        "incomplete HIR cannot consume a complete version map"
    );
}

#[test]
fn generated_symbols_reject_normalized_versions_scopes_and_cross_category_collisions() {
    for source in [
        r#"@version enum V { v1, V1 };
        interface Store { @get(path="/save") string save(); };"#,
        r#"@version enum V { only };
        module A_B { interface Store { @get(path="/one") string save(); }; };
        module A { module B { interface Store { @get(path="/two") long save(); }; }; };"#,
        r#"@version enum V { only };
        module A { struct B { string id; }; };
        struct A_B { long id; };
        interface Store { @get(path="/one") A::B first(); @get(path="/two") A_B second(); };"#,
        r#"@version enum V { only };
        struct StoreSaveResultToOnly { string id; };
        interface Store { @get(path="/save") StoreSaveResultToOnly save(); };"#,
    ] {
        let error = try_render(source, "collision.idl", HashMap::new())
            .expect_err("ambiguous symbols must fail");
        assert!(error.contains("generated symbol"), "{error}");
        assert!(error.contains("ambiguous"), "{error}");
        assert!(error.contains("collision"), "{error}");
    }
}

#[test]
fn field_replacements_require_explicit_application_decisions_and_readers() {
    let source = r#"
        @version enum V { v1, v2 };
        struct Message {
            string id;
            @removed(V::v2) string text;
            @added(V::v2) string body;
            @removed(V::v2) @optional string subject;
        };
        interface Messages {
            @get(path = "/messages/{id}") Message get(@path string id);
            @post(path = "/messages") Message send(@body Message message);
        };"#;
    let files = render(source, "renamed.idl");
    let adapters = &files[0].1;
    assert!(adapters.contains("MessageUpcastDecisionFromV1"));
    assert!(adapters.contains("messageText"));
    insta::assert_snapshot!("explicit_field_replacement_typescript_adapters", adapters);
}

#[test]
fn defaulted_additions_require_the_implied_value_in_the_upcast_decision() {
    let source = r#"
        @version enum V { v1, v2 };
        struct SendMessageRequest {
            string to;
            @added(V::v2) @optional @default(false) boolean fallback_to_sms;
            @added(V::v2) @optional string note;
        };
        struct Message { string id; };
        interface Messages {
            @post(path = "/messages") Message send(@body SendMessageRequest request);
        };"#;
    let files = render(source, "defaults.idl");
    let adapters = &files[0].1;
    assert!(
        adapters.contains("fallback_to_sms: boolean;"),
        "a defaulted addition is a required decision: {adapters}"
    );
    assert!(
        !adapters.contains("fallback_to_sms?:"),
        "the decision must not fall back to the new default: {adapters}"
    );
    assert!(
        !adapters.contains("note?: string;"),
        "an optional addition without a default stays absent: {adapters}"
    );
    assert!(
        adapters.contains("[\"fallback_to_sms\"]: decision.value[\"fallback_to_sms\"]"),
        "the conversion assigns the stated value: {adapters}"
    );
    let removals = render(
        r#"
        @version enum V { v1, v2 };
        struct SendMessageRequest {
            string to;
            @removed(V::v2) @optional @default(false) boolean legacy_flag;
        };
        struct Message { string id; };
        interface Messages {
            @post(path = "/messages") Message send(@body SendMessageRequest request);
            @get(path = "/messages/{id}") SendMessageRequest get(@path string id);
        };"#,
        "removals.idl",
    );
    let adapters = &removals[0].1;
    assert!(
        adapters.contains("legacy_flag: boolean | Omitted"),
        "the downcast decision keeps the OMIT escape hatch: {adapters}"
    );
    assert!(
        adapters.contains(
            "sendMessageRequestLegacyFlag(source: types.v2.SendMessageRequest): boolean | undefined;"
        ),
        "the stored reader keeps its absent case for a defaulted removal: {adapters}"
    );
    assert!(
        !adapters.contains("legacy_flag: boolean;"),
        "a removed member never states an implied value: {adapters}"
    );
}

#[test]
fn update_request_conversions_must_stay_operation_disjoint() {
    let source = r#"
        @version enum V { v1, v2 };
        struct Item { @removed(V::v2) @optional string note; };
        struct ItemPatch { @removed(V::v2) @optional string note; };
        interface Store {
            @patch(path = "/a") Item first(@body ItemPatch patch);
            @patch(path = "/b") Item second(@body ItemPatch patch);
        };"#;
    let error = render_error(source, "shared.idl");
    assert!(error.contains("share the request conversion"), "{error}");
    assert!(error.contains("ItemPatch"), "{error}");
}

#[test]
fn update_current_never_reaches_paired_conversions_through_wrappers() {
    let source = r#"
        @version enum V { v1, v2 };
        struct Item { @removed(V::v2) @optional string note; };
        struct Patch { @optional sequence<Item> items; };
        interface Store { @patch(path = "/a") Item update(@body Patch patch); };"#;
    let error = render_error(source, "wrapped.idl");
    assert!(
        error.contains("through a sequence, map, or optional member"),
        "{error}"
    );
}

#[test]
fn update_current_never_routes_through_alias_conversions() {
    let source = r#"
        @version enum V { v1, v2 };
        struct Item { @removed(V::v2) @optional string note; };
        typedef Item PatchItem;
        interface Store { @patch(path = "/a") Item update(@body PatchItem patch); };"#;
    let error = render_error(source, "alias.idl");
    assert!(error.contains("routes current through"), "{error}");
    assert!(error.contains("alias"), "{error}");
}

fn render_error(source: &str, name: &str) -> String {
    try_render(source, name, HashMap::new())
        .expect_err("invalid update contract must fail generation")
}
