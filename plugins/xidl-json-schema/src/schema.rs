//! Translate schema locations without walking user data in examples, defaults or enums.

use serde_json::{Map, Value};
use std::collections::BTreeSet;
use xidlc::jsonrpc::RpcError;

pub(super) fn relocate(
    schemas: Map<String, Value>,
    version: Option<&str>,
) -> Result<Map<String, Value>, RpcError> {
    let prefix = version.map(|v| format!("{v}.")).unwrap_or_default();
    let mut definitions = Map::new();
    for (name, mut schema) in schemas {
        rewrite(&mut schema, &prefix)?;
        let key = name.strip_prefix(&prefix).unwrap_or(&name);
        if definitions.insert(key.into(), schema).is_some() {
            return Err(RpcError::new(format!("duplicate definition '{key}'")));
        }
    }
    // Leave ordinary recursive property references intact. Only allOf composes
    // flattened fields on one JSON object, so only those edges need inspection.
    let mut replacements = Vec::new();
    for (name, schema) in &definitions {
        if schema.get("allOf").is_none() {
            continue;
        }
        let mut fields = schema.clone();
        if let Some(extra) = catch_all(&mut fields, &definitions, &mut BTreeSet::new())? {
            fields["unevaluatedProperties"] = extra;
            replacements.push((name.clone(), fields));
        }
    }
    definitions.extend(replacements);
    Ok(definitions)
}

fn rewrite(schema: &mut Value, prefix: &str) -> Result<(), RpcError> {
    let Some(object) = schema.as_object_mut() else {
        return Ok(());
    };
    object.retain(|key, _| {
        !matches!(
            key.as_str(),
            "discriminator" | "xml" | "externalDocs" | "example"
        ) && !key.starts_with("x-")
    });
    if let Some(Value::String(reference)) = object.get_mut("$ref") {
        let (document, name) = reference
            .split_once("#/components/schemas/")
            .ok_or_else(|| {
                RpcError::new(format!("unexpected component reference '{reference}'"))
            })?;
        if document.is_empty() {
            *reference = format!("#/$defs/{}", name.strip_prefix(prefix).unwrap_or(name));
        } else {
            // The published projection uses openapi_<unit>[.<member>].json.
            let stem = document
                .strip_prefix("openapi_")
                .and_then(|path| path.strip_suffix(".json"))
                .ok_or_else(|| {
                    RpcError::new(format!("unexpected component document '{document}'"))
                })?;
            let key = stem
                .split_once('.')
                .and_then(|(_, member)| name.strip_prefix(member)?.strip_prefix('.'))
                .unwrap_or(name);
            *reference = format!("{stem}.schema.json#/$defs/{key}");
        }
    }
    for (keyword, value) in object {
        match keyword.as_str() {
            "properties" => {
                if let Some(fields) = value.as_object_mut() {
                    for field in fields.values_mut() {
                        rewrite(field, prefix)?;
                    }
                }
            }
            "allOf" | "anyOf" | "oneOf" => {
                if let Some(items) = value.as_array_mut() {
                    for item in items {
                        rewrite(item, prefix)?;
                    }
                }
            }
            "items" | "additionalProperties" | "unevaluatedProperties" => rewrite(value, prefix)?,
            _ => {}
        }
    }
    Ok(())
}

/// A flattened map must constrain only keys left over after *all* fields have
/// been evaluated. An inner additionalProperties would also test its siblings.
fn catch_all(
    fields: &mut Value,
    definitions: &Map<String, Value>,
    visiting: &mut BTreeSet<String>,
) -> Result<Option<Value>, RpcError> {
    if let Some(name) = fields
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|s| s.strip_prefix("#/$defs/"))
    {
        let Some(target) = definitions.get(name) else {
            return Ok(None);
        };
        if !visiting.insert(name.to_owned()) {
            return Err(RpcError::new(format!(
                "flattened reference cycle at '{name}'"
            )));
        }
        let mut target = target.clone();
        let extra = catch_all(&mut target, definitions, visiting)?;
        visiting.remove(name);
        if extra.is_some() {
            *fields = target;
        }
        return Ok(extra);
    }
    let Some(object) = fields.as_object_mut() else {
        return Ok(None);
    };
    let mut extra = object.remove("additionalProperties");
    if extra.is_some() {
        // On the enclosing object, maxProperties would count named keys too.
        object.remove("maxProperties");
    }
    if let Some(Value::Array(branches)) = object.get_mut("allOf") {
        for branch in branches {
            if let Some(value) = catch_all(branch, definitions, visiting)?
                && extra.replace(value).is_some()
            {
                return Err(RpcError::new("multiple flattened catch-all fields"));
            }
        }
    }
    Ok(extra)
}
