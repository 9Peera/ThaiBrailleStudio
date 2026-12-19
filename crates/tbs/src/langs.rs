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
/// 온표 (a letter on its own, 제8항) and the sign of a letter joined to a word (제10항), for ko/std.
pub const KO_ALONE: char = '\u{F8F0}';
pub const KO_JOINED: char = '\u{F8F1}';

/// A Hangul letter written on its own (compatibility jamo): consonants as finals (제8항), ㄸ ㅃ ㅉ (no finals) as
/// initials, vowels as vowels.
fn ko_letter(c: char) -> Option<char> {
    const FINALS: [u32; 30] = [0x11A8, 0x11A9, 0x11AA, 0x11AB, 0x11AC, 0x11AD, 0x11AE, 0x1104, 0x11AF, 0x11B0, 0x11B1, 0x11B2, 0x11B3, 0x11B4, 0x11B5,
        0x11B6, 0x11B7, 0x11B8, 0x1108, 0x11B9, 0x11BA, 0x11BB, 0x11BC, 0x11BD, 0x110D, 0x11BE, 0x11BF, 0x11C0, 0x11C1, 0x11C2];
    let n = c as u32;
    match n {
        0x3131..=0x314E => char::from_u32(FINALS[(n - 0x3131) as usize]),
        0x314F..=0x3163 => char::from_u32(0x1161 + n - 0x314F),
        // old letters (제19–25항): as their finals where there is one, else as initials; old vowels
        0x3165..=0x318E => char::from_u32(match n {
            0x3165 => 0x1114, 0x3171 => 0x11E2, 0x3172 => 0x111E, 0x3173 => 0x1120, 0x3174 => 0x1122, 0x3175 => 0x1123, 0x3176 => 0x1127,
            0x3177 => 0x1129, 0x3178 => 0x11E6, 0x3179 => 0x112C, 0x317A => 0x112D, 0x317B => 0x112E, 0x317C => 0x112F, 0x317D => 0x1132,
            0x317E => 0x1136, 0x317F => 0x11EB, 0x3180 => 0x1147, 0x3181 => 0x11F0, 0x3184 => 0x1157, 0x3185 => 0x1158, 0x3186 => 0x11F9,
            0x3187 => 0x1184, 0x3188 => 0x1185, 0x3189 => 0x1188, 0x318A => 0x1191, 0x318B => 0x1192, 0x318C => 0x1194, 0x318D => 0x119E,
            0x318E => 0x11A1, _ => return None,
        }),
        _ => None,
    }
}

/// An old vowel letter on its own is written without the 온표 (제25항: ㆍ 5-3456).
fn ko_old_vowel(c: char) -> bool { ('\u{3187}'..='\u{318E}').contains(&c) }

/// Hanyang PUA characters (old Hangul of HWP documents) as Unicode jamo (data/ko, from hypua2jamo, LGPLv3+).
fn hypua(c: char) -> Option<&'static [char]> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static T: OnceLock<HashMap<char, Vec<char>>> = OnceLock::new();
    if !('\u{E0BC}'..='\u{F8F7}').contains(&c) { return None }
    T.get_or_init(|| {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&include_bytes!("../../../data/ko/hypua.tsv.gz")[..]), &mut text);
        text.lines().filter_map(|l| {
            let (k, v) = l.split_once('\t')?;
            let k = char::from_u32(u32::from_str_radix(k, 16).ok()?)?;
            let v: Vec<char> = v.split(' ').filter_map(|x| char::from_u32(u32::from_str_radix(x, 16).ok()?)).collect();
            Some((k, v))
        }).collect()
    }).get(&c).map(Vec::as_slice)
}

fn hangul(text: &[char]) -> (Vec<char>, Vec<usize>) {
    // old Hangul typed as Hanyang PUA characters: as Unicode jamo first, each pointing at its character
    if text.iter().any(|&c| hypua(c).is_some()) {
        let mut t = vec![];
        let mut m0 = vec![];
        for (i, &c) in text.iter().enumerate() {
            match hypua(c) { Some(j) => { t.extend_from_slice(j); m0.extend(std::iter::repeat(i).take(j.len())); } None => { t.push(c); m0.push(i); } }
        }
        let (out, map) = hangul_jamo(&t);
        return (out, map.into_iter().map(|k| m0.get(k).copied().unwrap_or(text.len())).collect());
    }
    hangul_jamo(text)
}

fn hangul_jamo(text: &[char]) -> (Vec<char>, Vec<usize>) {
    // a syllable, a letter of a syllable written in jamo, or a Chinese character (洪ㄱ字, 烽火ㅣ: 제23항, 제26항)
    let syllable = |c: Option<&char>| c.is_some_and(|c| ('\u{AC00}'..='\u{D7A3}').contains(c) || ('\u{1100}'..='\u{11FF}').contains(c)
        || ('\u{A960}'..='\u{A97F}').contains(c) || ('\u{D7B0}'..='\u{D7FF}').contains(c) || ('\u{4E00}'..='\u{9FFF}').contains(c) || ('\u{3400}'..='\u{4DBF}').contains(c));
    let mut out = Vec::with_capacity(text.len() * 3);
    let mut map = Vec::with_capacity(text.len() * 3);
    let mut i = 0;
    while i < text.len() {
        let c = text[i];
        let n = c as u32;
        if ko_letter(c).is_some() {
            // a run of letters: joined to a word (_ before each, 제10항) when a syllable comes before it, or after
            // it within brackets of a pronunciation ([ㄹㄹ로마]) or after two or more letters; else each on its own
            let s = i;
            while i < text.len() && ko_letter(text[i]).is_some() { i += 1; }
            let before = if s > 0 { text.get(s - 1) } else { None };
            let joined = syllable(before) || (syllable(text.get(i)) && (matches!(before, Some('[') | Some('/')) || i - s > 1));
            for k in s..i {
                if !(ko_old_vowel(text[k]) && !joined) {
                    out.push(if joined { KO_JOINED } else { KO_ALONE });
                    map.push(k);
                }
                // ㄸ ㅃ ㅆ ㅉ (no finals of their own) as two finals
                let twice = match text[k] { 'ㄸ' => Some('\u{11AE}'), 'ㅃ' => Some('\u{11B8}'), 'ㅆ' => Some('\u{11BA}'), 'ㅉ' => Some('\u{11BD}'), _ => None };
                match twice {
                    Some(f) => { out.extend([f, f]); map.extend([k, k]); }
                    None => { out.push(ko_letter(text[k]).unwrap()); map.push(k); }
                }
            }
            continue;
        }
        // an initial letter written alone in jamo (ᄛ, ᄡ): the 온표, as a letter on its own (제8항)
        let initial = |c: char| ('\u{1100}'..='\u{115F}').contains(&c) || ('\u{A960}'..='\u{A97F}').contains(&c);
        let medial = |c: Option<&char>| c.is_some_and(|c| ('\u{1160}'..='\u{11A7}').contains(c) || ('\u{D7B0}'..='\u{D7C6}').contains(c));
        if initial(c) && !medial(text.get(i + 1)) && !syllable(if i > 0 { text.get(i - 1) } else { None }) && !syllable(text.get(i + 1)) {
            out.extend([KO_ALONE, c]);
            map.extend([i, i]);
            i += 1;
            continue;
        }
        // the squared unit signs (㎎ ㎞ ㎒ …) as their letters (제69항)
        if (0x3380..=0x33DF).contains(&n) {
            use unicode_normalization::UnicodeNormalization;
            for x in c.to_string().nfkc() { out.push(x); map.push(i); }
            i += 1;
            continue;
        }
        if (0xAC00..=0xD7A3).contains(&n) {
            let s = n - 0xAC00;
            let (l, v, t) = (s / (21 * 28), (s % (21 * 28)) / 28, s % 28);
            out.push(char::from_u32(0x1100 + l).unwrap());
            out.push(char::from_u32(0x1161 + v).unwrap());
            map.extend([i, i]);
            if t > 0 { out.push(char::from_u32(0x11A7 + t).unwrap()); map.push(i); }
        } else { out.push(c); map.push(i); }
        i += 1;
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
        let h = |t: &str| hangul(&t.chars().collect::<Vec<_>>()).0.into_iter().map(|c| match c { KO_ALONE => '=', KO_JOINED => '_', c => c }).collect::<String>();
        assert_eq!(h("ㄱ"), "=\u{11a8}");
        assert_eq!(h("ㅏ"), "=\u{1161}");
        assert_eq!(h("ㄸ"), "=\u{11ae}\u{11ae}");
        assert!(h("아이ㅅ").ends_with("_\u{11ba}"));
        assert!(h("ㄱ자").starts_with("=\u{11a8}"));
        assert!(h("[ㅅ떠").starts_with("[_\u{11ba}"));
        // old letters: ㅿ as its final, ㆍ without the 온표, ㄱ after a Chinese character joined
        assert_eq!(h("ㅿ"), "=\u{11eb}");
        assert_eq!(h("ㆍ"), "\u{119e}");
        assert_eq!(h("\u{111b}"), "=\u{111b}");
        // a Hanyang PUA character: ᄔᆞ
        assert_eq!(hangul(&['\u{e2c9}']).0, vec!['\u{1114}', '\u{119e}']);
        assert!(h("洪ㄱ字").contains("_\u{11a8}"));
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
