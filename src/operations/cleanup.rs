//! `clean_styles`: removes style definitions that are no longer used.

use crate::ass::document::{Document, StyleLine};
use crate::ass::event::EventKind;
use std::collections::HashSet;

/// Result of a `clean_styles` run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CleanStats {
    /// Style definitions that were removed.
    pub removed: usize,
    /// Style definitions that were kept.
    pub kept: usize,
}

/// Collects the style names used by the document (port of the
/// reference's `clean_styles`).
///
/// * every `Dialogue` event contributes its `Style` field;
/// * the last `\r` of every override block contributes its target name
///   (a name ends at a backslash or parenthesis, trailing spaces and
///   tabs are ignored, exactly like the reference);
/// * matching is case-sensitive, exactly like the reference.
pub fn used_style_names(doc: &Document) -> HashSet<String> {
    let mut used = HashSet::new();
    for event in doc.events() {
        if event.kind != EventKind::Dialogue {
            continue;
        }
        used.insert(event.style.clone());
        for block in override_blocks(&event.text) {
            if let Some(name) = last_reset_name(block) {
                used.insert(name);
            }
        }
    }
    used
}

/// Deletes unused styles from the `[V4+ Styles]` section.
pub fn clean_styles(doc: &mut Document) -> CleanStats {
    let used = used_style_names(doc);
    let mut stats = CleanStats::default();

    let section = doc.styles_section_mut();
    let mut kept_lines = Vec::with_capacity(section.lines.len());
    for line in std::mem::take(section.lines) {
        match line {
            StyleLine::Style(style) => {
                if used.contains(&style.name) {
                    stats.kept += 1;
                    kept_lines.push(StyleLine::Style(style));
                } else {
                    stats.removed += 1;
                }
            }
            raw => kept_lines.push(raw),
        }
    }
    *section.lines = kept_lines;
    stats
}

/// Extracts the contents of every `{...}` override block.
fn override_blocks(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut blocks = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'{' {
            match bytes[index + 1..].iter().position(|&b| b == b'}') {
                Some(relative) => {
                    let end = index + 1 + relative;
                    blocks.push(&text[index + 1..end]);
                    index = end + 1;
                }
                None => break,
            }
        } else {
            index += 1;
        }
    }
    blocks
}

/// Returns the target of the *last* `\r` in an override block, if any.
///
/// Mirrors `\\[ \t]*r([^\\()]*)`: the name ends at a backslash or a
/// parenthesis and trailing spaces/tabs are stripped. An empty last
/// reset (`{\rA\r}`) clears the result, just like the reference.
fn last_reset_name(block: &str) -> Option<String> {
    let bytes = block.as_bytes();
    let mut last: Option<(usize, usize)> = None;
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'\\' {
            let mut cursor = index + 1;
            while cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b'\t') {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b'r' {
                let mut end = cursor + 1;
                while end < bytes.len()
                    && bytes[end] != b'\\'
                    && bytes[end] != b'('
                    && bytes[end] != b')'
                {
                    end += 1;
                }
                last = Some((cursor + 1, end));
                index = end;
                continue;
            }
        }
        index += 1;
    }

    let (start, end) = last?;
    let name = block[start..end].trim_end_matches([' ', '\t']);
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ass::document::SectionKind;
    use crate::ass::event::Event;

    fn doc_with_styles_and_text(text: &str) -> Document {
        let mut doc = Document::default();
        doc.sections.push(crate::ass::document::Section {
            name: "V4+ Styles".to_string(),
            kind: SectionKind::Styles {
                format: crate::ass::document::default_style_format("V4+ Styles"),
                lines: ["Default", "A", "B", "Sign", "Sign (top)"]
                    .iter()
                    .map(|name| {
                        StyleLine::Style(crate::ass::style::Style {
                            name: (*name).to_string(),
                            ..crate::ass::style::Style::default()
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
                    style: "Default".to_string(),
                    text: text.to_string(),
                    ..Event::default()
                })],
            },
        });
        doc
    }

    fn kept_names(doc: &Document) -> HashSet<String> {
        let section = doc.styles_section().unwrap();
        section
            .lines
            .iter()
            .filter_map(|line| match line {
                StyleLine::Style(style) => Some(style.name.clone()),
                _ => None,
            })
            .collect()
    }

    /// The exact cases from `muxtools/tests/test_sub_restyling.py`.
    #[test]
    fn reset_cases_match_reference() {
        let cases: [(&str, &[&str]); 8] = [
            (r"{\i1\rA\b1}text", &["A"]),
            (r"{\rA\b1\rB}text", &["B"]),
            (r"{\rA\r}text", &[]),
            (r"{\rA}x{\rB}y", &["A", "B"]),
            (r"{\rA  }text", &["A"]),
            (r"{\rSign (top)}text", &["Sign"]),
            (r"{\t(\rA)}text", &["A"]),
            (r"C:\rB {\i1}text", &[]),
        ];
        for (text, expected) in cases {
            let mut doc = doc_with_styles_and_text(text);
            clean_styles(&mut doc);
            let mut names: Vec<String> = kept_names(&doc).into_iter().collect();
            names.sort();
            let mut expected: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
            expected.push("Default".to_string());
            expected.sort();
            assert_eq!(names, expected, "for text {text:?}");
        }
    }

    #[test]
    fn styles_without_events_are_all_removed() {
        let mut doc = doc_with_styles_and_text("hello");
        // Remove the event entirely.
        doc.sections.pop();
        let stats = clean_styles(&mut doc);
        assert_eq!(stats.removed, 5);
        assert_eq!(stats.kept, 0);
    }

    #[test]
    fn used_styles_are_kept() {
        let mut doc = doc_with_styles_and_text(r"{\rSign}hi");
        let stats = clean_styles(&mut doc);
        assert_eq!(stats.kept, 2); // Default (event style) + Sign (\r target)
        assert_eq!(stats.removed, 3);
    }

    #[test]
    fn comment_events_do_not_keep_styles_alive() {
        let mut doc = doc_with_styles_and_text("hi");
        if let SectionKind::Events { lines, .. } = &mut doc.sections[1].kind
            && let crate::ass::document::EventLine::Event(event) = &mut lines[0]
        {
            event.kind = EventKind::Comment;
        }
        let stats = clean_styles(&mut doc);
        assert_eq!(stats.kept, 0);
        assert_eq!(stats.removed, 5);
    }
}
