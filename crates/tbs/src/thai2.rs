//! Thai grade 2 (contracted) braille of the national standard
//! (คู่มือมาตรฐานการใช้อักษรเบรลล์ในประเทศไทย ฉบับปรับปรุง พ.ศ. 2559, บทที่ 2).
//!
//! The standard contracts by the structure of Thai words, so it is done here on the text, before the
//! ordinary rules run: each contraction becomes a fixed span whose output is cells of the contraction and
//! pieces of text (the initial consonants, a tone) that the grade 1 rules translate as usual.
//!
//! Kinds, in the order they are tried at a position (the longest match of the first kind that matches wins):
//! 1. `phrase` (การย่อกลุ่มคำ): a group of words → its consonants; written with a blank before and after.
//! 2. `attached` (คำมูล 2 พยางค์ขึ้นไป): a whole word of two or more syllables.
//! 3. `word` (คำมูลพยางค์เดียว): a whole one-syllable word.
//! 4. `part` (ส่วนประกอบของคำ): a syllable such as กระ ประ การ ความ.
//! 5. `rhyme` (สัญลักษณ์จุดย่อนำหน้า / ตามหลังพยัญชนะต้น): vowel, tone and final of a syllable, written
//!    before the initial consonant(s) (`place = "before"`) or after them (`place = "after"`).
//!
//! Whole words are found by dictionary word segmentation (longest-matching with fewest words).

use std::collections::{BTreeMap, HashMap, HashSet};

/// A piece of a contraction's output.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// Cells written as they are.
    Cells(String),
    /// Text (character range) translated by the ordinary rules.
    Text(usize, usize),
}

/// A contraction found in the text: it covers `start..end` and is written as `pieces`.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub end: usize,
    pub pieces: Vec<Piece>,
    pub kind: &'static str,
}

#[derive(Clone, Debug)]
struct Rhyme {
    lead: Option<char>,
    rest: Vec<char>,
    cells: String,
    before: bool,
    tone_free: bool,
}

/// The data of the standard (loaded from `[thai_g2]` in rule files) and the dictionary.
#[derive(Clone, Debug, Default)]
pub struct ThaiG2 {
    rhymes: Vec<Rhyme>,
    parts: HashMap<Vec<char>, String>,
    words: HashMap<Vec<char>, String>,
    attached: HashMap<Vec<char>, String>,
    phrases: HashMap<Vec<char>, String>,
    lexicon: HashSet<Vec<char>>,
    max_word: usize,
    max_entry: usize,
    /// Kinds in use (all when empty).
    pub kinds: Vec<String>,
}

pub fn is_consonant(c: char) -> bool { ('ก'..='ฮ').contains(&c) }
pub fn is_thai(c: char) -> bool { ('\u{0E01}'..='\u{0E5B}').contains(&c) }
fn is_tone(c: char) -> bool { "่้๊๋".contains(c) }
fn is_lead(c: char) -> bool { "เแโใไ".contains(c) }
/// Characters that belong to the consonant before them: after a final consonant, one of these would make
/// that consonant the start of another syllable.
fn attaches(c: char) -> bool { "ะัาำิีึืุู็่้๊๋์ํๅฺ".contains(c) }

/// Two consonants written as one initial: true and false clusters (ควบกล้ำ), ห นำ, อ นำ ย.
fn unit2(a: char, b: char) -> bool {
    let cluster = match b {
        'ร' => "กขคตปพบดฟทจสศซ".contains(a),
        'ล' => "กขคปพผบฟ".contains(a),
        'ว' => "กขคฃฅ".contains(a),
        _ => false,
    };
    cluster || (a == 'ห' && "งญนมยรลว".contains(b)) || (a == 'อ' && b == 'ย')
}

pub type Spans = BTreeMap<usize, Span>;

impl ThaiG2 {
    pub fn is_empty(&self) -> bool { self.rhymes.is_empty() && self.parts.is_empty() && self.words.is_empty() && self.attached.is_empty() && self.phrases.is_empty() }

    pub(crate) fn add_rhyme(&mut self, pattern: &str, cells: String, before: bool, tone_free: bool) -> Result<(), String> {
        let p: Vec<char> = pattern.chars().collect();
        let dash = p.iter().position(|&c| c == '-').ok_or_else(|| format!("rhyme {pattern:?}: no '-' for the initial"))?;
        let lead = match dash { 0 => None, 1 if is_lead(p[0]) => Some(p[0]), _ => return Err(format!("rhyme {pattern:?}: only a leading vowel may stand before '-'")) };
        self.rhymes.push(Rhyme { lead, rest: p[dash + 1..].to_vec(), cells, before, tone_free });
        Ok(())
    }
    fn add(map: &mut HashMap<Vec<char>, String>, max: &mut usize, text: &str, cells: String) {
        let t: Vec<char> = text.chars().collect();
        *max = (*max).max(t.len());
        map.insert(t, cells);
    }
    pub(crate) fn add_part(&mut self, text: &str, cells: String) { Self::add(&mut self.parts, &mut self.max_entry, text, cells) }
    pub(crate) fn add_word(&mut self, text: &str, cells: String) { self.add_lex(text); Self::add(&mut self.words, &mut self.max_entry, text, cells) }
    pub(crate) fn add_attached(&mut self, text: &str, cells: String) { self.add_lex(text); Self::add(&mut self.attached, &mut self.max_entry, text, cells) }
    pub(crate) fn add_phrase(&mut self, text: &str, cells: String) { Self::add(&mut self.phrases, &mut self.max_entry, text, cells) }
    pub(crate) fn add_lex(&mut self, w: &str) {
        let w: Vec<char> = w.chars().collect();
        if w.is_empty() { return; }
        self.max_word = self.max_word.max(w.len());
        self.lexicon.insert(w);
    }
    fn on(&self, kind: &str) -> bool { self.kinds.is_empty() || self.kinds.iter().any(|k| k == kind) }

    /// Word boundaries of a run of Thai text `text[a..b]`: dictionary words, fewest unknown characters
    /// first, then fewest words (words with a contraction not counted), then most words with a contraction. Returns the set of boundary positions (including `a` and `b`).
    pub fn segment(&self, text: &[char], a: usize, b: usize) -> HashSet<usize> {
        let n = b - a;
        // best[i] = (unknown chars, words, -contracted words, previous boundary)
        let mut best: Vec<Option<(usize, usize, isize, usize)>> = vec![None; n + 1];
        best[0] = Some((0, 0, 0, 0));
        for i in 0..n {
            let Some((u, w, k, _)) = best[i] else { continue };
            let mut relax = |j: usize, cu: usize, cw: usize, ck: isize| {
                let c = (cu, cw, ck, i);
                if best[j].map_or(true, |o| (c.0, c.1, c.2) < (o.0, o.1, o.2)) { best[j] = Some(c); }
            };
            for j in i + 1..=n.min(i + self.max_word) {
                let t = &text[a + i..a + j];
                // a word with a contraction costs nothing: a compound in the dictionary (ไม่ต้อง) is
                // split so that its contracted words are found (ไม่|ต้อง)
                if self.words.contains_key(t) || self.attached.contains_key(t) || self.phrases.contains_key(t) { relax(j, u, w, k - 1); }
                else if self.lexicon.contains(t) { relax(j, u, w + 1, k); }
            }
            // a character no word covers; marks that cannot start a word go with it
            let mut j = i + 1;
            while j < n && attaches(text[a + j]) { j += 1; }
            relax(j, u + (j - i), w + 1, k);
        }
        let mut cuts = HashSet::new();
        let mut j = n;
        cuts.insert(b);
        while j > 0 {
            let p = best[j].map(|x| x.3).unwrap_or(0);
            cuts.insert(a + p);
            j = p;
        }
        cuts.insert(a);
        cuts
    }

    /// Finds the contractions in a text (already normalized).
    pub fn analyse(&self, text: &[char]) -> Spans {
        let mut spans = Spans::new();
        let mut i = 0;
        while i < text.len() {
            if !is_thai(text[i]) { i += 1; continue; }
            let a = i;
            while i < text.len() && is_thai(text[i]) { i += 1; }
            self.analyse_run(text, a, i, &mut spans);
        }
        spans
    }

    fn analyse_run(&self, text: &[char], a: usize, b: usize, spans: &mut Spans) {
        let cuts = self.segment(text, a, b);
        let mut i = a;
        let mut last_part_end: Option<usize> = None;
        while i < b {
            if let Some(s) = self.at(text, a, b, i, &cuts) {
                // two parts side by side: one 3-6 between them, not two (ภูมิ + ศาสตร์)
                let mut s = s;
                if s.kind == "part" && last_part_end == Some(i) {
                    if let (Some(Piece::Cells(c)), Some((_, prev))) = (s.pieces.first_mut(), spans.iter_mut().next_back()) {
                        if let Some(Piece::Cells(pc)) = prev.pieces.last() {
                            if pc.ends_with('\u{2824}') && c.starts_with('\u{2824}') { c.remove(0); }
                        }
                    }
                }
                last_part_end = if s.kind == "part" { Some(s.end) } else { None };
                let end = s.end;
                spans.insert(i, s);
                i = end;
            } else {
                last_part_end = None;
                i += 1;
            }
        }
    }

    fn at(&self, text: &[char], a: usize, b: usize, i: usize, cuts: &HashSet<usize>) -> Option<Span> {
        let longest = |map: &HashMap<Vec<char>, String>, bounded: bool| -> Option<(usize, String)> {
            (1..=self.max_entry.min(b - i)).rev().find_map(|l| {
                let e = i + l;
                if bounded && !(cuts.contains(&i) && cuts.contains(&e)) { return None; }
                map.get(&text[i..e]).map(|c| (e, c.clone()))
            })
        };
        let blank = "\u{2800}".to_string();
        if self.on("phrase") {
            if let Some((e, c)) = longest(&self.phrases, true) {
                let mut pieces = vec![];
                if i > 0 && !text[i - 1].is_whitespace() { pieces.push(Piece::Cells(blank.clone())); }
                pieces.push(Piece::Cells(c));
                if e < text.len() && !text[e].is_whitespace() { pieces.push(Piece::Cells(blank)); }
                return Some(Span { end: e, pieces, kind: "phrase" });
            }
        }
        if self.on("attached") {
            if let Some((e, c)) = longest(&self.attached, true) {
                return Some(Span { end: e, pieces: vec![Piece::Cells(c)], kind: "attached" });
            }
        }
        if self.on("word") {
            if let Some((e, c)) = longest(&self.words, true) {
                // ไกลๆ ไทยๆ stay as they are: with ๆ they would read as ใกล้ ใหญ่
                let mut k = e;
                while k < text.len() && text[k] == ' ' { k += 1; }
                if !(k < text.len() && text[k] == 'ๆ') {
                    return Some(Span { end: e, pieces: vec![Piece::Cells(c)], kind: "word" });
                }
            }
        }
        if self.on("part") && (i == a || !is_lead(text[i - 1])) {
            if let Some((e, c)) = longest(&self.parts, false) {
                if e >= text.len() || !attaches(text[e]) {
                    return Some(Span { end: e, pieces: vec![Piece::Cells(c)], kind: "part" });
                }
            }
        }
        if self.on("rhyme") { return self.rhyme_at(text, a, b, i, cuts); }
        None
    }

    fn rhyme_at(&self, text: &[char], a: usize, b: usize, i: usize, cuts: &HashSet<usize>) -> Option<Span> {
        let ends_syllable = |e: usize| e >= b || !attaches(text[e]);
        // the rest of a syllable from `r` matches a rhyme's rest; returns (end, tone position)
        let rest = |r: usize, rh: &Rhyme| -> Option<(usize, Option<usize>)> {
            let mut k = r;
            let mut j = 0;
            let mut tone = None;
            while j < rh.rest.len() {
                if k >= b { return None; }
                if text[k] == rh.rest[j] { k += 1; j += 1; continue; }
                if rh.tone_free && tone.is_none() && is_tone(text[k]) { tone = Some(k); k += 1; continue; }
                return None;
            }
            if rh.tone_free && tone.is_none() && k < b && is_tone(text[k]) { return None; }
            if ends_syllable(k) { Some((k, tone)) } else { None }
        };
        let mut best: Option<Span> = None;
        fn offer(best: &mut Option<Span>, s: Span) { if best.as_ref().map_or(true, |o| s.end > o.end) { *best = Some(s) } }
        let c = text[i];
        if is_lead(c) {
            // leading vowel, one or two consonants, the rest
            for n in 1..=2 {
                let u = i + 1 + n;
                if u > b || !text[i + 1..u].iter().all(|&x| is_consonant(x)) { break; }
                for rh in self.rhymes.iter().filter(|r| r.lead == Some(c)) {
                    if let Some((e, tone)) = rest(u, rh) {
                        let mut pieces = vec![];
                        if rh.before {
                            pieces.push(Piece::Cells(rh.cells.clone()));
                            pieces.push(Piece::Text(i, u));
                        } else {
                            pieces.push(Piece::Text(i + 1, u));
                            pieces.push(Piece::Cells(rh.cells.clone()));
                        }
                        if let Some(t) = tone { pieces.push(Piece::Text(t, t + 1)); }
                        offer(&mut best, Span { end: e, pieces, kind: "rhyme" });
                    }
                }
            }
        } else if is_consonant(c) && (i == a || !is_lead(text[i - 1])) {
            let mut units = vec![];
            // two consonants as one initial, unless the first ends the syllable before it (รูป|ร่าง):
            // inside a word, a consonant right after a vowel mark is a final
            let after_vowel = i > a && attaches(text[i - 1]) && !cuts.contains(&i);
            if i + 1 < b && unit2(c, text[i + 1]) && !after_vowel { units.push(i + 2); }
            units.push(i + 1);
            for u in units {
                for rh in self.rhymes.iter().filter(|r| r.lead.is_none()) {
                    if let Some((e, tone)) = rest(u, rh) {
                        let mut pieces = vec![];
                        if rh.before { pieces.push(Piece::Cells(rh.cells.clone())); }
                        pieces.push(Piece::Text(i, u));
                        if let Some(t) = tone { pieces.push(Piece::Text(t, t + 1)); }
                        if !rh.before { pieces.push(Piece::Cells(rh.cells.clone())); }
                        offer(&mut best, Span { end: e, pieces, kind: "rhyme" });
                    }
                }
                if best.is_some() { break; }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn g() -> ThaiG2 {
        let mut g = ThaiG2::default();
        g.add_rhyme("-าง", "4".into(), true, true).unwrap();
        g.add_rhyme("-ัง", "5".into(), true, true).unwrap();
        g.add_rhyme("-อง", "6".into(), true, true).unwrap();
        g.add_rhyme("-ิ่ง", "4i".into(), false, false).unwrap();
        g.add_rhyme("เ-็ก", "4".into(), true, false).unwrap();
        g
    }
    fn chars(s: &str) -> Vec<char> { s.chars().collect() }
    #[test]
    fn rhyme_before_and_tone() {
        let t = chars("นั่ง");
        let s = g().analyse(&t);
        assert_eq!(s[&0].pieces, vec![Piece::Cells("5".into()), Piece::Text(0, 1), Piece::Text(2, 3)]);
    }
    #[test]
    fn cluster_and_leading_consonant() {
        let s = g().analyse(&chars("กลอง"));
        assert_eq!(s[&0].pieces, vec![Piece::Cells("6".into()), Piece::Text(0, 2)]);
        let s = g().analyse(&chars("ฉลอง"));
        assert_eq!(s[&1].pieces, vec![Piece::Cells("6".into()), Piece::Text(1, 2)]);
        let s = g().analyse(&chars("หวาง"));
        assert_eq!(s[&0].pieces, vec![Piece::Cells("4".into()), Piece::Text(0, 2)]);
    }
    #[test]
    fn syllable_must_end() {
        assert!(g().analyse(&chars("ทางะ")).is_empty());
    }
    #[test]
    fn after_and_lead() {
        let s = g().analyse(&chars("สิ่ง"));
        assert_eq!(s[&0].pieces, vec![Piece::Text(0, 1), Piece::Cells("4i".into())]);
        let s = g().analyse(&chars("เสด็ก"));
        assert_eq!(s[&0].pieces, vec![Piece::Cells("4".into()), Piece::Text(0, 3)]);
    }
}
