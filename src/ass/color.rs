//! ASS color values (`&HAABBGGRR`).

use std::fmt;

/// An ASS color with red, green, blue and alpha components.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Creates a color from its components.
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color { r, g, b, a }
    }

    /// Serializes to the canonical ASS form: `&HAABBGGRR` (uppercase).
    pub fn to_ass(&self) -> String {
        format!("&H{:02X}{:02X}{:02X}{:02X}", self.a, self.b, self.g, self.r)
    }

    /// Parses an ASS color.
    ///
    /// Accepts `&H[A]ABBGGRR` (any hex length, `&h` also recognized, an
    /// optional trailing `&` is tolerated) and `#RRGGBB` / `#AARRGGBB`.
    /// Short values are right-aligned exactly like the reference parser:
    /// `&H12345` yields `r=0x45, g=0x23, b=0x01, a=0x00`.
    pub fn parse(value: &str) -> Result<Color, String> {
        let trimmed = value.trim();
        if let Some(rest) = strip_prefix_ci(trimmed, "&H") {
            let rest = rest.strip_suffix('&').unwrap_or(rest);
            return Color::from_hex_digits(rest, false);
        }
        if let Some(rest) = trimmed.strip_prefix('#') {
            return Color::from_hex_digits(rest, true);
        }
        Err(format!(
            "'{trimmed}' is not a valid color (expected &HAABBGGRR or #RRGGBB)"
        ))
    }

    /// Parses hex digits; `hash_order` selects `#RRGGBB`/`#AARRGGBB`
    /// (red first) instead of the ASS `&HAABBGGRR` order (red last).
    fn from_hex_digits(hex: &str, hash_order: bool) -> Result<Color, String> {
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("'{hex}' is not a valid color value"));
        }
        if hash_order && !matches!(hex.len(), 6 | 8) {
            return Err(format!(
                "'#{hex}' must contain 6 (RRGGBB) or 8 (AARRGGBB) hex digits"
            ));
        }
        let value = u32::from_str_radix(hex, 16)
            .map_err(|_| format!("'{hex}' is not a valid color value"))?;
        if hash_order {
            if hex.len() == 6 {
                Ok(Color {
                    r: ((value >> 16) & 0xFF) as u8,
                    g: ((value >> 8) & 0xFF) as u8,
                    b: (value & 0xFF) as u8,
                    a: 0,
                })
            } else {
                Ok(Color {
                    a: ((value >> 24) & 0xFF) as u8,
                    r: ((value >> 16) & 0xFF) as u8,
                    g: ((value >> 8) & 0xFF) as u8,
                    b: (value & 0xFF) as u8,
                })
            }
        } else {
            // AABBGGRR: red is the least significant byte.
            let r = (value & 0xFF) as u8;
            let g = ((value >> 8) & 0xFF) as u8;
            let b = ((value >> 16) & 0xFF) as u8;
            let a = ((value >> 24) & 0xFF) as u8;
            Ok(Color { r, g, b, a })
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_ass())
    }
}

/// Case-insensitive prefix strip for ASCII prefixes.
fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_canonical() {
        let c = Color::new(0xFF, 0x00, 0xFF, 0x00);
        assert_eq!(c.to_ass(), "&H00FF00FF");
        assert_eq!(Color::parse("&H00FF00FF").unwrap(), c);
    }

    #[test]
    fn parses_short_and_long_forms() {
        // AABBGGRR
        assert_eq!(
            Color::parse("&HA0000000").unwrap(),
            Color::new(0, 0, 0, 0xA0)
        );
        // BBGGRR
        assert_eq!(
            Color::parse("&H00743E15").unwrap(),
            Color::new(0x15, 0x3E, 0x74, 0x00)
        );
        // Short values right-align like the reference implementation.
        assert_eq!(
            Color::parse("&H12345").unwrap(),
            Color::new(0x45, 0x23, 0x01, 0x00)
        );
    }

    #[test]
    fn accepts_lowercase_and_trailing_ampersand() {
        assert_eq!(
            Color::parse("&h00ffffff&").unwrap(),
            Color::new(0xFF, 0xFF, 0xFF, 0x00)
        );
    }

    #[test]
    fn accepts_hash_form() {
        // #RRGGBB / #AARRGGBB read red first, unlike &HAABBGGRR.
        assert_eq!(
            Color::parse("#112233").unwrap(),
            Color::new(0x11, 0x22, 0x33, 0x00)
        );
        assert_eq!(
            Color::parse("#AA112233").unwrap(),
            Color::new(0x11, 0x22, 0x33, 0xAA)
        );
    }

    #[test]
    fn rejects_garbage() {
        assert!(Color::parse("red").is_err());
        assert!(Color::parse("&HZZZZ").is_err());
        assert!(Color::parse("").is_err());
        assert!(Color::parse("#12345").is_err());
    }
}
