//! Structured error types for restyle.

use std::path::PathBuf;

/// Convenience alias used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// All errors produced by restyle.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read '{path}': {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error("failed to write '{path}': {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },

    #[error(
        "'{path}' is not valid UTF-8 ({detail}); only UTF-8 encoded subtitle files are supported"
    )]
    NotUtf8 { path: PathBuf, detail: String },

    #[error("parse error at line {line}: {message}")]
    Parse { line: usize, message: String },

    #[error("invalid configuration{}: {message}", path.as_ref().map(|p| format!(" in '{}'", p.display())).unwrap_or_default())]
    Config {
        path: Option<PathBuf>,
        message: String,
    },

    #[error("preset '{name}' was not found in the style configuration")]
    MissingPreset { name: String },

    #[error("unknown operation '{name}'; valid operations are: unfuck-cr, restyle, clean")]
    UnknownOperation { name: String },

    #[error("{0}")]
    Message(String),
}

impl Error {
    /// Builds a parse error with a 1-based line number.
    pub fn parse(line: usize, message: impl Into<String>) -> Self {
        Error::Parse {
            line,
            message: message.into(),
        }
    }

    /// Builds a configuration error, optionally tied to a file.
    pub fn config(path: Option<PathBuf>, message: impl Into<String>) -> Self {
        Error::Config {
            path,
            message: message.into(),
        }
    }

    /// Builds a plain message error.
    pub fn msg(message: impl Into<String>) -> Self {
        Error::Message(message.into())
    }
}
