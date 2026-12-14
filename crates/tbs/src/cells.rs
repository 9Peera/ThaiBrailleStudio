//! Braille cells as Unicode braille patterns (U+2800–U+28FF) and dot numbers ("1245", "6-3456-1").

/// The blank cell.
pub const BLANK: char = '\u{2800}';

/// "1245" → '⠛'; "0" → blank. None when a digit is not 1–8.
pub fn cell(dots: &str) -> Option<char> {
    let mut bits = 0u32;
    for d in dots.chars() {
        match d {
            '0' => {}
            '1'..='8' => bits |= 1 << (d as u32 - '1' as u32),
            _ => return None,
        }
    }
    char::from_u32(0x2800 + bits)
}

/// "6-3456-1" → "⠠⠼⠁". Cells are separated by '-'; a group of cells may also be written as braille.
pub fn cells(text: &str) -> Option<String> {
    let t = text.trim();
    if t.chars().all(|c| ('\u{2800}'..='\u{28FF}').contains(&c)) {
        return Some(t.to_string());
    }
    t.split('-').map(cell).collect()
}

/// '⠛' → "1245"; blank → "0".
pub fn dots(c: char) -> String {
    let b = (c as u32).wrapping_sub(0x2800);
    if b > 0xFF {
        return "?".into();
    }
    let s: String = (0..8).filter(|i| b >> i & 1 == 1).map(|i| char::from(b'1' + i as u8)).collect();
    if s.is_empty() { "0".into() } else { s }
}

/// "⠠⠼⠁" → "6-3456-1".
pub fn dots_of(cells: &str) -> String {
    cells.chars().map(dots).collect::<Vec<_>>().join("-")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        assert_eq!(cells("6-3456-1").unwrap(), "⠠⠼⠁");
        assert_eq!(dots_of("⠠⠼⠁"), "6-3456-1");
        assert_eq!(cell("0"), Some(BLANK));
        assert_eq!(cells("⠛⠥").unwrap(), "⠛⠥");
        assert!(cells("19").is_none());
    }
}
