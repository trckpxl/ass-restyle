//! Locating, parsing and generating the configuration files.

use crate::config::schema::{
    CONFIG_VERSION, PresetConfig, RestyleConfig, StyleConfig, StylesConfig,
};
use crate::config::validation;
use crate::error::{Error, Result};
use crate::presets::{Preset, builtin_presets, with_complementary};
use std::path::{Path, PathBuf};

/// Where the configuration files are expected when none are given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPaths {
    pub restyle: PathBuf,
    pub styles: PathBuf,
}

impl ConfigPaths {
    /// The configuration directory.
    pub fn dir(&self) -> &Path {
        self.restyle.parent().unwrap_or_else(|| Path::new("config"))
    }
}

/// The default `config/` directory relative to the working directory.
pub fn default_paths() -> ConfigPaths {
    let dir = PathBuf::from("config");
    ConfigPaths {
        restyle: dir.join("restyle.toml"),
        styles: dir.join("styles.toml"),
    }
}

/// Whether a value came from a file or from the built-in defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigSource {
    BuiltIn,
    File(PathBuf),
}

impl ConfigSource {
    pub fn describe(&self) -> String {
        match self {
            ConfigSource::BuiltIn => "built-in defaults".to_string(),
            ConfigSource::File(path) => path.display().to_string(),
        }
    }
}

/// The fully resolved configuration.
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub restyle: RestyleConfig,
    pub styles: StylesConfig,
    pub restyle_source: ConfigSource,
    pub styles_source: ConfigSource,
}

/// Resolves explicit paths (or falls back to the defaults) and loads
/// both configuration files.
///
/// Missing *default* files are fine (the built-in defaults are used);
/// explicitly requested files must exist. Any validation issue is an
/// error.
pub fn load(restyle_path: Option<&Path>, styles_path: Option<&Path>) -> Result<LoadedConfig> {
    let defaults = default_paths();
    let restyle_explicit = restyle_path.is_some();
    let styles_explicit = styles_path.is_some();
    let restyle_path = restyle_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| defaults.restyle.clone());
    let styles_path = styles_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| defaults.styles.clone());

    let issues = validation::validate_files(
        &restyle_path,
        restyle_explicit,
        &styles_path,
        styles_explicit,
    );
    if !issues.is_empty() {
        return Err(Error::config(
            None,
            format!("configuration is invalid:\n{}", issues.join("\n")),
        ));
    }

    let restyle_source = if restyle_path.exists() {
        ConfigSource::File(restyle_path.clone())
    } else {
        ConfigSource::BuiltIn
    };
    let styles_source = if styles_path.exists() {
        ConfigSource::File(styles_path.clone())
    } else {
        ConfigSource::BuiltIn
    };

    let restyle = match &restyle_source {
        ConfigSource::File(path) => parse_restyle(&read_config(path)?, Some(path))?,
        ConfigSource::BuiltIn => RestyleConfig::default(),
    };
    let styles = match &styles_source {
        ConfigSource::File(path) => parse_styles(&read_config(path)?, Some(path))?,
        ConfigSource::BuiltIn => StylesConfig::default(),
    };

    Ok(LoadedConfig {
        restyle,
        styles,
        restyle_source,
        styles_source,
    })
}

/// Reads a configuration file as UTF-8, tolerating a leading BOM.
pub fn read_config(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let text = String::from_utf8(bytes).map_err(|_| Error::NotUtf8 {
        path: path.to_path_buf(),
        detail: "the configuration must be UTF-8 encoded".to_string(),
    })?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

/// Parses `restyle.toml` content.
pub fn parse_restyle(text: &str, path: Option<&Path>) -> Result<RestyleConfig> {
    let config: RestyleConfig = toml::from_str(text)
        .map_err(|error| Error::config(path.map(Path::to_path_buf), error.to_string()))?;
    check_version(config.version, path)?;
    Ok(config)
}

/// Parses `styles.toml` content.
pub fn parse_styles(text: &str, path: Option<&Path>) -> Result<StylesConfig> {
    let config: StylesConfig = toml::from_str(text)
        .map_err(|error| Error::config(path.map(Path::to_path_buf), error.to_string()))?;
    check_version(config.version, path)?;
    Ok(config)
}

fn check_version(version: Option<u32>, path: Option<&Path>) -> Result<()> {
    if let Some(version) = version
        && version != CONFIG_VERSION
    {
        return Err(Error::config(
            path.map(Path::to_path_buf),
            format!(
                "unsupported configuration version {version} (this build understands version {CONFIG_VERSION})"
            ),
        ));
    }
    Ok(())
}

/// The effective preset list: built-ins overridden/extended by the
/// configured presets.
pub fn effective_presets(styles: &StylesConfig) -> Vec<Preset> {
    let mut presets = builtin_presets();
    for configured in &styles.preset {
        let preset = preset_from_config(configured);
        match presets
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(&preset.name))
        {
            Some(index) => presets[index] = preset,
            None => presets.push(preset),
        }
    }
    presets
}

/// Converts one configured preset into a runtime preset.
fn preset_from_config(configured: &PresetConfig) -> Preset {
    let styles: Vec<_> = configured.style.iter().map(style_from_config).collect();
    with_complementary(Preset {
        name: configured.name.clone(),
        description: configured
            .description
            .clone()
            .unwrap_or_else(|| "custom preset".to_string()),
        styles,
    })
}

/// Builds a style from a configuration entry on top of the preset base.
fn style_from_config(entry: &StyleConfig) -> crate::ass::style::Style {
    use crate::ass::color::Color;
    let mut style = crate::presets::defaults::preset_base_style();
    style.name = entry.name.clone();
    if let Some(value) = &entry.fontname {
        style.fontname = value.clone();
    }
    if let Some(value) = entry.fontsize {
        style.fontsize = value;
    }
    for (value, slot) in [
        (&entry.primary_color, &mut style.primary_color),
        (&entry.secondary_color, &mut style.secondary_color),
        (&entry.outline_color, &mut style.outline_color),
        (&entry.back_color, &mut style.back_color),
    ] {
        if let Some(value) = value
            && let Ok(color) = Color::parse(value)
        {
            *slot = color;
        }
    }
    if let Some(value) = entry.bold {
        style.bold = value;
    }
    if let Some(value) = entry.italic {
        style.italic = value;
    }
    if let Some(value) = entry.underline {
        style.underline = value;
    }
    if let Some(value) = entry.strike_out {
        style.strike_out = value;
    }
    if let Some(value) = entry.scale_x {
        style.scale_x = value;
    }
    if let Some(value) = entry.scale_y {
        style.scale_y = value;
    }
    if let Some(value) = entry.spacing {
        style.spacing = value;
    }
    if let Some(value) = entry.angle {
        style.angle = value;
    }
    if let Some(value) = entry.border_style {
        style.border_style = value;
    }
    if let Some(value) = entry.outline {
        style.outline = value;
    }
    if let Some(value) = entry.shadow {
        style.shadow = value;
    }
    if let Some(value) = entry.alignment {
        style.alignment = value;
    }
    if let Some(value) = entry.margin_l {
        style.margin_l = value;
    }
    if let Some(value) = entry.margin_r {
        style.margin_r = value;
    }
    if let Some(value) = entry.margin_v {
        style.margin_v = value;
    }
    if let Some(value) = entry.encoding {
        style.encoding = value;
    }
    style
}

/// Looks up a preset by (case-insensitive) name.
pub fn find_preset<'a>(presets: &'a [Preset], name: &str) -> Option<&'a Preset> {
    presets.iter().find(|p| p.name.eq_ignore_ascii_case(name))
}

/// The default `config/restyle.toml` content.
pub fn default_restyle_toml() -> String {
    let config = RestyleConfig::default();
    let mut out = String::new();
    out.push_str("# restyle configuration - documentation: docs/configuration.md\n");
    out.push_str("# Remove a key to fall back to its default value; an explicitly empty\n");
    out.push_str("# list ([]) always means \"disabled\", never \"default\".\n");
    out.push_str(&format!("version = {CONFIG_VERSION}\n"));

    out.push_str("\n[process]\n");
    out.push_str("# Preset used when --preset is not passed on the command line.\n");
    out.push_str(&format!(
        "preset = {}\n",
        toml_string(&config.process.preset)
    ));
    out.push_str("# Operations and the order they run in.\n");
    out.push_str("# Valid names: \"unfuck-cr\", \"restyle\", \"clean\"\n");
    out.push_str(&format!(
        "operations = [{}]\n",
        config
            .process
            .operations
            .iter()
            .map(|op| toml_string(op))
            .collect::<Vec<_>>()
            .join(", ")
    ));

    out.push_str("\n# Port of muxtools' SubFile.unfuck_cr().\n[unfuck_cr]\n");
    out.push_str(&format!(
        "default_style = {}\n",
        toml_string(&config.unfuck_cr.default_style)
    ));
    out.push_str("# Styles whose name contains \"flashback\" stay \"Flashback\" when true.\n");
    out.push_str(&format!(
        "keep_flashback = {}\n",
        config.unfuck_cr.keep_flashback
    ));
    out.push_str("# Styles converted to default_style (substring match, case-insensitive).\n");
    out.push_str(&format!(
        "dialogue_styles = [{}]\n",
        toml_string_list(config.unfuck_cr.dialogue_styles.as_deref().unwrap_or(&[]))
    ));
    out.push_str("# Styles converted to default_style with an \\an8 tag prepended.\n");
    out.push_str(&format!(
        "top_styles = [{}]\n",
        toml_string_list(config.unfuck_cr.top_styles.as_deref().unwrap_or(&[]))
    ));
    out.push_str("# Styles converted to default_style with an \\i1 tag prepended.\n");
    out.push_str(&format!(
        "italics_styles = [{}]\n",
        toml_string_list(config.unfuck_cr.italics_styles.as_deref().unwrap_or(&[]))
    ));
    out.push_str(&format!(
        "alt_style = {}\n",
        toml_string(&config.unfuck_cr.alt_style)
    ));
    out.push_str("# Identifiers for alt/overlap styles; absent (or []) means none.\n");
    out.push_str("# alt_styles = [\"overlap\"]\n");
    out.push_str("# Match style names exactly instead of by substring.\n");
    out.push_str(&format!("exact_names = {}\n", config.unfuck_cr.exact_names));
    out.push_str("# Custom replacements, matched in order before every other rule.\n");
    out.push_str("# Each entry: name (style substring), tags (prepended without braces)\n");
    out.push_str(
        "# and optional margin_l / margin_r overrides. Use replacements = [] to disable.\n",
    );
    out.push_str("replacements = [\n");
    for replacement in config.unfuck_cr.replacements.as_deref().unwrap_or(&[]) {
        out.push_str(&format!(
            "  {{ name = {}, tags = {}",
            toml_string(&replacement.name),
            toml_string(&replacement.tags)
        ));
        if let Some(margin) = replacement.margin_l {
            out.push_str(&format!(", margin_l = {margin}"));
        }
        if let Some(margin) = replacement.margin_r {
            out.push_str(&format!(", margin_r = {margin}"));
        }
        out.push_str(" },\n");
    }
    out.push_str("]\n");

    out.push_str("\n# Port of muxtools' SubFile.restyle().\n[restyle]\n");
    out.push_str("# Delete unused styles after restyling (clean_styles).\n");
    out.push_str(&format!("clean_after = {}\n", config.restyle.clean_after));
    out.push_str("# Delete all existing styles before adding the preset styles.\n");
    out.push_str(&format!(
        "delete_existing = {}\n",
        config.restyle.delete_existing
    ));
    out.push_str("# Resize the preset when PlayResY is not 1080.\n");
    out.push_str(&format!(
        "adjust_styles = {}\n",
        config.restyle.adjust_styles
    ));
    out
}

/// The default `config/styles.toml` content, generated from the
/// built-in presets so it can be edited in place.
pub fn default_styles_toml() -> String {
    let mut out = String::new();
    out.push_str("# restyle style presets - documentation: docs/configuration.md\n");
    out.push_str("# Each preset lists every style explicitly; unset style fields fall back\n");
    out.push_str("# to the preset base style. Presets listed here override built-in presets\n");
    out.push_str("# with the same name (case-insensitive); other built-ins stay available.\n");
    out.push_str(&format!("version = {CONFIG_VERSION}\n"));

    for preset in builtin_presets() {
        out.push_str("\n[[preset]]\n");
        out.push_str(&format!("name = {}\n", toml_string(&preset.name)));
        out.push_str(&format!(
            "description = {}\n",
            toml_string(&preset.description)
        ));
        for style in &preset.styles {
            out.push_str("\n[[preset.style]]\n");
            out.push_str(&style_toml(style));
        }
    }
    out
}

fn style_toml(style: &crate::ass::style::Style) -> String {
    let mut out = String::new();
    out.push_str(&format!("name = {}\n", toml_string(&style.name)));
    out.push_str(&format!("fontname = {}\n", toml_string(&style.fontname)));
    out.push_str(&format!("fontsize = {}\n", toml_float(style.fontsize)));
    out.push_str(&format!(
        "primary_color = {}\n",
        toml_string(&style.primary_color.to_ass())
    ));
    out.push_str(&format!(
        "secondary_color = {}\n",
        toml_string(&style.secondary_color.to_ass())
    ));
    out.push_str(&format!(
        "outline_color = {}\n",
        toml_string(&style.outline_color.to_ass())
    ));
    out.push_str(&format!(
        "back_color = {}\n",
        toml_string(&style.back_color.to_ass())
    ));
    out.push_str(&format!("bold = {}\n", style.bold));
    out.push_str(&format!("italic = {}\n", style.italic));
    out.push_str(&format!("underline = {}\n", style.underline));
    out.push_str(&format!("strike_out = {}\n", style.strike_out));
    out.push_str(&format!("scale_x = {}\n", toml_float(style.scale_x)));
    out.push_str(&format!("scale_y = {}\n", toml_float(style.scale_y)));
    out.push_str(&format!("spacing = {}\n", toml_float(style.spacing)));
    out.push_str(&format!("angle = {}\n", toml_float(style.angle)));
    out.push_str(&format!("border_style = {}\n", style.border_style));
    out.push_str(&format!("outline = {}\n", toml_float(style.outline)));
    out.push_str(&format!("shadow = {}\n", toml_float(style.shadow)));
    out.push_str(&format!("alignment = {}\n", style.alignment));
    out.push_str(&format!("margin_l = {}\n", style.margin_l));
    out.push_str(&format!("margin_r = {}\n", style.margin_r));
    out.push_str(&format!("margin_v = {}\n", style.margin_v));
    out.push_str(&format!("encoding = {}\n", style.encoding));
    out
}

/// Formats a float as a TOML float (always with a fraction or exponent).
fn toml_float(value: f64) -> String {
    let formatted = crate::ass::fmt::fmt_g(value);
    if formatted.contains('.') || formatted.contains('e') || formatted.contains('E') {
        formatted
    } else {
        format!("{formatted}.0")
    }
}

/// Quotes and escapes a TOML basic string.
fn toml_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn toml_string_list(values: &[String]) -> String {
    values
        .iter()
        .map(|v| toml_string(v))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_restyle_toml_parses_back_to_defaults() {
        let text = default_restyle_toml();
        let parsed = parse_restyle(&text, None).unwrap();
        assert_eq!(parsed, RestyleConfig::default());
    }

    #[test]
    fn default_styles_toml_parses_and_matches_builtins() {
        let text = default_styles_toml();
        let parsed = parse_styles(&text, None).unwrap();
        assert_eq!(parsed.preset.len(), 8);
        assert_eq!(parsed.preset[0].name, "gandhi");
        assert_eq!(parsed.preset[0].style.len(), 4);
        assert_eq!(
            parsed.preset[0].style[0].fontname.as_deref(),
            Some("Gandhi Sans")
        );
        assert_eq!(parsed.preset[0].style[0].fontsize, Some(75.0));

        let effective = effective_presets(&parsed);
        assert_eq!(effective.len(), 8);
        for (configured, builtin) in effective.iter().zip(builtin_presets()) {
            assert_eq!(configured.name, builtin.name);
            assert_eq!(configured.styles, builtin.styles);
        }
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let text = "version = 1\n[process]\npreset = \"gandhi\"\nnope = true\n";
        assert!(parse_restyle(text, None).is_err());
        let text = "version = 1\n[[preset]]\nname = \"x\"\n[[preset.style]]\nname = \"Default\"\nnope = 1\n";
        assert!(parse_styles(text, None).is_err());
    }

    #[test]
    fn wrong_version_is_rejected() {
        assert!(parse_restyle("version = 99\n", None).is_err());
        assert!(parse_styles("version = 0\n", None).is_err());
        // An absent version is accepted (treated as the current one).
        assert!(parse_restyle("[process]\npreset = \"lato\"\n", None).is_ok());
    }

    #[test]
    fn empty_list_is_not_missing() {
        // Missing key -> reference defaults.
        let parsed = parse_restyle("version = 1\n[unfuck_cr]\n", None).unwrap();
        assert_eq!(
            parsed.unfuck_cr.dialogue_styles.as_deref().unwrap().len(),
            5
        );
        // Explicit empty list -> disabled.
        let parsed =
            parse_restyle("version = 1\n[unfuck_cr]\ndialogue_styles = []\n", None).unwrap();
        assert_eq!(
            parsed.unfuck_cr.dialogue_styles.as_deref().unwrap().len(),
            0
        );
        // Missing replacements -> CCC defaults.
        let parsed = parse_restyle("version = 1\n[unfuck_cr]\n", None).unwrap();
        assert_eq!(parsed.unfuck_cr.replacements.as_deref().unwrap().len(), 7);
        // Explicit empty replacements -> none.
        let parsed = parse_restyle("version = 1\n[unfuck_cr]\nreplacements = []\n", None).unwrap();
        assert_eq!(parsed.unfuck_cr.replacements.as_deref().unwrap().len(), 0);
    }

    #[test]
    fn configured_preset_overrides_builtin_and_extends() {
        let text = "version = 1\n[[preset]]\nname = \"gandhi\"\n[[preset.style]]\nname = \"Default\"\nfontname = \"Other\"\nfontsize = 10.0\n";
        let parsed = parse_styles(text, None).unwrap();
        let effective = effective_presets(&parsed);
        assert_eq!(effective.len(), 8);
        let gandhi = find_preset(&effective, "gandhi").unwrap();
        assert_eq!(gandhi.styles[0].fontname, "Other");
        // Complementary styles are generated for the single-Default preset.
        assert_eq!(gandhi.styles.len(), 4);
        assert_eq!(gandhi.styles[1].name, "Overlap");

        let text = "version = 1\n[[preset]]\nname = \"mine\"\n[[preset.style]]\nname = \"Default\"\nfontname = \"X\"\n";
        let parsed = parse_styles(text, None).unwrap();
        let effective = effective_presets(&parsed);
        assert_eq!(effective.len(), 9);
    }
}
