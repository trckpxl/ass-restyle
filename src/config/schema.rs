//! Configuration schema for `config/restyle.toml` and `config/styles.toml`.
//!
//! Every unknown key is rejected (`deny_unknown_fields`), and both files
//! carry an optional `version` key so future schema changes can be
//! detected. A *missing* key falls back to the reference default, while
//! an explicit `enabled = false` (or an empty `names = []`) disables the
//! corresponding behaviour.
//!
//! `styles.toml` is organised as `[presets.<name>.<Style>]` tables. A
//! style table may declare `extends = "<Parent>"` to inherit every
//! property it does not override, so shared styles are spelled out once.

use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// The configuration schema version understood by this build.
pub const CONFIG_VERSION: u32 = 1;

// ---------------------------------------------------------------------------
// restyle.toml
// ---------------------------------------------------------------------------

/// Root of `config/restyle.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestyleConfig {
    /// Schema version (defaults to 1 when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub process: ProcessConfig,
    #[serde(default)]
    pub unfuck: UnfuckConfig,
    #[serde(default)]
    pub restyle: RestyleOpConfig,
}

/// `[general]` – the style names and matching rules shared by the
/// unfuck rule categories.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneralConfig {
    /// Style most conversions land on.
    #[serde(default = "default_default_style")]
    pub default_style: String,
    /// Style used for alt/overlap lines.
    #[serde(default = "default_alt_style")]
    pub alt_style: String,
    /// Keep flashback styles named `Flashback` instead of converting them.
    #[serde(default = "default_true")]
    pub keep_flashback: bool,
    /// Match style names exactly instead of by substring.
    #[serde(default)]
    pub exact_names: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        GeneralConfig {
            default_style: default_default_style(),
            alt_style: default_alt_style(),
            keep_flashback: true,
            exact_names: false,
        }
    }
}

/// `[process]` – defaults for the processing run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProcessConfig {
    /// Preset used when `--preset` is not passed.
    #[serde(default = "default_preset_name")]
    pub preset: String,
    /// Operations and their order. Valid names: `unfuck`, `restyle`, `clean`.
    #[serde(default = "default_operations")]
    pub operations: Vec<String>,
}

fn default_preset_name() -> String {
    "gandhi".to_string()
}

fn default_operations() -> Vec<String> {
    vec!["unfuck".to_string(), "restyle".to_string()]
}

impl Default for ProcessConfig {
    fn default() -> Self {
        ProcessConfig {
            preset: default_preset_name(),
            operations: default_operations(),
        }
    }
}

/// `[unfuck]` – the rule categories of the unfuck operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnfuckConfig {
    /// Master switch: `false` makes the unfuck operation a no-op.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Custom replacements; matched first and short-circuit everything
    /// else. Omitted: the Crunchyroll positional styles. `[]`: none.
    #[serde(default = "default_replacements")]
    pub replacements: Option<Vec<Replacement>>,
    /// Styles converted to `general.default_style`.
    #[serde(default = "default_dialogue_styles")]
    pub dialogue_styles: RuleList,
    /// Styles converted to `general.default_style` with `\an8` prepended.
    #[serde(default = "default_top_styles")]
    pub top_styles: RuleList,
    /// Styles converted to `general.default_style` with `\i1` prepended.
    #[serde(default = "default_italics_styles")]
    pub italics_styles: RuleList,
    /// Identifiers for alt/overlap styles (reference default: none).
    #[serde(default = "default_alt_styles")]
    pub alt_styles: RuleList,
}

impl Default for UnfuckConfig {
    fn default() -> Self {
        UnfuckConfig {
            enabled: true,
            replacements: default_replacements(),
            dialogue_styles: default_dialogue_styles(),
            top_styles: default_top_styles(),
            italics_styles: default_italics_styles(),
            alt_styles: default_alt_styles(),
        }
    }
}

/// One `[unfuck.<category>]` table: an `enabled` switch plus the style
/// identifiers the category matches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleList {
    /// Whether the category is evaluated at all.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Style identifiers to match (substring by default, whole name
    /// when `general.exact_names` is set).
    #[serde(default)]
    pub names: Vec<String>,
}

impl Default for RuleList {
    fn default() -> Self {
        RuleList {
            enabled: true,
            names: Vec::new(),
        }
    }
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
fn default_dialogue_styles() -> RuleList {
    RuleList {
        enabled: true,
        names: vec![
            "main".into(),
            "default".into(),
            "narrator".into(),
            "narration".into(),
            "bottomcenter".into(),
        ],
    }
}
fn default_top_styles() -> RuleList {
    RuleList {
        enabled: true,
        names: vec!["top".into()],
    }
}
fn default_italics_styles() -> RuleList {
    RuleList {
        enabled: true,
        names: vec!["italics".into(), "internal".into()],
    }
}
fn default_alt_styles() -> RuleList {
    RuleList {
        enabled: true,
        names: Vec::new(),
    }
}
fn default_replacements() -> Option<Vec<Replacement>> {
    Some(crate::operations::replacements::default_replacements())
}

/// One entry of `unfuck.replacements`.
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
            general: GeneralConfig::default(),
            process: ProcessConfig::default(),
            unfuck: UnfuckConfig::default(),
            restyle: RestyleOpConfig::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// styles.toml
// ---------------------------------------------------------------------------

/// Root of `config/styles.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StylesConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// Reusable style fragments that any preset style may `extends`.
    #[serde(default)]
    pub shared: StyleMap,
    /// The configured presets, in declaration order. They override
    /// built-in presets of the same name (case-insensitive); built-in
    /// presets not listed here remain available.
    #[serde(default)]
    pub presets: PresetMap,
}

/// One `[presets.<name>]` table.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetConfig {
    /// Identifier used by `--preset` (case-insensitive); taken from the
    /// table key.
    pub name: String,
    /// Description shown by `restyle presets`.
    pub description: Option<String>,
    /// The styles of the preset, in declaration order.
    pub styles: StyleMap,
}

impl<'de> Deserialize<'de> for PresetConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PresetVisitor;

        impl<'de> Visitor<'de> for PresetVisitor {
            type Value = PresetConfig;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a preset table of style definitions")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut description: Option<String> = None;
                let mut styles: Vec<(String, StyleEntry)> = Vec::new();
                while let Some(key) = map.next_key::<String>()? {
                    if key == "description" {
                        if description.is_some() {
                            return Err(de::Error::duplicate_field("description"));
                        }
                        description = Some(map.next_value::<String>()?);
                    } else {
                        let entry = map.next_value::<StyleEntry>()?;
                        styles.push((key, entry));
                    }
                }
                Ok(PresetConfig {
                    name: String::new(),
                    description,
                    styles: StyleMap(styles),
                })
            }
        }

        deserializer.deserialize_map(PresetVisitor)
    }
}

impl Serialize for PresetConfig {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let len = self.styles.0.len() + usize::from(self.description.is_some());
        let mut map = serializer.serialize_map(Some(len))?;
        if let Some(description) = &self.description {
            map.serialize_entry("description", description)?;
        }
        for (name, entry) in &self.styles.0 {
            map.serialize_entry(name, entry)?;
        }
        map.end()
    }
}

/// An insertion-ordered map of style name → definition.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleMap(pub Vec<(String, StyleEntry)>);

impl StyleMap {
    /// The definition of `name`, matched case-insensitively.
    pub fn get(&self, name: &str) -> Option<&StyleEntry> {
        self.0
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, entry)| entry)
    }

    /// Whether a style called `name` exists (case-insensitive).
    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
}

impl<'de> Deserialize<'de> for StyleMap {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct StyleVisitor;

        impl<'de> Visitor<'de> for StyleVisitor {
            type Value = StyleMap;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a table of style definitions")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut styles = Vec::new();
                while let Some((name, entry)) = map.next_entry::<String, StyleEntry>()? {
                    styles.push((name, entry));
                }
                Ok(StyleMap(styles))
            }
        }

        deserializer.deserialize_map(StyleVisitor)
    }
}

impl Serialize for StyleMap {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (name, entry) in &self.0 {
            map.serialize_entry(name, entry)?;
        }
        map.end()
    }
}

/// An insertion-ordered map of preset name → preset.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresetMap(pub Vec<PresetConfig>);

impl<'de> Deserialize<'de> for PresetMap {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PresetMapVisitor;

        impl<'de> Visitor<'de> for PresetMapVisitor {
            type Value = PresetMap;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a table of presets")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut presets = Vec::new();
                while let Some((name, mut preset)) = map.next_entry::<String, PresetConfig>()? {
                    preset.name = name;
                    presets.push(preset);
                }
                Ok(PresetMap(presets))
            }
        }

        deserializer.deserialize_map(PresetMapVisitor)
    }
}

impl Serialize for PresetMap {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for preset in &self.0 {
            map.serialize_entry(&preset.name, preset)?;
        }
        map.end()
    }
}

/// One `[presets.<name>.<Style>]` (or `[shared.<Style>]`) table; unset
/// fields fall back to the inherited style, and a style without
/// `extends` falls back to the preset base style (the reference's
/// `default_style_args`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleEntry {
    /// Name of the style to inherit from: another style of the same
    /// preset, or a `[shared]` definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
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
