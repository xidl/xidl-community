use fluent_uri::UriRef;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use xidl_parser::versioning::map::VersionMap;
use xidlc::jsonrpc::{CompilationInput, RpcError};

const ENCODE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
const VERSION: &str = "{version}";

pub(super) struct IdTemplate<'a>(&'a str);

impl<'a> IdTemplate<'a> {
    pub(super) fn parse(
        template: &'a str,
        compilation: &CompilationInput,
    ) -> Result<Self, RpcError> {
        if let Some(import) = compilation
            .units
            .iter()
            .flat_map(|unit| &unit.imports)
            .next()
        {
            return Err(RpcError::new(format!(
                "XIDL_JSON_SCHEMA_ID cannot name imported unit '{}'",
                import.prefix
            )));
        }
        if compilation.units.len() != 1 {
            return Err(RpcError::new(
                "XIDL_JSON_SCHEMA_ID requires a single input unit",
            ));
        }
        if template.is_empty() {
            return Err(RpcError::new("XIDL_JSON_SCHEMA_ID must not be empty"));
        }
        if template
            .split(VERSION)
            .any(|part| part.contains(['{', '}']))
        {
            return Err(RpcError::new(
                "XIDL_JSON_SCHEMA_ID only accepts the {version} placeholder",
            ));
        }
        Ok(Self(template))
    }

    pub(super) fn render(
        &self,
        version: Option<&str>,
        map: Option<&VersionMap>,
    ) -> Result<String, RpcError> {
        let id = match (version, self.0.contains(VERSION)) {
            (None, false) => self.0.to_owned(),
            (None, true) => {
                return Err(RpcError::new(
                    "XIDL_JSON_SCHEMA_ID cannot contain {version} for an unversioned contract",
                ));
            }
            (Some(_), false) => {
                return Err(RpcError::new(
                    "XIDL_JSON_SCHEMA_ID requires {version} for a versioned contract",
                ));
            }
            (Some(member), true) => {
                let version = map
                    .and_then(|map| map.versions.iter().find(|v| v.id == member))
                    .ok_or_else(|| {
                        RpcError::new(format!("no wire value for version '{member}'"))
                    })?;
                self.0.replace(
                    VERSION,
                    &utf8_percent_encode(&version.value, ENCODE).to_string(),
                )
            }
        };
        let uri = UriRef::parse(id.as_str()).map_err(|error| {
            RpcError::new(format!(
                "XIDL_JSON_SCHEMA_ID is an invalid URI reference: {error}"
            ))
        })?;
        if uri.fragment().is_some_and(|fragment| !fragment.is_empty()) {
            return Err(RpcError::new(
                "XIDL_JSON_SCHEMA_ID cannot contain a nonempty fragment",
            ));
        }
        Ok(id)
    }
}
