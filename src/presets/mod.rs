//! Style presets and style helpers, ported from `muxtools.subtitle.styles`.

pub mod defaults;

use crate::ass::color::Color;
use crate::ass::style::Style;

pub use defaults::builtin_presets;

/// A named style preset (a list of styles) as shipped or configured.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    /// Lowercase identifier used on the CLI and in the configuration.
    pub name: String,
    /// Human readable description.
    pub description: String,
    /// The styles of the preset, in the order they are written out.
    pub styles: Vec<Style>,
}

/// Copies a style under a new name (port of `edit_style`).
pub fn edit_style(style: &Style, name: &str) -> Style {
    let mut copy = style.clone();
    copy.name = name.to_string();
    copy
}

/// Generates the colored Alt/Overlap and Flashback styles for a style
/// (port of `get_complimenting_styles`).
///
/// * Overlap / Alt: outline `&H00743E15` (RGB 21, 62, 116)
/// * Flashback: outline `&H00013E12` (RGB 18, 62, 1)
pub fn get_complimenting_styles(style: &Style) -> Vec<Style> {
    let alt_outline = Color::new(0x15, 0x3E, 0x74, 0x00);
    let flashback_outline = Color::new(0x12, 0x3E, 0x01, 0x00);

    let mut overlap = edit_style(style, "Overlap");
    overlap.outline_color = alt_outline;
    let mut alt = edit_style(style, "Alt");
    alt.outline_color = alt_outline;
    let mut flashback = edit_style(style, "Flashback");
    flashback.outline_color = flashback_outline;

    vec![overlap, alt, flashback]
}

/// Resizes styles that were designed for 1080p to another height
/// (port of `resize_preset`).
///
/// Font size and margins are truncated to integers, shadow and outline
/// are rounded to one decimal place, everything else is left alone.
pub fn resize_preset(styles: &[Style], target_height: i64) -> Vec<Style> {
    let multiplier = target_height as f64 / 1080.0;
    styles
        .iter()
        .map(|style| {
            let mut style = style.clone();
            style.fontsize = crate::ass::fmt::trunc_i64(style.fontsize * multiplier) as f64;
            style.margin_l = crate::ass::fmt::trunc_i64(style.margin_l as f64 * multiplier);
            style.margin_r = crate::ass::fmt::trunc_i64(style.margin_r as f64 * multiplier);
            style.margin_v = crate::ass::fmt::trunc_i64(style.margin_v as f64 * multiplier);
            style.shadow = crate::ass::fmt::round1(style.shadow * multiplier);
            style.outline = crate::ass::fmt::round1(style.outline * multiplier);
            style
        })
        .collect()
}

/// Fills in the complementary styles of a preset: when a preset only
/// defines its main style, Overlap/Alt/Flashback are generated from it
/// (mirroring `get_complimenting_styles` applied to every preset in the
/// reference implementation).
pub fn with_complementary(mut preset: Preset) -> Preset {
    let base = match preset
        .styles
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case("Default"))
    {
        Some(base) => base.clone(),
        None => match preset.styles.first() {
            Some(base) => base.clone(),
            None => return preset,
        },
    };
    for style in get_complimenting_styles(&base) {
        if !preset
            .styles
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(&style.name))
        {
            preset.styles.push(style);
        }
    }
    preset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complimenting_colors_match_reference() {
        let base = Style::default();
        let styles = get_complimenting_styles(&base);
        assert_eq!(styles.len(), 3);
        assert_eq!(styles[0].name, "Overlap");
        assert_eq!(styles[0].outline_color.to_ass(), "&H00743E15");
        assert_eq!(styles[1].name, "Alt");
        assert_eq!(styles[1].outline_color.to_ass(), "&H00743E15");
        assert_eq!(styles[2].name, "Flashback");
        assert_eq!(styles[2].outline_color.to_ass(), "&H00013E12");
        // Everything else is untouched.
        assert_eq!(styles[0].fontname, base.fontname);
        assert_eq!(styles[0].fontsize, base.fontsize);
    }

    #[test]
    fn edit_style_only_changes_the_name() {
        let base = Style::default();
        let edited = edit_style(&base, "Signs");
        assert_eq!(edited.name, "Signs");
        assert_eq!(edited.fontname, base.fontname);
        assert_eq!(edited.margin_v, base.margin_v);
    }

    #[test]
    fn resize_matches_reference_arithmetic() {
        let base = Style {
            fontsize: 75.0,
            outline: 3.6,
            shadow: 1.5,
            margin_l: 180,
            margin_r: 180,
            margin_v: 55,
            ..Style::default()
        };

        let resized = resize_preset(std::slice::from_ref(&base), 360)[0].clone();
        assert_eq!(resized.fontsize, 25.0);
        assert_eq!(resized.outline, 1.2);
        assert_eq!(resized.shadow, 0.5);
        assert_eq!(resized.margin_l, 60);
        assert_eq!(resized.margin_r, 60);
        assert_eq!(resized.margin_v, 18);

        // 1080 is the identity.
        let identity = resize_preset(std::slice::from_ref(&base), 1080)[0].clone();
        assert_eq!(identity.fontsize, 75.0);
        assert_eq!(identity.outline, 3.6);
        assert_eq!(identity.shadow, 1.5);
        assert_eq!(identity.margin_l, 180);
    }

    #[test]
    fn truncation_uses_integer_truncation() {
        // 72 * (720/1080) = 48.0 but floating point may produce
        // 47.99999... which Python's int() truncates to 47? No: int()
        // truncates the float value, so verify the exact behaviour.
        let base = Style {
            fontsize: 72.0,
            ..Style::default()
        };
        let resized = resize_preset(std::slice::from_ref(&base), 720)[0].clone();
        // 72.0 * 0.6666... = 47.99999999999999 -> int() -> 47
        assert_eq!(resized.fontsize, (72.0 * (720.0 / 1080.0)) as i64 as f64);
    }

    #[test]
    fn builtin_presets_have_complementary_styles() {
        let presets = builtin_presets();
        assert_eq!(presets.len(), 8);
        for preset in &presets {
            let names: Vec<&str> = preset.styles.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(
                names,
                ["Default", "Overlap", "Alt", "Flashback"],
                "{}",
                preset.name
            );
        }
    }

    #[test]
    fn gandhi_preset_matches_reference() {
        let presets = builtin_presets();
        let gandhi = presets.iter().find(|p| p.name == "gandhi").unwrap();
        let default = &gandhi.styles[0];
        assert_eq!(default.fontname, "Gandhi Sans");
        assert_eq!(default.fontsize, 75.0);
        assert_eq!(default.outline, 3.6);
        assert_eq!(default.shadow, 1.5);
        assert_eq!(default.margin_l, 180);
        assert_eq!(default.margin_r, 180);
        assert_eq!(default.margin_v, 55);
        assert!(default.bold);
        assert!(!default.italic);
        assert_eq!(default.primary_color.to_ass(), "&H00FFFFFF");
        assert_eq!(default.secondary_color.to_ass(), "&H000000FF");
        assert_eq!(default.back_color.to_ass(), "&HA0000000");
        assert_eq!(default.alignment, 2);
        assert_eq!(default.border_style, 1);
        assert_eq!(default.encoding, 1);
    }

    #[test]
    fn ltf_and_fira_are_not_bold() {
        let presets = builtin_presets();
        let ltf = presets.iter().find(|p| p.name == "ltf").unwrap();
        assert!(!ltf.styles[0].bold);
        assert_eq!(ltf.styles[0].fontname, "LTFinnegan Medium");
        assert_eq!(ltf.styles[0].margin_v, 60);

        let fira = presets.iter().find(|p| p.name == "fira").unwrap();
        assert!(!fira.styles[0].bold);
        assert_eq!(fira.styles[0].scale_x, 103.0);
        assert_eq!(fira.styles[0].shadow, 2.5);
        assert_eq!(fira.styles[0].margin_v, 56);
    }
}
