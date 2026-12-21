//! External XIDL plugin generating Rust Axum API version adapters.

mod construction;
mod context;
mod errors;
mod layout;
mod names;
mod render;
mod renderer;
mod rust_types;
mod wire_context;

use std::path::Path;
use xidl_adapter_core::AdapterPlanner;
use xidl_parser::hir::ParserProperties;
use xidlc::jsonrpc::{Artifact, ArtifactFile, Codegen, CodegenInput, RpcError};

/// Codegen implementation served by the `xidl-rust-axum-adapters` plugin binary.
#[derive(Debug, Default, Clone, Copy)]
pub struct RustAxumAdaptersPlugin;

impl Codegen for RustAxumAdaptersPlugin {
    fn get_engine_version(&self) -> Result<String, RpcError> {
        Ok("*".into())
    }

    fn get_properties(&self) -> Result<ParserProperties, RpcError> {
        Ok(ParserProperties::from([
            ("hir_kind".to_string(), serde_json::Value::from("http")),
            ("enable_metadata".to_string(), serde_json::Value::from(true)),
        ]))
    }

    fn generate(
        &self,
        input: CodegenInput,
        path: String,
        props: ParserProperties,
    ) -> Result<Vec<Artifact>, RpcError> {
        let http = input.try_into_rest_hir()?;
        let plan = AdapterPlanner::from_props(&http, &props)
            .and_then(|planner| planner.plan())
            .map_err(|error| RpcError::new(error.to_string()))?;
        let stem = Path::new(&path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| RpcError::new(format!("rust-axum-adapters: invalid contract {path}")))?;
        let renderer = renderer::RustAxumAdaptersRenderer::new()
            .map_err(|error| RpcError::new(error.to_string()))?;
        let models = rust_types::RustTypeRenderer::new("::xidl_rust_axum");
        let context = render::AdapterRenderer::new(&http, &plan, &models)
            .context()
            .map_err(|error| RpcError::new(error.to_string()))?;
        let content = renderer
            .render_template("adapters.rs.j2", &context)
            .map_err(|error| RpcError::new(error.to_string()))?;
        Ok(vec![Artifact::new_file(ArtifactFile {
            path: format!("{stem}.adapters.rs"),
            content,
        })])
    }
}
