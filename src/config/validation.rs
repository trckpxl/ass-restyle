//! Semantic validation of the configuration files.

use crate::config::loader::{effective_presets, parse_restyle, parse_styles, read_config};
use crate::config::schema::{RestyleConfig, StyleEntry, StyleMap, StylesConfig};
use std::collections::HashMap;
use std::path::Path;

/// Operations understood by the `process` command.
pub const KNOWN_OPERATIONS: [&str; 3] = ["unfuck", "restyle", "clean"];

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
        match effective_presets(styles) {
            Ok(presets) => {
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
            Err(error) => issues.push(error.to_string()),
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

    if config.general.default_style.is_empty() {
        issues.push("general.default_style: must not be empty".to_string());
    }
    if config.unfuck.alt_styles.enabled
        && !config.unfuck.alt_styles.names.is_empty()
        && config.general.alt_style.is_empty()
    {
        issues.push(
            "general.alt_style: must not be empty when unfuck.alt_styles has names".to_string(),
        );
    }

    for (key, rules) in [
        ("dialogue_styles", &config.unfuck.dialogue_styles),
        ("top_styles", &config.unfuck.top_styles),
        ("italics_styles", &config.unfuck.italics_styles),
        ("alt_styles", &config.unfuck.alt_styles),
    ] {
        for entry in &rules.names {
            if entry.is_empty() {
                issues.push(format!("unfuck.{key}.names: entries must not be empty (an empty entry matches every style)"));
            }
        }
    }

    if let Some(replacements) = &config.unfuck.replacements {
        for (index, replacement) in replacements.iter().enumerate() {
            if replacement.name.is_empty() {
                issues.push(format!(
                    "unfuck.replacements[{index}]: name must not be empty"
                ));
            }
            if replacement.tags.is_empty() {
                issues.push(format!(
                    "unfuck.replacements[{index}]: tags must not be empty (use replacements = [] to disable)"
                ));
            }
        }
    }

    issues
}

/// Validates the semantics of `styles.toml`: names, colors and the
/// style inheritance graph (`extends`).
pub fn validate_styles(config: &StylesConfig) -> Vec<String> {
    let mut issues = Vec::new();

    // [shared] definitions.
    let mut seen_shared: Vec<&str> = Vec::new();
    for (name, entry) in &config.shared.0 {
        if name.trim().is_empty() {
            issues.push("shared: style name must not be empty".to_string());
            continue;
        }
        if seen_shared
            .iter()
            .any(|seen| seen.eq_ignore_ascii_case(name))
        {
            issues.push(format!(
                "shared: duplicate style name '{name}' (names are case-insensitive)"
            ));
        }
        seen_shared.push(name);
        issues.extend(color_issues(&format!("shared style '{name}'"), entry));
    }
    issues.extend(shared_inheritance_issues(&config.shared));

    // The configured presets.
    let mut seen_names: Vec<&str> = Vec::new();
    for preset in &config.presets.0 {
        if preset.name.trim().is_empty() {
            issues.push("presets: preset name must not be empty".to_string());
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

        if preset.styles.0.is_empty() {
            issues.push(format!(
                "preset '{}': at least one style must be defined",
                preset.name
            ));
            continue;
        }

        let mut seen_styles: Vec<&str> = Vec::new();
        for (style_name, entry) in &preset.styles.0 {
            if style_name.trim().is_empty() {
                issues.push(format!(
                    "preset '{}': style name must not be empty",
                    preset.name
                ));
            }
            if seen_styles
                .iter()
                .any(|name| name.eq_ignore_ascii_case(style_name))
            {
                issues.push(format!(
                    "preset '{}': duplicate style name '{}'",
                    preset.name, style_name
                ));
            }
            seen_styles.push(style_name);

            let label = format!("preset '{}': style '{}'", preset.name, style_name);
            issues.extend(color_issues(&label, entry));
        }

        issues.extend(preset_inheritance_issues(
            &preset.name,
            &preset.styles,
            &config.shared,
        ));
    }

    issues
}

/// Checks the `extends` edges of one preset: every parent must exist
/// (in the preset or in `[shared]`) and no chain may loop.
fn preset_inheritance_issues(
    preset_name: &str,
    styles: &StyleMap,
    shared: &StyleMap,
) -> Vec<String> {
    let label = |name: &str| format!("preset '{preset_name}': style '{name}'");

    let mut issues = Vec::new();
    for (name, entry) in &styles.0 {
        if let Some(parent) = &entry.extends
            && !styles.contains(parent)
            && !shared.contains(parent)
        {
            issues.push(format!(
                "{}: unknown parent style '{}'",
                label(name),
                parent
            ));
        }
    }
    // Only edges inside the preset can form a cycle: a chain that
    // reaches `[shared]` can never come back.
    issues.extend(cycle_issues(styles, styles, &label));
    issues
}

/// Checks the `extends` edges of the `[shared]` definitions.
fn shared_inheritance_issues(shared: &StyleMap) -> Vec<String> {
    let label = |name: &str| format!("shared style '{name}'");

    let mut issues = Vec::new();
    for (name, entry) in &shared.0 {
        if let Some(parent) = &entry.extends
            && !shared.contains(parent)
        {
            issues.push(format!(
                "{}: unknown parent style '{}'",
                label(name),
                parent
            ));
        }
    }
    issues.extend(cycle_issues(shared, shared, &label));
    issues
}

/// Walks every chain reachable inside `walk` and reports cycles once.
fn cycle_issues(
    entries: &StyleMap,
    walk: &StyleMap,
    label: &dyn Fn(&str) -> String,
) -> Vec<String> {
    let mut issues = Vec::new();
    // 0/absent = unvisited, 1 = on the current chain, 2 = finished.
    let mut state: HashMap<String, u8> = HashMap::new();

    for (start, _) in &entries.0 {
        let mut chain: Vec<String> = Vec::new();
        let mut current = start.clone();
        loop {
            match state.get(&current.to_lowercase()).copied().unwrap_or(0) {
                2 => break,
                1 => {
                    if let Some(offset) = chain
                        .iter()
                        .position(|entry| entry.eq_ignore_ascii_case(&current))
                    {
                        let mut cycle: Vec<String> = chain[offset..].to_vec();
                        cycle.push(current.clone());
                        issues.push(format!(
                            "{}: circular inheritance: {}",
                            label(&chain[offset]),
                            cycle.join(" -> ")
                        ));
                    }
                    break;
                }
                _ => {}
            }
            state.insert(current.to_lowercase(), 1);
            chain.push(current.clone());

            let parent = walk
                .get(&current)
                .and_then(|entry| entry.extends.as_ref())
                .filter(|parent| walk.contains(parent))
                .cloned();
            match parent {
                Some(parent) => current = parent,
                None => break,
            }
        }
        for visited in &chain {
            state.insert(visited.to_lowercase(), 2);
        }
    }

    issues
}

/// Checks the parseability of every declared color of `entry`.
fn color_issues(label: &str, entry: &StyleEntry) -> Vec<String> {
    let mut issues = Vec::new();
    for (field, value) in [
        ("primary_color", entry.primary_color.as_deref()),
        ("secondary_color", entry.secondary_color.as_deref()),
        ("outline_color", entry.outline_color.as_deref()),
        ("back_color", entry.back_color.as_deref()),
    ] {
        if let Some(value) = value
            && let Err(error) = crate::ass::color::Color::parse(value)
        {
            issues.push(format!("{label}: {field}: {error}"));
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
             [presets.x]\n\
             [presets.x.Default]\n\
             [presets.X]\n\
             [presets.X.Default]\n\
             primary_color = \"nope\"\n";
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
    fn unknown_parents_are_reported() {
        let text = "version = 1\n\
             [presets.x]\n\
             [presets.x.Default]\n\
             fontsize = 64.0\n\
             [presets.x.Signs]\n\
             extends = \"Nope\"\n";
        let styles = parse_styles(text, None).unwrap();
        let issues = validate_styles(&styles);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(
            issues[0].contains("unknown parent style 'Nope'"),
            "{issues:?}"
        );
        assert!(issues[0].contains("Signs"), "{issues:?}");

        // A parent in [shared] resolves.
        let text = "version = 1\n\
             [shared.Base]\n\
             fontsize = 64.0\n\
             [presets.x.Default]\n\
             extends = \"Base\"\n";
        let styles = parse_styles(text, None).unwrap();
        assert!(validate_styles(&styles).is_empty());
    }

    #[test]
    fn circular_chains_are_reported_once() {
        let text = "version = 1\n\
             [presets.x]\n\
             [presets.x.A]\n\
             extends = \"B\"\n\
             [presets.x.B]\n\
             extends = \"A\"\n";
        let styles = parse_styles(text, None).unwrap();
        let issues = validate_styles(&styles);
        let cycles: Vec<&String> = issues
            .iter()
            .filter(|issue| issue.contains("circular inheritance"))
            .collect();
        assert_eq!(cycles.len(), 1, "{issues:?}");
        assert!(cycles[0].contains("A -> B -> A"), "{issues:?}");

        // A shared cycle is reported too.
        let text = "version = 1\n\
             [shared.A]\n\
             extends = \"B\"\n\
             [shared.B]\n\
             extends = \"A\"\n";
        let styles = parse_styles(text, None).unwrap();
        let issues = validate_styles(&styles);
        assert!(
            issues
                .iter()
                .any(|issue| issue.contains("circular inheritance")),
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
