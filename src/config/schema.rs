//! Configuration schema for `config/restyle.toml` and `config/styles.toml`.
//!
//! Every unknown key is rejected (`deny_unknown_fields`), and both files
//! carry an optional `version` key so future schema changes can be
//! detected. An explicitly empty list is *not* the same as a missing key:
//! missing keys fall back to the reference defaults, while `[]` disables
//! the corresponding behaviour.

use serde::{Deserialize, Serialize};

/// The configuration schema version understood by this build.
pub const CONFIG_VERSION: u32 = 1;

/// Root of `config/restyle.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestyleConfig {
    /// Schema version (defaults to 1 when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    #[serde(default)]
    pub process: ProcessConfig,
    #[serde(default)]
    pub unfuck_cr: UnfuckCrConfig,
    #[serde(default)]
    pub restyle: RestyleOpConfig,
}

/// `[process]` – defaults for the `process` command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessConfig {
    /// Preset used when `--preset` is not passed.
    #[serde(default = "default_preset_name")]
    pub preset: String,
    /// Operations and their order. Valid names: `unfuck-cr`, `restyle`, `clean`.
    #[serde(default = "default_operations")]
    pub operations: Vec<String>,
}

fn default_preset_name() -> String {
    "gandhi".to_string()
}

fn default_operations() -> Vec<String> {
    vec!["unfuck-cr".to_string(), "restyle".to_string()]
}

impl Default for ProcessConfig {
    fn default() -> Self {
        ProcessConfig {
            preset: default_preset_name(),
            operations: default_operations(),
        }
    }
}

/// `[unfuck_cr]` – mirrors `muxtools.SubFile.unfuck_cr`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnfuckCrConfig {
    /// Style everything is set to.
    #[serde(default = "default_default_style")]
    pub default_style: String,
    /// Keep flashback styles named `Flashback` instead of converting them.
    #[serde(default = "default_true")]
    pub keep_flashback: bool,
    /// Styles converted to `default_style`.
    ///
    /// Omitted: the reference defaults. `[]`: disable the conversion.
    #[serde(default = "default_dialogue_styles")]
    pub dialogue_styles: Option<Vec<String>>,
    /// Styles converted to `default_style` with `\an8` prepended.
    #[serde(default = "default_top_styles")]
    pub top_styles: Option<Vec<String>>,
    /// Styles converted to `default_style` with `\i1` prepended.
    #[serde(default = "default_italics_styles")]
    pub italics_styles: Option<Vec<String>>,
    /// Style used for alt/overlap lines.
    #[serde(default = "default_alt_style")]
    pub alt_style: String,
    /// Identifiers for alt/overlap styles (reference default: none).
    #[serde(default)]
    pub alt_styles: Option<Vec<String>>,
    /// Match style names exactly instead of by substring.
    #[serde(default)]
    pub exact_names: bool,
    /// Custom replacements; matched first and short-circuit everything
    /// else. Omitted: the Crunchyroll positional styles. `[]`: none.
    #[serde(default = "default_replacements")]
    pub replacements: Option<Vec<Replacement>>,
}

fn default_default_style() -> String {
    "Default".to_string()
}
fn default_true() -> bool {
    true
}
fn default_alt_style() -> String {
    "Alt".to_string()
}
fn default_dialogue_styles() -> Option<Vec<String>> {
    Some(vec![
        "main".into(),
        "default".into(),
        "narrator".into(),
        "narration".into(),
        "bottomcenter".into(),
    ])
}
fn default_top_styles() -> Option<Vec<String>> {
    Some(vec!["top".into()])
}
fn default_italics_styles() -> Option<Vec<String>> {
    Some(vec!["italics".into(), "internal".into()])
}
fn default_replacements() -> Option<Vec<Replacement>> {
    Some(crate::operations::replacements::default_replacements())
}

impl Default for UnfuckCrConfig {
    fn default() -> Self {
        UnfuckCrConfig {
            default_style: default_default_style(),
            keep_flashback: true,
            dialogue_styles: default_dialogue_styles(),
            top_styles: default_top_styles(),
            italics_styles: default_italics_styles(),
            alt_style: default_alt_style(),
            alt_styles: None,
            exact_names: false,
            replacements: default_replacements(),
        }
    }
}

/// One entry of `unfuck_cr.replacements`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replacement {
    /// Style name (substring) to match.
    pub name: String,
    /// Override tags prepended to the text, without braces.
    pub tags: String,
    /// Optional `MarginL` override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_l: Option<i64>,
    /// Optional `MarginR` override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_r: Option<i64>,
}

/// `[restyle]` – mirrors `muxtools.SubFile.restyle`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestyleOpConfig {
    /// Delete unused styles afterwards (`clean_styles`).
    #[serde(default = "default_true")]
    pub clean_after: bool,
    /// Delete all existing styles before adding the preset styles.
    #[serde(default)]
    pub delete_existing: bool,
    /// Resize the preset when `PlayResY` is not 1080.
    #[serde(default = "default_true")]
    pub adjust_styles: bool,
}

impl Default for RestyleOpConfig {
    fn default() -> Self {
        RestyleOpConfig {
            clean_after: true,
            delete_existing: false,
            adjust_styles: true,
        }
    }
}

impl Default for RestyleConfig {
    fn default() -> Self {
        RestyleConfig {
            version: Some(CONFIG_VERSION),
            process: ProcessConfig::default(),
            unfuck_cr: UnfuckCrConfig::default(),
            restyle: RestyleOpConfig::default(),
        }
    }
}

/// Root of `config/styles.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StylesConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// Configured presets. They override built-in presets of the same
    /// name; built-in presets not listed here remain available.
    #[serde(default)]
    pub preset: Vec<PresetConfig>,
}

/// One `[[preset]]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetConfig {
    /// Identifier used by `--preset` (case-insensitive).
    pub name: String,
    /// Description shown by `restyle presets`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The styles of the preset. When only `Default` is listed, the
    /// complementary Overlap/Alt/Flashback styles are generated.
    #[serde(default)]
    pub style: Vec<StyleConfig>,
}

/// One `[[preset.style]]` table; unset fields fall back to the preset
/// base style (the reference's `default_style_args`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleConfig {
    #[serde(default = "default_style_name")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fontname: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fontsize: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike_out: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_style: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_l: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_r: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_v: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<i64>,
}

fn default_style_name() -> String {
    "Default".to_string()
}
