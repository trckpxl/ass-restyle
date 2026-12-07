//! ASS/SSA serializer.
//!
//! Output is always UTF-8 without BOM and with Unix line endings, on
//! every platform. Sections are separated by exactly one blank line and
//! the file ends with a single newline.

use crate::ass::document::{Document, EventLine, FieldLine, SectionKind, StyleLine};

/// Serializes a document to a string.
///
/// The result uses `\n` exclusively and never contains a BOM.
pub fn to_string(doc: &Document) -> String {
    let mut blocks: Vec<String> = Vec::new();

    if !doc.preamble.is_empty() {
        let mut block = String::new();
        for line in &doc.preamble {
            block.push_str(line);
            block.push('\n');
        }
        blocks.push(block);
    }

    for section in &doc.sections {
        let mut block = String::new();
        block.push('[');
        block.push_str(&section.name);
        block.push_str("]\n");

        match &section.kind {
            SectionKind::Fields(lines) => {
                for line in lines {
                    match line {
                        FieldLine::Field(key, value) => {
                            block.push_str(key);
                            block.push_str(": ");
                            block.push_str(value);
                        }
                        FieldLine::Raw(raw) => block.push_str(raw),
                    }
                    block.push('\n');
                }
            }
            SectionKind::Styles { format, lines } => {
                write_format(&mut block, format);
                for line in lines {
                    match line {
                        StyleLine::Style(style) => {
                            block.push_str("Style: ");
                            block.push_str(&style.to_line(format));
                        }
                        StyleLine::Raw(raw) => block.push_str(raw),
                    }
                    block.push('\n');
                }
            }
            SectionKind::Events { format, lines } => {
                write_format(&mut block, format);
                for line in lines {
                    match line {
                        EventLine::Event(event) => {
                            block.push_str(event.kind.as_str());
                            block.push_str(": ");
                            block.push_str(&event.to_line(format));
                        }
                        EventLine::Raw(raw) => block.push_str(raw),
                    }
                    block.push('\n');
                }
            }
            SectionKind::Lines { lines } => {
                for line in lines {
                    block.push_str(line);
                    block.push('\n');
                }
            }
        }

        blocks.push(block);
    }

    // Exactly one blank line between sections, single trailing newline.
    blocks.join("\n")
}

fn write_format(block: &mut String, format: &[String]) {
    if format.is_empty() {
        return;
    }
    block.push_str("Format: ");
    block.push_str(&format.join(", "));
    block.push('\n');
}

/// Writes a document to a file with UTF-8 encoding, no BOM and LF.
///
/// The bytes first land in a hidden temporary file next to the target
/// and are renamed into place, so an interrupted write can never leave a
/// half-written subtitle file behind. The temporary file is removed
/// when anything goes wrong.
pub fn write_file(doc: &Document, path: &std::path::Path) -> crate::error::Result<()> {
    let contents = to_string(doc);
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));

    let mut name = std::ffi::OsString::from(".");
    name.push(
        path.file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("output")),
    );
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = parent.join(name);

    let result = (|| {
        std::fs::write(&temporary, &contents).map_err(|source| crate::error::Error::Write {
            path: temporary.clone(),
            source,
        })?;
        std::fs::rename(&temporary, path).map_err(|source| crate::error::Error::Write {
            path: path.to_path_buf(),
            source,
        })
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ass::parser::parse;

    #[test]
    fn separates_sections_with_one_blank_line() {
        let doc = parse("[Script Info]\nTitle: X\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n").unwrap();
        let out = to_string(&doc);
        assert_eq!(
            out,
            "[Script Info]\nTitle: X\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n"
        );
        assert!(out.ends_with('\n'));
        assert!(!out.ends_with("\n\n"));
        assert!(!out.contains('\r'));
    }

    #[test]
    fn roundtrips_event_text_with_commas() {
        let source = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hi, there: ok\n";
        let doc = parse(source).unwrap();
        let out = to_string(&doc);
        assert!(out.contains("Hi, there: ok"));
        let doc2 = parse(&out).unwrap();
        assert_eq!(doc.events()[0].text, doc2.events()[0].text);
    }

    #[test]
    fn roundtrips_styles() {
        let source = "[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,-1,0,0,0,100,100,0,0,1,3.6,1.5,2,60,60,18,1\n";
        let doc = parse(source).unwrap();
        let out = to_string(&doc);
        assert!(out.contains(
            "Style: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,-1,0,0,0,100,100,0,0,1,3.6,1.5,2,60,60,18,1"
        ));
        let doc2 = parse(&out).unwrap();
        assert_eq!(
            doc.styles_section().unwrap().lines,
            doc2.styles_section().unwrap().lines
        );
    }

    #[test]
    fn preserves_raw_lines_and_preamble() {
        let source = "; preamble\n[Foo]\nbar\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n; a comment\n";
        let doc = parse(source).unwrap();
        let out = to_string(&doc);
        assert!(out.starts_with("; preamble\n\n[Foo]\n"));
        assert!(out.contains("; a comment\n"));
        assert!(!out.contains("\n\n\n"));
    }
}
