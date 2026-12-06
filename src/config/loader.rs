//! Locating, parsing and generating the configuration files.

use crate::config::inherit;
use crate::config::schema::{CONFIG_VERSION, RestyleConfig, StylesConfig};
use crate::config::validation;
use crate::error::{Error, Result};
use crate::presets::{Preset, builtin_presets};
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
///
/// Configured presets are resolved through the inheritance rules of
/// [`crate::config::inherit`] (which reports unknown parents and
/// circular chains as errors).
pub fn effective_presets(styles: &StylesConfig) -> Result<Vec<Preset>> {
    let mut presets = builtin_presets();
    for configured in &styles.presets.0 {
        let preset = inherit::resolve_preset(styles, configured)?;
        match presets
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(&preset.name))
        {
            Some(index) => presets[index] = preset,
            None => presets.push(preset),
        }
    }
    Ok(presets)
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
    out.push_str("# Remove a key to fall back to its default value; a rule category is\n");
    out.push_str("# turned off with enabled = false (or an empty names list).\n");
    out.push_str(&format!("version = {CONFIG_VERSION}\n"));

    out.push_str("\n# Style names and matching rules shared by the unfuck categories.\n");
    out.push_str("[general]\n");
    out.push_str(&format!(
        "default_style = {}\n",
        toml_string(&config.general.default_style)
    ));
    out.push_str(&format!(
        "alt_style = {}\n",
        toml_string(&config.general.alt_style)
    ));
    out.push_str("# Styles whose name contains \"flashback\" stay \"Flashback\" when true.\n");
    out.push_str(&format!(
        "keep_flashback = {}\n",
        config.general.keep_flashback
    ));
    out.push_str("# Match style names exactly instead of by substring.\n");
    out.push_str(&format!("exact_names = {}\n", config.general.exact_names));

    out.push_str("\n[process]\n");
    out.push_str("# Preset used when --preset is not passed on the command line.\n");
    out.push_str(&format!(
        "preset = {}\n",
        toml_string(&config.process.preset)
    ));
    out.push_str("# Operations and the order they run in.\n");
    out.push_str("# Valid names: \"unfuck\", \"restyle\", \"clean\"\n");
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

    out.push_str("\n# Port of muxtools' unfuck routine (SubFile).\n[unfuck]\n");
    out.push_str("# Master switch: false makes the unfuck operation a no-op.\n");
    out.push_str(&format!("enabled = {}\n", config.unfuck.enabled));
    out.push_str("# Custom replacements, matched in order before every other rule.\n");
    out.push_str("# Each entry: name (style substring), tags (prepended without braces)\n");
    out.push_str(
        "# and optional margin_l / margin_r overrides. Use replacements = [] to disable.\n",
    );
    out.push_str("replacements = [\n");
    for replacement in config.unfuck.replacements.as_deref().unwrap_or(&[]) {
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

    for (comment, key, rules) in [
        (
            "# Styles converted to default_style (substring match, case-insensitive).",
            "dialogue_styles",
            &config.unfuck.dialogue_styles,
        ),
        (
            "# Styles converted to default_style with an \\an8 tag prepended.",
            "top_styles",
            &config.unfuck.top_styles,
        ),
        (
            "# Styles converted to default_style with an \\i1 tag prepended.",
            "italics_styles",
            &config.unfuck.italics_styles,
        ),
        (
            "# Identifiers for alt/overlap styles; none by default.",
            "alt_styles",
            &config.unfuck.alt_styles,
        ),
    ] {
        out.push_str(&format!("\n{comment}\n[unfuck.{key}]\n"));
        out.push_str(&format!("enabled = {}\n", rules.enabled));
        out.push_str(&format!("names = [{}]\n", toml_string_list(&rules.names)));
    }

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
///
/// Every preset is written as `[presets.<name>.<Style>]` tables; the
/// complementary styles declare `extends = "Default"` and spell out only
/// the property that differs, so shared values appear exactly once.
pub fn default_styles_toml() -> String {
    let mut out = String::new();
    out.push_str("# restyle style presets - documentation: docs/configuration.md\n");
    out.push_str("# Each preset is a table of styles: [presets.<name>.<Style>].\n");
    out.push_str("# A style may declare extends = \"<Parent>\" to inherit every property it\n");
    out.push_str("# does not override; a style without extends starts from the preset base\n");
    out.push_str("# style. Configured presets override built-in presets with the same name\n");
    out.push_str("# (case-insensitive); other built-ins stay available.\n");
    out.push_str(&format!("version = {CONFIG_VERSION}\n"));

    let base = crate::presets::defaults::preset_base_style();
    for preset in builtin_presets() {
        out.push_str(&format!("\n[presets.{}]\n", preset.name));
        out.push_str(&format!(
            "description = {}\n",
            toml_string(&preset.description)
        ));
        let parent = preset
            .styles
            .iter()
            .find(|style| style.name.eq_ignore_ascii_case("Default"));
        for style in &preset.styles {
            out.push_str(&format!("\n[presets.{}.{}]\n", preset.name, style.name));
            // Complementary styles inherit from Default; everything else
            // starts from the preset base style.
            let inherited =
                parent.filter(|candidate| !candidate.name.eq_ignore_ascii_case(&style.name));
            if let Some(parent) = inherited {
                out.push_str(&format!("extends = {}\n", toml_string(&parent.name)));
            }
            let from = inherited.unwrap_or(&base);
            for (key, value) in style_diff(from, style) {
                out.push_str(&format!("{key} = {value}\n"));
            }
        }
    }
    out
}

/// The properties of `style` that differ from `base`, in canonical
/// order, as `key = value` TOML lines.
fn style_diff(
    base: &crate::ass::style::Style,
    style: &crate::ass::style::Style,
) -> Vec<(&'static str, String)> {
    let mut diffs = Vec::new();
    if base.fontname != style.fontname {
        diffs.push(("fontname", toml_string(&style.fontname)));
    }
    if base.fontsize != style.fontsize {
        diffs.push(("fontsize", toml_float(style.fontsize)));
    }
    for (key, before, after) in [
        (
            "primary_color",
            base.primary_color.to_ass(),
            style.primary_color.to_ass(),
        ),
        (
            "secondary_color",
            base.secondary_color.to_ass(),
            style.secondary_color.to_ass(),
        ),
        (
            "outline_color",
            base.outline_color.to_ass(),
            style.outline_color.to_ass(),
        ),
        (
            "back_color",
            base.back_color.to_ass(),
            style.back_color.to_ass(),
        ),
    ] {
        if before != after {
            diffs.push((key, toml_string(&after)));
        }
    }
    for (key, before, after) in [
        ("bold", base.bold, style.bold),
        ("italic", base.italic, style.italic),
        ("underline", base.underline, style.underline),
        ("strike_out", base.strike_out, style.strike_out),
    ] {
        if before != after {
            diffs.push((key, after.to_string()));
        }
    }
    for (key, before, after) in [
        ("scale_x", base.scale_x, style.scale_x),
        ("scale_y", base.scale_y, style.scale_y),
        ("spacing", base.spacing, style.spacing),
        ("angle", base.angle, style.angle),
        ("outline", base.outline, style.outline),
        ("shadow", base.shadow, style.shadow),
    ] {
        if before != after {
            diffs.push((key, toml_float(after)));
        }
    }
    for (key, before, after) in [
        ("border_style", base.border_style, style.border_style),
        ("alignment", base.alignment, style.alignment),
        ("margin_l", base.margin_l, style.margin_l),
        ("margin_r", base.margin_r, style.margin_r),
        ("margin_v", base.margin_v, style.margin_v),
        ("encoding", base.encoding, style.encoding),
    ] {
        if before != after {
            diffs.push((key, after.to_string()));
        }
    }
    diffs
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
        assert_eq!(parsed.presets.0.len(), 8);
        assert_eq!(parsed.presets.0[0].name, "gandhi");
        assert_eq!(parsed.presets.0[0].styles.0.len(), 4);
        assert_eq!(parsed.presets.0[0].styles.0[0].0, "Default");
        assert_eq!(
            parsed.presets.0[0].styles.0[0].1.fontname.as_deref(),
            Some("Gandhi Sans")
        );
        assert_eq!(parsed.presets.0[0].styles.0[0].1.fontsize, Some(75.0));
        assert_eq!(parsed.presets.0[0].styles.0[0].1.extends, None);
        // The complementary styles inherit from Default.
        assert_eq!(parsed.presets.0[0].styles.0[1].0, "Overlap");
        assert_eq!(
            parsed.presets.0[0].styles.0[1].1.extends.as_deref(),
            Some("Default")
        );

        let effective = effective_presets(&parsed).unwrap();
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
        let text = "version = 1\n[presets.x.Default]\nnope = 1\n";
        assert!(parse_styles(text, None).is_err());
        // A preset-level scalar typo is not a style table.
        let text = "version = 1\n[presets.x]\ndescripton = \"typo\"\n";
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
    fn missing_rule_tables_and_empty_names_differ() {
        // Missing table -> reference defaults.
        let parsed = parse_restyle("version = 1\n[unfuck]\n", None).unwrap();
        assert!(parsed.unfuck.dialogue_styles.enabled);
        assert_eq!(parsed.unfuck.dialogue_styles.names.len(), 5);
        // Present table with an explicit empty list -> matches nothing.
        let parsed = parse_restyle(
            "version = 1\n[unfuck]\n[unfuck.dialogue_styles]\nnames = []\n",
            None,
        )
        .unwrap();
        assert!(parsed.unfuck.dialogue_styles.enabled);
        assert_eq!(parsed.unfuck.dialogue_styles.names.len(), 0);
        // enabled = false turns the category off.
        let parsed = parse_restyle(
            "version = 1\n[unfuck]\n[unfuck.top_styles]\nenabled = false\nnames = [\"top\"]\n",
            None,
        )
        .unwrap();
        assert!(!parsed.unfuck.top_styles.enabled);
        assert_eq!(parsed.unfuck.top_styles.names.len(), 1);
        // Missing replacements -> CCC defaults.
        let parsed = parse_restyle("version = 1\n[unfuck]\n", None).unwrap();
        assert_eq!(parsed.unfuck.replacements.as_deref().unwrap().len(), 7);
        // Explicit empty replacements -> none.
        let parsed = parse_restyle("version = 1\n[unfuck]\nreplacements = []\n", None).unwrap();
        assert_eq!(parsed.unfuck.replacements.as_deref().unwrap().len(), 0);
        // The unfuck master switch defaults to on.
        let parsed = parse_restyle("version = 1\n[unfuck]\nenabled = false\n", None).unwrap();
        assert!(!parsed.unfuck.enabled);
    }

    #[test]
    fn configured_preset_overrides_builtin_and_extends() {
        let text = "version = 1\n[presets.gandhi]\n[presets.gandhi.Default]\nfontname = \"Other\"\nfontsize = 10.0\n";
        let parsed = parse_styles(text, None).unwrap();
        let effective = effective_presets(&parsed).unwrap();
        assert_eq!(effective.len(), 8);
        let gandhi = find_preset(&effective, "gandhi").unwrap();
        assert_eq!(gandhi.styles[0].fontname, "Other");
        // Complementary styles are generated for the single-Default preset.
        assert_eq!(gandhi.styles.len(), 4);
        assert_eq!(gandhi.styles[1].name, "Overlap");

        let text = "version = 1\n[presets.mine]\n[presets.mine.Default]\nfontname = \"X\"\n";
        let parsed = parse_styles(text, None).unwrap();
        let effective = effective_presets(&parsed).unwrap();
        assert_eq!(effective.len(), 9);
    }

    #[test]
    fn declared_style_order_is_preserved() {
        let text = "version = 1\n\
                    [presets.mine]\n\
                    [presets.mine.Zeta]\n\
                    fontsize = 10.0\n\
                    [presets.mine.Alpha]\n\
                    fontsize = 20.0\n";
        let parsed = parse_styles(text, None).unwrap();
        let names: Vec<&str> = parsed.presets.0[0]
            .styles
            .0
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(names, ["Zeta", "Alpha"], "declaration order is kept");
        let effective = effective_presets(&parsed).unwrap();
        let names: Vec<&str> = effective
            .iter()
            .find(|preset| preset.name == "mine")
            .expect("the configured preset is present")
            .styles
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["Zeta", "Alpha", "Overlap", "Alt", "Flashback"],
            "resolved styles keep the declaration order"
        );
    }
}
