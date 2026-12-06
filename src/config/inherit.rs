//! Resolution of style inheritance for configured presets.
//!
//! A style table may declare `extends = "<Parent>"`. The parent is
//! looked up among the other styles of the same preset first and in
//! `[shared]` afterwards; a style without `extends` starts from the
//! preset base style. Resolution walks the chain to its root, then
//! applies every declared property from the root down, so the result is
//! always a complete, valid ASS style. Missing parents and circular
//! chains are reported as configuration errors.

use crate::ass::style::Style;
use crate::config::schema::{PresetConfig, StyleEntry, StyleMap, StylesConfig};
use crate::error::{Error, Result};
use crate::presets::{Preset, with_complementary};
use std::collections::HashMap;

/// Resolves every configured preset of `config`, in declaration order.
pub fn resolve_presets(config: &StylesConfig) -> Result<Vec<Preset>> {
    config
        .presets
        .0
        .iter()
        .map(|preset| resolve_preset(config, preset))
        .collect()
}

/// Resolves one configured preset into a runtime preset.
///
/// The resolved styles keep the declaration order of the preset table;
/// complementary Overlap/Alt/Flashback styles are generated for a
/// preset that does not list them (mirroring the reference).
pub fn resolve_preset(config: &StylesConfig, preset: &PresetConfig) -> Result<Preset> {
    let mut resolver = Resolver {
        preset_name: &preset.name,
        styles: &preset.styles,
        shared: &config.shared,
        memo: HashMap::new(),
        stack: Vec::new(),
    };

    let mut styles = Vec::with_capacity(preset.styles.0.len());
    for (name, _) in &preset.styles.0 {
        styles.push(resolver.resolve(Scope::Preset, name)?);
    }

    Ok(with_complementary(Preset {
        name: preset.name.clone(),
        description: preset
            .description
            .clone()
            .unwrap_or_else(|| "custom preset".to_string()),
        styles,
    }))
}

/// Which table a style name is resolved in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Scope {
    /// The styles of the current preset (falling back to `[shared]`).
    Preset,
    /// The `[shared]` definitions only.
    Shared,
}

/// The inheritance graph of one preset.
struct Resolver<'a> {
    preset_name: &'a str,
    styles: &'a StyleMap,
    shared: &'a StyleMap,
    /// Already resolved styles, keyed by scope and lowercase name.
    memo: HashMap<(Scope, String), Style>,
    /// The chain currently being resolved (for cycle detection).
    stack: Vec<(Scope, String)>,
}

impl Resolver<'_> {
    /// Resolves `name` in `scope` into a complete style.
    fn resolve(&mut self, scope: Scope, name: &str) -> Result<Style> {
        let key = (scope, name.to_lowercase());
        if let Some(style) = self.memo.get(&key) {
            return Ok(style.clone());
        }
        if self
            .stack
            .iter()
            .any(|(stacked, entry)| *stacked == scope && entry.eq_ignore_ascii_case(name))
        {
            return Err(Error::config(None, self.cycle_message(scope, name)));
        }
        let Some(entry) = self.lookup(scope, name) else {
            return Err(Error::config(None, self.missing_message(scope, name)));
        };
        let entry = entry.clone();

        self.stack.push((scope, name.to_string()));
        let resolved = self.build(scope, name, &entry);
        self.stack.pop();

        if let Ok(style) = &resolved {
            self.memo.insert(key, style.clone());
        }
        resolved
    }

    /// Walks to the root of the chain and applies every declared
    /// property from there down to `entry`.
    fn build(&mut self, scope: Scope, name: &str, entry: &StyleEntry) -> Result<Style> {
        let mut style = match &entry.extends {
            Some(parent) => {
                let parent_scope = if scope == Scope::Preset && self.styles.contains(parent) {
                    Scope::Preset
                } else {
                    Scope::Shared
                };
                self.resolve(parent_scope, parent)?
            }
            None => crate::presets::defaults::preset_base_style(),
        };
        // The style name always comes from the table key, never from
        // the parent.
        style.name = name.to_string();
        apply_overrides(&style, entry).map_err(|message| {
            Error::config(
                None,
                format!(
                    "preset '{}': {}: {}",
                    self.preset_name,
                    self.describe(scope, name),
                    message
                ),
            )
        })
    }

    /// The definition of `name` for `scope`, with the preset's styles
    /// falling back to `[shared]`.
    fn lookup(&self, scope: Scope, name: &str) -> Option<&StyleEntry> {
        match scope {
            Scope::Preset => self.styles.get(name).or_else(|| self.shared.get(name)),
            Scope::Shared => self.shared.get(name),
        }
    }

    /// How a style is named in error messages.
    fn describe(&self, scope: Scope, name: &str) -> String {
        match scope {
            Scope::Preset => format!("style '{name}'"),
            Scope::Shared => format!("shared style '{name}'"),
        }
    }

    fn missing_message(&self, scope: Scope, name: &str) -> String {
        match self.stack.last() {
            Some((declarer, declarer_name)) => format!(
                "preset '{}': {}: unknown parent style '{}'",
                self.preset_name,
                self.describe(*declarer, declarer_name),
                name
            ),
            None => format!(
                "preset '{}': {}: unknown style",
                self.preset_name,
                self.describe(scope, name)
            ),
        }
    }

    fn cycle_message(&self, scope: Scope, name: &str) -> String {
        let start = self
            .stack
            .iter()
            .position(|(stacked, entry)| *stacked == scope && entry.eq_ignore_ascii_case(name))
            .unwrap_or(0);
        let mut chain: Vec<String> = self.stack[start..]
            .iter()
            .map(|(_, entry)| entry.clone())
            .collect();
        chain.push(name.to_string());
        format!(
            "preset '{}': {}: circular inheritance: {}",
            self.preset_name,
            self.describe(scope, name),
            chain.join(" -> ")
        )
    }
}

/// Applies every property declared by `entry` on top of `base`.
///
/// Returns the field-level message of the first invalid value; the
/// resulting style is always a complete ASS definition because `base`
/// already is one.
pub fn apply_overrides(base: &Style, entry: &StyleEntry) -> std::result::Result<Style, String> {
    use crate::ass::color::Color;

    let mut style = base.clone();
    if let Some(value) = &entry.fontname {
        style.fontname = value.clone();
    }
    if let Some(value) = entry.fontsize {
        style.fontsize = value;
    }
    for (value, slot, field) in [
        (
            &entry.primary_color,
            &mut style.primary_color,
            "primary_color",
        ),
        (
            &entry.secondary_color,
            &mut style.secondary_color,
            "secondary_color",
        ),
        (
            &entry.outline_color,
            &mut style.outline_color,
            "outline_color",
        ),
        (&entry.back_color, &mut style.back_color, "back_color"),
    ] {
        if let Some(value) = value {
            *slot = Color::parse(value).map_err(|error| format!("{field}: {error}"))?;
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
    Ok(style)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::loader::{default_styles_toml, parse_styles};
    use crate::presets::builtin_presets;

    fn resolve(text: &str) -> Result<Vec<Preset>> {
        let config = parse_styles(text, None)?;
        resolve_presets(&config)
    }

    #[test]
    fn styles_inherit_from_the_preset_base_by_default() {
        let presets = resolve(
            "version = 1\n\
             [presets.mine]\n\
             [presets.mine.Default]\n\
             fontsize = 64.0\n",
        )
        .unwrap();
        let default = &presets[0].styles[0];
        // Declared property.
        assert_eq!(default.fontsize, 64.0);
        // Everything else comes from the preset base style.
        assert_eq!(default.fontname, "Arial");
        assert!(default.bold, "base style: bold = true");
        assert_eq!(default.primary_color.to_ass(), "&H00FFFFFF");
        assert_eq!(default.back_color.to_ass(), "&HA0000000");
        assert_eq!(default.alignment, 2);
        assert_eq!(default.encoding, 1);
        assert_eq!(default.margin_l, 10);
    }

    #[test]
    fn complementary_styles_inherit_default_and_override_the_outline() {
        let presets = resolve(
            "version = 1\n\
             [presets.mine]\n\
             [presets.mine.Default]\n\
             fontname = \"Inter\"\n\
             fontsize = 64.0\n\
             margin_v = 30\n\
             [presets.mine.Overlap]\n\
             extends = \"Default\"\n\
             outline_color = \"&H00743E15\"\n\
             [presets.mine.Alt]\n\
             extends = \"Default\"\n\
             outline_color = \"&H00743E15\"\n\
             [presets.mine.Flashback]\n\
             extends = \"Default\"\n\
             outline_color = \"&H00013E12\"\n",
        )
        .unwrap();
        let styles = &presets[0].styles;
        assert_eq!(
            styles.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["Default", "Overlap", "Alt", "Flashback"]
        );
        let default = &styles[0];
        for child in &styles[1..] {
            assert_eq!(child.fontname, default.fontname, "{}", child.name);
            assert_eq!(child.fontsize, default.fontsize, "{}", child.name);
            assert_eq!(child.margin_v, default.margin_v, "{}", child.name);
            assert_eq!(child.bold, default.bold, "{}", child.name);
        }
        assert_eq!(styles[1].outline_color.to_ass(), "&H00743E15");
        assert_eq!(styles[2].outline_color.to_ass(), "&H00743E15");
        assert_eq!(styles[3].outline_color.to_ass(), "&H00013E12");
        // The child's own table key wins as the name.
        assert_eq!(styles[1].name, "Overlap");
    }

    #[test]
    fn child_properties_override_the_parent() {
        let presets = resolve(
            "version = 1\n\
             [presets.mine]\n\
             [presets.mine.Default]\n\
             fontsize = 64.0\n\
             outline = 3.0\n\
             [presets.mine.Signs]\n\
             extends = \"Default\"\n\
             fontsize = 32.0\n",
        )
        .unwrap();
        let styles = &presets[0].styles;
        let signs = styles.iter().find(|s| s.name == "Signs").unwrap();
        assert_eq!(signs.fontsize, 32.0, "child overrides the parent");
        assert_eq!(signs.outline, 3.0, "undeclared properties are inherited");
        assert_eq!(signs.fontname, "Arial", "base properties survive the chain");
    }

    #[test]
    fn multi_level_chains_resolve_from_the_root_down() {
        let presets = resolve(
            "version = 1\n\
             [presets.mine]\n\
             [presets.mine.Root]\n\
             fontsize = 64.0\n\
             margin_v = 30\n\
             [presets.mine.Middle]\n\
             extends = \"Root\"\n\
             fontsize = 48.0\n\
             [presets.mine.Leaf]\n\
             extends = \"Middle\"\n\
             margin_v = 12\n",
        )
        .unwrap();
        let styles = &presets[0].styles;
        let leaf = styles.iter().find(|s| s.name == "Leaf").unwrap();
        assert_eq!(leaf.fontsize, 48.0, "from Middle");
        assert_eq!(leaf.margin_v, 12, "overridden by Leaf");
        assert_eq!(leaf.fontname, "Arial", "from the preset base");
        assert!(leaf.bold);
    }

    #[test]
    fn missing_parents_are_reported() {
        let error = resolve(
            "version = 1\n\
             [presets.mine]\n\
             [presets.mine.Default]\n\
             fontsize = 64.0\n\
             [presets.mine.Signs]\n\
             extends = \"Nope\"\n",
        )
        .unwrap_err();
        let message = error.to_string();
        assert!(message.contains("Nope"), "{message}");
        assert!(message.contains("Signs"), "{message}");
        assert!(message.contains("unknown parent"), "{message}");
    }

    #[test]
    fn circular_chains_are_reported() {
        // A style extending itself.
        let error = resolve(
            "version = 1\n\
             [presets.mine]\n\
             [presets.mine.Default]\n\
             extends = \"Default\"\n",
        )
        .unwrap_err();
        let message = error.to_string();
        assert!(message.contains("circular inheritance"), "{message}");

        // A longer cycle between two styles.
        let error = resolve(
            "version = 1\n\
             [presets.mine]\n\
             [presets.mine.A]\n\
             extends = \"B\"\n\
             [presets.mine.B]\n\
             extends = \"A\"\n",
        )
        .unwrap_err();
        let message = error.to_string();
        assert!(message.contains("circular inheritance"), "{message}");
        assert!(message.contains("A -> B -> A"), "{message}");
    }

    #[test]
    fn shared_definitions_can_be_extended() {
        let config = parse_styles(
            "version = 1\n\
             [shared.Comic]\n\
             fontname = \"Comic Sans\"\n\
             fontsize = 40.0\n\
             [presets.one.Default]\n\
             extends = \"Comic\"\n\
             margin_v = 20\n\
             [presets.two.Default]\n\
             extends = \"Comic\"\n",
            None,
        )
        .unwrap();
        let presets = resolve_presets(&config).unwrap();
        assert_eq!(presets[0].styles[0].fontname, "Comic Sans");
        assert_eq!(presets[0].styles[0].fontsize, 40.0);
        assert_eq!(presets[0].styles[0].margin_v, 20);
        assert_eq!(presets[1].styles[0].fontname, "Comic Sans");
        assert_eq!(presets[1].styles[0].margin_v, 10, "preset base value");
    }

    #[test]
    fn preset_styles_shadow_shared_definitions_of_the_same_name() {
        let config = parse_styles(
            "version = 1\n\
             [shared.Default]\n\
             fontsize = 99.0\n\
             [presets.mine.Default]\n\
             fontsize = 64.0\n",
            None,
        )
        .unwrap();
        let presets = resolve_presets(&config).unwrap();
        assert_eq!(presets[0].styles[0].fontsize, 64.0);
    }

    #[test]
    fn resolved_styles_are_complete_ass_definitions() {
        let presets = resolve(
            "version = 1\n\
             [presets.mine]\n\
             [presets.mine.Default]\n\
             fontname = \"Inter\"\n\
             fontsize = 64.0\n\
             [presets.mine.Signs]\n\
             extends = \"Default\"\n\
             outline_color = \"#112233\"\n",
        )
        .unwrap();

        let fields: Vec<String> = crate::ass::style::STYLE_FIELDS
            .iter()
            .map(|field| field.to_string())
            .collect();
        for style in &presets[0].styles {
            let line = style.to_line(&fields);
            let parts: Vec<&str> = line.split(',').collect();
            assert_eq!(parts.len(), fields.len(), "{}: full field set", style.name);
            for (field, part) in fields.iter().zip(&parts) {
                assert!(
                    !part.is_empty(),
                    "{}: field {field} must be set",
                    style.name
                );
            }
            let reparsed =
                crate::ass::style::style_from_parts(&parts, &fields).expect("round-trips");
            assert_eq!(
                &reparsed, style,
                "{}: survives an ASS round-trip",
                style.name
            );
        }
    }

    #[test]
    fn generated_builtin_styles_resolve_to_the_builtins() {
        let config = parse_styles(&default_styles_toml(), None).unwrap();
        let resolved = resolve_presets(&config).unwrap();
        let builtins = builtin_presets();
        assert_eq!(resolved.len(), builtins.len());
        for (configured, builtin) in resolved.iter().zip(&builtins) {
            assert_eq!(configured.name, builtin.name);
            assert_eq!(configured.styles, builtin.styles, "{}", configured.name);
        }
    }

    #[test]
    fn builtins_are_expressed_with_inheritance() {
        let text = default_styles_toml();
        assert!(
            text.contains("[presets.gandhi.Default]"),
            "the generated file uses preset tables"
        );
        assert!(
            text.contains("extends = \"Default\""),
            "complementary styles extend Default"
        );
        // No style repeats the properties of its parent.
        let gandhi = text
            .split("[presets.gandhi.Overlap]")
            .nth(1)
            .expect("gandhi has an Overlap style");
        let overlap = gandhi.split('[').next().unwrap();
        assert!(
            !overlap.contains("fontsize"),
            "inherited properties are not spelled out again"
        );
    }
}
