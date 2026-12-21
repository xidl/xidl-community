//! IDL-to-TypeScript and IDL-to-Zod expression mappers.

use xidl_parser::hir;

use super::contexts::{TsType, ZodCoercion, ZodSchema};
use super::names::{ts_ident, ts_scoped_name, zod_schema_ref};
use super::type_target::TypeRefTarget;

pub(crate) fn ts_type_for_decl(
    ty: &hir::TypeSpec,
    decl: &hir::Declarator,
    module_path: &[String],
    target: TypeRefTarget,
) -> TsType {
    apply_array_ts(ts_type_for_type_spec(ty, module_path, target), decl)
}

pub(crate) fn zod_schema_for_decl(
    ty: &hir::TypeSpec,
    decl: &hir::Declarator,
    module_path: &[String],
) -> ZodSchema {
    apply_array_zod(zod_schema_for_type_spec(ty, module_path), decl)
}

fn ts_type_for_type_spec(
    ty: &hir::TypeSpec,
    module_path: &[String],
    target: TypeRefTarget,
) -> TsType {
    match ty {
        hir::TypeSpec::IntegerType(_) | hir::TypeSpec::FixedPtType(_) => {
            TsType::Primitive("number".to_string())
        }
        hir::TypeSpec::FloatingPtType => TsType::Primitive("number".to_string()),
        hir::TypeSpec::CharType | hir::TypeSpec::WideCharType => {
            TsType::Primitive("string".to_string())
        }
        hir::TypeSpec::Boolean => TsType::Primitive("boolean".to_string()),
        hir::TypeSpec::AnyType | hir::TypeSpec::ObjectType | hir::TypeSpec::ValueBaseType => {
            TsType::Any
        }
        hir::TypeSpec::ScopedName(value) => {
            TsType::ScopedName(ts_scoped_name(value, module_path, target))
        }
        hir::TypeSpec::SequenceType(seq) => TsType::Sequence(Box::new(ts_type_for_type_spec(
            &seq.ty,
            module_path,
            target,
        ))),
        hir::TypeSpec::StringType(_) | hir::TypeSpec::WideStringType(_) => {
            TsType::Primitive("string".to_string())
        }
        hir::TypeSpec::MapType(map) => TsType::Map(Box::new(ts_type_for_type_spec(
            &map.value,
            module_path,
            target,
        ))),
        hir::TypeSpec::TemplateType(value) => ts_template_type(value, module_path, target),
    }
}

fn zod_schema_for_type_spec(ty: &hir::TypeSpec, module_path: &[String]) -> ZodSchema {
    zod_schema_for_type_spec_impl(ty, module_path, None, ZodCoercion::Strict)
}

fn zod_schema_for_type_spec_impl(
    ty: &hir::TypeSpec,
    module_path: &[String],
    prefix: Option<&str>,
    coercion: ZodCoercion,
) -> ZodSchema {
    match ty {
        hir::TypeSpec::IntegerType(value) => {
            let kind = hir::IntegerKind::from_hir(value);
            let (minimum, maximum) = kind.bounds();
            ZodSchema::Integer {
                minimum: minimum.to_string(),
                maximum: (maximum + i128::from(kind.bits() == 64)).to_string(),
                maximum_exclusive: kind.bits() == 64,
                unsigned: !kind.is_signed(),
                coerce: false,
            }
        }
        hir::TypeSpec::FloatingPtType | hir::TypeSpec::FixedPtType(_) => {
            ZodSchema::Primitive("number()".to_string())
        }
        hir::TypeSpec::CharType | hir::TypeSpec::WideCharType => ZodSchema::Character,
        hir::TypeSpec::Boolean => ZodSchema::Primitive("boolean()".to_string()),
        hir::TypeSpec::AnyType | hir::TypeSpec::ObjectType | hir::TypeSpec::ValueBaseType => {
            ZodSchema::Any
        }
        hir::TypeSpec::ScopedName(value) => {
            ZodSchema::ScopedName(zod_schema_ref(value, module_path, prefix))
        }
        hir::TypeSpec::SequenceType(seq) => ZodSchema::Array {
            element: Box::new(zod_schema_for_type_spec_impl(
                &seq.ty,
                module_path,
                prefix,
                coercion,
            )),
            length: None,
            maximum: seq
                .len
                .as_ref()
                .and_then(|len| xidl_parser::hir::const_expr_to_i64(&len.0)),
        },
        hir::TypeSpec::StringType(value) => ZodSchema::string(value.bound.as_ref(), coercion),
        hir::TypeSpec::WideStringType(value) => ZodSchema::string(value.bound.as_ref(), coercion),
        hir::TypeSpec::MapType(map) => {
            let bounded_key = matches!(
                map.key.as_ref(),
                hir::TypeSpec::StringType(v) if v.bound.is_some()
            ) || matches!(
                map.key.as_ref(),
                hir::TypeSpec::WideStringType(v) if v.bound.is_some()
            );
            let key = bounded_key.then(|| {
                Box::new(zod_schema_for_type_spec_impl(
                    &map.key,
                    module_path,
                    prefix,
                    coercion,
                ))
            });
            ZodSchema::Record {
                key,
                value: Box::new(zod_schema_for_type_spec_impl(
                    &map.value,
                    module_path,
                    prefix,
                    coercion,
                )),
                maximum: map
                    .len
                    .as_ref()
                    .and_then(|bound| hir::const_expr_to_i64(&bound.0)),
            }
        }
        hir::TypeSpec::TemplateType(value) => {
            let ty = ts_template_type(value, module_path, TypeRefTarget::Types);
            ZodSchema::Custom(ty)
        }
    }
}

fn ts_template_type(
    value: &hir::TemplateType,
    module_path: &[String],
    target: TypeRefTarget,
) -> TsType {
    let args = value
        .args
        .iter()
        .map(|arg| ts_type_for_type_spec(arg, module_path, target))
        .collect::<Vec<_>>();
    TsType::Template {
        ident: ts_ident(&value.ident),
        args,
    }
}

fn apply_array_ts(mut base: TsType, decl: &hir::Declarator) -> TsType {
    if let hir::Declarator::ArrayDeclarator(array) = decl {
        for _ in &array.len {
            base = TsType::Sequence(Box::new(base));
        }
    }
    base
}

fn apply_array_zod(mut base: ZodSchema, decl: &hir::Declarator) -> ZodSchema {
    if let hir::Declarator::ArrayDeclarator(array) = decl {
        for len in array.len.iter().rev() {
            base = ZodSchema::Array {
                element: Box::new(base),
                length: xidl_parser::hir::const_expr_to_i64(&len.0),
                maximum: None,
            };
        }
    }
    base
}
