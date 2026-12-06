//! `restyle`: adds (and replaces) styles in the document.

use crate::ass::document::{Document, StyleLine};
use crate::ass::style::Style;
use crate::error::Result;
use crate::operations::cleanup::{self, CleanStats};

/// Options mirroring `muxtools.SubFile.restyle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestyleOptions {
    /// Delete unused styles afterwards.
    pub clean_after: bool,
    /// Delete all existing styles before adding the preset styles.
    pub delete_existing: bool,
    /// Resize the styles when `PlayResY` is not 1080.
    pub adjust_styles: bool,
}

impl Default for RestyleOptions {
    fn default() -> Self {
        RestyleOptions {
            clean_after: true,
            delete_existing: false,
            adjust_styles: true,
        }
    }
}

/// Result of a `restyle` run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RestyleStats {
    /// `PlayResY` used for the decision to resize.
    pub play_res_y: i64,
    /// Whether the preset was resized to the script resolution.
    pub resized: bool,
    /// Style definitions before the operation.
    pub styles_before: usize,
    /// Style definitions after the operation.
    pub styles_after: usize,
    /// Statistics of the trailing `clean_styles` run, if it ran.
    pub clean: Option<CleanStats>,
}

/// Adds the given styles to the document (port of `SubFile.restyle`).
///
/// Order of operations, identical to the reference:
/// 1. resize the preset when `PlayResY != 1080` (and `adjust_styles`),
/// 2. optionally delete all existing styles,
/// 3. append the surviving existing styles (name matches are
///    case-insensitive and remove duplicates),
/// 4. optionally run `clean_styles`.
pub fn apply(
    doc: &mut Document,
    styles: Vec<Style>,
    options: &RestyleOptions,
) -> Result<RestyleStats> {
    crate::ass::parser::ensure_sections(doc);

    let mut stats = RestyleStats {
        play_res_y: doc.play_res_y(),
        ..RestyleStats::default()
    };

    let mut styles = styles;
    if stats.play_res_y != 1080 && options.adjust_styles {
        styles = crate::presets::resize_preset(&styles, stats.play_res_y);
        stats.resized = true;
    }

    let before = count_styles(doc);
    stats.styles_before = before;

    let existing = if options.delete_existing {
        Vec::new()
    } else {
        current_styles(doc)
    };

    let names: Vec<String> = styles.iter().map(|s| s.name.to_lowercase()).collect();
    let mut combined = styles;
    combined.extend(
        existing
            .into_iter()
            .filter(|style| !names.contains(&style.name.to_lowercase())),
    );

    replace_styles(doc, combined);
    stats.styles_after = count_styles(doc);

    if options.clean_after {
        stats.clean = Some(cleanup::clean_styles(doc));
        stats.styles_after = count_styles(doc);
    }

    Ok(stats)
}

/// The current style definitions of the `[V4+ Styles]` section.
fn current_styles(doc: &Document) -> Vec<Style> {
    doc.styles_section()
        .map(|section| {
            section
                .lines
                .iter()
                .filter_map(|line| match line {
                    StyleLine::Style(style) => Some(style.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn count_styles(doc: &Document) -> usize {
    doc.styles_section()
        .map(|section| {
            section
                .lines
                .iter()
                .filter(|line| matches!(line, StyleLine::Style(_)))
                .count()
        })
        .unwrap_or_default()
}

/// Replaces the style definitions with `styles`, keeping preserved raw
/// lines (comments) at their original positions.
fn replace_styles(doc: &mut Document, styles: Vec<Style>) {
    let section = doc.styles_section_mut();
    let mut remaining = styles.into_iter();
    let mut lines = Vec::with_capacity(section.lines.len());
    for line in std::mem::take(section.lines) {
        match line {
            StyleLine::Raw(raw) => lines.push(StyleLine::Raw(raw)),
            StyleLine::Style(_) => {
                if let Some(style) = remaining.next() {
                    lines.push(StyleLine::Style(style));
                }
            }
        }
    }
    lines.extend(remaining.map(StyleLine::Style));
    *section.lines = lines;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ass::document::SectionKind;
    use crate::ass::event::{Event, EventKind};
    use crate::presets::builtin_presets;

    fn doc_with_styles(names: &[&str], event_style: &str) -> Document {
        let mut doc = Document::default();
        doc.sections.push(crate::ass::document::Section {
            name: "Script Info".to_string(),
            kind: crate::ass::document::SectionKind::Fields(vec![
                crate::ass::document::FieldLine::Field("PlayResY".to_string(), "1080".to_string()),
            ]),
        });
        doc.sections.push(crate::ass::document::Section {
            name: "V4+ Styles".to_string(),
            kind: SectionKind::Styles {
                format: crate::ass::document::default_style_format("V4+ Styles"),
                lines: names
                    .iter()
                    .map(|name| {
                        StyleLine::Style(Style {
                            name: (*name).to_string(),
                            ..Style::default()
                        })
                    })
                    .collect(),
            },
        });
        doc.sections.push(crate::ass::document::Section {
            name: "Events".to_string(),
            kind: SectionKind::Events {
                format: crate::ass::document::default_event_format(),
                lines: vec![crate::ass::document::EventLine::Event(Event {
                    kind: EventKind::Dialogue,
                    style: event_style.to_string(),
                    text: "hi".to_string(),
                    ..Event::default()
                })],
            },
        });
        doc
    }

    fn style_names(doc: &Document) -> Vec<String> {
        doc.styles_section()
            .unwrap()
            .lines
            .iter()
            .filter_map(|line| match line {
                StyleLine::Style(style) => Some(style.name.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn new_styles_come_first_and_duplicates_are_replaced() {
        let mut doc = doc_with_styles(&["Main", "Default", "Signs"], "Main");
        let preset = builtin_presets();
        let gandhi = &preset[0];
        let options = RestyleOptions {
            clean_after: false,
            ..RestyleOptions::default()
        };
        apply(&mut doc, gandhi.styles.clone(), &options).unwrap();

        let names = style_names(&doc);
        // Preset first, then surviving existing styles (Default replaced).
        assert_eq!(
            names,
            ["Default", "Overlap", "Alt", "Flashback", "Main", "Signs"]
        );
    }

    #[test]
    fn delete_existing_drops_old_styles() {
        let mut doc = doc_with_styles(&["Main", "Signs"], "Main");
        let preset = builtin_presets();
        let options = RestyleOptions {
            clean_after: false,
            delete_existing: true,
            ..RestyleOptions::default()
        };
        apply(&mut doc, preset[0].styles.clone(), &options).unwrap();
        assert_eq!(
            style_names(&doc),
            ["Default", "Overlap", "Alt", "Flashback"]
        );
    }

    #[test]
    fn clean_after_removes_unused_styles() {
        let mut doc = doc_with_styles(&["Main", "Default", "Unused"], "Default");
        let preset = builtin_presets();
        let options = RestyleOptions {
            clean_after: true,
            ..RestyleOptions::default()
        };
        let stats = apply(&mut doc, preset[0].styles.clone(), &options).unwrap();
        let names = style_names(&doc);
        // Only the style used by the dialogue survives; everything that is
        // not referenced (including the old Main/Unused styles) is dropped.
        assert_eq!(names, ["Default"]);
        assert!(stats.clean.is_some());
        assert_eq!(stats.clean.unwrap().removed, 5);
        assert_eq!(stats.styles_after, 1);
    }

    #[test]
    fn resizes_when_play_res_y_is_not_1080() {
        let mut doc = doc_with_styles(&["Main"], "Main");
        if let crate::ass::document::SectionKind::Fields(lines) = &mut doc.sections[0].kind {
            lines[0] =
                crate::ass::document::FieldLine::Field("PlayResY".to_string(), "360".to_string());
        }
        let preset = builtin_presets();
        let options = RestyleOptions {
            clean_after: false,
            ..RestyleOptions::default()
        };
        let stats = apply(&mut doc, preset[0].styles.clone(), &options).unwrap();
        assert!(stats.resized);
        let default = doc
            .styles_section()
            .unwrap()
            .lines
            .iter()
            .find_map(|line| match line {
                StyleLine::Style(style) if style.name == "Default" => Some(style.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(default.fontsize, 25.0);
        assert_eq!(default.outline, 1.2);
        assert_eq!(default.shadow, 0.5);
        assert_eq!(default.margin_l, 60);
        assert_eq!(default.margin_v, 18);
    }
}
