//! `unfuck_cr`: replaces positional/italics/top styles with override tags.

use crate::ass::document::Document;
use crate::ass::tags::prepend_tags;
use crate::config::schema::UnfuckCrConfig;
use crate::operations::{any_matches, name_matches};

/// Counters reported by [`apply`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UnfuckCrStats {
    /// Lines whose style was converted by a custom replacement.
    pub replaced: usize,
    /// Lines that received `\i1` and/or `\an8` tags.
    pub tagged: usize,
    /// Lines whose style was changed at all.
    pub restyled: usize,
}

/// The style a line is converted to (port of the reference's
/// `get_default` inner function).
fn get_default(style: &str, config: &UnfuckCrConfig, allow_default: bool) -> String {
    let mut placeholder = config.default_style.clone();
    let mut is_default = true;

    if let Some(alt_styles) = &config.alt_styles {
        for candidate in alt_styles {
            if name_matches(candidate, style, config.exact_names) {
                placeholder = config.alt_style.clone();
                is_default = false;
            }
        }
    }

    if style.to_lowercase().contains("flashback") {
        return if !config.keep_flashback {
            placeholder
        } else {
            "Flashback".to_string()
        };
    }

    if is_default {
        if allow_default {
            placeholder
        } else {
            style.to_string()
        }
    } else {
        placeholder
    }
}

/// Applies `unfuck_cr` to every event of the document.
///
/// Processing order per line (identical to the reference):
/// 1. custom replacement (first match wins and short-circuits),
/// 2. italics/top conversion with `\i1` / `\an8` tags,
/// 3. `get_default(allow_default=False)`,
/// 4. dialogue style conversion.
///
/// Afterwards `clean_styles` runs, exactly like the reference.
pub fn apply(doc: &mut Document, config: &UnfuckCrConfig) -> UnfuckCrStats {
    let mut stats = UnfuckCrStats::default();

    for event in doc.events_mut() {
        let original_style = event.style.clone();
        let original_text = event.text.clone();

        if let Some(replacement) = config.replacements.as_deref().and_then(|replacements| {
            replacements
                .iter()
                .find(|r| name_matches(&r.name, &event.style, config.exact_names))
        }) {
            let style = get_default(&event.style, config, true);
            event.style = style;
            event.text = prepend_tags(&event.text, &replacement.tags);
            if let Some(margin) = replacement.margin_l {
                event.margin_l = margin;
            }
            if let Some(margin) = replacement.margin_r {
                event.margin_r = margin;
            }
            stats.replaced += 1;
            if event.style != original_style || event.text != original_text {
                stats.restyled += 1;
            }
            continue;
        }

        let add_italics_tag = config
            .italics_styles
            .as_deref()
            .is_some_and(|list| any_matches(list, &event.style, config.exact_names));
        let add_top_tag = config
            .top_styles
            .as_deref()
            .is_some_and(|list| any_matches(list, &event.style, config.exact_names));

        if add_italics_tag || add_top_tag {
            let style = get_default(&event.style, config, true);
            event.style = style;
            let mut tags = String::new();
            if add_italics_tag {
                tags.push_str(r"\i1");
            }
            if add_top_tag {
                tags.push_str(r"\an8");
            }
            event.text = prepend_tags(&event.text, &tags);
            stats.tagged += 1;
        }

        let style = get_default(&event.style, config, false);
        event.style = style;

        if let Some(dialogue_styles) = &config.dialogue_styles
            && any_matches(dialogue_styles, &event.style, config.exact_names)
        {
            event.style = config.default_style.clone();
        }

        if event.style != original_style || event.text != original_text {
            stats.restyled += 1;
        }
    }

    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ass::event::{Event, EventKind};
    use crate::config::schema::UnfuckCrConfig;

    fn doc_with(style: &str, text: &str) -> Document {
        let mut doc = Document::default();
        doc.sections.push(crate::ass::document::Section {
            name: "Events".to_string(),
            kind: crate::ass::document::SectionKind::Events {
                format: crate::ass::document::default_event_format(),
                lines: vec![crate::ass::document::EventLine::Event(Event {
                    kind: EventKind::Dialogue,
                    style: style.to_string(),
                    text: text.to_string(),
                    ..Event::default()
                })],
            },
        });
        doc
    }

    fn text_of(doc: &Document) -> String {
        doc.events()[0].text.clone()
    }

    fn style_of(doc: &Document) -> String {
        doc.events()[0].style.clone()
    }

    #[test]
    fn italics_style_gets_i1_and_default_style() {
        let mut doc = doc_with("Italics", "hello");
        let stats = apply(&mut doc, &UnfuckCrConfig::default());
        assert_eq!(text_of(&doc), r"{\i1}hello");
        assert_eq!(style_of(&doc), "Default");
        assert_eq!(stats.tagged, 1);
        assert_eq!(stats.replaced, 0);
    }

    #[test]
    fn top_style_gets_an8() {
        let mut doc = doc_with("Top", "hi");
        apply(&mut doc, &UnfuckCrConfig::default());
        assert_eq!(text_of(&doc), r"{\an8}hi");
        assert_eq!(style_of(&doc), "Default");
    }

    #[test]
    fn style_matching_both_tags_orders_i1_before_an8() {
        let mut doc = doc_with("TopInternal", "hi");
        apply(&mut doc, &UnfuckCrConfig::default());
        assert_eq!(text_of(&doc), r"{\i1\an8}hi");
    }

    #[test]
    fn custom_replacement_short_circuits() {
        let mut doc = doc_with("TopLeft", "hi");
        let stats = apply(&mut doc, &UnfuckCrConfig::default());
        assert_eq!(text_of(&doc), r"{\an7}hi");
        assert_eq!(style_of(&doc), "Default");
        let event = &doc.events()[0];
        assert_eq!(event.margin_l, 25);
        assert_eq!(event.margin_r, 25);
        assert_eq!(stats.replaced, 1);
        assert_eq!(stats.tagged, 0);
    }

    #[test]
    fn flashback_is_kept_by_default() {
        let mut doc = doc_with("SignFlashback", "hi");
        apply(&mut doc, &UnfuckCrConfig::default());
        assert_eq!(style_of(&doc), "Flashback");
        assert_eq!(text_of(&doc), "hi");
    }

    #[test]
    fn flashback_can_be_converted() {
        let config = UnfuckCrConfig {
            keep_flashback: false,
            ..UnfuckCrConfig::default()
        };
        let mut doc = doc_with("Flashback", "hi");
        apply(&mut doc, &config);
        assert_eq!(style_of(&doc), "Default");
    }

    #[test]
    fn dialogue_styles_are_converted_to_default() {
        let mut doc = doc_with("Main", "hi");
        apply(&mut doc, &UnfuckCrConfig::default());
        assert_eq!(style_of(&doc), "Default");
        assert_eq!(text_of(&doc), "hi");
    }

    #[test]
    fn unknown_styles_are_left_alone() {
        let mut doc = doc_with("Signs", "hi");
        let stats = apply(&mut doc, &UnfuckCrConfig::default());
        assert_eq!(style_of(&doc), "Signs");
        assert_eq!(text_of(&doc), "hi");
        assert_eq!(stats.restyled, 0);
    }

    #[test]
    fn alt_styles_route_to_alt_style() {
        let config = UnfuckCrConfig {
            alt_styles: Some(vec!["overlap".to_string()]),
            ..UnfuckCrConfig::default()
        };
        let mut doc = doc_with("OverlapMain", "hi");
        apply(&mut doc, &config);
        assert_eq!(style_of(&doc), "Alt");
    }

    #[test]
    fn empty_lists_disable_the_conversion() {
        let config = UnfuckCrConfig {
            italics_styles: Some(Vec::new()),
            top_styles: Some(Vec::new()),
            dialogue_styles: Some(Vec::new()),
            replacements: Some(Vec::new()),
            ..UnfuckCrConfig::default()
        };
        let mut doc = doc_with("Italics", "hi");
        let stats = apply(&mut doc, &config);
        assert_eq!(style_of(&doc), "Italics");
        assert_eq!(text_of(&doc), "hi");
        assert_eq!(stats.restyled, 0);
    }

    #[test]
    fn exact_names_disable_substring_matching() {
        let config = UnfuckCrConfig {
            exact_names: true,
            ..UnfuckCrConfig::default()
        };
        let mut doc = doc_with("MainTop", "hi");
        apply(&mut doc, &config);
        assert_eq!(style_of(&doc), "MainTop");
        assert_eq!(text_of(&doc), "hi");
    }
}
