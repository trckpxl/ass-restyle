//! Loading, generating and resolving the configuration files.

pub mod loader;
pub mod schema;
pub mod validation;

pub use loader::{
    ConfigPaths, ConfigSource, LoadedConfig, default_paths, default_restyle_toml,
    default_styles_toml, effective_presets, find_preset, load, parse_restyle, parse_styles,
};
pub use schema::{
    CONFIG_VERSION, PresetConfig, ProcessConfig, Replacement, RestyleConfig, RestyleOpConfig,
    StyleConfig, StylesConfig, UnfuckCrConfig,
};
