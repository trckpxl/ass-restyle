//! The in-memory representation of an ASS/SSA document.

use crate::ass::event::{EVENT_FIELDS, Event, EventKind};
use crate::ass::style::{SSA_STYLE_FIELDS, STYLE_FIELDS, Style};
use crate::error::{Error, Result};

/// A `key: value` line of a field section such as `[Script Info]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldLine {
    /// A `Key: Value` pair.
    Field(String, String),
    /// A preserved line without a `:` separator or a `;` comment.
    Raw(String),
}

/// One line of a style section.
#[derive(Debug, Clone, PartialEq)]
pub enum StyleLine {
    Style(Style),
    /// Preserved comment or unrecognized line.
    Raw(String),
}

/// One line of an events section.
#[derive(Debug, Clone, PartialEq)]
pub enum EventLine {
    Event(Event),
    /// Preserved comment or unrecognized line.
    Raw(String),
}

/// A section of a style file.
#[derive(Debug, Clone, PartialEq)]
pub enum SectionKind {
    /// Key/value section (`[Script Info]`, `[Aegisub Project Garbage]`).
    Fields(Vec<FieldLine>),
    /// Style section (`[V4+ Styles]`, `[V4 Styles]`).
    Styles {
        format: Vec<String>,
        lines: Vec<StyleLine>,
    },
    /// Events section (`[Events]`).
    Events {
        format: Vec<String>,
        lines: Vec<EventLine>,
    },
    /// Any other section, preserved line by line (`[Fonts]`, `[Graphics]`, ...).
    Lines { lines: Vec<String> },
}

/// A section with its (case-insensitively unique) name.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub name: String,
    pub kind: SectionKind,
}

impl Section {
    fn is_named(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }
}

/// A parsed ASS/SSA document.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    /// Lines that appear before the first section header.
    pub preamble: Vec<String>,
    pub sections: Vec<Section>,
}

/// Canonical section names recognized by kind.
pub const SCRIPT_INFO: &str = "Script Info";
pub const PROJECT_GARBAGE: &str = "Aegisub Project Garbage";
pub const STYLES_SSA: &str = "V4 Styles";
pub const STYLES_ASS: &str = "V4+ Styles";
pub const EVENTS: &str = "Events";

impl Document {
    /// The section kind that should be used for a section name.
    pub fn kind_for(name: &str) -> SectionKind {
        if name.eq_ignore_ascii_case(SCRIPT_INFO) || name.eq_ignore_ascii_case(PROJECT_GARBAGE) {
            SectionKind::Fields(Vec::new())
        } else if name.eq_ignore_ascii_case(STYLES_SSA) || name.eq_ignore_ascii_case(STYLES_ASS) {
            SectionKind::Styles {
                format: default_style_format(name),
                lines: Vec::new(),
            }
        } else if name.eq_ignore_ascii_case(EVENTS) {
            SectionKind::Events {
                format: default_event_format(),
                lines: Vec::new(),
            }
        } else {
            SectionKind::Lines { lines: Vec::new() }
        }
    }

    /// Returns an immutable section by (case-insensitive) name.
    pub fn section(&self, name: &str) -> Option<&Section> {
        self.sections.iter().find(|s| s.is_named(name))
    }

    /// Returns a mutable section by (case-insensitive) name.
    pub fn section_mut(&mut self, name: &str) -> Option<&mut Section> {
        self.sections.iter_mut().find(|s| s.is_named(name))
    }

    /// Returns the section, creating an empty one (in canonical form) if
    /// it does not exist yet.
    pub fn section_or_insert(&mut self, name: &str) -> &mut Section {
        if let Some(index) = self.sections.iter().position(|s| s.is_named(name)) {
            return &mut self.sections[index];
        }
        self.sections.push(Section {
            name: canonical_section_name(name),
            kind: Document::kind_for(name),
        });
        self.sections.last_mut().expect("just pushed")
    }

    /// The `[Script Info]` field lines.
    pub fn info(&self) -> Option<&Vec<FieldLine>> {
        match &self.section(SCRIPT_INFO)?.kind {
            SectionKind::Fields(lines) => Some(lines),
            _ => None,
        }
    }

    /// The `[Script Info]` field lines, creating the section if needed.
    pub fn info_mut(&mut self) -> &mut Vec<FieldLine> {
        let section = self.section_or_insert(SCRIPT_INFO);
        match &mut section.kind {
            SectionKind::Fields(lines) => lines,
            other => {
                // A malformed document reused the name with another kind;
                // start fresh to keep the section well-formed.
                *other = SectionKind::Fields(Vec::new());
                match other {
                    SectionKind::Fields(lines) => lines,
                    _ => unreachable!(),
                }
            }
        }
    }

    /// Looks up a `[Script Info]` value (last occurrence wins, like the
    /// reference's dictionary semantics).
    pub fn info_value(&self, key: &str) -> Option<&str> {
        let lines = self.info()?;
        let mut found = None;
        for line in lines {
            if let FieldLine::Field(k, v) = line
                && k == key
            {
                found = Some(v.as_str());
            }
        }
        found
    }

    /// The style section used by all operations: `[V4+ Styles]`.
    pub fn styles_section(&self) -> Option<StylesSectionRef<'_>> {
        let section = self.section(STYLES_ASS)?;
        match &section.kind {
            SectionKind::Styles { format, lines } => Some(StylesSectionRef { format, lines }),
            _ => None,
        }
    }

    /// The style section used by all operations, creating it if needed.
    pub fn styles_section_mut(&mut self) -> StylesSectionOwn<'_> {
        let section = self.section_or_insert(STYLES_ASS);
        if !matches!(section.kind, SectionKind::Styles { .. }) {
            section.kind = Document::kind_for(STYLES_ASS);
        }
        match &mut section.kind {
            SectionKind::Styles { format, lines } => StylesSectionOwn { format, lines },
            _ => unreachable!(),
        }
    }

    /// Mutable access to all events across `[Events]` sections.
    pub fn events_mut(&mut self) -> Vec<&mut Event> {
        let mut events = Vec::new();
        for section in &mut self.sections {
            if let SectionKind::Events { lines, .. } = &mut section.kind {
                for line in lines {
                    if let EventLine::Event(event) = line {
                        events.push(event);
                    }
                }
            }
        }
        events
    }

    /// Immutable access to all events across `[Events]` sections.
    pub fn events(&self) -> Vec<&Event> {
        let mut events = Vec::new();
        for section in &self.sections {
            if let SectionKind::Events { lines, .. } = &section.kind {
                for line in lines {
                    if let EventLine::Event(event) = line {
                        events.push(event);
                    }
                }
            }
        }
        events
    }

    /// The event lines (events plus preserved raw lines), mutable.
    pub fn event_lines_mut(&mut self) -> Vec<&mut EventLine> {
        let mut lines = Vec::new();
        for section in &mut self.sections {
            if let SectionKind::Events {
                lines: section_lines,
                ..
            } = &mut section.kind
            {
                lines.extend(section_lines.iter_mut());
            }
        }
        lines
    }

    /// Reads `PlayResY` from `[Script Info]`.
    ///
    /// Missing, non-numeric or non-positive values resolve to 360, the
    /// same fallback the reference uses when the header is absent.
    pub fn play_res_y(&self) -> i64 {
        match self.info_value("PlayResY") {
            Some(raw) => {
                let parsed = crate::ass::style::parse_i64(raw);
                if parsed > 0 { parsed } else { 360 }
            }
            None => 360,
        }
    }

    /// Returns the number of lines of each section kind, for `info`.
    pub fn stats(&self) -> DocStats {
        let mut stats = DocStats {
            sections: self.sections.len(),
            ..DocStats::default()
        };
        for section in &self.sections {
            match &section.kind {
                SectionKind::Fields(lines) => stats.field_lines += lines.len(),
                SectionKind::Styles { lines, .. } => {
                    stats.styles += lines
                        .iter()
                        .filter(|l| matches!(l, StyleLine::Style(_)))
                        .count();
                }
                SectionKind::Events { lines, .. } => {
                    for line in lines {
                        if let EventLine::Event(event) = line {
                            stats.events += 1;
                            match event.kind {
                                EventKind::Dialogue => stats.dialogues += 1,
                                EventKind::Comment => stats.comments += 1,
                                _ => stats.other_events += 1,
                            }
                        }
                    }
                }
                SectionKind::Lines { lines } => stats.raw_lines += lines.len(),
            }
        }
        stats
    }
}

/// Counters produced by [`Document::stats`].
#[derive(Debug, Default, Clone, Copy)]
pub struct DocStats {
    pub sections: usize,
    pub styles: usize,
    pub events: usize,
    pub dialogues: usize,
    pub comments: usize,
    pub other_events: usize,
    pub field_lines: usize,
    pub raw_lines: usize,
}

/// Borrowed view of the `[V4+ Styles]` section contents.
pub struct StylesSectionRef<'a> {
    pub format: &'a [String],
    pub lines: &'a [StyleLine],
}

/// Mutable view of the `[V4+ Styles]` section contents.
pub struct StylesSectionOwn<'a> {
    pub format: &'a mut Vec<String>,
    pub lines: &'a mut Vec<StyleLine>,
}

/// The default `Format` line for a styles section.
pub fn default_style_format(section_name: &str) -> Vec<String> {
    if section_name.eq_ignore_ascii_case(STYLES_SSA) {
        SSA_STYLE_FIELDS.iter().map(|s| s.to_string()).collect()
    } else {
        STYLE_FIELDS.iter().map(|s| s.to_string()).collect()
    }
}

/// The default `Format` line for the events section.
pub fn default_event_format() -> Vec<String> {
    EVENT_FIELDS.iter().map(|s| s.to_string()).collect()
}

/// Canonical capitalization for well-known section names.
pub fn canonical_section_name(name: &str) -> String {
    if name.eq_ignore_ascii_case(SCRIPT_INFO) {
        SCRIPT_INFO.to_string()
    } else if name.eq_ignore_ascii_case(PROJECT_GARBAGE) {
        PROJECT_GARBAGE.to_string()
    } else if name.eq_ignore_ascii_case(STYLES_SSA) {
        STYLES_SSA.to_string()
    } else if name.eq_ignore_ascii_case(STYLES_ASS) {
        STYLES_ASS.to_string()
    } else if name.eq_ignore_ascii_case(EVENTS) {
        EVENTS.to_string()
    } else {
        name.to_string()
    }
}

/// Validates that a parsed document contains the sections the
/// operations rely on; called after parsing.
pub fn sanity_check(doc: &Document) -> Result<()> {
    if doc.sections.is_empty() {
        return Err(Error::msg("the document contains no sections"));
    }
    Ok(())
}
