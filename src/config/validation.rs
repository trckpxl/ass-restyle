//! Semantic validation of the configuration files.

use crate::config::loader::{effective_presets, parse_restyle, parse_styles, read_config};
use crate::config::schema::{RestyleConfig, StylesConfig};
use std::path::Path;

/// Operations understood by the `process` command.
pub const KNOWN_OPERATIONS: [&str; 3] = ["unfuck-cr", "restyle", "clean"];

/// Validates both configuration files on disk and returns a list of
/// problems (an empty list means the configuration is valid).
///
/// Missing files are only a problem when they were requested explicitly;
/// otherwise the built-in defaults are used.
pub fn validate_files(
    restyle_path: &Path,
    restyle_required: bool,
    styles_path: &Path,
    styles_required: bool,
) -> Vec<String> {
    let mut issues = Vec::new();

    let restyle = load_restyle_file(restyle_path, restyle_required, &mut issues);
    let styles = load_styles_file(styles_path, styles_required, &mut issues);

    if let (Some(restyle), Some(styles)) = (&restyle, &styles) {
        let presets = effective_presets(styles);
        if !presets
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&restyle.process.preset))
        {
            issues.push(format!(
                "process.preset: unknown preset '{}' (available: {})",
                restyle.process.preset,
                presets
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }

    issues
}

fn load_restyle_file(
    path: &Path,
    required: bool,
    issues: &mut Vec<String>,
) -> Option<RestyleConfig> {
    let text = read_existing(path, required, issues)?;
    match parse_restyle(&text, Some(path)) {
        Ok(config) => {
            issues.extend(validate_restyle(&config));
            Some(config)
        }
        Err(error) => {
            issues.push(error.to_string());
            None
        }
    }
}

fn load_styles_file(path: &Path, required: bool, issues: &mut Vec<String>) -> Option<StylesConfig> {
    let text = read_existing(path, required, issues)?;
    match parse_styles(&text, Some(path)) {
        Ok(config) => {
            issues.extend(validate_styles(&config));
            Some(config)
        }
        Err(error) => {
            issues.push(error.to_string());
            None
        }
    }
}

fn read_existing(path: &Path, required: bool, issues: &mut Vec<String>) -> Option<String> {
    if !path.exists() {
        if required {
            issues.push(format!("configuration file not found: {}", path.display()));
        }
        return None;
    }
    match read_config(path) {
        Ok(text) => Some(text),
        Err(error) => {
            issues.push(error.to_string());
            None
        }
    }
}

/// Validates the semantics of `restyle.toml`.
pub fn validate_restyle(config: &RestyleConfig) -> Vec<String> {
    let mut issues = Vec::new();

    if config.process.operations.is_empty() {
        issues.push("process.operations: at least one operation must be configured".to_string());
    }
    for operation in &config.process.operations {
        if !KNOWN_OPERATIONS.contains(&operation.as_str()) {
            issues.push(format!(
                "process.operations: unknown operation '{operation}' (valid: {})",
                KNOWN_OPERATIONS.join(", ")
            ));
        }
    }

    let unfuck = &config.unfuck_cr;
    if unfuck.default_style.is_empty() {
        issues.push("unfuck_cr.default_style: must not be empty".to_string());
    }
    if unfuck.alt_styles.is_some() && unfuck.alt_style.is_empty() {
        issues.push("unfuck_cr.alt_style: must not be empty when alt_styles is set".to_string());
    }
    for (key, list) in [
        ("dialogue_styles", unfuck.dialogue_styles.as_deref()),
        ("top_styles", unfuck.top_styles.as_deref()),
        ("italics_styles", unfuck.italics_styles.as_deref()),
        ("alt_styles", unfuck.alt_styles.as_deref()),
    ] {
        if let Some(list) = list {
            for entry in list {
                if entry.is_empty() {
                    issues.push(format!("unfuck_cr.{key}: entries must not be empty (an empty entry matches every style)"));
                }
            }
        }
    }
    if let Some(replacements) = &unfuck.replacements {
        for (index, replacement) in replacements.iter().enumerate() {
            if replacement.name.is_empty() {
                issues.push(format!(
                    "unfuck_cr.replacements[{index}]: name must not be empty"
                ));
            }
            if replacement.tags.is_empty() {
                issues.push(format!(
                    "unfuck_cr.replacements[{index}]: tags must not be empty (use replacements = [] to disable)"
                ));
            }
        }
    }

    issues
}

/// Validates the semantics of `styles.toml`.
pub fn validate_styles(config: &StylesConfig) -> Vec<String> {
    let mut issues = Vec::new();
    let mut seen_names: Vec<&str> = Vec::new();

    for preset in &config.preset {
        if preset.name.trim().is_empty() {
            issues.push("preset: name must not be empty".to_string());
            continue;
        }
        if seen_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&preset.name))
        {
            issues.push(format!(
                "preset '{}': duplicate preset name (names are case-insensitive)",
                preset.name
            ));
        }
        seen_names.push(&preset.name);

        if preset.style.is_empty() {
            issues.push(format!(
                "preset '{}': at least one style must be defined",
                preset.name
            ));
            continue;
        }

        let mut seen_styles: Vec<&str> = Vec::new();
        for style in &preset.style {
            if style.name.trim().is_empty() {
                issues.push(format!(
                    "preset '{}': style name must not be empty",
                    preset.name
                ));
            }
            if seen_styles
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&style.name))
            {
                issues.push(format!(
                    "preset '{}': duplicate style name '{}'",
                    preset.name, style.name
                ));
            }
            seen_styles.push(&style.name);

            for (name, value) in [
                ("primary_color", style.primary_color.as_deref()),
                ("secondary_color", style.secondary_color.as_deref()),
                ("outline_color", style.outline_color.as_deref()),
                ("back_color", style.back_color.as_deref()),
            ] {
                if let Some(value) = value
                    && let Err(error) = crate::ass::color::Color::parse(value)
                {
                    issues.push(format!(
                        "preset '{}': style '{}' {name}: {error}",
                        preset.name, style.name
                    ));
                }
            }
        }
    }

    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::loader::{default_restyle_toml, default_styles_toml};

    #[test]
    fn default_configs_are_valid() {
        let restyle = parse_restyle(&default_restyle_toml(), None).unwrap();
        assert!(
            validate_restyle(&restyle).is_empty(),
            "{:?}",
            validate_restyle(&restyle)
        );
        let styles = parse_styles(&default_styles_toml(), None).unwrap();
        assert!(
            validate_styles(&styles).is_empty(),
            "{:?}",
            validate_styles(&styles)
        );
    }

    #[test]
    fn unknown_operation_is_reported() {
        let restyle =
            parse_restyle("version = 1\n[process]\noperations = [\"nope\"]\n", None).unwrap();
        let issues = validate_restyle(&restyle);
        assert_eq!(issues.len(), 1);
        assert!(issues[0].contains("nope"));
    }

    #[test]
    fn empty_operations_are_reported() {
        let restyle = parse_restyle("version = 1\n[process]\noperations = []\n", None).unwrap();
        let issues = validate_restyle(&restyle);
        assert!(!issues.is_empty());
    }

    #[test]
    fn duplicate_presets_and_bad_colors_are_reported() {
        let text = "version = 1\n\
             [[preset]]\nname = \"x\"\n[[preset.style]]\nname = \"Default\"\n\
             [[preset]]\nname = \"X\"\n[[preset.style]]\nname = \"Default\"\nprimary_color = \"nope\"\n";
        let styles = parse_styles(text, None).unwrap();
        let issues = validate_styles(&styles);
        assert!(
            issues.iter().any(|i| i.contains("duplicate preset")),
            "{issues:?}"
        );
        assert!(
            issues.iter().any(|i| i.contains("primary_color")),
            "{issues:?}"
        );
    }

    #[test]
    fn missing_required_file_is_reported() {
        let issues = validate_files(
            Path::new("definitely/missing/restyle.toml"),
            true,
            Path::new("definitely/missing/styles.toml"),
            false,
        );
        assert_eq!(issues.len(), 1);
        assert!(issues[0].contains("not found"));
    }
}
