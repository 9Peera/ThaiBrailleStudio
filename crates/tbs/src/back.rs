//! Back-translation: braille → print, for a teacher checking a pupil's braille, or an old braille book made
//! text again. Thai grade 1 and 2 reorder and contract what is printed, so no rule can be read backwards; the
//! forward translation is the reference instead. Every word of the lexicon (also inside a text, where grade 2
//! contracts differently), syllables and single characters are translated with the rule set, and the braille
//! is read back by the cheapest sequence of those pieces, words first. Numbers and capital letters are read
//! from their indicators. English words (the SCOWL list) are told from Thai by the capital sign, by whether
//! the Thai reading is made of real words, and by the words around them; a braille word that is a real word in
//! both is kept for the reader to choose.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::RuleSet;

const BLANK: char = '\u{2800}';
const LEXICON: u32 = 10;
const SYLLABLE: u32 = 16;
const CHAR: u32 = 30;
const UNREAD: u32 = 200;

/// English words from SCOWL (Spell Checker Oriented Word Lists, © Kevin Atkinson; see rules/en/README.md).
const ENGLISH: &str = include_str!("../../../rules/en/words.txt");

#[derive(Default)]
struct Node { next: Vec<(char, u32)>, entries: Vec<(u32, u32)> } // (text index, cost), cheapest first

/// Readings kept per braille piece, and partial readings kept per position.
const PER_PIECE: usize = 3;
const BEAM: usize = 6;

/// The reading of one rule set.
pub struct Back {
    nodes: Vec<Node>,
    texts: Vec<String>,
    english: HashMap<String, String>,
    /// Cells of the letters a–z.
    letters: HashMap<char, char>,
    /// Punctuation next to an English word (its braille may differ from next to Thai).
    en_punct: HashMap<String, String>,
    /// The rule set, to check a reading by translating it again.
    set: Option<RuleSet>,
    /// English is contracted (UEB or EBAE grade 2): unknown words are spelt with group signs.
    contracted: bool,
}

/// A braille word read both as Thai and as English.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Choice { pub line: usize, pub cells: String, pub thai: String, pub english: String, pub chosen_english: bool }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read { pub text: String, pub choices: Vec<Choice>, /// Cells no piece matched (kept as braille).
    pub unread: usize, /// Inside a capitals passage (⠠⠠⠠ … ⠠⠄).
    passage: bool,
    /// Words read both ways that the reader has decided: braille word → English.
    pub force: HashMap<String, bool>,
    /// Back-translation corrections: braille word → its print (tbs::corrections).
    pub words: HashMap<String, String> }

pub fn lexicon_words() -> Vec<&'static str> {
    crate::builtin::FILES.iter().find(|(k, _)| *k == "th/lexicon").map(|(_, t)| {
        t.lines().filter_map(|l| { let l = l.trim(); l.strip_prefix('"').and_then(|x| x.strip_suffix("\",").or_else(|| x.strip_suffix('"'))) }).collect()
    }).unwrap_or_default()
}

/// Syllables: initial consonant (or cluster) × vowel × tone × final. Many are not words; they are cheaper than
/// single characters and dearer than words, so they read names and words the lexicon lacks.
fn syllables() -> Vec<String> {
    let initials: Vec<String> = ('ก'..='ฮ').filter(|c| !matches!(c, 'ฃ' | 'ฅ' | 'ฤ' | 'ฦ')).map(String::from)
        .chain(["กร", "กล", "กว", "ขร", "ขล", "ขว", "คร", "คล", "คว", "ตร", "ปร", "ปล", "พร", "พล", "ผล", "หน", "หม", "หล", "หว", "หย", "หร", "หง", "อย"].iter().map(|s| s.to_string())).collect();
    // vowel patterns: C stands for the initial, T for the tone, F for the final
    let open = ["CTะ", "CTา", "CิT", "CีT", "CึT", "CืTอ", "CุT", "CูT", "เCTะ", "เCT", "แCTะ", "แCT", "โCTะ", "โCT", "เCTาะ", "CTอ", "เCืTอ", "เCีTย", "CัTว", "เCTา", "ไCT", "ใCT", "CำT", "เCอT"];
    let closed = ["CัTF", "CTาF", "CิTF", "CีTF", "CึTF", "CืTF", "CุTF", "CูTF", "เCTF", "แCTF", "โCTF", "CTอF", "เCิTF", "เCีTยF", "เCืTอF", "CTวF", "CF"];
    let finals = ["ก", "ด", "บ", "ง", "น", "ม", "ย", "ว"];
    let tones = ["", "่", "้", "๊", "๋"];
    let mut out = vec![];
    for i in &initials {
        for t in tones {
            for v in open { out.push(v.replace('C', i).replace('T', t)); }
            for v in closed { for f in finals { if v.ends_with('F') && (f == "ย" && v.contains('ย') || f == "ว" && v.contains('ว')) { continue } out.push(v.replace('C', i).replace('T', t).replace('F', f)); } }
        }
    }
    out
}

/// The cells of `text[a..b]` in a translation of the whole text, when no cell mixes it with what is around it.
fn cells_of(t: &crate::Translation, a: usize, b: usize) -> Option<String> {
    let mut out = String::new();
    for (c, &(s, e)) in t.cells.chars().zip(&t.sources) {
        if e <= a || s >= b { continue }
        if s < a || e > b { return None }
        out.push(c);
    }
    (!out.is_empty()).then_some(out)
}

/// UEB/EBAE group signs (dots, letters, where in a word: 0 anywhere, 1 start only, 2 inside only).
const GROUPS: &[(&str, &str, u8)] = &[
    ("16", "ch", 0), ("126", "gh", 0), ("146", "sh", 0), ("1456", "th", 0), ("156", "wh", 0), ("1246", "ed", 0), ("12456", "er", 0),
    ("1256", "ou", 0), ("246", "ow", 0), ("34", "st", 0), ("345", "ar", 0), ("346", "ing", 0), ("12346", "and", 0), ("123456", "for", 0),
    ("12356", "of", 0), ("2346", "the", 0), ("23456", "with", 0), ("26", "en", 0), ("35", "in", 0),
    ("23", "be", 1), ("25", "con", 1), ("256", "dis", 1), ("36", "com", 1),
    ("2", "ea", 2), ("23", "bb", 2), ("25", "cc", 2), ("235", "ff", 2), ("2356", "gg", 2),
    ("46-1456", "ence", 2), ("56-1345", "tion", 2), ("46-1345", "sion", 2), ("56-234", "ness", 2), ("46-234", "less", 2), ("56-145", "ound", 2), ("56-2345", "ount", 2), ("46-145", "ance", 2), ("456-1345", "ong", 2), ("56-15", "ence", 2), ("5-1456", "there", 0), ("5-135", "one", 0), ("5-1235", "right", 0), ("5-2345", "time", 0), ("5-125", "here", 0), ("5-145", "day", 0), ("5-15", "ever", 0), ("5-124", "father", 0), ("5-1345", "name", 0), ("5-134", "mother", 0), ("5-1234", "part", 0), ("5-12345", "question", 0), ("5-1236", "under", 0), ("5-2456", "work", 0), ("5-13456", "young", 0),
];

impl Back {
    /// An English word not in the list, from letters and group signs (fewest pieces).
    fn spell(&self, c: &[char]) -> Option<String> {
        static G: OnceLock<Vec<(Vec<char>, &'static str, u8)>> = OnceLock::new();
        let groups = G.get_or_init(|| GROUPS.iter().map(|(d, l, w)| (crate::cells::cells(d).unwrap().chars().collect(), *l, *w)).collect());
        let n = c.len();
        let mut best: Vec<Option<(u32, usize, String)>> = vec![None; n + 1];
        best[0] = Some((0, 0, String::new()));
        for i in 0..n {
            let Some((cost, _, _)) = best[i].clone() else { continue };
            let mut try_ = |j: usize, add: u32, t: String| { if best[j].as_ref().map_or(true, |b| cost + add < b.0) { best[j] = Some((cost + add, i, t)); } };
            if let Some(l) = self.letters.get(&c[i]) { try_(i + 1, 10, l.to_string()); }
            for (g, l, w) in groups {
                let j = i + g.len();
                if j > n || c[i..j] != g[..] { continue }
                if (*w == 1 && i != 0) || (*w == 2 && (i == 0 || j == n)) { continue }
                try_(j, 9, l.to_string());
            }
        }
        let mut parts = vec![];
        let mut j = n;
        while j > 0 { let (_, i, t) = best[j].clone()?; parts.push(t); j = i; }
        parts.reverse();
        Some(parts.concat())
    }

    /// A cell that belongs to an English word (a letter, a group sign, a capital or grade 1 sign).
    fn wordish(&self, x: char) -> bool {
        self.letters.contains_key(&x) || matches!(x, '\u{2820}' | '\u{2830}') || GROUPS.iter().any(|(d, _, w)| *w == 0 && !d.contains('-') && crate::cells::cells(d).map_or(false, |c| c.starts_with(x)))
    }

    fn add(&mut self, cells: &str, text: &str, cost: u32) {
        if cells.is_empty() || cells.contains(BLANK) { return }
        let mut n = 0usize;
        for c in cells.chars() {
            n = match self.nodes[n].next.iter().find(|x| x.0 == c) {
                Some(&(_, k)) => k as usize,
                None => { self.nodes.push(Node::default()); let k = self.nodes.len() - 1; self.nodes[n].next.push((c, k as u32)); k }
            };
        }
        let e = &self.nodes[n].entries;
        if e.iter().any(|&(t, _)| self.texts[t as usize] == text) { return }
        if e.len() >= PER_PIECE && e.last().map_or(false, |&(_, c)| c <= cost) { return }
        self.texts.push(text.to_string());
        let t = self.texts.len() as u32 - 1;
        let e = &mut self.nodes[n].entries;
        let at = e.iter().position(|&(_, c)| c > cost).unwrap_or(e.len());
        e.insert(at, (t, cost));
        e.truncate(PER_PIECE);
    }

    /// The reading of a rule set (a few seconds: the lexicon is translated with it).
    pub fn build(set: &RuleSet) -> Back {
        let mut b = Back { nodes: vec![Node::default()], texts: vec![], english: HashMap::new(), letters: HashMap::new(), en_punct: HashMap::new(), set: None, contracted: false };
        for (l, d) in "abcdefghijklmnopqrstuvwxyz".chars().zip(["1", "12", "14", "145", "15", "124", "1245", "125", "24", "245", "13", "123", "134", "1345", "135", "1234", "12345", "1235", "234", "2345", "136", "1236", "2456", "1346", "13456", "1356"]) {
            b.letters.insert(crate::cells::cells(d).unwrap().chars().next().unwrap(), l);
        }
        // single characters, alone and between Thai letters (punctuation may change there); next to English
        // words they are kept apart
        let chars: Vec<char> = ('\u{0E01}'..='\u{0E5B}').chain('!'..='~').chain('\u{00A1}'..='\u{00FF}').chain(('\u{2010}'..='\u{205E}').filter(|c| !('\u{2018}'..='\u{201F}').contains(c)))
            .chain('\u{2190}'..='\u{21FF}').chain('\u{2200}'..='\u{22FF}').chain('\u{25A0}'..='\u{25FF}').collect();
        for c in chars {
            let s = c.to_string();
            let t = set.translate(&s);
            if !t.unknown.is_empty() { continue }
            // a Thai vowel or tone mark alone is rarely what was written: punctuation of the same cells comes first
            let cost = if crate::thai2::is_thai(c) && !crate::thai2::is_consonant(c) && c != 'ๆ' && !('๐'..='๙').contains(&c) { CHAR + 10 } else { CHAR };
            b.add(&t.cells, &s, cost);
            for ctx in [format!("ก{c}ก"), format!("ก {c} ก"), format!("ก {c}ก"), format!("ก{c} ก"), format!("ก{c}")] {
                let t = set.translate(&ctx);
                let a = ctx.chars().position(|x| x == c).unwrap();
                if let Some(x) = cells_of(&t, a, a + 1) { b.add(&x, &s, cost); }
            }
            // quotes in pairs: the closing one is written differently
            if "\"'".contains(c) {
                for ctx in [format!("{c}กก{c}"), format!("ก {c}กก{c} ก"), format!("{c}ทดสอบ{c}"), format!("ก {c}แมว{c} ก"), format!("ก {c}พิมพ์แล้ว{c} ก"), format!("{c}word{c}"), format!("a {c}word{c} a")] {
                    let t = set.translate(&ctx);
                    let last = ctx.chars().count() - 1 - ctx.chars().rev().position(|x| x == c).unwrap();
                    let first = ctx.chars().position(|x| x == c).unwrap();
                    for a in [first, last] {
                        if let Some(x) = cells_of(&t, a, a + 1) {
                            if ctx.contains("word") { b.en_punct.entry(x).or_insert(s.clone()); } else { b.add(&x, &s, cost); }
                        }
                    }
                }
            }
            if !c.is_alphanumeric() && !crate::thai2::is_thai(c) {
                for ctx in [format!("word{c}"), format!("{c}word"), format!("word{c}word")] {
                    let t = set.translate(&ctx);
                    let a = ctx.chars().position(|x| x == c).unwrap();
                    if let Some(x) = cells_of(&t, a, a + 1) { b.en_punct.entry(x).or_insert(s.clone()); }
                }
            }
        }
        let mut words = lexicon_words();
        // abbreviations written with full stops
        words.extend(["มม.", "ซม.", "กม.", "กก.", "ก.ก.", "ม.", "ล.", "มล.", "ตร.ม.", "พ.ศ.", "ค.ศ.", "จ.ศ.", "ร.ศ.", "น.", "ดร.", "ศ.", "รศ.", "ผศ.", "อ.", "ต.", "จ.", "ถ.", "ร.ร.", "ร.พ.", "ป.", "ม.ค.", "ก.พ.", "มี.ค.", "เม.ย.", "พ.ค.", "มิ.ย.", "ก.ค.", "ส.ค.", "ก.ย.", "ต.ค.", "พ.ย.", "ธ.ค.", "ฯลฯ", "บ.", "หจก.", "สพฐ.", "กทม."]);
        let syl = syllables();
        // translations in parallel: (cells, text, cost)
        let work = |list: &[String], cost: u32, context: bool| -> Vec<(String, String, u32)> {
            let mut out = vec![];
            for w in list {
                let t = set.translate(w);
                if t.unknown.is_empty() { out.push((t.cells, w.clone(), cost)); }
                if context {
                    // a word inside a text: grade 2 contracts some words only there
                    let n = w.chars().count();
                    for (pre, post) in [("และ", ""), ("", "และ"), ("และ", "และ")] {
                        let a = pre.chars().count();
                        let t = set.translate(&format!("{pre}{w}{post}"));
                        if let Some(c) = cells_of(&t, a, a + n) { out.push((c, w.clone(), cost)); }
                    }
                }
            }
            out
        };
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 8);
        let words: Vec<String> = words.iter().map(|s| s.to_string()).collect();
        let english: Vec<String> = ENGLISH.lines().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let results: Vec<(Vec<(String, String, u32)>, Vec<(String, String)>)> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..threads).map(|k| {
                let (words, syl, english, work) = (&words, &syl, &english, &work);
                s.spawn(move || {
                    let part = |v: &[String]| -> Vec<String> { v.iter().skip(k).step_by(threads).cloned().collect() };
                    let mut r = work(&part(words), LEXICON, true);
                    r.extend(work(&part(syl), SYLLABLE, false));
                    let en = part(english).into_iter().filter_map(|w| { let t = set.translate(&w); t.unknown.is_empty().then(|| (t.cells, w)) }).collect();
                    (r, en)
                })
            }).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        // words before syllables: the same braille reads as the word
        let mut all: Vec<(String, String, u32)> = results.iter().flat_map(|r| r.0.iter().cloned()).collect();
        // the same braille for two words of the same kind: the longer (the braille is its contraction)
        all.sort_by(|x, y| x.2.cmp(&y.2).then(y.1.chars().count().cmp(&x.1.chars().count())).then(x.1.cmp(&y.1)));
        for (c, t, cost) in all { b.add(&c, &t, cost); }
        let mut en: Vec<(String, String)> = results.into_iter().flat_map(|r| r.1).collect();
        en.sort_by(|x, y| x.1.len().cmp(&y.1.len()).then(x.1.cmp(&y.1)));
        for (c, w) in en { b.english.entry(c).or_insert(w); }
        b.set = Some(set.clone());
        // contracted English: a word that contracts in this set
        b.contracted = set.translate("the").cells.chars().count() == 1;
        b
    }

    /// What the index holds for some cells (for checking): (text, cost).
    pub fn lookup(&self, cells: &str) -> Option<(String, u32)> {
        let mut n = 0usize;
        for c in cells.chars() { n = self.nodes[n].next.iter().find(|x| x.0 == c)?.1 as usize; }
        self.nodes[n].entries.first().map(|&(t, c)| (self.texts[t as usize].clone(), c))
    }

    /// The reading of a built-in rule set, built once.
    pub fn of(name: &str) -> Result<&'static Back, String> {
        static CACHE: OnceLock<Mutex<HashMap<String, &'static Back>>> = OnceLock::new();
        let cache = CACHE.get_or_init(Default::default);
        if let Some(b) = cache.lock().unwrap().get(name) { return Ok(b); }
        let set = crate::builtin::load(name).map_err(|e| e.to_string())?;
        let b: &'static Back = Box::leak(Box::new(Back::build(&set)));
        cache.lock().unwrap().insert(name.to_string(), b);
        Ok(b)
    }

    /// A number at `i` (⠼, Thai digits ⠠⠼): (text, cells used).
    fn number(&self, c: &[char], i: usize) -> Option<(String, usize)> {
        let ns = '\u{283C}';
        let (thai, start) = if c[i] == ns { (false, i + 1) } else if c[i] == '\u{2820}' && c.get(i + 1) == Some(&ns) { (true, i + 2) } else { return None };
        let digit = |x: char| -> Option<char> { self.letters.get(&x).and_then(|l| "abcdefghij".find(*l)).map(|k| char::from(b"1234567890"[k])) };
        let mut out = String::new();
        let mut k = start;
        while k < c.len() {
            if let Some(d) = digit(c[k]) { out.push(d); k += 1; continue }
            // , and . inside a number (a digit follows)
            let sep = match c[k] { '\u{2802}' => ',', '\u{2832}' => '.', _ => break };
            // Thai digits take their sign again after the separator
            let again = if thai && c.get(k + 1) == Some(&'\u{2820}') && c.get(k + 2) == Some(&ns) { 2 } else { 0 };
            if c.get(k + 1 + again).and_then(|&x| digit(x)).is_none() { break }
            out.push(sep);
            k += 1 + again;
        }
        if out.is_empty() { return None }
        // punctuation after a number (1. 94% 3)) is read as it is beside numbers, not as Thai
        while k < c.len() {
            let Some(j) = (1..=(c.len() - k).min(3)).rev().find(|&j| self.en_punct.contains_key(&c[k..k + j].iter().collect::<String>())) else { break };
            let p = &self.en_punct[&c[k..k + j].iter().collect::<String>()];
            // a full stop or comma only at the end of the word
            if (p == "." || p == ",") && k + j < c.len() { break }
            out.push_str(p);
            k += j;
        }
        if thai { out = out.chars().map(|d| if d.is_ascii_digit() { char::from_u32('๐' as u32 + d.to_digit(10).unwrap()).unwrap() } else { d }).collect(); }
        Some((out, k - i))
    }

    /// The cheapest reading of a run of cells with no blank: (text, cost, every piece a lexicon word, pieces, unread cells).
    fn thai(&self, c: &[char]) -> (String, u32, bool, usize, usize) { self.thai_with(c, &HashMap::new()) }

    /// As `thai`, with corrected words (cells → print) taken before the lexicon, and kept although they do not
    /// translate back to the same cells.
    fn thai_with(&self, c: &[char], extra: &HashMap<String, String>) -> (String, u32, bool, usize, usize) {
        #[derive(Clone)]
        struct St { cost: u32, from: (usize, usize), text: String, words: bool, pieces: usize, unread: usize, fixed: bool }
        let n = c.len();
        let mut beam: Vec<Vec<St>> = vec![vec![]; n + 1];
        beam[0].push(St { cost: 0, from: (0, 0), text: String::new(), words: true, pieces: 0, unread: 0, fixed: false });
        for i in 0..n {
            if beam[i].is_empty() { continue }
            let here = std::mem::take(&mut beam[i]);
            let add = |beam: &mut Vec<Vec<St>>, j: usize, extra: u32, text: String, word: bool, bad: usize, fixed: bool| {
                let real = !text.chars().all(|x| !x.is_alphanumeric() && !crate::thai2::is_thai(x));
                for (k, s) in here.iter().enumerate() {
                    let st = St { cost: s.cost + extra, from: (i, k), text: text.clone(), words: s.words && word, pieces: s.pieces + usize::from(real), unread: s.unread + bad, fixed: s.fixed || fixed };
                    let b = &mut beam[j];
                    if b.len() >= BEAM && b.last().map_or(false, |x| x.cost <= st.cost) { break }
                    let at = b.iter().position(|x| x.cost > st.cost).unwrap_or(b.len());
                    b.insert(at, st);
                    b.truncate(BEAM);
                }
            };
            if let Some((t, k)) = self.number(c, i) { add(&mut beam, i + k, 5, t, true, 0, false); }
            for (cells, text) in extra {
                let k = cells.chars().count();
                if i + k <= n && c[i..i + k].iter().copied().eq(cells.chars()) { add(&mut beam, i + k, LEXICON - 2, text.clone(), true, 0, true); }
            }
            let mut node = 0usize;
            let mut matched = false;
            for j in i..n {
                match self.nodes[node].next.iter().find(|x| x.0 == c[j]) { Some(&(_, k)) => node = k as usize, None => break }
                for &(t, cost) in &self.nodes[node].entries {
                    let text = self.texts[t as usize].clone();
                    // punctuation is most often at the start or end of a braille word ("ทาง:" and "ทางู" are the same cells)
                    let punct = text.chars().all(|x| !x.is_alphanumeric() && !crate::thai2::is_thai(x));
                    let edge = (j + 1 == n && text.chars().all(|x| ".:!?)\"'".contains(x))) || (i == 0 && text.chars().all(|x| "(\"'".contains(x)));
                    let cost = if punct && edge { 6 } else { cost };
                    add(&mut beam, j + 1, cost, text, cost == LEXICON || punct, 0, false);
                    matched = true;
                }
            }
            if !matched || here[0].unread > 0 { add(&mut beam, i + 1, UNREAD, c[i].to_string(), false, 1, false); }
            beam[i] = here;
        }
        let path = |k: usize| -> (String, bool) {
            let mut parts = vec![];
            let (mut j, mut k) = (n, k);
            let mut words = true;
            while j > 0 { let s = &beam[j][k]; words &= s.words; parts.push(s.text.clone()); (j, k) = s.from; }
            parts.reverse();
            (parts.concat(), words)
        };
        if beam[n].is_empty() { return (c.iter().collect(), UNREAD * n as u32, false, n, n) }
        // the cheapest reading that translates back to the same braille; else the cheapest
        let want: String = c.iter().collect();
        let pick = self.set.as_ref().and_then(|set| (0..beam[n].len()).find(|&k| beam[n][k].fixed || set.translate(&path(k).0).cells == want)).unwrap_or(0);
        let (text, words) = path(pick);
        let s = &beam[n][pick];
        (text, s.cost, words, s.pieces, s.unread)
    }

    /// English with signs inside (Ctrl+O, e-mail, NVDA+Alt): letter runs and the punctuation between them.
    fn english(&self, c: &[char]) -> Option<String> {
        if let Some(w) = self.english_word(c) { return Some(w) }
        let mut out = String::new();
        let mut i = 0;
        let mut any_cap = false;
        while i < c.len() {
            if let Some((t, k)) = self.number(c, i) { out.push_str(&t); i += k; continue }
            // a run of letters; a capital sign inside starts a new run (OpenTyphoon)
            let mut j = i;
            while j < c.len() && c[j] == '\u{2820}' { j += 1; }
            while j < c.len() && self.letters.contains_key(&c[j]) { j += 1; }
            if j > i {
                any_cap |= c[i] == '\u{2820}';
                let run = &c[i..j];
                let single = run.iter().filter(|x| self.letters.contains_key(x)).count() == 1;
                let w = if single { run.iter().filter_map(|x| self.letters.get(x)).collect::<String>() } else { self.english_word(run)? };
                let w = if run.starts_with(&['\u{2820}', '\u{2820}']) || (single && run[0] == '\u{2820}') { w.to_uppercase() } else { w };
                out.push_str(&w);
                i = j;
                continue;
            }
            let k = (1..=(c.len() - i).min(3)).rev().find(|&k| self.en_punct.contains_key(&c[i..i + k].iter().collect::<String>()))?;
            out.push_str(&self.en_punct[&c[i..i + k].iter().collect::<String>()]);
            i += k;
        }
        any_cap.then_some(out)
    }

    /// An English word: with a capital sign it is English whatever it spells; else from the word list.
    fn english_word(&self, c: &[char]) -> Option<String> {
        let cap = '\u{2820}';
        let g1 = '\u{2830}';
        // the grade 1 indicator (⠰, ⠰⠰) says what follows is letters, not contractions
        let mut c = c;
        let mut grade1 = false;
        while c.first() == Some(&g1) { c = &c[1..]; grade1 = true; }
        let (caps, rest) = if c.starts_with(&[cap, cap]) { (2, &c[2..]) } else if c.first() == Some(&cap) { (1, &c[1..]) } else { (0, c) };
        let mut rest = rest;
        while rest.first() == Some(&g1) { rest = &rest[1..]; grade1 = true; }
        if rest.is_empty() { return None }
        let key: String = rest.iter().collect();
        let letters = || rest.iter().map(|x| self.letters.get(x).copied()).collect::<Option<String>>();
        let word = match self.english.get(&key) {
            Some(w) if !(grade1 && rest.len() == 1) => w.clone(),
            _ if grade1 => letters()?,
            // spelt with group signs: weak (marked with \u{1}), as Thai words can look like it
            _ if caps > 0 => letters().or_else(|| if self.contracted { self.spell(rest).map(|w| format!("\u{1}{w}")) } else { None })?,
            _ => return None,
        };
        let (weak, word) = match word.strip_prefix('\u{1}') { Some(w) => ("\u{1}", w.to_string()), None => ("", word) };
        Some(weak.to_string() + &match caps {
            2 => word.to_uppercase(),
            1 => { let mut ch = word.chars(); ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default() }
            _ => word,
        })
    }

    /// Punctuation next to an English word: the English readings first (longest first), else as Thai.
    fn punct(&self, c: &[char]) -> (String, usize) {
        let mut out = String::new();
        let mut unread = 0;
        let mut i = 0;
        while i < c.len() {
            if let Some(k) = (1..=(c.len() - i).min(3)).rev().find(|&k| self.en_punct.contains_key(&c[i..i + k].iter().collect::<String>())) {
                out.push_str(&self.en_punct[&c[i..i + k].iter().collect::<String>()]);
                i += k;
                continue;
            }
            let j = (i + 1..=c.len()).find(|&j| j == c.len() || (1..=3).any(|k| j + k <= c.len() && self.en_punct.contains_key(&c[j..j + k].iter().collect::<String>()))).unwrap();
            let (t, _, _, _, u) = self.thai(&c[i..j]);
            out.push_str(&t);
            unread += u;
            i = j;
        }
        (out, unread)
    }

    /// A line of braille (cells; blanks are spaces) as print. A braille word is English with a capital sign,
    /// or when it is an English word and its Thai reading is not one word of the lexicon; a word that is a word
    /// in both goes with its neighbours (English beside English) and is listed for the reader.
    pub fn line(&self, cells: &str, line_no: usize, prev_english: &mut bool, out: &mut Read) -> String {
        struct W { chunk: String, thai: String, unread: usize, en: Option<String>, lead: usize, trail: usize, sure: Option<bool> }
        let mut ws: Vec<W> = vec![];
        for chunk in cells.split(BLANK).filter(|c| !c.is_empty()) {
            if let Some(t) = out.words.get(chunk) {
                ws.push(W { chunk: chunk.to_string(), thai: t.clone(), unread: 0, en: None, lead: 0, trail: 0, sure: Some(false) });
                continue;
            }
            let cap = '\u{2820}';
            let all: Vec<char> = chunk.chars().collect();
            // a capitals passage: ⠠⠠⠠ starts it, ⠠⠄ ends it; every word in it is in capitals
            let mut c: &[char] = &all;
            if c.starts_with(&[cap, cap, cap]) { out.passage = true; c = &c[3..]; }
            let in_passage = out.passage;
            let mut ends = false;
            if in_passage { if let Some(p) = c.windows(2).position(|w| w == [cap, '\u{2804}']) { ends = true; let _ = p; } }
            if in_passage && !c.is_empty() {
                let (body, tail): (Vec<char>, Vec<char>) = match c.windows(2).rposition(|w| w == [cap, '\u{2804}']) { Some(p) => (c[..p].to_vec(), c[p + 2..].to_vec()), None => (c.to_vec(), vec![]) };
                let lead = body.iter().take_while(|x| !self.letters.contains_key(x)).count();
                let trail = body[lead..].iter().rev().take_while(|x| !self.letters.contains_key(x)).count();
                let core = &body[lead..body.len() - trail];
                let word: Option<String> = if core.is_empty() { None } else {
                    self.english(core).or_else(|| core.iter().map(|x| self.letters.get(x).copied()).collect::<Option<String>>()).map(|w| w.to_uppercase())
                };
                if let Some(w) = word {
                    let (a, u1) = self.punct(&body[..lead]);
                    let (z, u2) = self.punct(&body[body.len() - trail..]);
                    let (t, u3) = self.punct(&tail);
                    out.unread += u1 + u2 + u3;
                    if ends { out.passage = false; }
                    ws.push(W { chunk: chunk.to_string(), thai: String::new(), unread: 0, en: Some(format!("{a}{w}{z}{t}")), lead: 0, trail: 0, sure: Some(true) });
                    continue;
                }
                // a word that cannot be English ends the passage (the terminator is not always written)
                out.passage = false;
            }
            let lead = c.iter().take_while(|x| !self.wordish(**x)).count().min(c.len());
            let trail = c[lead..].iter().rev().take_while(|x| !self.wordish(**x)).count();
            let core = &c[lead..c.len() - trail];
            let (thai, _, all_words, pieces, unread) = self.thai_with(c, &out.words);
            let en = if core.is_empty() || c[..=lead.min(c.len() - 1)].contains(&'\u{283C}') { None } else { self.english(core) };
            let weak = en.as_ref().map_or(false, |e| e.contains('\u{1}'));
            let en = en.map(|e| e.replace('\u{1}', ""));
            // a Thai reading made of lexicon words is as likely as an English word: the neighbours decide
            let thai_real = all_words && unread == 0 && pieces <= 3;
            let marked = matches!(core.first(), Some('\u{2820}') | Some('\u{2830}'));
            let sure = match &en {
                None => Some(false),
                // dots 5-6 also start Thai grade 2 contractions (สั้น): only a capital sign decides by itself
                Some(_) if marked && !(thai_real && (weak || core.first() == Some(&'\u{2830}'))) => Some(true),
                Some(_) if !thai_real => Some(true),
                Some(_) => None,
            };
            ws.push(W { chunk: chunk.to_string(), thai, unread, en, lead, trail, sure });
        }
        // undecided words take the side of the nearest decided neighbour before or after (Thai when none is English)
        let n = ws.len();
        let decided: Vec<Option<bool>> = ws.iter().map(|w| w.sure).collect();
        let mut words = vec![];
        for k in 0..n {
            let english = match decided[k] {
                Some(e) => e,
                None if out.force.contains_key(&ws[k].chunk) => out.force[&ws[k].chunk],
                None => {
                    let before = if k == 0 { Some(*prev_english) } else { decided[..k].iter().rev().flatten().next().copied() };
                    let after = decided[k + 1..].iter().flatten().next().copied();
                    before == Some(true) || after == Some(true)
                }
            };
            let w = &ws[k];
            if decided[k].is_none() {
                out.choices.push(Choice { line: line_no, cells: w.chunk.clone(), thai: w.thai.clone(), english: w.en.clone().unwrap(), chosen_english: english });
            }
            let text = if english {
                let c: Vec<char> = w.chunk.chars().collect();
                let (a, u1) = self.punct(&c[..w.lead]);
                let (z, u2) = self.punct(&c[c.len() - w.trail..]);
                out.unread += u1 + u2;
                format!("{a}{}{z}", w.en.as_ref().unwrap())
            } else { out.unread += w.unread; w.thai.clone() };
            *prev_english = english;
            words.push((text, w.chunk.clone(), english));
        }
        // grade 2 writes a blank where print has none (after some contractions): a blank between Thai words goes
        // when the words written together translate to the same braille
        let mut out_text = String::new();
        for (k, (t, chunk, en)) in words.iter().enumerate() {
            if k > 0 {
                let (pt, pc, pen) = &words[k - 1];
                let thai_pair = !en && !pen && pt.chars().last().map_or(false, crate::thai2::is_thai) && t.chars().next().map_or(false, crate::thai2::is_thai);
                // (when the text with a space gives the same braille, the blank is the one grade 2 adds)
                let joined = thai_pair && self.set.as_ref().map_or(false, |set| set.translate(&format!("{pt}{t}")).cells == format!("{pc}{BLANK}{chunk}"));
                if !joined { out_text.push(' '); }
            }
            out_text.push_str(t);
        }
        out_text
    }

    /// Braille text (lines of cells) as print, line for line.
    pub fn text(&self, braille: &str) -> Read { self.text_with(braille, HashMap::new()) }

    /// As `text`, with the reader's choices for words read both ways.
    pub fn text_with(&self, braille: &str, force: HashMap<String, bool>) -> Read {
        let mut r = Read { force, ..Default::default() };
        let mut en = false;
        let lines: Vec<String> = braille.lines().enumerate().map(|(i, l)| self.line(l, i, &mut en, &mut r)).collect();
        r.text = lines.join("\n");
        r
    }

    /// Braille pages (as laid out for an embosser) as print text: page numbers and running heads dropped, a
    /// print page line becomes [[หน้า n]], lines broken across the page joined back into paragraphs (Thai to Thai
    /// with no space), an indented line starts a paragraph, a centred line stands alone (a heading).
    pub fn pages(&self, pages: &[Vec<String>]) -> Read { self.pages_with(pages, HashMap::new()) }

    /// As `pages`, with the reader's choices for words read both ways.
    pub fn pages_with(&self, pages: &[Vec<String>], force: HashMap<String, bool>) -> Read { self.pages_corrected(pages, force, HashMap::new()) }

    /// As `pages_with`, with back-translation corrections (braille word → print).
    pub fn pages_corrected(&self, pages: &[Vec<String>], force: HashMap<String, bool>, words: HashMap<String, String>) -> Read {
        let mut r = Read { force, words, ..Default::default() };
        let mut en = false;
        let mut paras: Vec<String> = vec![];
        let mut open = false;
        let mut line_no = 0;
        let mut prev_len = 0usize;
        let mut print_page: Option<String> = None;
        // a print page marker goes into the paragraph it falls in
        let mark = |paras: &mut Vec<String>, open: bool, p: String| {
            let m = format!("[[หน้า {p}]]");
            match paras.last_mut() { Some(last) if open => last.push_str(&m), _ => paras.push(m) }
        };
        for page in pages {
            let width = page.iter().map(|l| l.trim_end_matches(BLANK).chars().count()).max().unwrap_or(0);
            for (k, raw) in page.iter().enumerate() {
                line_no += 1;
                let l = raw.trim_end_matches(BLANK);
                if l.is_empty() { open = false; continue }
                let lead = l.chars().take_while(|c| *c == BLANK).count();
                let body: String = l.chars().skip(lead).collect();
                // the top line with the page number(s) and running head, or a page number alone at the bottom
                if (k == 0 || k + 1 == page.len()) && self.page_line(&body) {
                    // numbers at both ends of the top line: the right one is the print page
                    if k == 0 {
                        let c: Vec<char> = body.chars().collect();
                        let left = self.number(&c, 0).is_some();
                        let right = c.iter().rposition(|x| *x == BLANK).and_then(|p| self.number(&c, p + 1).filter(|(_, n)| p + 1 + n == c.len()).map(|x| x.0));
                        if let (true, Some(p)) = (left, right) {
                            if print_page.as_deref() != Some(p.as_str()) { print_page = Some(p.clone()); if paras.is_empty() { paras.push(format!("[[หน้า {p}]]")); } else { mark(&mut paras, open, p); } }
                        }
                    }
                    continue
                }
                // a print page line: dots 3-6 to a number
                if let Some(p) = self.print_page(&body) { print_page = Some(p.clone()); mark(&mut paras, open, p); continue }
                let text = self.line(&body, line_no - 1, &mut en, &mut r);
                let len = body.chars().count();
                let centred = lead >= 3 && width > 0 && (lead as i64 - (width as i64 - (lead + len) as i64)).abs() <= 2;
                if centred { paras.push(text); open = false; continue }
                // a new paragraph: indented, a list item, or the line above stopped short (this line's first word
                // would have fitted on it)
                let first_word = body.split(BLANK).next().map_or(0, |w| w.chars().count());
                let short_above = width > 0 && prev_len + 1 + first_word <= width;
                let list = { let t = text.trim_start(); let k = t.chars().take_while(|c| c.is_ascii_digit() || ('๐'..='๙').contains(c) || ('ก'..='ฮ').contains(c)).count();
                    (k > 0 && k <= 3 && matches!(t.chars().nth(k), Some('.') | Some(')')) && t.chars().nth(k + 1) == Some(' ')) || t.starts_with("- ") || t.starts_with("• ") };
                let new_para = !open || lead >= 1 || short_above || list;
                prev_len = lead + len;
                if new_para { paras.push(text); }
                else if let Some(last) = paras.last_mut() {
                    // the character before a print page marker the paragraph ends with
                    let bare = if last.ends_with("]]") { last.rfind("[[").map_or(last.as_str(), |k| &last[..k]) } else { last.as_str() };
                    let a = bare.chars().last().unwrap_or(' ');
                    let b = text.chars().next().unwrap_or(' ');
                    if !(crate::thai2::is_thai(a) && crate::thai2::is_thai(b)) { last.push(' '); }
                    last.push_str(&text);
                }
                open = true;
            }
            open = open && true;
        }
        r.text = paras.join("\n");
        r
    }

    /// A line that is only page numbers and a running head: a braille number at the left or the right end,
    /// with blanks between the parts.
    fn page_line(&self, body: &str) -> bool {
        let c: Vec<char> = body.chars().collect();
        let starts = self.number(&c, 0).map_or(false, |(_, k)| k == c.len() || c.get(k) == Some(&BLANK));
        let ends = c.iter().rposition(|x| *x == BLANK).map_or(false, |p| self.number(&c, p + 1).map_or(false, |(_, k)| p + 1 + k == c.len()));
        let gaps = body.contains("\u{2800}\u{2800}");
        (starts && (c.len() <= 6 || gaps)) || (ends && gaps) || (starts && ends)
    }

    fn print_page(&self, body: &str) -> Option<String> {
        let c: Vec<char> = body.chars().collect();
        let dashes = c.iter().take_while(|x| **x == '\u{2824}').count();
        if dashes < 4 { return None }
        let p = c.iter().rposition(|x| *x == BLANK)?;
        let (n, k) = self.number(&c, p + 1)?;
        (p + 1 + k == c.len()).then_some(n)
    }
}

/// Braille pages from a file: BRF (braille ASCII, form feeds between pages), PEF, or Unicode braille text.
pub fn read_pages(bytes: &[u8]) -> Result<Vec<Vec<String>>, String> {
    let text = crate::document::decode(bytes);
    if text.contains("<pef") {
        let mut pages = vec![];
        for page in text.split("<page").skip(1) {
            let page = page.split("</page>").next().unwrap_or("");
            let rows: Vec<String> = page.split("<row").skip(1).map(|r| {
                let r = r.split_once('>').map(|x| x.1).unwrap_or("");
                if r.trim_start().starts_with('/') || r.is_empty() { String::new() } else { r.split("</row>").next().unwrap_or("").to_string() }
            }).collect();
            pages.push(rows);
        }
        if pages.is_empty() { return Err(crate::tr!("ไฟล์ PEF ไม่มีหน้า", "The PEF file has no pages").into()) }
        return Ok(pages);
    }
    let unicode = text.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c));
    const A: &[u8] = b" A1B'K2L@CIF/MSP\"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\\0Z7(_?W]#Y)=";
    let to_cells = |l: &str| -> String {
        if unicode { return l.to_string() }
        l.chars().map(|c| {
            let u = c.to_ascii_uppercase();
            match A.iter().position(|&x| x as char == u) { Some(k) => char::from_u32(0x2800 + k as u32).unwrap(), None => if c == '`' { '\u{2808}' } else if c == '{' { '\u{282A}' } else if c == '|' { '\u{2833}' } else if c == '}' { '\u{283B}' } else if c == '~' { '\u{2818}' } else { c } }
        }).collect()
    };
    let pages: Vec<Vec<String>> = text.replace("\r\n", "\n").split('\x0c').map(|p| {
        let mut lines: Vec<String> = p.split('\n').map(|l| to_cells(l.trim_end_matches('\r'))).collect();
        while lines.first().map_or(false, |l| l.is_empty()) && lines.len() > 1 { lines.remove(0); }
        while lines.last().map_or(false, |l| l.is_empty()) { lines.pop(); }
        lines
    }).filter(|p| !p.is_empty()).collect();
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_pieces() {
        let set = RuleSet::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules"), "th/g1").unwrap();
        let mut b = Back { nodes: vec![Node::default()], texts: vec![], english: HashMap::new(), letters: HashMap::new(), en_punct: HashMap::new(), set: None, contracted: false };
        for (l, d) in "abcdefghij".chars().zip(["1", "12", "14", "145", "15", "124", "1245", "125", "24", "245"]) { b.letters.insert(crate::cells::cells(d).unwrap().chars().next().unwrap(), l); }
        for w in ["แมว", "กิน", "ปลา", "ก", "น"] { let t = set.translate(w); b.add(&t.cells, w, if w.chars().count() > 1 { LEXICON } else { CHAR }); }
        let braille = set.translate("แมวกินปลา 12 ๑,๒๐๐").cells;
        let r = b.text(&braille);
        assert_eq!(r.text, "แมวกินปลา 12 ๑,๒๐๐");
        let p = read_pages("A1B\r\n\x0cK2L\r\n".as_bytes()).unwrap();
        assert_eq!(p, vec![vec!["⠁⠂⠃".to_string()], vec!["⠅⠆⠇".to_string()]]);
    }
}
