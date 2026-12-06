//! ASS/SSA event lines (Dialogue, Comment and friends).

use crate::ass::style::{parse_i64, parse_timestamp};

/// Canonical ASS event field names in default order.
pub const EVENT_FIELDS: [&str; 10] = [
    "Layer", "Start", "End", "Style", "Name", "MarginL", "MarginR", "MarginV", "Effect", "Text",
];

/// A timestamp stored with centisecond precision, like the reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeCode(pub u64);

impl TimeCode {
    /// Creates a timestamp from centiseconds.
    pub const fn new(centiseconds: u64) -> Self {
        TimeCode(centiseconds)
    }

    /// Serializes to `H:MM:SS.CC` (hours are not zero-padded).
    pub fn to_ass(self) -> String {
        let cs = self.0;
        let hours = cs / 360_000;
        let mins = (cs / 6_000) % 60;
        let secs = (cs / 100) % 60;
        let centis = cs % 100;
        format!("{hours}:{mins:02}:{secs:02}.{centis:02}")
    }
}

impl std::fmt::Display for TimeCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_ass())
    }
}

/// The type of an event line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Dialogue,
    Comment,
    Picture,
    Sound,
    Movie,
    Command,
}

impl EventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EventKind::Dialogue => "Dialogue",
            EventKind::Comment => "Comment",
            EventKind::Picture => "Picture",
            EventKind::Sound => "Sound",
            EventKind::Movie => "Movie",
            EventKind::Command => "Command",
        }
    }

    /// Parses the type name of an event line, case-insensitively.
    pub fn from_name(name: &str) -> Option<EventKind> {
        if name.eq_ignore_ascii_case("dialogue") {
            Some(EventKind::Dialogue)
        } else if name.eq_ignore_ascii_case("comment") {
            Some(EventKind::Comment)
        } else if name.eq_ignore_ascii_case("picture") {
            Some(EventKind::Picture)
        } else if name.eq_ignore_ascii_case("sound") {
            Some(EventKind::Sound)
        } else if name.eq_ignore_ascii_case("movie") {
            Some(EventKind::Movie)
        } else if name.eq_ignore_ascii_case("command") {
            Some(EventKind::Command)
        } else {
            None
        }
    }
}

/// A single event line.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub kind: EventKind,
    pub layer: i64,
    pub start: TimeCode,
    pub end: TimeCode,
    pub style: String,
    pub name: String,
    pub margin_l: i64,
    pub margin_r: i64,
    pub margin_v: i64,
    pub effect: String,
    pub text: String,
    /// `Format` fields outside the known set, kept verbatim.
    pub extras: Vec<(String, String)>,
}

impl Default for Event {
    fn default() -> Self {
        Event {
            kind: EventKind::Dialogue,
            layer: 0,
            start: TimeCode(0),
            end: TimeCode(0),
            style: "Default".to_string(),
            name: String::new(),
            margin_l: 0,
            margin_r: 0,
            margin_v: 0,
            effect: String::new(),
            text: String::new(),
            extras: Vec::new(),
        }
    }
}

impl Event {
    /// Returns the serialized value for a `Format` field name.
    pub fn field_value(&self, field: &str) -> Option<String> {
        let value = match field {
            f if f.eq_ignore_ascii_case("Layer") => self.layer.to_string(),
            f if f.eq_ignore_ascii_case("Start") => self.start.to_ass(),
            f if f.eq_ignore_ascii_case("End") => self.end.to_ass(),
            f if f.eq_ignore_ascii_case("Style") => self.style.clone(),
            f if f.eq_ignore_ascii_case("Name") => self.name.clone(),
            f if f.eq_ignore_ascii_case("MarginL") => self.margin_l.to_string(),
            f if f.eq_ignore_ascii_case("MarginR") => self.margin_r.to_string(),
            f if f.eq_ignore_ascii_case("MarginV") => self.margin_v.to_string(),
            f if f.eq_ignore_ascii_case("Effect") => self.effect.clone(),
            f if f.eq_ignore_ascii_case("Text") => self.text.clone(),
            _ => {
                return self
                    .extras
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(field))
                    .map(|(_, value)| value.clone());
            }
        };
        Some(value)
    }

    /// Sets a known field from its string representation.
    ///
    /// Returns `Ok(false)` when the field is not a known event property.
    pub fn set_field(&mut self, field: &str, value: &str) -> Result<bool, String> {
        match field {
            f if f.eq_ignore_ascii_case("Layer") => self.layer = parse_i64(value),
            f if f.eq_ignore_ascii_case("Start") => self.start = parse_timestamp(value)?,
            f if f.eq_ignore_ascii_case("End") => self.end = parse_timestamp(value)?,
            f if f.eq_ignore_ascii_case("Style") => self.style = value.to_string(),
            f if f.eq_ignore_ascii_case("Name") => self.name = value.to_string(),
            f if f.eq_ignore_ascii_case("MarginL") => self.margin_l = parse_i64(value),
            f if f.eq_ignore_ascii_case("MarginR") => self.margin_r = parse_i64(value),
            f if f.eq_ignore_ascii_case("MarginV") => self.margin_v = parse_i64(value),
            f if f.eq_ignore_ascii_case("Effect") => self.effect = value.to_string(),
            f if f.eq_ignore_ascii_case("Text") => self.text = value.to_string(),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Serializes the event as `f1,f2,...` for the given field order.
    pub fn to_line(&self, field_order: &[String]) -> String {
        let mut parts = Vec::with_capacity(field_order.len());
        for field in field_order {
            parts.push(self.field_value(field).unwrap_or_default());
        }
        parts.join(",")
    }
}

/// Builds an `Event` from comma-separated values and a field order.
///
/// The text field receives all remaining commas (the split is already
/// bounded by the caller), so commas inside dialogue are preserved.
pub fn event_from_parts(
    kind: EventKind,
    parts: &[&str],
    field_order: &[String],
) -> Result<Event, String> {
    let mut event = Event {
        kind,
        ..Event::default()
    };
    for (field, value) in field_order.iter().zip(parts.iter()) {
        if !event.set_field(field, value)? {
            event
                .extras
                .retain(|(name, _)| !name.eq_ignore_ascii_case(field));
            event.extras.push((field.clone(), (*value).to_string()));
        }
    }
    Ok(event)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_roundtrip() {
        assert_eq!(TimeCode(0).to_ass(), "0:00:00.00");
        assert_eq!(TimeCode(340).to_ass(), "0:00:03.40");
        assert_eq!(TimeCode(3_661_234).to_ass(), "10:10:12.34");
        assert_eq!(
            parse_timestamp("101:42:03.34").unwrap(),
            TimeCode(36_612_334)
        );
        assert_eq!(parse_timestamp("0:06:32.95").unwrap(), TimeCode(39_295));
        assert_eq!(TimeCode(36_612_334).to_ass(), "101:42:03.34");
    }

    #[test]
    fn timestamp_fraction_is_centiseconds() {
        // The reference parses the fractional digits as whole centiseconds:
        // `int("567") * 1e-2` seconds are added to the whole seconds, so a
        // three-digit fraction ends up as 5.67 seconds (a quirk of the
        // reference implementation that this port reproduces).
        assert_eq!(parse_timestamp("0:00:01.5").unwrap(), TimeCode(105));
        assert_eq!(parse_timestamp("0:00:01.567").unwrap(), TimeCode(667));
        assert_eq!(parse_timestamp("0:00:01.56").unwrap(), TimeCode(156));
        assert_eq!(parse_timestamp("0:00:01").unwrap(), TimeCode(100));
    }

    #[test]
    fn timestamp_rejects_garbage() {
        assert!(parse_timestamp("nonsense").is_err());
        assert!(parse_timestamp("0:00:xx.00").is_err());
        assert!(parse_timestamp("00:00:00:12").is_err());
    }
}
