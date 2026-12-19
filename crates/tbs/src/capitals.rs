//! Capital letter indicators, worked out before the rules run.
//!
//! The rules translate an uppercase letter like its lowercase one; this pass decides where the
//! capital indicators go and the translator writes them in at those positions:
//!
//! * a single capital letter → `letter`; a run of two or more → `word` (and `word_end` when the
//!   run is followed by a lowercase letter in the same word: "IDs");
//! * three or more words in a row that have capitals and no lowercase letters → `passage` before
//!   the first capital and `passage_end` after the last of those words;
//! * caseless letters (Thai) neither start nor end capitals: inside a word that has capitals they
//!   continue a run ("Aกข") or, after a hyphen or other mark, form a run of their own ("AB-กข");
//!   a word of caseless letters only takes no indicator and does not break a passage.

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Capitals {
    pub letter: String,
    pub word: String,
    pub word_end: String,
    pub passage: String,
    pub passage_end: String,
    pub passage_words: usize,
    pub upper: usize,
    pub lower: usize,
    pub caseless: usize,
    /// Cells a rule may write before the capital indicator (the grade 1 indicator: ⠰⠠⠃), one or more.
    pub before_caps: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum K { Upper, Lower, Caseless, Other }

impl Capitals {
    /// Indicator cells to write before each position (a position may equal the text length).
    pub fn marks(&self, text: &[char], class: &dyn Fn(usize, char) -> bool) -> BTreeMap<usize, String> {
        let kind = |c: char| {
            if class(self.upper, c) { K::Upper } else if class(self.lower, c) { K::Lower } else if class(self.caseless, c) { K::Caseless } else { K::Other }
        };
        let kinds: Vec<K> = text.iter().map(|&c| kind(c)).collect();
        let mut marks: BTreeMap<usize, String> = BTreeMap::new();
        let put = |m: &mut BTreeMap<usize, String>, at: usize, cells: &str| m.entry(at).or_default().push_str(cells);

        // words: runs of characters other than white space
        let mut words = Vec::new();
        let mut i = 0;
        while i < text.len() {
            if text[i].is_whitespace() { i += 1; continue; }
            let s = i;
            while i < text.len() && !text[i].is_whitespace() { i += 1; }
            words.push((s, i));
        }
        let has = |(s, e): (usize, usize), k: K| kinds[s..e].contains(&k);

        // passages
        let mut in_passage = vec![false; words.len()];
        if self.passage_words > 0 {
            let mut run: Vec<usize> = Vec::new();
            let close = |run: &mut Vec<usize>, marks: &mut BTreeMap<usize, String>, in_passage: &mut Vec<bool>| {
                if run.len() >= self.passage_words {
                    let (s, e) = (words[run[0]], words[*run.last().unwrap()]);
                    let first = (s.0..s.1).find(|&j| kinds[j] == K::Upper).unwrap();
                    put(marks, first, &self.passage);
                    put(marks, e.1, &self.passage_end);
                    for w in run[0]..=*run.last().unwrap() { in_passage[w] = true; }
                }
                run.clear();
            };
            for (wi, &w) in words.iter().enumerate() {
                if has(w, K::Lower) {
                    close(&mut run, &mut marks, &mut in_passage);
                } else if has(w, K::Upper) {
                    run.push(wi);
                }
            }
            close(&mut run, &mut marks, &mut in_passage);
        }

        // words and letters outside passages
        for (wi, &(s, e)) in words.iter().enumerate() {
            if in_passage[wi] || !has((s, e), K::Upper) { continue; }
            let mut active = false;
            let mut j = s;
            while j < e {
                match kinds[j] {
                    K::Lower => { active = false; j += 1; }
                    K::Other => { j += 1; }
                    K::Upper | K::Caseless => {
                        let seg_start = j == s || kinds[j - 1] == K::Other;
                        if kinds[j] == K::Caseless && !(active && seg_start) { j += 1; continue; }
                        let r = j;
                        while j < e && matches!(kinds[j], K::Upper | K::Caseless) { j += 1; }
                        let len = j - r;
                        let upper = kinds[r..j].contains(&K::Upper);
                        if len >= 2 {
                            put(&mut marks, r, &self.word);
                            if j < e && kinds[j] == K::Lower { put(&mut marks, j, &self.word_end); }
                        } else if upper {
                            put(&mut marks, r, &self.letter);
                        }
                        active = true;
                    }
                }
            }
        }
        marks
    }
}
