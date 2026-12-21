//! Self-contained Rust identifier, constant, and bounded-type rendering helpers.

use convert_case::{Case, Casing};
use minijinja::{Error, ErrorKind};
use xidl_adapter_core::error::{AdapterError, AdapterResult};
use xidl_parser::hir;

/// Maps IDL type expressions into Rust model types using the selected runtime crate.
pub(crate) struct RustTypeRenderer {
    runtime: &'static str,
}

impl RustTypeRenderer {
    pub(crate) fn new(runtime: &'static str) -> Self {
        Self { runtime }
    }

    pub(crate) fn type_name(&self, ty: &hir::TypeSpec) -> AdapterResult<String> {
        match ty {
            hir::TypeSpec::StringType(value) => self.string_type(value.bound.as_ref()),
            hir::TypeSpec::WideStringType(value) => self.string_type(value.bound.as_ref()),
            hir::TypeSpec::SequenceType(value) => {
                let elem = self.type_name(&value.ty)?;
                match Self::normalized_bound(value.len.as_ref(), "collection")? {
                    Some(max) => Ok(format!("{}::BoundedVec<{elem}, {max}>", self.runtime)),
                    None => Ok(format!("Vec<{elem}>")),
                }
            }
            hir::TypeSpec::MapType(value) => {
                let key = self.type_name(&value.key)?;
                let val = self.type_name(&value.value)?;
                match Self::normalized_bound(value.len.as_ref(), "collection")? {
                    Some(max) => Ok(format!("{}::BoundedMap<{key}, {val}, {max}>", self.runtime)),
                    None => Ok(format!("::std::collections::BTreeMap<{key}, {val}>")),
                }
            }
            hir::TypeSpec::TemplateType(value) => Ok(format!(
                "{}<{}>",
                rust_ident(&value.ident),
                value
                    .args
                    .iter()
                    .map(|ty| self.type_name(ty))
                    .collect::<AdapterResult<Vec<_>>>()?
                    .join(", "),
            )),
            hir::TypeSpec::AnyType | hir::TypeSpec::ObjectType | hir::TypeSpec::ValueBaseType => {
                Ok(format!("{}::serde_json::Value", self.runtime))
            }
            _ => Ok(rust_type(ty)),
        }
    }

    pub(crate) fn declared_type(
        &self,
        ty: &hir::TypeSpec,
        decl: &hir::Declarator,
    ) -> AdapterResult<String> {
        Ok(array_type(&self.type_name(ty)?, &declarator_dims(decl)))
    }

    fn string_type(&self, bound: Option<&hir::PositiveIntConst>) -> AdapterResult<String> {
        match Self::normalized_bound(bound, "string")? {
            Some(max) => Ok(format!("{}::BoundedString<{max}>", self.runtime)),
            None => Ok("String".to_string()),
        }
    }

    fn normalized_bound(
        bound: Option<&hir::PositiveIntConst>,
        kind: &str,
    ) -> AdapterResult<Option<i64>> {
        bound
            .map(|bound| {
                hir::const_expr_to_i64(&bound.0)
                    .filter(|value| *value > 0)
                    .ok_or_else(|| {
                        AdapterError::rpc(format!(
                            "Rust {kind} bound must be normalized before rendering"
                        ))
                    })
            })
            .transpose()
    }
}

pub(crate) fn rust_format_filter(value: String) -> std::result::Result<String, Error> {
    xidlc::fmt::format_rust_source(&value).map_err(|err| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("rust format failed: {err}"),
        )
    })
}

pub(crate) fn rust_ident(value: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
        "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe",
        "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do",
        "final", "macro", "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
    ];
    if KEYWORDS.contains(&value) {
        format!("r#{value}")
    } else {
        value.to_string()
    }
}

pub(crate) fn declarator_name(decl: &hir::Declarator) -> String {
    match decl {
        hir::Declarator::SimpleDeclarator(value) => value.0.clone(),
        hir::Declarator::ArrayDeclarator(value) => value.ident.clone(),
    }
}

pub(crate) fn http_union_case_ident(ident: &str) -> String {
    ident
        .strip_prefix("r#")
        .unwrap_or(ident)
        .to_case(Case::Pascal)
}

pub(crate) fn render_const(expr: &hir::ConstExpr) -> String {
    xidlc::generate::render_const_expr(expr, &rust_scoped_name, &rust_literal, &|operator| {
        match operator {
            hir::UnaryOperator::Add => "",
            hir::UnaryOperator::Sub => "-",
            hir::UnaryOperator::Not => "!",
        }
    })
}

fn array_type(base: &str, dims: &[String]) -> String {
    let mut out = base.to_string();
    for dim in dims.iter().rev() {
        out = format!("[{out}; {dim}]");
    }
    out
}

fn declarator_dims(decl: &hir::Declarator) -> Vec<String> {
    match decl {
        hir::Declarator::SimpleDeclarator(_) => Vec::new(),
        hir::Declarator::ArrayDeclarator(value) => {
            value.len.iter().map(|len| render_const(&len.0)).collect()
        }
    }
}

fn rust_scoped_name(value: &hir::ScopedName) -> String {
    let mut iter = value.name.iter();
    let mut parts = Vec::new();
    if let Some(first) = iter.next() {
        if !value.is_root && matches!(first.as_str(), "crate" | "super" | "self") {
            parts.push(first.clone());
        } else {
            parts.push(rust_ident(first));
        }
    }
    for part in iter {
        parts.push(if part == "super" {
            part.clone()
        } else {
            rust_ident(part)
        });
    }
    let mut name = parts.join("::");
    if value.is_root {
        name = format!("::{name}");
    }
    name
}

fn rust_integer_type(value: &hir::IntegerType) -> String {
    match value {
        hir::IntegerType::Char => "i8".to_string(),
        hir::IntegerType::UChar | hir::IntegerType::Octet | hir::IntegerType::U8 => {
            "u8".to_string()
        }
        hir::IntegerType::U16 => "u16".to_string(),
        hir::IntegerType::U32 => "u32".to_string(),
        hir::IntegerType::U64 => "u64".to_string(),
        hir::IntegerType::I8 => "i8".to_string(),
        hir::IntegerType::I16 => "i16".to_string(),
        hir::IntegerType::I32 => "i32".to_string(),
        hir::IntegerType::I64 => "i64".to_string(),
    }
}

fn rust_type(ty: &hir::TypeSpec) -> String {
    match ty {
        hir::TypeSpec::IntegerType(value) => rust_integer_type(value),
        hir::TypeSpec::FloatingPtType => "f64".to_string(),
        hir::TypeSpec::CharType | hir::TypeSpec::WideCharType => "char".to_string(),
        hir::TypeSpec::Boolean => "bool".to_string(),
        hir::TypeSpec::AnyType | hir::TypeSpec::ObjectType | hir::TypeSpec::ValueBaseType => {
            "::serde_json::Value".to_string()
        }
        hir::TypeSpec::ScopedName(value) => rust_scoped_name(value),
        hir::TypeSpec::SequenceType(seq) => format!("Vec<{}>", rust_type(&seq.ty)),
        hir::TypeSpec::StringType(_) | hir::TypeSpec::WideStringType(_) => "String".to_string(),
        hir::TypeSpec::FixedPtType(_) => "f64".to_string(),
        hir::TypeSpec::MapType(map) => format!(
            "::std::collections::BTreeMap<{}, {}>",
            rust_type(&map.key),
            rust_type(&map.value)
        ),
        hir::TypeSpec::TemplateType(value) => format!(
            "{}<{}>",
            rust_ident(&value.ident),
            value
                .args
                .iter()
                .map(rust_type)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn rust_literal(value: &hir::Literal) -> String {
    match value {
        hir::Literal::IntegerLiteral(lit) => lit.0.clone(),
        hir::Literal::FloatingPtLiteral(lit) => {
            let sign = lit
                .sign
                .as_ref()
                .map(hir::IntegerSign::as_str)
                .unwrap_or("");
            format!("{}{}.{}", sign, lit.integer.0, lit.fraction.0)
        }
        hir::Literal::CharLiteral(value) | hir::Literal::StringLiteral(value) => value.clone(),
        hir::Literal::WideCharacterLiteral(value) | hir::Literal::WideStringLiteral(value) => {
            value.strip_prefix('L').unwrap_or(value).into()
        }
        hir::Literal::BooleanLiteral(value) => value.to_string(),
    }
}
