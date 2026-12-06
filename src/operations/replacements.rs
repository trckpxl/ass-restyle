//! The default custom replacements: the positional styles used by
//! Crunchyroll ("CCC") subtitles, with reduced margins.

use crate::config::schema::Replacement;

/// `CCC_REPLACEMENTS_REDUCED_MARGINS` from the reference implementation:
/// each positional style is replaced with an `\anX` tag and margins of
/// 25/25.
pub fn default_replacements() -> Vec<Replacement> {
    [
        ("TopLeft", 7),
        ("TopRight", 9),
        ("CenterLeft", 4),
        ("CenterCenter", 5),
        ("CenterRight", 6),
        ("BottomLeft", 1),
        ("BottomRight", 3),
    ]
    .into_iter()
    .map(|(name, alignment)| Replacement {
        name: name.to_string(),
        tags: format!(r"\an{alignment}"),
        margin_l: Some(25),
        margin_r: Some(25),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_reference_order_and_values() {
        let replacements = default_replacements();
        let names: Vec<&str> = replacements.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "TopLeft",
                "TopRight",
                "CenterLeft",
                "CenterCenter",
                "CenterRight",
                "BottomLeft",
                "BottomRight"
            ]
        );
        let tags: Vec<&str> = replacements.iter().map(|r| r.tags.as_str()).collect();
        assert_eq!(
            tags,
            [
                r"\an7", r"\an9", r"\an4", r"\an5", r"\an6", r"\an1", r"\an3"
            ]
        );
        for replacement in &replacements {
            assert_eq!(replacement.margin_l, Some(25));
            assert_eq!(replacement.margin_r, Some(25));
        }
    }
}
