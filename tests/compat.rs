//! Compatibility regression tests mirroring
//! `muxtools/tests/test_sub_restyling.py`.
//!
//! The reference test compares style names and event text/style of the
//! processed input against the stored output fixture (byte equality is
//! not used because the fixtures carry a BOM, CRLF line endings and
//! `;` comments that this port preserves differently).

use restyle::ass::document::{SectionKind, StyleLine};
use restyle::ass::event::EventKind;
use restyle::ass::parse;
use restyle::config::loader::find_preset;
use restyle::config::schema::RestyleConfig;
use restyle::operations::{cleanup, restyle as restyle_op, unfuck};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("fixture must exist")
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Style names in document order (as `doc.styles` does in the reference).
fn style_names(doc: &restyle::ass::document::Document) -> Vec<String> {
    doc.styles_section()
        .map(|section| {
            section
                .lines
                .iter()
                .filter_map(|line| match line {
                    StyleLine::Style(style) => Some(style.name.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `(style, text)` of every event in document order.
fn event_styles_and_text(doc: &restyle::ass::document::Document) -> Vec<(String, String)> {
    doc.events()
        .iter()
        .map(|event| (event.style.clone(), event.text.clone()))
        .collect()
}

fn dialogue_count(doc: &restyle::ass::document::Document) -> usize {
    doc.events()
        .iter()
        .filter(|event| event.kind == EventKind::Dialogue)
        .count()
}

/// The reference's `SubFile(path)` + muxtools' unfuck routine followed
/// by `restyle(GJM_GANDHI_PRESET)` with the default configuration.
fn unfuck_and_restyle(input: &str) -> restyle::ass::document::Document {
    let mut doc = parse(strip_bom(input)).expect("input fixture must parse");
    let config = RestyleConfig::default();

    unfuck::apply(&mut doc, &config.general, &config.unfuck);

    let options = restyle_op::RestyleOptions {
        clean_after: config.restyle.clean_after,
        delete_existing: config.restyle.delete_existing,
        adjust_styles: config.restyle.adjust_styles,
    };
    let gandhi = find_preset(&restyle::presets::builtin_presets(), "gandhi")
        .expect("gandhi preset")
        .clone();
    restyle_op::apply(&mut doc, gandhi.styles, &options).expect("restyle");

    doc
}

#[test]
fn vigilantes_unfuck_and_restyle_matches_fixture() {
    let actual_doc = unfuck_and_restyle(&fixture("vigilantes_in.ass"));
    let expected_doc = parse(strip_bom(&fixture("vigilantes_out.ass"))).expect("output parses");

    let actual_styles = style_names(&actual_doc);
    let expected_styles = style_names(&expected_doc);
    assert_eq!(
        actual_styles, expected_styles,
        "style names must match in order"
    );

    let actual_events = event_styles_and_text(&actual_doc);
    let expected_events = event_styles_and_text(&expected_doc);
    assert_eq!(
        actual_events.len(),
        expected_events.len(),
        "event count must match"
    );
    for (index, (actual, expected)) in actual_events.iter().zip(&expected_events).enumerate() {
        assert_eq!(actual.1, expected.1, "text of event {index} must match");
        assert_eq!(actual.0, expected.0, "style of event {index} must match");
    }
}

#[test]
fn last_boss_ccc_unfuck_and_restyle_matches_fixture() {
    let actual_doc = unfuck_and_restyle(&fixture("lastboss_in.ass"));
    let expected_doc = parse(strip_bom(&fixture("lastboss_out.ass"))).expect("output parses");

    let actual_styles = style_names(&actual_doc);
    let expected_styles = style_names(&expected_doc);
    assert_eq!(
        actual_styles, expected_styles,
        "style names must match in order"
    );

    let actual_events = event_styles_and_text(&actual_doc);
    let expected_events = event_styles_and_text(&expected_doc);
    assert_eq!(
        actual_events.len(),
        expected_events.len(),
        "event count must match"
    );
    for (index, (actual, expected)) in actual_events.iter().zip(&expected_events).enumerate() {
        assert_eq!(actual.1, expected.1, "text of event {index} must match");
        assert_eq!(actual.0, expected.0, "style of event {index} must match");
    }
}

/// The unfuck operation orphans the converted positional styles;
/// cleaning after it must remove exactly the ones no event references
/// any more.
#[test]
fn clean_after_removes_styles_orphaned_by_unfuck() {
    let mut doc = parse(strip_bom(&fixture("vigilantes_in.ass"))).expect("parses");
    let before = style_names(&doc);
    let config = RestyleConfig::default();
    unfuck::apply(&mut doc, &config.general, &config.unfuck);
    let stats = cleanup::clean_styles(&mut doc);

    assert!(
        stats.removed > 0,
        "converted positional styles must be orphaned"
    );
    let after = style_names(&doc);
    // Every surviving style must be referenced by an event or a \r reset.
    let used = cleanup::used_style_names(&doc);
    for name in &after {
        assert!(used.contains(name), "kept style {name} must be used");
    }
    // Removal only ever shrinks the set, never adds.
    assert!(after.len() < before.len());
}

/// The fixtures must be readable and use the documented encoding.
#[test]
fn fixtures_are_utf8() {
    for name in [
        "vigilantes_in.ass",
        "vigilantes_out.ass",
        "lastboss_in.ass",
        "lastboss_out.ass",
    ] {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests")
                .join("fixtures")
                .join(name),
        )
        .unwrap();
        assert!(
            String::from_utf8(bytes.clone()).is_ok(),
            "{name} must be UTF-8"
        );
        // The reference fixtures start with a BOM; that is tolerated.
        assert!(
            bytes.starts_with(b"\xef\xbb\xbf") || bytes.is_ascii(),
            "{name}"
        );
    }
}

/// Round-tripping the fixtures through parse/write must preserve the
/// style names and every event's text/style (this is the invariant the
/// port promises for untouched files).
#[test]
fn fixture_roundtrip_preserves_semantics() {
    for name in [
        "vigilantes_in.ass",
        "vigilantes_out.ass",
        "lastboss_in.ass",
        "lastboss_out.ass",
    ] {
        let text = fixture(name);
        let doc = parse(strip_bom(&text)).expect("parses");
        let written = restyle::ass::writer::to_string(&doc);
        let reparsed = parse(&written).expect("reparses");

        assert_eq!(
            style_names(&doc),
            style_names(&reparsed),
            "{name}: style names survive a round-trip"
        );
        assert_eq!(
            event_styles_and_text(&doc),
            event_styles_and_text(&reparsed),
            "{name}: events survive a round-trip"
        );
        assert_eq!(
            dialogue_count(&doc),
            dialogue_count(&reparsed),
            "{name}: dialogue count survives a round-trip"
        );
    }
}

/// The written output must obey the strict output policy: UTF-8 without
/// BOM, Unix LF only, single trailing newline.
#[test]
fn writer_output_policy() {
    let text = fixture("vigilantes_in.ass");
    let doc = parse(strip_bom(&text)).unwrap();
    let written = restyle::ass::writer::to_string(&doc);

    assert!(!written.starts_with('\u{feff}'), "no BOM");
    assert!(!written.contains('\r'), "no CR");
    assert!(written.ends_with('\n'), "ends with a newline");
    assert!(!written.ends_with("\n\n"), "exactly one trailing newline");
    assert!(std::str::from_utf8(written.as_bytes()).is_ok());
}

/// Unknown sections and raw `;` lines must survive processing.
#[test]
fn preserves_comments_and_unknown_sections() {
    let input = "\
; a leading comment
[Script Info]
Title: test
; another comment
PlayResY: 1080

[My Custom Section]
Whatever: kept

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Main,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:01.00,0:00:02.00,Main,,0,0,0,,hello
; event comment
Comment: 0,0:00:03.00,0:00:04.00,Main,,0,0,0,,a comment
";
    let mut doc = parse(input).unwrap();
    let options = restyle_op::RestyleOptions {
        clean_after: false,
        ..restyle_op::RestyleOptions::default()
    };
    let preset = restyle::presets::builtin_presets();
    let gandhi = find_preset(&preset, "gandhi").unwrap();
    restyle_op::apply(&mut doc, gandhi.styles.clone(), &options).unwrap();

    let out = restyle::ass::writer::to_string(&doc);
    assert!(out.contains("; a leading comment"));
    assert!(out.contains("; another comment"));
    assert!(out.contains("; event comment"));
    assert!(out.contains("[My Custom Section]"));
    assert!(out.contains("Whatever: kept"));
    assert!(out.contains("hello"), "dialogue text untouched");
    assert!(out.contains("a comment"), "comment event untouched");

    // The Comment event must not be treated as a dialogue for cleaning.
    let comments = doc
        .events()
        .iter()
        .filter(|event| event.kind == EventKind::Comment)
        .count();
    assert_eq!(comments, 1);

    // The custom section kind is preserved.
    assert!(doc.sections.iter().any(|section| matches!(
        &section.kind,
        SectionKind::Fields(_) | SectionKind::Lines { .. }
    )));
}
