//! Forward translation: text → cells, with the source of every cell.

use std::collections::BTreeMap;
use crate::rules::RuleSet;

/// Braille for a text, and for each cell the range of text characters it came from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Translation {
    pub cells: String,
    /// Per cell: (start, end) in characters of the input.
    pub sources: Vec<(usize, usize)>,
    /// Characters no rule translated (shown as a placeholder).
    pub unknown: Vec<usize>,
}

/// What a character no rule knows becomes: its code point in dots, between two marks (as a reader can tell
/// something is missing and which character it was).
/// A character no rule covers: written as '\x2030' in computer braille digits, the same form
/// version 0.3.0 produced, so a reader can tell the code point.
fn placeholder(c: char) -> String {
    let d = |dots: &str| crate::cells::cell(dots).expect("dots");
    let mut s = String::new();
    s.push(d("3"));
    s.push(d("12567"));
    s.push(d("1346"));
    for h in format!("{:04x}", c as u32).chars() {
        s.push(d(match h {
            '0' => "356", '1' => "2", '2' => "23", '3' => "25", '4' => "256", '5' => "26", '6' => "235", '7' => "2356",
            '8' => "236", '9' => "35", 'a' => "1", 'b' => "12", 'c' => "14", 'd' => "145", 'e' => "15", _ => "124",
        }));
    }
    s.push(d("3"));
    s
}

impl RuleSet {
    /// Translates text with these rules.
    /// Translate text: Thai typing problems are repaired first (see normalize.rs); sources still
    /// refer to the text as given.
    pub fn translate(&self, text: &str) -> Translation {
        let orig: Vec<char> = text.chars().collect();
        let (mut norm, mut map) = crate::normalize::normalize(&orig);
        // the language's own preparation (tones of Vietnamese, Korean syllables in letters, …)
        for step in &self.prepare {
            let (next, m) = crate::langs::prepare(step, &norm);
            map = m.into_iter().map(|i| if i < map.len() { map[i] } else { orig.len() }).collect();
            norm = next;
        }
        if norm == orig { return self.translate_raw(text); }
        let mut t = self.translate_raw(&norm.iter().collect::<String>());
        let back = |p: usize, end: bool| -> usize {
            if p >= map.len() { orig.len() } else if end && p > 0 { map[p - 1] + 1 } else { map[p] }
        };
        for s in t.sources.iter_mut() {
            *s = (back(s.0, false), if s.1 > s.0 { back(s.1, true) } else { back(s.0, false) });
        }
        for u in t.unknown.iter_mut() { *u = back(*u, false); }
        t
    }

    /// This set knows Thai words (it has a lexicon): it can find word boundaries for line breaks.
    pub fn has_lexicon(&self) -> bool { self.thai2.as_ref().map_or(false, |g| g.has_lexicon()) }

    /// Places in `text` (character indices) between two Thai words, where a line may break although there
    /// is no space (Thai is written without spaces between words).
    pub fn word_breaks(&self, text: &[char]) -> Vec<usize> {
        let Some(g) = self.thai2.as_ref() else { return vec![] };
        let thai = |c: char| ('\u{0e01}'..='\u{0e4e}').contains(&c);
        let mut out = vec![];
        let mut i = 0;
        while i < text.len() {
            if !thai(text[i]) { i += 1; continue; }
            let a = i;
            while i < text.len() && thai(text[i]) { i += 1; }
            let mut b: Vec<usize> = g.segment(text, a, i).into_iter().filter(|&k| k > a && k < i).collect();
            b.sort();
            out.extend(b);
        }
        out
    }

    /// The line width of music inside text (rules/music/spans.toml sets 40).
    pub fn set_music_width(&mut self, width: usize) {
        if let Some(m) = self.music.as_mut() { m.width = width; }
    }

    /// A score in braille music; titles and lyrics are written with these rules (uncontracted, as the
    /// music code asks), lines of `width` cells joined by '\n'.
    pub fn music(&self, score: &crate::music::Score, width: usize) -> String {
        crate::music::braille(score, width, &|w| self.translate_words(w))
    }

    /// A score on braille pages of `lines` lines (see music::pages).
    pub fn music_pages(&self, score: &crate::music::Score, width: usize, lines: usize) -> Vec<Vec<String>> {
        crate::music::pages(score, width, lines, &|w| self.translate_words(w))
    }

    /// Words inside mathematics (Thai, English text): the ordinary rules, without math or contractions.
    fn translate_words(&self, w: &str) -> String {
        let chars: Vec<char> = w.chars().collect();
        let mut out = Translation::default();
        let mut marks = match &self.capitals { Some(c) => c.marks(&chars, &|k, ch| self.in_class(k, ch)), None => Default::default() };
        self.translate_range(&chars, 0, chars.len(), &mut out, &mut Vec::new(), &mut marks, 0, false, &Default::default());
        for (_, cells) in marks { out.cells.push_str(&cells); }
        out.cells
    }

    pub(crate) fn translate_raw(&self, text: &str) -> Translation {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Translation::default();
        // music spans are found first: their letters are notes, not words, and take no capital signs
        let music_spans = match &self.music { Some(m) if m.whole.is_none() => m.spans(&chars), _ => vec![] };
        let mut masked: Option<Vec<char>> = None;
        for &(o, _, _, c, _) in &music_spans {
            let v = masked.get_or_insert_with(|| chars.clone());
            for ch in &mut v[o..c] { *ch = ' '; }
        }
        let mut marks = match &self.capitals {
            Some(c) => c.marks(masked.as_deref().unwrap_or(&chars), &|k, ch| self.in_class(k, ch)),
            None => Default::default(),
        };
        if let Some(m) = self.music.as_ref() {
            if let Some(n) = m.whole {
                // a music-only rule set: the whole text is music
                let cells = crate::music::render(text, n, m.line_width(), &|w| self.translate_words(w));
                out.sources = cells.chars().map(|_| (0, chars.len())).collect();
                out.cells = cells;
                return out;
            }
        }
        if let Some(m) = self.math.as_ref().filter(|m| m.whole) {
            // a math-only rule set: the whole text is one expression
            let cells = m.translate(text, &|w| self.translate_words(w));
            out.sources = cells.chars().map(|_| (0, chars.len())).collect();
            out.cells = cells;
            return out;
        }
        let mut spans = match &self.thai2 { Some(g) => g.analyse(&chars), None => Default::default() };
        if let Some(m) = &self.math {
            for (o, s, e, c) in m.spans(&chars) {
                let inner: Vec<usize> = spans.range(o..c).map(|(&k, _)| k).collect();
                for k in inner { spans.remove(&k); }
                let expr: String = chars[s..e].iter().collect();
                let cells = m.translate(&expr, &|w| self.translate_words(w));
                spans.insert(o, crate::thai2::Span { end: c, pieces: vec![crate::thai2::Piece::Cells(cells)], kind: "math" });
            }
        }
        if let Some(m) = &self.music {
            for (o, s, e, c, n) in music_spans {
                let inner: Vec<usize> = spans.range(o..c).map(|(&k, _)| k).collect();
                for k in inner { spans.remove(&k); }
                let src: String = chars[s..e].iter().collect();
                let cells = crate::music::render(&src, n, m.line_width(), &|w| self.translate_words(w));
                spans.insert(o, crate::thai2::Span { end: c, pieces: vec![crate::thai2::Piece::Cells(cells)], kind: "music" });
            }
        }
        // line breaks stay line breaks
        let covered = |i: usize, spans: &crate::thai2::Spans| spans.range(..=i).next_back().map_or(false, |(&k, sp)| k <= i && i < sp.end);
        for i in 0..chars.len() {
            if (chars[i] == '\n' || chars[i] == '\r') && !covered(i, &spans) {
                spans.insert(i, crate::thai2::Span { end: i + 1, pieces: vec![crate::thai2::Piece::Cells(chars[i].to_string())], kind: "line" });
            }
        }
        self.translate_range(&chars, 0, chars.len(), &mut out, &mut Vec::new(), &mut marks, 0, false, &spans);
        for (at, cells) in marks {
            for ch in cells.chars() {
                out.cells.push(ch);
                out.sources.push((at, at));
            }
        }
        // a blank that a rule writes around a word (grade 2 phrase contractions) and the blank of
        // a space next to it are one blank, as in version 0.3.0
        {
            let cells: Vec<char> = out.cells.chars().collect();
            let is_space_blank = |k: usize| {
                let (a, b) = out.sources[k];
                cells[k] == '\u{2800}' && b == a + 1 && chars.get(a).map_or(false, |c| c.is_whitespace())
            };
            let is_rule_blank = |k: usize| cells[k] == '\u{2800}' && !is_space_blank(k);
            let mut keep = vec![true; cells.len()];
            for k in 0..cells.len() {
                if is_space_blank(k) && ((k > 0 && keep[k - 1] && is_rule_blank(k - 1)) || (k + 1 < cells.len() && is_rule_blank(k + 1))) {
                    keep[k] = false;
                }
            }
            if keep.iter().any(|k| !k) {
                out.cells = cells.iter().zip(&keep).filter(|(_, k)| **k).map(|(c, _)| *c).collect();
                out.sources = out.sources.iter().zip(&keep).filter(|(_, k)| **k).map(|(s, _)| *s).collect();
            }
        }
        if !self.passes.is_empty() {
            let mut cells: Vec<char> = out.cells.chars().collect();
            let mut i = 0;
            while i < cells.len() {
                match self.passes.iter().find(|(f, _)| cells[i..].starts_with(f)) {
                    Some((f, t)) => {
                        // the cells move; each keeps the source of the cell it replaces by position
                        // unless it is the same cell moved (then its own source goes with it)
                        let old: Vec<(char, (usize, usize))> = (0..f.len()).map(|k| (cells[i + k], out.sources[i + k])).collect();
                        for k in 0..t.len() {
                            cells[i + k] = t[k];
                            if let Some(&(_, src)) = old.iter().find(|(c, _)| *c == t[k]) { out.sources[i + k] = src; }
                        }
                        i += f.len();
                    }
                    None => i += 1,
                }
            }
            out.cells = cells.into_iter().collect();
        }
        out
    }

    /// `marks`: indicator cells to write before a position (capitals); each is written once.
    fn translate_range(&self, text: &[char], from: usize, to: usize, out: &mut Translation, exclude: &mut Vec<usize>, marks: &mut BTreeMap<usize, String>, mut prev_len: usize, capture: bool, spans: &crate::thai2::Spans) -> usize {
        let mut pos = from;
        // rules see the text up to `to` only (a capture is translated on its own)
        let view = &text[..to];
        while pos < to {
            // indicators due here, or inside the last match (written after it)
            let due: Vec<usize> = marks.range(..=pos).map(|(&k, _)| k).collect();
            let m0 = out.cells.len();
            for k in due {
                for ch in marks.remove(&k).unwrap().chars() {
                    out.cells.push(ch);
                    out.sources.push((k, k));
                }
            }
            let m1 = out.cells.len();
            // a Thai grade 2 contraction found before (thai2.rs): its cells, and its text pieces by the rules
            if let Some(sp) = spans.get(&pos).filter(|s| s.end <= to) {
                let none = crate::thai2::Spans::new();
                for p in &sp.pieces {
                    match p {
                        crate::thai2::Piece::Cells(c) => for ch in c.chars() { out.cells.push(ch); out.sources.push((pos, sp.end)); },
                        crate::thai2::Piece::Text(a, b) => { self.translate_range(text, *a, *b, out, exclude, marks, prev_len, false, &none); }
                    }
                }
                prev_len = sp.end - pos;
                pos = sp.end;
                continue;
            }
            // inside a capture, no other rule may wrap the whole capture again (its own rules would then be lost)
            let no_wrap = if capture && pos == from { Some(to) } else { None };
            match self.best_at(view, pos, exclude, prev_len, no_wrap) {
                Some((ri, end, caps)) => {
                    let rule = self.rule(ri);
                    for (cells, cap, other) in rule.output() {
                        if let Some(c) = cells {
                            for ch in c.chars() {
                                out.cells.push(ch);
                                out.sources.push((pos, end));
                            }
                        } else if let Some(g) = cap {
                            let (a, b) = rule.capture(&caps, g);
                            if a < b && b <= end && other.is_some() {
                                // translated by another rule set, which writes its own indicators
                                let sub = other.and_then(|o| self.others.get(o)).unwrap_or(self);
                                let piece: String = text[a..b].iter().collect();
                                let t = sub.translate(&piece);
                                out.cells.push_str(&t.cells);
                                out.sources.extend(t.sources.iter().map(|&(x, y)| (x + a, y + a)));
                                let inner: Vec<usize> = marks.range(a..b).map(|(&k, _)| k).collect();
                                for k in inner { marks.remove(&k); }
                            } else if a < b && b <= end {
                                // a capture is translated without the rule that captured it
                                exclude.push(ri);
                                self.translate_range(text, a, b, out, exclude, marks, prev_len, true, spans);
                                exclude.pop();
                            }
                        }
                    }
                    // a rule that starts with the grade 1 indicator writes it before the capital indicator
                    if let Some(c) = &self.capitals {
                        for bc in &c.before_caps {
                            let bc: Vec<char> = bc.chars().collect();
                            if !(m1 > m0 && !bc.is_empty()) { continue }
                            let mut tail: Vec<char> = out.cells[m0..].chars().collect();
                            let nm = out.cells[m0..m1].chars().count();
                            if tail.len() >= nm + bc.len() && tail[nm..nm + bc.len()] == bc[..] {
                                tail[..nm + bc.len()].rotate_right(bc.len());
                                let first = out.cells[..m0].chars().count();
                                out.sources[first..first + nm + bc.len()].rotate_right(bc.len());
                                out.cells.truncate(m0);
                                out.cells.extend(tail);
                                break;
                            }
                        }
                    }
                    prev_len = end - pos;
                    pos = end;
                }
                // a braille cell in the text (written by a prepare step, or typed) is itself
                None if ('\u{2801}'..='\u{28FF}').contains(&text[pos]) => {
                    out.cells.push(text[pos]);
                    out.sources.push((pos, pos + 1));
                    pos += 1;
                    prev_len = 1;
                }
                None => {
                    for ch in placeholder(text[pos]).chars() {
                        out.cells.push(ch);
                        out.sources.push((pos, pos + 1));
                    }
                    out.unknown.push(pos);
                    pos += 1;
                    prev_len = 1;
                }
            }
        }
        prev_len
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn set(src: &str) -> RuleSet {
        let mut m = HashMap::new();
        m.insert("t".to_string(), src.to_string());
        RuleSet::from_sources(&m, "t").unwrap()
    }

    #[test]
    fn chars_captures_longest_and_later_wins() {
        let s = set(r#"
[classes]
c = "ก-ฮ"
tone = "่้"
[chars]
"ก" = "1245"
"ม" = "134"
"เ" = "124"
"า" = "16"
"้" = "256"
[[rule]]
match = "เ({c}+)({tone}?)า"
braille = "$1 235 $2"
"#);
        assert_eq!(s.translate("กา").cells, "⠛⠡");
        assert_eq!(s.translate("เกา").cells, "⠛⠖");
        assert_eq!(s.translate("เก้า").cells, "⠛⠖⠲");
        let t = s.translate("เก้า");
        assert_eq!(t.sources[0], (1, 2));      // ก came from position 1
        assert_eq!(t.sources[1], (0, 4));      // the vowel from the whole syllable
        assert_eq!(s.translate("เก").cells, "⠋⠛");
    }

    #[test]
    fn context_and_unknown() {
        let s = set(r#"
[classes]
thai = "ก-๛"
[chars]
"ก" = "1245"
"!" = "235"
[[rule]]
match = "!"
braille = "456-235"
before = "{thai}"
"#);
        assert_eq!(s.translate("ก!").cells, "⠛⠸⠖");
        assert_eq!(s.translate("!").cells, "⠖");
        let u = s.translate("ข");
        assert_eq!(u.unknown, vec![0]);
    }
}
