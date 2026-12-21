//! Typed errors returned by the adapter planner and plugin renderers.

use std::fmt;

/// Error returned during version adapter planning or rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterError {
    /// Contract validation or planning error.
    Rpc(String),
    /// Formatting or unsupported input layout error.
    Fmt(String),
    /// Template rendering error.
    Template(String),
}

impl AdapterError {
    /// Creates a contract validation or planning error.
    pub fn rpc(message: impl Into<String>) -> Self {
        Self::Rpc(message.into())
    }

    /// Creates a formatting or unsupported layout error.
    pub fn fmt(message: impl Into<String>) -> Self {
        Self::Fmt(message.into())
    }

    /// Creates a template rendering error.
    pub fn template(message: impl Into<String>) -> Self {
        Self::Template(message.into())
    }
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rpc(msg) | Self::Fmt(msg) | Self::Template(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for AdapterError {}

impl From<serde_json::Error> for AdapterError {
    fn from(error: serde_json::Error) -> Self {
        Self::Rpc(error.to_string())
    }
}

/// Convenience result alias for version adapter planning and rendering.
pub type AdapterResult<T> = Result<T, AdapterError>;
