//! Generate one Draft 2020-12 document per selected compilation unit and version.

mod identifier;
mod projection;
mod schema;

#[cfg(test)]
mod tests;

use identifier::IdTemplate;
use serde::Serialize;
use serde_json::{Map, Value};
use xidl_parser::hir::ParserProperties;
use xidl_parser::versioning::{LAYOUT_PER_VERSION, VERSION_LAYOUT_PROPERTY};
use xidlc::jsonrpc::{
    Artifact, ArtifactFile, COMPILATION_FORMAT, Codegen, CodegenInput, RpcError, serve_stdio,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let identifier = match std::env::var("XIDL_JSON_SCHEMA_ID") {
        Ok(template) => Some(template),
        Err(std::env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    serve_stdio(JsonSchema { identifier })?;
    Ok(())
}

struct JsonSchema {
    identifier: Option<String>,
}

#[derive(Serialize)]
struct Document {
    #[serde(rename = "$schema")]
    dialect: &'static str,
    #[serde(rename = "$id", skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    #[serde(rename = "$defs")]
    definitions: Map<String, Value>,
}

impl Codegen for JsonSchema {
    fn get_engine_version(&self) -> Result<String, RpcError> {
        Ok(">=0.119.0".into())
    }

    fn get_properties(&self) -> Result<ParserProperties, RpcError> {
        Ok(ParserProperties::from([
            ("generation_scope".into(), "compilation".into()),
            ("hir_kind".into(), "http".into()),
            (VERSION_LAYOUT_PROPERTY.into(), LAYOUT_PER_VERSION.into()),
        ]))
    }

    fn generate(
        &self,
        input: CodegenInput,
        _path: String,
        _props: ParserProperties,
    ) -> Result<Vec<Artifact>, RpcError> {
        let compilation = input.try_into_compilation()?;
        if compilation.format != COMPILATION_FORMAT {
            return Err(RpcError::new(format!(
                "unsupported compilation format {}",
                compilation.format
            )));
        }
        let template = self
            .identifier
            .as_deref()
            .map(|value| IdTemplate::parse(value, &compilation))
            .transpose()?;
        let mut artifacts = Vec::new();
        for unit in compilation.units {
            let props = ParserProperties::from([(
                xidlc::units::IMPORT_PROPERTY.into(),
                serde_json::to_value(unit.imports)?,
            )]);
            for selected in unit.inputs {
                let version = selected.version.as_deref();
                let id = template
                    .as_ref()
                    .map(|template| template.render(version, unit.version_map.as_ref()))
                    .transpose()?;
                let document = Document {
                    dialect: "https://json-schema.org/draft/2020-12/schema",
                    id,
                    definitions: projection::definitions(
                        selected.input.try_into_rest_hir()?,
                        &props,
                        version,
                    )?,
                };
                let stem = match version {
                    Some(member) => format!("{}.{member}", unit.id),
                    None => unit.id.clone(),
                };
                artifacts.push(Artifact::new_file(ArtifactFile {
                    path: format!("{stem}.schema.json"),
                    content: serde_json::to_string_pretty(&document)?,
                }));
            }
        }
        Ok(artifacts)
    }
}
