//! The restyling operations, ported from `muxtools.subtitle.sub`.

pub mod cleanup;
pub mod replacements;
pub mod restyle;
pub mod unfuck_cr;

/// Style name matching, mirroring the reference implementation:
/// case-insensitive, either by exact name or by substring.
///
/// Note: the reference uses Python's `casefold()`, this port uses
/// `to_lowercase()`; for the ASCII style names used in subtitle files
/// the two are equivalent.
pub fn name_matches(pattern: &str, style: &str, exact: bool) -> bool {
    if exact {
        pattern.to_lowercase() == style.to_lowercase()
    } else {
        style.to_lowercase().contains(&pattern.to_lowercase())
    }
}

/// Whether any of `patterns` matches `style`.
pub fn any_matches(patterns: &[String], style: &str, exact: bool) -> bool {
    patterns.iter().any(|p| name_matches(p, style, exact))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substring_matching_is_case_insensitive() {
        assert!(name_matches("top", "MainTop", false));
        assert!(name_matches("TOP", "maintop", false));
        assert!(!name_matches("topleft", "TopCenter", false));
        assert!(name_matches("bottomcenter", "BottomCenter", true));
        assert!(!name_matches("bottom", "BottomCenter", true));
    }
}
