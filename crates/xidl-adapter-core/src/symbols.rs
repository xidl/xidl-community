//! Language-neutral symbol stems shared by adapter renderers.

use convert_case::{Case, Casing};

/// Persisted-member bag type of one update operation, named by the operation.
pub fn stored_type(key: &str) -> String {
    format!(
        "{}Stored",
        key.replace("::", "_")
            .replace('.', "_")
            .to_case(Case::Pascal)
    )
}

/// Stored-value accessor stem for one removed member before case conversion.
pub fn reader_key(key: &str, member: &str) -> String {
    format!("{}_{member}", key.replace("::", "_"))
}
