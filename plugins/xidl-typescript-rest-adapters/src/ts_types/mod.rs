//! Self-contained TypeScript and Zod schema rendering helpers for the adapter plugin.

pub(crate) mod contexts;
pub(crate) mod names;
pub(crate) mod type_expr;
pub(crate) mod type_target;

pub(crate) use type_target::TypeRefTarget;
