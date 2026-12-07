//! Colors as a plugin's `Config.toml` writes them.

/// The red, green and blue of a color written as six hex digits, with or
/// without a `#` in front: `#1a1a2e` or `1a1a2e`. `None` for anything else.
#[must_use]
pub fn parse_hex_color(color: &str) -> Option<[u8; 3]> {
    let hex = color.strip_prefix('#').unwrap_or(color);
    // Six ASCII digits: slicing by byte then never splits a character.
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hex_color() {
        assert_eq!(parse_hex_color("#171717"), Some([0x17, 0x17, 0x17]));
        assert_eq!(parse_hex_color("#1A2b3C"), Some([0x1a, 0x2b, 0x3c]));
        // The `#` may be left out.
        assert_eq!(parse_hex_color("171717"), Some([0x17, 0x17, 0x17]));
    }

    #[test]
    fn test_parse_hex_color_refuses_other_forms() {
        assert_eq!(parse_hex_color("#fff"), None);
        assert_eq!(parse_hex_color("#12345g"), None);
        // A sign is no hex digit.
        assert_eq!(parse_hex_color("#+12345"), None);
        // Six bytes that are not six characters.
        assert_eq!(parse_hex_color("#1234é"), None);
        assert_eq!(parse_hex_color("##17171"), None);
        assert_eq!(parse_hex_color(""), None);
    }
}
