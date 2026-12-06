//! Tests for the configuration files shipped in `config/`.
//!
//! The repository ships the defaults written by `restyle config init`,
//! so a fresh clone validates out of the box. These tests make sure
//! the shipped files can never drift away from the built-in defaults.

use restyle::config::loader::{self, default_restyle_toml, default_styles_toml};
use restyle::config::validation;

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(relative: &str) -> Option<String> {
    let path = root().join(relative);
    if !path.exists() {
        return None;
    }
    Some(std::fs::read_to_string(path).expect("config file is UTF-8"))
}

#[test]
fn shipped_configs_are_present_and_validate() {
    let restyle = read("config/restyle.toml").expect("config/restyle.toml must be shipped");
    let styles = read("config/styles.toml").expect("config/styles.toml must be shipped");

    let restyle_config = loader::parse_restyle(&restyle, Some(&root().join("config/restyle.toml")))
        .expect("shipped restyle.toml parses");
    let styles_config = loader::parse_styles(&styles, Some(&root().join("config/styles.toml")))
        .expect("shipped styles.toml parses");

    let issues = validation::validate_restyle(&restyle_config);
    assert!(issues.is_empty(), "restyle.toml issues: {issues:?}");
    let issues = validation::validate_styles(&styles_config);
    assert!(issues.is_empty(), "styles.toml issues: {issues:?}");

    // The shipped preset must exist (the configured one references it).
    let presets = loader::effective_presets(&styles_config).expect("presets resolve");
    assert!(
        loader::find_preset(&presets, &restyle_config.process.preset).is_some(),
        "process.preset '{}' must resolve",
        restyle_config.process.preset
    );
}

#[test]
fn shipped_configs_match_the_generated_defaults() {
    let restyle = read("config/restyle.toml").expect("shipped restyle.toml");
    let styles = read("config/styles.toml").expect("shipped styles.toml");

    assert_eq!(
        restyle,
        default_restyle_toml(),
        "config/restyle.toml must be exactly what 'restyle config init' generates"
    );
    assert_eq!(
        styles,
        default_styles_toml(),
        "config/styles.toml must be exactly what 'restyle config init' generates"
    );
}

#[test]
fn shipped_configs_roundtrip_into_the_builtins() {
    let restyle = loader::parse_restyle(
        &read("config/restyle.toml").expect("shipped restyle.toml"),
        None,
    )
    .unwrap();
    assert_eq!(
        restyle,
        restyle::config::schema::RestyleConfig::default(),
        "the shipped restyle.toml must express the built-in defaults"
    );

    let styles = loader::parse_styles(
        &read("config/styles.toml").expect("shipped styles.toml"),
        None,
    )
    .unwrap();
    let effective = loader::effective_presets(&styles).expect("presets resolve");
    assert_eq!(effective.len(), 8);
    for (configured, builtin) in effective
        .iter()
        .zip(restyle::presets::defaults::builtin_presets())
    {
        assert_eq!(configured.name, builtin.name);
        assert_eq!(configured.styles, builtin.styles);
    }
}
