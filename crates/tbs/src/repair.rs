//! Thai text from OCR or PDF extraction repaired: floating vowels and tone marks (ตัวอักษรลอย) and spaces that
//! split words. Text people wrote (HTML, Word, typing) does not come through here.
//!
//! Spaces are of two kinds. An uncertain one (a single OCR space, a gap the PDF layout was not sure of, U+2009)
//! goes when the best dictionary segmentation of the joined text puts a word across it (ประ ดิษฐ์ → ประดิษฐ์,
//! but ไม่ ได้ stays). A certain one goes only when joining turns unknown fragments into words (สำห รับ →
//! สำหรับ). Marks: a space before a vowel or mark that cannot start a syllable goes (เห็ น → เห็น), a space after
//! a leading vowel goes (เ ป็น → เป็น), marks written before their consonant move after it (เ่ก → เก่), and
//! marks with nothing to sit on are dropped.

use std::collections::HashSet;
use std::sync::OnceLock;

use crate::pdf::UNCERTAIN;

const CERTAIN: char = '\u{2002}';

fn combining(c: char) -> bool { c == 'ั' || ('ิ'..='ฺ').contains(&c) || ('็'..='๎').contains(&c) }
fn following_vowel(c: char) -> bool { matches!(c, 'ะ' | 'า' | 'ำ' | 'ๅ') }
fn leading_vowel(c: char) -> bool { ('เ'..='ไ').contains(&c) }
fn consonant(c: char) -> bool { ('ก'..='ฮ').contains(&c) }
fn thai_letter(c: char) -> bool { ('ก'..='ๅ').contains(&c) || ('็'..='๎').contains(&c) }
fn space(c: char) -> bool { matches!(c, ' ' | '\t' | '\u{a0}') || c == UNCERTAIN || c == CERTAIN }

struct Words { set: HashSet<String>, max: usize }

fn words() -> &'static Words {
    static W: OnceLock<Words> = OnceLock::new();
    W.get_or_init(|| {
        let set: HashSet<String> = crate::back::lexicon_words().into_iter().map(|s| s.to_string()).collect();
        let max = set.iter().map(|w| w.chars().count()).max().unwrap_or(0).min(30);
        Words { set, max }
    })
}

/// Maximal matching: the fewest characters outside dictionary words, then the fewest words: (cut positions,
/// unknown characters).
fn segment(s: &[char]) -> (HashSet<usize>, usize) {
    let w = words();
    let n = s.len();
    let mut best: Vec<Option<(usize, usize, usize)>> = vec![None; n + 1]; // (unknown, words, from)
    best[0] = Some((0, 0, 0));
    for i in 0..n {
        let Some((u, k, _)) = best[i] else { continue };
        let mut relax = |j: usize, du: usize| { let c = (u + du, k + 1, i); if best[j].map_or(true, |b| (c.0, c.1) < (b.0, b.1)) { best[j] = Some(c); } };
        relax(i + 1, 1);
        let mut t = String::new();
        for j in i..n.min(i + w.max) { t.push(s[j]); if j > i && w.set.contains(&t) { relax(j + 1, 0); } }
    }
    let mut cuts = HashSet::new();
    let mut j = n;
    while j > 0 { let (_, _, i) = best[j].unwrap(); cuts.insert(i); j = i; }
    (cuts, best[n].map_or(n, |b| b.0))
}

/// The words of a Thai run by maximal matching with the dictionary and `extra` words (corrections), which win
/// over dictionary words of the same span: (start, end) in characters.
pub fn words_with(s: &[char], extra: &HashSet<String>) -> Vec<(usize, usize)> {
    let w = words();
    let max = w.max.max(extra.iter().map(|x| x.chars().count()).max().unwrap_or(0));
    let n = s.len();
    // (unknown characters, words, extra words used negated, from)
    let mut best: Vec<Option<(usize, usize, isize, usize)>> = vec![None; n + 1];
    best[0] = Some((0, 0, 0, 0));
    for i in 0..n {
        let Some((u, k, x, _)) = best[i] else { continue };
        let mut relax = |j: usize, du: usize, dx: isize| { let c = (u + du, k + 1, x - dx, i); if best[j].map_or(true, |b| (c.0, c.1, c.2) < (b.0, b.1, b.2)) { best[j] = Some(c); } };
        relax(i + 1, 1, 0);
        let mut t = String::new();
        for j in i..n.min(i + max) {
            t.push(s[j]);
            let ex = extra.contains(&t);
            if ex { relax(j + 1, 0, 1); } else if j > i && w.set.contains(&t) { relax(j + 1, 0, 0); }
        }
    }
    let mut out = vec![];
    let mut j = n;
    while j > 0 { let (_, _, _, i) = best[j].unwrap(); out.push((i, j)); j = i; }
    out.reverse();
    out
}

#[derive(Debug, Default, PartialEq)]
pub struct Repaired { pub text: String, pub spaces_removed: usize, pub marks_moved: usize, pub marks_dropped: usize }

/// `ocr`: plain single spaces are uncertain (Tesseract). `keep_at_word_boundary`: an uncertain gap between two
/// words stays (false for gaps measured from boxes, where real Thai spaces are wider).
pub fn repair(text: &str, ocr: bool, keep_at_word_boundary: bool) -> Repaired {
    let mut r = Repaired::default();
    let lines: Vec<String> = text.replace('\r', "").split('\n').map(|line| {
        let m = marks(line, &mut r);
        let (norm, _) = crate::normalize::normalize(&m.chars().collect::<Vec<_>>());
        let m: String = norm.into_iter().filter(|c| *c != '\u{200b}').collect();
        spaces(&m, ocr, keep_at_word_boundary, &mut r)
    }).collect();
    r.text = lines.join("\n");
    r
}

fn marks(s: &str, r: &mut Repaired) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(c.len());
    let mut i = 0;
    while i < c.len() {
        let x = c[i];
        if space(x) {
            let mut j = i;
            while j < c.len() && space(c[j]) { j += 1; }
            let last = out.last().copied().unwrap_or('\0');
            if j < c.len() && (combining(c[j]) || following_vowel(c[j])) && thai_letter(last) { r.spaces_removed += j - i; i = j; continue }
            if j < c.len() && consonant(c[j]) && leading_vowel(last) { r.spaces_removed += j - i; i = j; continue }
            out.push(x);
            i += 1;
            continue;
        }
        if combining(x) {
            let prev = out.last().copied().unwrap_or('\0');
            if leading_vowel(prev) {
                let mut k = i;
                while k < c.len() && combining(c[k]) { k += 1; }
                if k < c.len() && consonant(c[k]) {
                    out.push(c[k]);
                    out.extend_from_slice(&c[i..k]);
                    r.marks_moved += k - i;
                    i = k + 1;
                    continue;
                }
            }
            if !thai_letter(prev) || leading_vowel(prev) { r.marks_dropped += 1; i += 1; continue }
        }
        out.push(x);
        i += 1;
    }
    out.into_iter().collect()
}

fn spaces(s: &str, ocr: bool, keep: bool, r: &mut Repaired) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut parts: Vec<Vec<char>> = vec![vec![]];
    let mut uncertain: Vec<bool> = vec![];
    let mut i = 0;
    while i < c.len() {
        if !space(c[i]) { parts.last_mut().unwrap().push(c[i]); i += 1; continue }
        let mut j = i;
        while j < c.len() && space(c[j]) { j += 1; }
        let raw = &c[i..j];
        uncertain.push(raw.iter().all(|x| *x == UNCERTAIN) || (ocr && raw == [' ']));
        parts.push(vec![]);
        i = j;
    }
    let g = uncertain.len();
    let thai_both: Vec<bool> = (0..g).map(|k| {
        let (a, b) = (parts[k].last().copied(), parts[k + 1].first().copied());
        matches!((a, b), (Some(a), Some(b)) if thai_letter(a) && thai_letter(b) && !matches!(a, 'ๆ' | 'ฯ') && !matches!(b, 'ๆ' | 'ฯ'))
    }).collect();
    let last_run = |p: &[char]| -> Vec<char> { let k = p.iter().rposition(|c| !thai_letter(*c)).map_or(0, |k| k + 1); p[k..].to_vec() };
    let first_run = |p: &[char]| -> Vec<char> { let k = p.iter().position(|c| !thai_letter(*c)).unwrap_or(p.len()); p[..k].to_vec() };
    let have_words = !words().set.is_empty();
    let mut join = vec![false; g];
    // certain gaps: join only when that makes words of unknown fragments
    for k in 0..g {
        if thai_both[k] && !uncertain[k] && have_words {
            let (a, b) = (last_run(&parts[k]), first_run(&parts[k + 1]));
            let ab: Vec<char> = a.iter().chain(b.iter()).copied().collect();
            join[k] = segment(&ab).1 < segment(&a).1 + segment(&b).1;
        }
    }
    // uncertain gaps: one decision for the chain they connect
    let mut k = 0;
    while k < g {
        if !(thai_both[k] && uncertain[k]) { k += 1; continue }
        let mut h = k;
        while h < g && thai_both[h] && uncertain[h] { h += 1; }
        let mut joined: Vec<char> = vec![];
        let mut at = vec![];
        for m in k..=h {
            let piece = if m == k { last_run(&parts[m]) } else if m == h { first_run(&parts[m]) } else { parts[m].clone() };
            if m > k { at.push(joined.len()); }
            joined.extend(piece);
        }
        let cuts = if have_words { segment(&joined).0 } else { HashSet::new() };
        for m in k..h { join[m] = !keep || !have_words || !cuts.contains(&at[m - k]); }
        k = h;
    }
    let mut out: String = parts[0].iter().collect();
    for k in 0..g {
        if join[k] { r.spaces_removed += 1; } else { out.push(' '); }
        out.extend(parts[k + 1].iter());
    }
    out.trim().to_string()
}

#[cfg(all(test, feature = "builtin-rules"))]
mod tests {
    use super::*;
    #[test]
    fn floating_marks_and_spaces() {
        assert_eq!(repair("เห ็น เ ป็น เ่กง", false, true).text, "เห็น เป็น เก่ง");
        assert_eq!(repair("ประ ดิษฐ์ โดย", true, true).text, "ประดิษฐ์ โดย");
        assert_eq!(repair("สำห รับ", false, true).text, "สำหรับ");
        assert_eq!(repair("ไม่\u{2009}ได้", false, true).text, "ไม่ ได้");
        assert_eq!(repair("ไม่\u{2009}ได้", false, false).text, "ไม่ได้");
        assert_eq!(repair("แมว กิน ปลา", false, true).text, "แมว กิน ปลา");
    }
}
