//! Java 25 (Unicode 16) operations on one UTF-16 code unit.
//!
//! Tables come from the public Character API on Temurin 25.0.5, not JDK implementation source.
//! The char overloads deliberately reject surrogate units, including halves of supplementary letters.

/// The Java char's digit value for a radix in 2..=36, or none when it is not a digit there.
pub fn digit(unit: u16, radix: u32) -> Option<u32> {
    if !(2..=36).contains(&radix) {
        return None;
    }
    let index = DIGITS.partition_point(|&(start, _, _)| start <= unit);
    let &(start, end, first) = DIGITS.get(index.checked_sub(1)?)?;
    if unit > end {
        return None;
    }
    let value = u32::from(first) + u32::from(unit - start);
    (value < radix).then_some(value)
}

/// Minecraft's `StringUtil.isWhitespace` for one Java char:
/// `Character.isWhitespace(c) || Character.isSpaceChar(c)`.
///
/// Unlike Rust's `char::is_whitespace` it takes the separators U+001C..U+001F
/// and not NEXT LINE (U+0085). The no-break spaces (U+00A0, U+2007, U+202F)
/// are space chars, so they count here too.
pub fn is_whitespace_or_space(unit: u16) -> bool {
    matches!(
        unit,
        0x0009..=0x000D
            | 0x001C..=0x0020
            | 0x00A0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
    )
}

/// Minecraft's `StringUtil.isBlank`: empty, or every UTF-16 unit is
/// [`is_whitespace_or_space`]. Not Java's `String.isBlank`, which asks
/// `Character.isWhitespace` alone.
pub fn is_blank(text: &str) -> bool {
    text.encode_utf16().all(is_whitespace_or_space)
}

/// Java's `String.trim`: drops the chars up to U+0020 at both ends, and no
/// other whitespace (NEXT LINE and the no-break spaces stay).
pub fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

const DIGITS: &[(u16, u16, u8)] = &[
    (0x0030, 0x0039, 0),
    (0x0041, 0x005A, 10),
    (0x0061, 0x007A, 10),
    (0x0660, 0x0669, 0),
    (0x06F0, 0x06F9, 0),
    (0x07C0, 0x07C9, 0),
    (0x0966, 0x096F, 0),
    (0x09E6, 0x09EF, 0),
    (0x0A66, 0x0A6F, 0),
    (0x0AE6, 0x0AEF, 0),
    (0x0B66, 0x0B6F, 0),
    (0x0BE6, 0x0BEF, 0),
    (0x0C66, 0x0C6F, 0),
    (0x0CE6, 0x0CEF, 0),
    (0x0D66, 0x0D6F, 0),
    (0x0DE6, 0x0DEF, 0),
    (0x0E50, 0x0E59, 0),
    (0x0ED0, 0x0ED9, 0),
    (0x0F20, 0x0F29, 0),
    (0x1040, 0x1049, 0),
    (0x1090, 0x1099, 0),
    (0x17E0, 0x17E9, 0),
    (0x1810, 0x1819, 0),
    (0x1946, 0x194F, 0),
    (0x19D0, 0x19D9, 0),
    (0x1A80, 0x1A89, 0),
    (0x1A90, 0x1A99, 0),
    (0x1B50, 0x1B59, 0),
    (0x1BB0, 0x1BB9, 0),
    (0x1C40, 0x1C49, 0),
    (0x1C50, 0x1C59, 0),
    (0xA620, 0xA629, 0),
    (0xA8D0, 0xA8D9, 0),
    (0xA900, 0xA909, 0),
    (0xA9D0, 0xA9D9, 0),
    (0xA9F0, 0xA9F9, 0),
    (0xAA50, 0xAA59, 0),
    (0xABF0, 0xABF9, 0),
    (0xFF10, 0xFF19, 0),
    (0xFF21, 0xFF3A, 10),
    (0xFF41, 0xFF5A, 10),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::process::Command;

    #[test]
    fn known_units_have_java_outcomes() {
        assert_eq!(digit(0x0661, 10), Some(1));
        assert_eq!(digit(0xFF12, 10), Some(2));
        assert_eq!(digit(0xD800, 10), None);
        assert_eq!(digit(u16::from(b'z'), 36), Some(35));
        assert_eq!(digit(u16::from(b'z'), 35), None);
        assert_eq!(digit(u16::from(b'7'), 1), None);
        assert_eq!(digit(u16::from(b'7'), u32::MAX), None);
    }

    /// Where `StringUtil.isBlank` and Rust's `trim().is_empty()` part, as
    /// JDK 25 answers `Character.isWhitespace(c) || Character.isSpaceChar(c)`.
    #[test]
    fn blank_follows_string_util() {
        assert!(is_blank(""));
        assert!(is_blank(" \t\n"));
        assert!(is_blank("\u{1C}\u{1D}\u{1E}\u{1F}"));
        assert!(is_blank("\u{A0}\u{2007}\u{202F}\u{3000}"));
        assert!(!is_blank("\u{85}"));
        assert!(!is_blank("\u{200B}"));
        assert!(!is_blank(" a "));
    }

    /// JDK 25's `String.trim` on the same edges.
    #[test]
    fn trim_follows_string_trim() {
        assert_eq!(trim("\u{85}x\u{1F} "), "\u{85}x");
        assert_eq!(trim("\u{85}"), "\u{85}");
        assert_eq!(trim(" \u{1F}a\u{A0}"), "a\u{A0}");
    }

    /// Compares every unit and radix with `tools/JavaCharacterTables.java dump`, which asks the JDK.
    #[test]
    #[ignore = "daily"]
    fn matches_java_character() {
        let dump = Command::new("java")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tools/JavaCharacterTables.java"
            ))
            .arg("dump")
            .output()
            .expect("java starts");
        assert!(
            dump.status.success(),
            "{}",
            String::from_utf8_lossy(&dump.stderr)
        );
        let dump = String::from_utf8(dump.stdout).expect("utf-8 dump");
        let mut java = HashMap::new();
        for line in dump.lines() {
            let mut fields = line.split(' ');
            let unit: u16 = fields.next().unwrap().parse().unwrap();
            let digits: Vec<i32> = fields.map(|value| value.parse().unwrap()).collect();
            java.insert(unit, digits);
        }
        let radices = (0..=37).chain([u32::MAX]).collect::<Vec<_>>();
        for unit in 0..=u16::MAX {
            let digits = java.get(&unit).cloned().unwrap_or_default();
            for (index, &radix) in radices.iter().enumerate() {
                let expected = digits
                    .get(index)
                    .and_then(|&value| u32::try_from(value).ok());
                assert_eq!(
                    digit(unit, radix),
                    expected,
                    "unit {unit:#06x} radix {radix}"
                );
            }
        }
    }
}
