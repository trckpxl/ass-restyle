//! restyle: a standalone, cross-platform subtitle restyling tool.
//!
//! It faithfully ports the subtitle styling functionality of the Python
//! library `muxtools` (style presets, `restyle`, `unfuck`,
//! `clean_styles`, resizing) to pure Rust with no runtime dependencies
//! beyond the standard library.

pub mod ass;
pub mod batch;
pub mod cli;
pub mod config;
pub mod error;
pub mod operations;
pub mod presets;

pub use error::{Error, Result};
