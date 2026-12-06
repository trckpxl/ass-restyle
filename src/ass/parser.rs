//! ASS/SSA parser.
//!
//! The parser mirrors the reference implementation used by `muxtools`
//! (the `ass` Python package) with a few deliberate deviations that are
//! documented in `docs/compatibility.md`:
//!
//! * `;` comment lines and other unrecognized lines are preserved
//!   instead of being dropped;
//! * lines before the first section header are kept as a preamble;
//! * duplicate unknown sections are merged instead of overwriting;
//! * `&h` prefixed and trailing-`&` colors are accepted.

use crate::ass::document::{
    Document, EVENTS, EventLine, FieldLine, SCRIPT_INFO, STYLES_ASS, Section, SectionKind,
    StyleLine, canonical_section_name, default_event_format, default_style_format,
};
use crate::ass::event::{EventKind, event_from_parts};
use crate::ass::style::style_from_parts;
use crate::error::{Error, Result};

/// Parses an ASS/SSA document from a string.
///
/// A leading UTF-8 BOM is tolerated on input (it is never written back).
pub fn parse(source: &str) -> Result<Document> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut doc = Document::default();
    let mut current: Option<usize> = None;

    for (index, raw) in source.lines().enumerate() {
        let line_number = index + 1;
        let line = raw.trim_end();
        let trimmed = line.trim();

        if trimmed.is_empty() {
            continue;
        }

        if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() >= 2 {
            let name = trimmed[1..trimmed.len() - 1].trim();
            current = Some(append_section(&mut doc, name));
            continue;
        }

        let Some(section_index) = current else {
            // Content before the first section header.
            doc.preamble.push(line.to_string());
            continue;
        };

        let section = &mut doc.sections[section_index];
        match &mut section.kind {
            SectionKind::Fields(lines) => {
                if let Some((key, value)) =
                    split_kv(trimmed).filter(|(key, _)| !key.starts_with(';'))
                {
                    let value = normalize_info_field(&key, value);
                    // Field sections behave like a dictionary: a repeated
                    // key replaces the value in place (first position wins).
                    let existing = lines.iter().position(
                        |line| matches!(line, FieldLine::Field(existing, _) if *existing == key),
                    );
                    match existing {
                        Some(index) => {
                            if let FieldLine::Field(_, slot) = &mut lines[index] {
                                *slot = value;
                            }
                        }
                        None => lines.push(FieldLine::Field(key, value)),
                    }
                } else {
                    lines.push(FieldLine::Raw(line.to_string()));
                }
            }
            SectionKind::Styles { format, lines } => {
                if let Some(rest) = strip_prefix_ci(trimmed, "Format:") {
                    *format = canonicalize(parse_format(rest), true);
                    continue;
                }
                if let Some(rest) = strip_prefix_ci(trimmed, "Style:") {
                    let rest = rest.trim_start();
                    let order = effective_format(format, || default_style_format(STYLES_ASS));
                    let parts = split_parts(rest, order.len());
                    check_arity(line_number, parts.len(), order.len())?;
                    let style = style_from_parts(&parts, &order)
                        .map_err(|message| Error::parse(line_number, message))?;
                    lines.push(StyleLine::Style(style));
                } else {
                    lines.push(StyleLine::Raw(line.to_string()));
                }
            }
            SectionKind::Events { format, lines } => {
                if let Some(rest) = strip_prefix_ci(trimmed, "Format:") {
                    *format = canonicalize(parse_format(rest), false);
                    continue;
                }
                if let Some((kind, rest)) = split_event_line(trimmed) {
                    let order = effective_format(format, default_event_format);
                    let parts = split_parts(rest, order.len());
                    check_arity(line_number, parts.len(), order.len())?;
                    let event = event_from_parts(kind, &parts, &order)
                        .map_err(|message| Error::parse(line_number, message))?;
                    lines.push(EventLine::Event(event));
                } else {
                    lines.push(EventLine::Raw(line.to_string()));
                }
            }
            SectionKind::Lines { lines } => lines.push(line.to_string()),
        }
    }

    // The reference pre-creates the default sections and appends any that
    // the file did not contain.
    ensure_sections(&mut doc);

    Ok(doc)
}

/// Appends a section, merging duplicate unknown sections.
fn append_section(doc: &mut Document, name: &str) -> usize {
    if let Some(index) = doc
        .sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(name))
    {
        return index;
    }
    doc.sections.push(Section {
        name: canonical_section_name(name),
        kind: Document::kind_for(name),
    });
    doc.sections.len() - 1
}

/// Splits a `Key: Value` line at the first colon.
fn split_kv(line: &str) -> Option<(String, String)> {
    let index = line.find(':')?;
    let key = line[..index].trim();
    if key.is_empty() {
        return None;
    }
    Some((key.to_string(), line[index + 1..].trim().to_string()))
}

/// Normalizes the typed `[Script Info]` fields the reference parses
/// (`PlayResX`, `PlayResY`, `WrapStyle` are integers; everything else is
/// kept verbatim).
fn normalize_info_field(key: &str, value: String) -> String {
    match key {
        "PlayResX" | "PlayResY" | "WrapStyle" => crate::ass::style::parse_i64(&value).to_string(),
        _ => value,
    }
}

/// Rejects lines whose comma arity does not match the field order, like
/// the reference parser.
fn check_arity(line: usize, actual: usize, expected: usize) -> Result<()> {
    if actual != expected {
        return Err(Error::parse(
            line,
            format!(
                "arity of line does not match arity of field order (expected {expected} fields, found {actual})"
            ),
        ));
    }
    Ok(())
}

/// Rewrites known `Format` fields to their canonical casing, mirroring
/// muxtools' style definition fix.
fn canonicalize(mut fields: Vec<String>, styles: bool) -> Vec<String> {
    let known: &[&str] = if styles {
        &crate::ass::style::STYLE_FIELDS
    } else {
        &crate::ass::event::EVENT_FIELDS
    };
    for field in fields.iter_mut() {
        if let Some(canonical) = known.iter().find(|k| k.eq_ignore_ascii_case(field)) {
            *field = (*canonical).to_string();
        }
    }
    fields
}

/// Parses a `Format:` field list.
fn parse_format(rest: &str) -> Vec<String> {
    let fields: Vec<String> = rest.split(',').map(|f| f.trim().to_string()).collect();
    if fields.iter().all(|f| f.is_empty()) {
        Vec::new()
    } else {
        fields
    }
}

/// Returns the active field order, falling back to the section default.
fn effective_format<F>(format: &[String], default: F) -> Vec<String>
where
    F: FnOnce() -> Vec<String>,
{
    if format.is_empty() {
        default()
    } else {
        format.to_vec()
    }
}

/// Splits a value line into at most `count` parts; the last part keeps
/// any remaining commas (dialogue text may contain them).
fn split_parts(rest: &str, count: usize) -> Vec<&str> {
    let count = count.max(1);
    rest.splitn(count, ',').collect()
}

/// Splits `Dialogue: ...` into its kind and payload.
fn split_event_line(line: &str) -> Option<(EventKind, &str)> {
    let index = line.find(':')?;
    let kind = EventKind::from_name(&line[..index])?;
    Some((kind, line[index + 1..].trim()))
}

/// Case-insensitive ASCII prefix strip.
fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

/// Ensures the canonical sections exist, appending missing ones in the
/// canonical order (Script Info, V4+ Styles, Events).
pub fn ensure_sections(doc: &mut Document) {
    for name in [SCRIPT_INFO, STYLES_ASS, EVENTS] {
        if !doc
            .sections
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(name))
        {
            doc.sections.push(Section {
                name: name.to_string(),
                kind: Document::kind_for(name),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ass::document::StyleLine;
    use crate::ass::event::TimeCode;

    const SAMPLE: &str = "\
[Script Info]
; Script generated by Aegisub
Title: Sample
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,20,20,20,1
Style: Signs,Arial,60,&H0000E6FF,&H00FFFFFF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,3,1,8,25,25,25,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,Hello, world: with commas
Comment: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,A comment
";

    #[test]
    fn parses_sections_in_order() {
        let doc = parse(SAMPLE).unwrap();
        let names: Vec<&str> = doc.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Script Info", "V4+ Styles", "Events"]);
    }

    #[test]
    fn parses_script_info_with_comments_preserved() {
        let doc = parse(SAMPLE).unwrap();
        let info = doc.info().unwrap();
        assert_eq!(info.len(), 5);
        assert!(matches!(&info[0], FieldLine::Raw(r) if r.starts_with(';')));
        assert_eq!(doc.info_value("Title"), Some("Sample"));
        assert_eq!(doc.info_value("PlayResY"), Some("1080"));
        assert_eq!(doc.play_res_y(), 1080);
    }

    #[test]
    fn parses_styles() {
        let doc = parse(SAMPLE).unwrap();
        let section = doc.styles_section().unwrap();
        let styles: Vec<&crate::ass::style::Style> = section
            .lines
            .iter()
            .filter_map(|l| match l {
                StyleLine::Style(s) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(styles.len(), 2);
        assert_eq!(styles[0].name, "Default");
        assert_eq!(styles[0].fontsize, 48.0);
        assert!(styles[1].bold);
        assert_eq!(styles[1].alignment, 8);
        assert_eq!(styles[1].margin_l, 25);
        assert_eq!(styles[1].outline, 3.0);
        assert_eq!(styles[1].primary_color.to_ass(), "&H0000E6FF");
    }

    #[test]
    fn event_text_keeps_commas_and_colons() {
        let doc = parse(SAMPLE).unwrap();
        let events = doc.events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].text, "Hello, world: with commas");
        assert_eq!(events[0].kind, EventKind::Dialogue);
        assert_eq!(events[0].start, TimeCode(100));
        assert_eq!(events[0].end, TimeCode(350));
        assert_eq!(events[1].kind, EventKind::Comment);
        assert_eq!(events[1].text, "A comment");
    }

    #[test]
    fn parses_crlf_and_bom() {
        let source = "\u{feff}[Script Info]\r\nTitle: X\r\n\r\n";
        let doc = parse(source).unwrap();
        assert_eq!(doc.info_value("Title"), Some("X"));
    }

    #[test]
    fn tolerates_missing_format_lines() {
        // A legacy `[V4 Styles]` section without a Format line is parsed
        // with the 16-field SSA order (the reference would reject it).
        let source = "[V4 Styles]\nStyle: Default,Arial,20,&H00FFFFFF,&H0000FF00,&H00000000,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nDialogue: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,Hi\n";
        let doc = parse(source).unwrap();
        let section = doc.section("V4 Styles").unwrap();
        let style = match &section.kind {
            SectionKind::Styles { lines, .. } => match &lines[0] {
                StyleLine::Style(s) => s,
                _ => panic!("expected style"),
            },
            _ => panic!("expected styles section"),
        };
        assert_eq!(style.name, "Default");
        assert_eq!(style.fontname, "Arial");
        assert_eq!(style.fontsize, 20.0);
        assert_eq!(style.back_color.to_ass(), "&H00000000");
        assert_eq!(style.alignment, 2);
        let events = doc.events();
        assert_eq!(events[0].text, "Hi");
    }

    #[test]
    fn rejects_lines_with_wrong_arity() {
        let source = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:00.00,0:00:01.00,Default\n";
        let err = parse(source).unwrap_err();
        assert!(matches!(err, Error::Parse { line: 3, .. }));
    }

    #[test]
    fn appends_missing_default_sections() {
        let doc = parse("[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n").unwrap();
        let names: Vec<&str> = doc.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Events", "Script Info", "V4+ Styles"]);
    }

    #[test]
    fn repeated_info_keys_replace_in_place() {
        let source = "[Script Info]\nTitle: One\nTitle: Two\nPlayResY: 720\n";
        let doc = parse(source).unwrap();
        assert_eq!(doc.info_value("Title"), Some("Two"));
        let info = doc.info().unwrap();
        assert_eq!(info.len(), 2);
    }

    #[test]
    fn keeps_unknown_sections_and_preamble() {
        let source = "; preamble comment\n[Fonts]\nfont: file.bin\n; inner comment\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
        let doc = parse(source).unwrap();
        assert_eq!(doc.preamble, ["; preamble comment"]);
        let fonts = doc.section("Fonts").unwrap();
        match &fonts.kind {
            SectionKind::Lines { lines } => {
                assert_eq!(lines, &["font: file.bin", "; inner comment"]);
            }
            _ => panic!("expected raw lines"),
        }
    }

    #[test]
    fn merges_duplicate_unknown_sections() {
        let source = "[Foo]\na: 1\n[Foo]\nb: 2\n";
        let doc = parse(source).unwrap();
        assert_eq!(doc.sections.iter().filter(|s| s.name == "Foo").count(), 1);
    }

    #[test]
    fn rejects_invalid_timestamps() {
        let source = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,bad,0:00:01.00,Default,,0,0,0,,Hi\n";
        let err = parse(source).unwrap_err();
        assert!(matches!(err, Error::Parse { line: 3, .. }));
    }
}
