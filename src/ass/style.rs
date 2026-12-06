//! ASS/SSA style definitions.

use crate::ass::color::Color;
use crate::ass::event::TimeCode;
use crate::ass::fmt::fmt_g;

/// Canonical ASS style field names in default order.
pub const STYLE_FIELDS: [&str; 23] = [
    "Name",
    "Fontname",
    "Fontsize",
    "PrimaryColour",
    "SecondaryColour",
    "OutlineColour",
    "BackColour",
    "Bold",
    "Italic",
    "Underline",
    "StrikeOut",
    "ScaleX",
    "ScaleY",
    "Spacing",
    "Angle",
    "BorderStyle",
    "Outline",
    "Shadow",
    "Alignment",
    "MarginL",
    "MarginR",
    "MarginV",
    "Encoding",
];

/// Legacy SSA (`[V4 Styles]`) field order used when no `Format` line exists.
pub const SSA_STYLE_FIELDS: [&str; 16] = [
    "Name",
    "Fontname",
    "Fontsize",
    "PrimaryColour",
    "SecondaryColour",
    "BackColour",
    "Bold",
    "Italic",
    "BorderStyle",
    "Outline",
    "Shadow",
    "Alignment",
    "MarginL",
    "MarginR",
    "MarginV",
    "Encoding",
];

/// A single style line.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub name: String,
    pub fontname: String,
    pub fontsize: f64,
    pub primary_color: Color,
    pub secondary_color: Color,
    pub outline_color: Color,
    pub back_color: Color,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike_out: bool,
    pub scale_x: f64,
    pub scale_y: f64,
    pub spacing: f64,
    pub angle: f64,
    pub border_style: i64,
    pub outline: f64,
    pub shadow: f64,
    pub alignment: i64,
    pub margin_l: i64,
    pub margin_r: i64,
    pub margin_v: i64,
    pub encoding: i64,
    /// `Format` fields outside the known set, kept verbatim.
    pub extras: Vec<(String, String)>,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            name: "Default".to_string(),
            fontname: "Arial".to_string(),
            fontsize: 20.0,
            primary_color: Color::new(0xFF, 0xFF, 0xFF, 0x00),
            secondary_color: Color::new(0xFF, 0x00, 0x00, 0x00),
            outline_color: Color::new(0x00, 0x00, 0x00, 0x00),
            back_color: Color::new(0x00, 0x00, 0x00, 0x00),
            bold: false,
            italic: false,
            underline: false,
            strike_out: false,
            scale_x: 100.0,
            scale_y: 100.0,
            spacing: 0.0,
            angle: 0.0,
            border_style: 1,
            outline: 2.0,
            shadow: 2.0,
            alignment: 2,
            margin_l: 10,
            margin_r: 10,
            margin_v: 10,
            encoding: 1,
            extras: Vec::new(),
        }
    }
}

impl Style {
    /// Returns the serialized value for a `Format` field name.
    ///
    /// Known fields are matched case-insensitively; unknown fields are
    /// looked up in `extras`. Returns `None` when the style does not
    /// carry the field at all.
    pub fn field_value(&self, field: &str) -> Option<String> {
        if let Some(value) = self.known_field_value(field) {
            return Some(value);
        }
        self.extras
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(field))
            .map(|(_, value)| value.clone())
    }

    fn known_field_value(&self, field: &str) -> Option<String> {
        let value = match field {
            f if f.eq_ignore_ascii_case("Name") => self.name.clone(),
            f if f.eq_ignore_ascii_case("Fontname") => self.fontname.clone(),
            f if f.eq_ignore_ascii_case("Fontsize") => fmt_g(self.fontsize),
            f if f.eq_ignore_ascii_case("PrimaryColour") => self.primary_color.to_ass(),
            f if f.eq_ignore_ascii_case("SecondaryColour") => self.secondary_color.to_ass(),
            f if f.eq_ignore_ascii_case("OutlineColour") => self.outline_color.to_ass(),
            f if f.eq_ignore_ascii_case("BackColour") => self.back_color.to_ass(),
            f if f.eq_ignore_ascii_case("Bold") => dump_bool(self.bold),
            f if f.eq_ignore_ascii_case("Italic") => dump_bool(self.italic),
            f if f.eq_ignore_ascii_case("Underline") => dump_bool(self.underline),
            f if f.eq_ignore_ascii_case("StrikeOut") => dump_bool(self.strike_out),
            f if f.eq_ignore_ascii_case("ScaleX") => fmt_g(self.scale_x),
            f if f.eq_ignore_ascii_case("ScaleY") => fmt_g(self.scale_y),
            f if f.eq_ignore_ascii_case("Spacing") => fmt_g(self.spacing),
            f if f.eq_ignore_ascii_case("Angle") => fmt_g(self.angle),
            f if f.eq_ignore_ascii_case("BorderStyle") => self.border_style.to_string(),
            f if f.eq_ignore_ascii_case("Outline") => fmt_g(self.outline),
            f if f.eq_ignore_ascii_case("Shadow") => fmt_g(self.shadow),
            f if f.eq_ignore_ascii_case("Alignment") => self.alignment.to_string(),
            f if f.eq_ignore_ascii_case("MarginL") => self.margin_l.to_string(),
            f if f.eq_ignore_ascii_case("MarginR") => self.margin_r.to_string(),
            f if f.eq_ignore_ascii_case("MarginV") => self.margin_v.to_string(),
            f if f.eq_ignore_ascii_case("Encoding") => self.encoding.to_string(),
            _ => return None,
        };
        Some(value)
    }

    /// Sets a known field from its string representation.
    ///
    /// Returns `Ok(false)` when the field is not a known style property.
    pub fn set_field(&mut self, field: &str, value: &str) -> Result<bool, String> {
        // String fields keep their exact content (like the reference);
        // typed fields are trimmed while parsing.
        let trimmed = value.trim();
        match field {
            f if f.eq_ignore_ascii_case("Name") => self.name = value.to_string(),
            f if f.eq_ignore_ascii_case("Fontname") => self.fontname = value.to_string(),
            f if f.eq_ignore_ascii_case("Fontsize") => {
                self.fontsize = parse_f64(trimmed, field)?;
            }
            f if f.eq_ignore_ascii_case("PrimaryColour") => {
                self.primary_color = Color::parse(trimmed)?;
            }
            f if f.eq_ignore_ascii_case("SecondaryColour") => {
                self.secondary_color = Color::parse(trimmed)?;
            }
            f if f.eq_ignore_ascii_case("OutlineColour") => {
                self.outline_color = Color::parse(trimmed)?;
            }
            f if f.eq_ignore_ascii_case("BackColour") => {
                self.back_color = Color::parse(trimmed)?;
            }
            f if f.eq_ignore_ascii_case("Bold") => self.bold = parse_style_bool(trimmed),
            f if f.eq_ignore_ascii_case("Italic") => self.italic = parse_style_bool(trimmed),
            f if f.eq_ignore_ascii_case("Underline") => {
                self.underline = parse_style_bool(trimmed);
            }
            f if f.eq_ignore_ascii_case("StrikeOut") => {
                self.strike_out = parse_style_bool(trimmed);
            }
            f if f.eq_ignore_ascii_case("ScaleX") => self.scale_x = parse_f64(trimmed, field)?,
            f if f.eq_ignore_ascii_case("ScaleY") => self.scale_y = parse_f64(trimmed, field)?,
            f if f.eq_ignore_ascii_case("Spacing") => self.spacing = parse_f64(trimmed, field)?,
            f if f.eq_ignore_ascii_case("Angle") => self.angle = parse_f64(trimmed, field)?,
            f if f.eq_ignore_ascii_case("BorderStyle") => self.border_style = parse_i64(trimmed),
            f if f.eq_ignore_ascii_case("Outline") => self.outline = parse_f64(trimmed, field)?,
            f if f.eq_ignore_ascii_case("Shadow") => self.shadow = parse_f64(trimmed, field)?,
            f if f.eq_ignore_ascii_case("Alignment") => self.alignment = parse_i64(trimmed),
            f if f.eq_ignore_ascii_case("MarginL") => self.margin_l = parse_i64(trimmed),
            f if f.eq_ignore_ascii_case("MarginR") => self.margin_r = parse_i64(trimmed),
            f if f.eq_ignore_ascii_case("MarginV") => self.margin_v = parse_i64(trimmed),
            f if f.eq_ignore_ascii_case("Encoding") => self.encoding = parse_i64(trimmed),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Serializes the style as `f1,f2,...` for the given field order.
    pub fn to_line(&self, field_order: &[String]) -> String {
        let mut parts = Vec::with_capacity(field_order.len());
        for field in field_order {
            parts.push(self.field_value(field).unwrap_or_default());
        }
        parts.join(",")
    }
}

/// Dumps a style boolean the way the reference does (`-1` / `0`).
pub fn dump_bool(value: bool) -> String {
    if value {
        "-1".to_string()
    } else {
        "0".to_string()
    }
}

/// Parses a style boolean: nonzero integers are true, like libass.
pub fn parse_style_bool(value: &str) -> bool {
    parse_i64(value) != 0
}

/// Parses a float field, mirroring Python's `float(value)`.
pub fn parse_f64(value: &str, field: &str) -> Result<f64, String> {
    value
        .parse::<f64>()
        .map_err(|_| format!("{field}: '{value}' is not a valid number"))
}

/// Parses an integer field the way libass does: decimal, `0x`, `&h` and
/// `&H` prefixes are all accepted, anything else becomes 0.
pub fn parse_i64(value: &str) -> i64 {
    let s = value.trim_start();
    let prefix = s.get(..2);
    let (digits, radix) =
        if prefix.is_some_and(|p| p.eq_ignore_ascii_case("0x") || p.eq_ignore_ascii_case("&h")) {
            (&s[2..], 16)
        } else {
            (s, 10)
        };
    let signed = matches!(digits.chars().next(), Some('+') | Some('-'));
    let (sign, body) = if signed {
        (&digits[..1], &digits[1..])
    } else {
        ("", digits)
    };
    let take: String = if radix == 16 {
        body.chars().take_while(|c| c.is_ascii_hexdigit()).collect()
    } else {
        body.chars().take_while(|c| c.is_ascii_digit()).collect()
    };
    if take.is_empty() {
        return 0;
    }
    i64::from_str_radix(&format!("{sign}{take}"), radix).unwrap_or(0)
}

/// Parses a `Start`/`End` timestamp (`H:MM:SS.CC`) into centiseconds.
///
/// Fractional digits are interpreted as whole centiseconds, matching the
/// reference (`0:00:01.5` is 1.05 seconds).
pub fn parse_timestamp(value: &str) -> Result<TimeCode, String> {
    let parts: Vec<&str> = value.split(':').collect();
    if parts.len() != 3 {
        return Err(format!(
            "'{value}' is not a valid timestamp (expected H:MM:SS.CC)"
        ));
    }
    let hours: u64 = parts[0]
        .trim()
        .parse()
        .map_err(|_| format!("'{value}' has an invalid hour component"))?;
    let mins: u64 = parts[1]
        .trim()
        .parse()
        .map_err(|_| format!("'{value}' has an invalid minute component"))?;
    let (secs_str, frac_str) = match parts[2].split_once('.') {
        Some((s, f)) => (s, f),
        None => (parts[2], ""),
    };
    let secs: u64 = secs_str
        .trim()
        .parse()
        .map_err(|_| format!("'{value}' has an invalid second component"))?;
    let centis: u64 = if frac_str.is_empty() {
        0
    } else {
        frac_str
            .trim()
            .parse()
            .map_err(|_| format!("'{value}' has an invalid fractional component"))?
    };
    Ok(TimeCode(((hours * 60 + mins) * 60 + secs) * 100 + centis))
}

/// Builds a `Style` from comma-separated values and a field order.
pub fn style_from_parts(parts: &[&str], field_order: &[String]) -> Result<Style, String> {
    let mut style = Style::default();
    for (field, value) in field_order.iter().zip(parts.iter()) {
        if !style.set_field(field, value)? {
            // Unknown field: keep the raw value so it round-trips.
            style
                .extras
                .retain(|(name, _)| !name.eq_ignore_ascii_case(field));
            style.extras.push((field.clone(), (*value).to_string()));
        }
    }
    Ok(style)
}
