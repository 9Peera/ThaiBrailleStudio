//! Repairs common Thai typing and encoding problems before translation (as version 0.3.0 did):
//! PDF private-use glyphs, decomposed sara am (ํ + า), sara am typed before its tone, a tone typed
//! before an above vowel, doubled sara e (เเ → แ), duplicated marks and invisible characters.

/// Normalized text and, for each of its characters, the index of the source character.
pub fn normalize(input: &[char]) -> (Vec<char>, Vec<usize>) {
    let tone = |c: char| ('\u{0E48}'..='\u{0E4B}').contains(&c);
    let above = |c: char| c == '\u{0E31}' || ('\u{0E34}'..='\u{0E37}').contains(&c) || c == '\u{0E47}';
    let combining = |c: char| c == '\u{0E31}' || ('\u{0E34}'..='\u{0E3A}').contains(&c) || ('\u{0E47}'..='\u{0E4E}').contains(&c);
    let mut out: Vec<char> = Vec::with_capacity(input.len());
    let mut map: Vec<usize> = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let mut c = input[i];
        if c == '\r' {
            if input.get(i + 1) == Some(&'\n') { i += 1; continue; }
            c = '\n';
        }
        if let Some(f) = pua(c) { c = f; }
        if matches!(c, '\u{200B}' | '\u{00AD}' | '\u{200C}' | '\u{200D}' | '\u{2060}' | '\u{FEFF}') { i += 1; continue; }
        // เ + เ → แ
        if c == 'เ' && out.last() == Some(&'เ') { *out.last_mut().unwrap() = 'แ'; i += 1; continue; }
        // nikhahit (+ tone) + sara aa → (tone) + sara am
        if c == 'ํ' {
            let mut j = i + 1;
            let mut t = None;
            if j < input.len() && tone(input[j]) { t = Some(input[j]); j += 1; }
            if input.get(j) == Some(&'า') {
                if let Some(t) = t { out.push(t); map.push(i + 1); }
                out.push('ำ'); map.push(i);
                i = j + 1;
                continue;
            }
        }
        // sara am typed before its tone (นำ้) → tone + sara am
        if tone(c) && out.last() == Some(&'ำ') {
            let k = out.len() - 1;
            out.insert(k, c); map.insert(k, i); i += 1; continue;
        }
        // tone typed before an above vowel (ก่ี) → vowel + tone
        if above(c) && out.last().map_or(false, |&p| tone(p)) {
            let k = out.len() - 1;
            out.insert(k, c); map.insert(k, i); i += 1; continue;
        }
        if combining(c) && out.last() == Some(&c) { i += 1; continue; }
        out.push(c); map.push(i);
        i += 1;
    }
    (out, map)
}

/// Thai glyphs that PDF fonts put in the private use area (Windows F7xx, Mac F8xx).
fn pua(c: char) -> Option<char> {
    const MAP: &[(char, [u32; 6])] = &[
        ('่', [0xF70A, 0xF88B, 0xF705, 0xF88C, 0xF713, 0xF88A]),
        ('้', [0xF70B, 0xF88E, 0xF706, 0xF88F, 0xF714, 0xF88D]),
        ('๊', [0xF70C, 0xF891, 0xF707, 0xF892, 0xF715, 0xF890]),
        ('๋', [0xF70D, 0xF894, 0xF708, 0xF895, 0xF716, 0xF893]),
        ('์', [0xF70E, 0xF897, 0xF709, 0xF898, 0xF717, 0xF896]),
        ('ุ', [0xF718, 0xF89B, 0, 0, 0, 0]), ('ู', [0xF719, 0xF89C, 0, 0, 0, 0]), ('ฺ', [0xF71A, 0xF89D, 0, 0, 0, 0]),
        ('ั', [0xF710, 0xF884, 0, 0, 0, 0]), ('ิ', [0xF701, 0xF885, 0, 0, 0, 0]), ('ี', [0xF702, 0xF886, 0, 0, 0, 0]),
        ('ึ', [0xF703, 0xF887, 0, 0, 0, 0]), ('ื', [0xF704, 0xF888, 0, 0, 0, 0]), ('็', [0xF712, 0xF889, 0, 0, 0, 0]),
        ('ํ', [0xF711, 0xF899, 0, 0, 0, 0]), ('ญ', [0xF70F, 0xF89A, 0, 0, 0, 0]), ('ฐ', [0xF700, 0xF89E, 0, 0, 0, 0]),
    ];
    let u = c as u32;
    if !(0xF700..=0xF8FF).contains(&u) { return None; }
    MAP.iter().find(|(_, cs)| cs.contains(&u)).map(|(t, _)| *t)
}

#[cfg(test)]
mod tests {
    use super::normalize;
    fn n(s: &str) -> String { normalize(&s.chars().collect::<Vec<_>>()).0.into_iter().collect() }
    #[test]
    fn repairs() {
        assert_eq!(n("ซํ้า"), "ซ้ำ");
        assert_eq!(n("นํา"), "นำ");
        assert_eq!(n("นำ้"), "น้ำ");
        assert_eq!(n("ก่ี"), "กี่");
        assert_eq!(n("เเม่"), "แม่");
        assert_eq!(n("ก่่า"), "ก่า");
        assert_eq!(n("a\u{200B}b"), "ab");
    }
}
