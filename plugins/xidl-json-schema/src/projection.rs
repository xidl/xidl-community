//! The published 0.119 OpenAPI projection owns names, wire shapes and constraints.
//! Restore the HIR facts that OpenAPI omits before moving the schemas to $defs.

use crate::schema;
use serde_json::{Map, Value, json};
use xidl_parser::{hir, rest_hir::RestHirDocument};
use xidlc::{generate::openapi::OpenApiProjection, jsonrpc::RpcError};

pub(super) fn definitions(
    document: RestHirDocument,
    props: &hir::ParserProperties,
    version: Option<&str>,
) -> Result<Map<String, Value>, RpcError> {
    let mut api = OpenApiProjection::render(&document, props)
        .map_err(|err| RpcError::new(err.to_string()))?;
    let mut components = match api.pointer_mut("/components/schemas").map(Value::take) {
        Some(Value::Object(schemas)) => schemas,
        None => Map::new(),
        _ => return Err(RpcError::new("invalid OpenAPI component schemas")),
    };
    apply_hir(&mut components, "", &document.spec.0);
    schema::relocate(components, version)
}

fn apply_hir(schemas: &mut Map<String, Value>, prefix: &str, declarations: &[hir::Definition]) {
    use hir::{ConstrTypeDcl, Definition, TypeDcl, TypedefType};

    for declaration in declarations {
        let constructed = match declaration {
            Definition::ModuleDcl(module) => {
                apply_hir(
                    schemas,
                    &format!("{prefix}{}.", module.ident),
                    &module.definition,
                );
                continue;
            }
            Definition::ExceptDcl(exception) => {
                if let Some(schema) = schemas.get_mut(&format!("{prefix}{}", exception.ident)) {
                    fields(schema, &exception.member, &exception.annotations);
                }
                continue;
            }
            Definition::TypeDcl(TypeDcl::TypedefDcl(alias)) => match &alias.ty {
                TypedefType::TypeSpec(ty) => {
                    for decl in &alias.decl {
                        if let Some(schema) = schemas.get_mut(&format!("{prefix}{}", decl.name())) {
                            declarator(schema, ty, decl);
                        }
                    }
                    continue;
                }
                TypedefType::ConstrTypeDcl(constructed) => constructed,
            },
            Definition::TypeDcl(TypeDcl::ConstrTypeDcl(constructed))
            | Definition::ConstrTypeDcl(constructed) => constructed,
            _ => continue,
        };
        match constructed {
            ConstrTypeDcl::StructDcl(def) => {
                if let Some(schema) = schemas.get_mut(&format!("{prefix}{}", def.ident)) {
                    fields(schema, &def.member, &def.annotations);
                }
            }
            ConstrTypeDcl::UnionDef(def) => {
                let Some(branches) = schemas
                    .get_mut(&format!("{prefix}{}", def.ident))
                    .and_then(|s| s.get_mut("oneOf"))
                    .and_then(Value::as_array_mut)
                else {
                    continue;
                };
                for (branch, case) in branches.iter_mut().zip(&def.case) {
                    let element = &case.element;
                    let name = if hir::has_annotation(&def.annotations, "http") {
                        element.value.name()
                    } else {
                        "data"
                    };
                    if let hir::ElementSpecTy::TypeSpec(ty) = &element.ty
                        && let Some(value) =
                            branch.get_mut("properties").and_then(|p| p.get_mut(name))
                    {
                        declarator(value, ty, &element.value);
                    }
                }
            }
            _ => {}
        }
    }
}

fn own_object(schema: &mut Value) -> &mut Value {
    if schema.get("properties").is_none() && schema.get("allOf").is_some() {
        return own_object(&mut schema["allOf"][0]);
    }
    schema
}

fn fields(schema: &mut Value, members: &[hir::Member], annotations: &[hir::Annotation]) {
    let mut flattened = 0;
    for member in members {
        if hir::is_skipped(&member.annotations) {
            continue;
        }
        for decl in &member.ident {
            if hir::has_annotation(&member.annotations, "flatten") {
                if let hir::TypeSpec::MapType(map) = &member.ty {
                    if let Some(value) = schema.get_mut("unevaluatedProperties") {
                        apply_type(value, &map.value);
                    }
                    continue;
                }
                let target = own_object(schema);
                if let Some(value) = target.get_mut("allOf").and_then(|a| a.get_mut(flattened)) {
                    declarator(value, &member.ty, decl);
                }
                flattened += 1;
                continue;
            }
            let name = hir::effective_wire_name(decl.name(), &member.annotations, annotations);
            let target = own_object(schema);
            if let Some(value) = target.get_mut("properties").and_then(|p| p.get_mut(name)) {
                declarator(value, &member.ty, decl);
                if member.is_optional() {
                    // Absence is encoded by required. A present optional value may be null.
                    let mut inner = value.take();
                    let mut outer = Map::new();
                    for key in ["default", "description", "deprecated"] {
                        if let Some(annotation) =
                            inner.as_object_mut().and_then(|obj| obj.remove(key))
                        {
                            outer.insert(key.into(), annotation);
                        }
                    }
                    outer.insert("anyOf".into(), json!([inner, {"type": "null"}]));
                    *value = Value::Object(outer);
                }
            }
        }
    }
}

fn declarator(mut schema: &mut Value, ty: &hir::TypeSpec, decl: &hir::Declarator) {
    if let hir::Declarator::ArrayDeclarator(array) = decl {
        for _ in &array.len {
            schema = &mut schema["items"];
        }
    }
    apply_type(schema, ty);
}

fn apply_type(schema: &mut Value, ty: &hir::TypeSpec) {
    use hir::TypeSpec;
    let bound = match ty {
        TypeSpec::StringType(string) => &string.bound,
        TypeSpec::WideStringType(string) => &string.bound,
        TypeSpec::SequenceType(seq) => return apply_type(&mut schema["items"], &seq.ty),
        TypeSpec::MapType(map) => {
            return apply_type(&mut schema["additionalProperties"], &map.value);
        }
        TypeSpec::AnyType | TypeSpec::ObjectType | TypeSpec::ValueBaseType => {
            if let Some(object) = schema.as_object_mut() {
                object.remove("type");
            }
            return;
        }
        _ => return,
    };
    if let Some(size) = bound
        .as_ref()
        .and_then(|bound| hir::const_expr_to_i64(&bound.0))
        && size >= 0
    {
        schema["maxLength"] = size.into();
    }
}
