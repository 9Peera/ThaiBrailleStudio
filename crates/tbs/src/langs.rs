//! Steps that prepare text of a language for its braille rules, each keeping for every character the place
//! of the character it came from (so translation sources still point into the text as given).
//!
//! - `vi-tones`: Vietnamese tone marks taken off their vowel and written as a tone letter before the vowel
//!   nucleus of the syllable (after its initial consonants; after the u of qu and the i of gi), as Vietnamese
//!   braille writes them. The tone letters are private characters (TONE_*) the rules give cells.
//! - `zh`: Chinese characters in Chinese braille (see zh.rs).
//! - `hangul`: Korean syllables written out in their letters (conjoining jamo: initial U+1100…, vowel
//!   U+1161…, final U+11A8…), as Korean braille writes a syllable letter by letter.

use unicode_normalization::UnicodeNormalization;

pub const STEPS: &[&str] = &["vi-tones", "hangul", "zh"];

/// Tone letters of Vietnamese (private use characters): sắc, huyền, hỏi, ngã, nặng.
pub const VI_ACUTE: char = '\u{F8E0}';
pub const VI_GRAVE: char = '\u{F8E1}';
pub const VI_HOOK: char = '\u{F8E2}';
pub const VI_TILDE: char = '\u{F8E3}';
pub const VI_DOT: char = '\u{F8E4}';
/// The same tone letters before a capital vowel (U+F8E8…): the rules count them as capitals, so the capital
/// sign comes before the tone letter (the tone and the vowel are one letter in print).
pub const VI_CAP: u32 = 8;

pub fn prepare(step: &str, text: &[char]) -> (Vec<char>, Vec<usize>) {
    match step {
        "vi-tones" => vi_tones(text),
        "hangul" => hangul(text),
        "zh" => crate::zh::prepare(text),
        _ => (text.to_vec(), (0..text.len()).collect()),
    }
}

/// Hangul syllables (U+AC00…U+D7A3) in conjoining jamo; each jamo points at its syllable.
fn hangul(text: &[char]) -> (Vec<char>, Vec<usize>) {
    let mut out = Vec::with_capacity(text.len() * 3);
    let mut map = Vec::with_capacity(text.len() * 3);
    for (i, &c) in text.iter().enumerate() {
        let n = c as u32;
        if (0xAC00..=0xD7A3).contains(&n) {
            let s = n - 0xAC00;
            let (l, v, t) = (s / (21 * 28), (s % (21 * 28)) / 28, s % 28);
            out.push(char::from_u32(0x1100 + l).unwrap());
            out.push(char::from_u32(0x1161 + v).unwrap());
            map.extend([i, i]);
            if t > 0 { out.push(char::from_u32(0x11A7 + t).unwrap()); map.push(i); }
        } else { out.push(c); map.push(i); }
    }
    (out, map)
}

fn vi_tone(c: char) -> Option<char> {
    match c { '\u{301}' | '\u{341}' => Some(VI_ACUTE), '\u{300}' | '\u{340}' => Some(VI_GRAVE), '\u{309}' => Some(VI_HOOK), '\u{303}' => Some(VI_TILDE), '\u{323}' => Some(VI_DOT), _ => None }
}

fn vi_vowel(c: char) -> bool { "aăâeêioôơuưyAĂÂEÊIOÔƠUƯY".contains(c) }

fn vi_tones(text: &[char]) -> (Vec<char>, Vec<usize>) {
    let mut out = Vec::with_capacity(text.len() + 8);
    let mut map = Vec::with_capacity(text.len() + 8);
    let mut i = 0;
    let letter = |c: char| c.is_alphabetic() || ('\u{300}'..='\u{36f}').contains(&c);
    while i < text.len() {
        if !letter(text[i]) { out.push(text[i]); map.push(i); i += 1; continue }
        let start = i;
        while i < text.len() && letter(text[i]) { i += 1; }
        // the word decomposed: each base letter with its marks, the tone taken out
        let mut tone: Option<(char, usize)> = None;
        let mut letters: Vec<(char, usize)> = vec![];
        for (k, &c) in text[start..i].iter().enumerate() {
            let at = start + k;
            let mut base = String::new();
            for d in c.to_string().nfd() {
                match vi_tone(d) {
                    Some(t) if tone.is_none() => tone = Some((t, at)),
                    Some(_) => {}
                    None => base.push(d),
                }
            }
            // a mark typed apart from its letter belongs to the letter before it
            let composed: String = base.nfc().collect();
            for ch in composed.chars() {
                if ('\u{300}'..='\u{36f}').contains(&ch) {
                    if let Some(last) = letters.last_mut() { if let Some(m) = format!("{}{}", last.0, ch).nfc().next() { last.0 = m; continue } }
                }
                letters.push((ch, at));
            }
        }
        let Some((t, tat)) = tone else { for (c, at) in letters { out.push(c); map.push(at); } continue };
        // the tone goes before the nucleus: after the initial consonants, after "qu" and "gi" before a vowel
        let low: Vec<char> = letters.iter().map(|x| x.0.to_lowercase().next().unwrap_or(x.0)).collect();
        let mut at = low.iter().position(|&c| vi_vowel(c)).unwrap_or(0);
        let next_vowel = |k: usize| low.get(k).is_some_and(|&c| vi_vowel(c));
        if at == 1 && low[0] == 'q' && low[1] == 'u' && next_vowel(2) { at = 2; }
        if at == 1 && low[0] == 'g' && low[1] == 'i' && next_vowel(2) { at = 2; }
        // a capital vowel: the tone letter takes the capital (the vowel written small), unless the whole word
        // is in capitals
        let all_caps = letters.len() > 1 && letters.iter().all(|x| !x.0.is_lowercase());
        let cap = letters.get(at).is_some_and(|x| x.0.is_uppercase());
        for (k, (c, a)) in letters.into_iter().enumerate() {
            if k == at {
                out.push(if cap { char::from_u32(t as u32 + VI_CAP).unwrap() } else { t });
                map.push(tat);
                if cap && !all_caps { out.push(c.to_lowercase().next().unwrap_or(c)); map.push(a); continue }
            }
            out.push(c);
            map.push(a);
        }
    }
    (out, map)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn vi(s: &str) -> String {
        vi_tones(&s.chars().collect::<Vec<_>>()).0.into_iter().map(|c| match c {
            VI_ACUTE => '1', VI_GRAVE => '2', VI_HOOK => '3', VI_TILDE => '4', VI_DOT => '5', c => c }).collect()
    }
    #[test]
    fn hangul_letters() {
        let (o, m) = hangul(&"한글 a".chars().collect::<Vec<_>>());
        assert_eq!(o.iter().collect::<String>(), "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af} a");
        assert_eq!(m, vec![0, 0, 0, 1, 1, 1, 2, 3]);
    }
    #[test]
    fn tones_before_the_vowel() {
        assert_eq!(vi("luyến"), "l1uyên");
        assert_eq!(vi("quán"), "qu1an");
        assert_eq!(vi("giữ"), "gi4ư");
        assert_eq!(vi("giọng"), "gi5ong");
        assert_eq!(vi("gì"), "g2i");
        assert_eq!(vi("Màn hình chữ nổi"), "M2an h2inh ch4ư n3ôi");
        assert_eq!(vi("ăn"), "ăn");
        assert_eq!(vi("ắt"), "1ăt");
        // decomposed input (the marks typed as combining characters) reads the same
        assert_eq!(vi("lu\u{79}e\u{302}\u{301}n"), "l1uyên");
        // sources: the tone letter points at the letter that carried it
        let caps = |s: &str| vi_tones(&s.chars().collect::<Vec<_>>()).0.into_iter().map(|c| if ('\u{F8E8}'..='\u{F8EC}').contains(&c) { '^' } else { c }).collect::<String>();
        assert_eq!(caps("Ánh"), "^anh");
        assert_eq!(caps("ÁNH"), "^ANH");
        let (o, m) = vi_tones(&"bà".chars().collect::<Vec<_>>());
        assert_eq!((o.len(), m), (3, vec![0, 1, 1]));
    }
}
