//! Loading, generating and resolving the configuration files.

pub mod inherit;
pub mod loader;
pub mod schema;
pub mod validation;

pub use loader::{
    ConfigPaths, ConfigSource, LoadedConfig, default_paths, default_restyle_toml,
    default_styles_toml, effective_presets, find_preset, load, parse_restyle, parse_styles,
};
pub use schema::{
    CONFIG_VERSION, GeneralConfig, PresetConfig, PresetMap, ProcessConfig, Replacement,
    RestyleConfig, RestyleOpConfig, RuleList, StyleEntry, StyleMap, StylesConfig, UnfuckConfig,
};
