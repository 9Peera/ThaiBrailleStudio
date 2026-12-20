//! From a place in the braille back to the print it came from: the line and column in the source text, and an
//! offset in the units of the editor the text came from (Notepad++ counts bytes, Notepad UTF-16 units), so
//! the caret can be put on the word there.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit { Utf8, Ansi, Utf16 }

impl Unit {
    pub fn parse(s: &str) -> Unit { match s { "ansi" => Unit::Ansi, "utf16" => Unit::Utf16, _ => Unit::Utf8 } }
    fn len(self, s: &str) -> usize {
        match self { Unit::Utf8 => s.len(), Unit::Ansi => s.chars().count(), Unit::Utf16 => s.encode_utf16().count() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Place {
    /// Line and column (characters), 0-based.
    pub line: usize,
    pub col: usize,
    /// The word's length in characters (0 if it was not found, then the place is the paragraph's start).
    pub len: usize,
    /// The offset from the start of the text, and the word's length, in the editor's units.
    pub offset: usize,
    pub span: usize,
}

/// The place of `word` in the paragraph that starts at line `line` of `text` (searched up to the next blank
/// line), the `nth` time it is there (0 the first); the paragraph's start if it is not there. Lines end with
/// "\n" or "\r\n", both kept in the offsets.
pub fn place(text: &str, line: usize, word: &str, nth: usize, unit: Unit) -> Place {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let start = |l: usize| -> usize { lines.iter().take(l).map(|x| unit.len(x)).sum() };
    let line = line.min(lines.len().saturating_sub(1));
    let word = word.trim();
    let mut seen = 0;
    let mut first: Option<Place> = None;
    if !word.is_empty() {
        for l in line..lines.len() {
            let body = lines[l].trim_end_matches(['\r', '\n']);
            if l > line && body.trim().is_empty() { break }
            for (b, _) in body.match_indices(word) {
                let p = Place { line: l, col: body[..b].chars().count(), len: word.chars().count(), offset: start(l) + unit.len(&body[..b]), span: unit.len(word) };
                if seen == nth { return p }
                if first.is_none() { first = Some(p); }
                seen += 1;
            }
        }
    }
    first.unwrap_or(Place { line, col: 0, len: 0, offset: start(line), span: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places() {
        let t = "หัวเรื่อง\r\n\r\nนายมานะไปตลาด\r\nกับนายปิติ ไปตลาด\r\n\r\nตลาด";
        let p = place(t, 2, "ปิติ", 0, Unit::Utf16);
        assert_eq!((p.line, p.col, p.len), (3, 6, 4));
        assert_eq!(p.offset, "หัวเรื่อง\r\n\r\nนายมานะไปตลาด\r\nกับนาย".encode_utf16().count());
        assert_eq!(place(t, 2, "ปิติ", 0, Unit::Utf8).offset, "หัวเรื่อง\r\n\r\nนายมานะไปตลาด\r\nกับนาย".len());
        assert_eq!(place(t, 2, "ปิติ", 0, Unit::Ansi).offset, "หัวเรื่อง\r\n\r\nนายมานะไปตลาด\r\nกับนาย".chars().count());
        // the second time in the paragraph, not past its end
        assert_eq!(place(t, 2, "ตลาด", 1, Unit::Utf8).line, 3);
        assert_eq!(place(t, 2, "ตลาด", 5, Unit::Utf8).line, 2);
        // not found: the paragraph's start
        let p = place(t, 2, "แมว", 0, Unit::Utf16);
        assert_eq!((p.line, p.col, p.len, p.offset), (2, 0, 0, "หัวเรื่อง\r\n\r\n".encode_utf16().count()));
        assert_eq!(place("", 9, "x", 0, Unit::Utf8).offset, 0);
    }
}
