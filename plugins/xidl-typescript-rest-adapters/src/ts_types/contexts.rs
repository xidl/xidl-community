//! TypeScript type and Zod schema render contexts used by the adapter templates.

use serde::Serialize;

#[derive(Serialize, Clone)]
#[serde(tag = "kind", content = "data")]
pub(crate) enum TsType {
    Primitive(String),
    ScopedName(String),
    Sequence(Box<TsType>),
    Map(Box<TsType>),
    Template { ident: String, args: Vec<TsType> },
    InlineStruct(Vec<FieldTypeContext>),
    InlineEnum(Vec<String>),
    Union(Vec<TsType>),
    Any,
    Void,
    Optional(Box<TsType>),
}

#[derive(Clone, Copy)]
pub(super) enum ZodCoercion {
    Strict,
}

#[derive(Serialize, Clone)]
#[serde(tag = "kind", content = "data")]
pub(crate) enum ZodSchema {
    Primitive(String),
    /// A string constrained to at most `maximum` Unicode scalar values.
    BoundedString {
        maximum: i64,
        coerce: bool,
    },
    /// One Unicode scalar value, including a non-BMP code point.
    Character,
    /// IDL width limits, rendered as decimal literals without host precision loss.
    Integer {
        minimum: String,
        maximum: String,
        maximum_exclusive: bool,
        unsigned: bool,
        coerce: bool,
    },
    ScopedName(String),
    Array {
        element: Box<ZodSchema>,
        length: Option<i64>,
        maximum: Option<i64>,
    },
    ByteBuffer {
        maximum: Option<i64>,
    },
    Record {
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<Box<ZodSchema>>,
        value: Box<ZodSchema>,
        maximum: Option<i64>,
    },
    Enum(Vec<String>),
    Custom(TsType),
    Any,
    Never,
}

impl ZodSchema {
    /// Builds a string schema, honoring a positive code-point bound when present.
    pub(super) fn string(
        bound: Option<&xidl_parser::hir::PositiveIntConst>,
        coercion: ZodCoercion,
    ) -> Self {
        let coerce = match coercion {
            ZodCoercion::Strict => false,
        };
        match bound
            .and_then(|bound| xidl_parser::hir::const_expr_to_i64(&bound.0))
            .filter(|bound| *bound > 0)
        {
            Some(maximum) => Self::BoundedString { maximum, coerce },
            None => Self::Primitive("string()".to_string()),
        }
    }

    /// Reports whether rendering this schema calls `boundedString(...)`.
    pub(crate) fn uses_bounded_string(&self) -> bool {
        match self {
            Self::BoundedString { .. } => true,
            Self::Array { element, .. } => element.uses_bounded_string(),
            Self::Record { key, value, .. } => {
                key.as_deref().is_some_and(Self::uses_bounded_string) || value.uses_bounded_string()
            }
            Self::Primitive(_)
            | Self::Character
            | Self::Integer { .. }
            | Self::ScopedName(_)
            | Self::ByteBuffer { .. }
            | Self::Enum(_)
            | Self::Custom(_)
            | Self::Any
            | Self::Never => false,
        }
    }
}

#[derive(Serialize, Clone)]
pub(crate) struct FieldTypeContext {
    pub(crate) prop: String,
    pub(crate) ty: TsType,
    pub(crate) optional: bool,
    pub(crate) doc: Vec<String>,
}
