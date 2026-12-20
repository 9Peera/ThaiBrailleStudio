//! Chinese braille (国家通用盲文方案, GF 0019-2018): Chinese characters read in pinyin (data/zh, from
//! pypinyin, MIT), joined into words by the longest phrase found (分词连写: words apart, the syllables of a word
//! together), each syllable written initial, final, tone, and the tone left out where the scheme says:
//! f — the first tone; p m t n h q ch r c — the second (not tóu); b d l g k j x zh sh z s — the fourth (not lè,
//! zì); a syllable with no initial — the fourth, except yī ér wǒ yě yǒu, whose own tone is left out and the
//! fourth written; o never takes a tone and e always does (they share a cell); zhi chi shi ri zi ci si are
//! written with their initial alone, and keep their tone before a syllable with no initial. The neutral tone
//! is not written; the tone changes of 一 and 不 are not written (their own tones are).
//! Sources of the cells: Braille Australia, "Chinese Mandarin and UEB" (2024), with the tone rules of the
//! scheme as given by 国家语委 publications.

use std::collections::HashMap;
use std::sync::OnceLock;

const DATA: &[u8] = include_bytes!("../../../data/zh/pinyin.tsv.gz");
const WORDS: &[u8] = include_bytes!("../../../data/zh/words.tsv.gz");

struct Dict { chars: HashMap<char, String>, words: HashMap<String, Vec<String>>, longest: usize,
    /// words with the log of how often they occur, for writing words apart
    freq: HashMap<String, f64>, freq_longest: usize, floor: f64 }

fn dict() -> &'static Dict {
    static D: OnceLock<Dict> = OnceLock::new();
    D.get_or_init(|| {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(DATA), &mut text);
        let mut d = Dict { chars: HashMap::new(), words: HashMap::new(), longest: 1, freq: HashMap::new(), freq_longest: 1, floor: 0.0 };
        let mut wt = String::new();
        let _ = std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(WORDS), &mut wt);
        let mut total = 0f64;
        for line in wt.lines() {
            let Some((w, f)) = line.split_once('\t') else { continue };
            let f: f64 = f.parse().unwrap_or(1.0);
            total += f;
            d.freq_longest = d.freq_longest.max(w.chars().count());
            d.freq.insert(w.to_string(), f);
        }
        let lt = total.max(1.0).ln();
        for v in d.freq.values_mut() { *v = v.ln() - lt; }
        d.floor = -lt;
        for line in text.lines() {
            let Some((w, p)) = line.split_once('\t') else { continue };
            let mut cs = w.chars();
            if let (Some(c), None) = (cs.next(), cs.next()) {
                if let Some(first) = p.split(' ').next() { d.chars.insert(c, first.to_string()); }
            } else {
                let n = w.chars().count();
                d.longest = d.longest.max(n);
                d.words.insert(w.to_string(), p.split(' ').map(str::to_string).collect());
            }
        }
        d
    })
}

pub fn han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2A6DF) || c == '〇'
}


/// A run of Chinese characters in words, the most likely way (the sum of the logs of how often each word
/// occurs, as jieba does).
fn segment(run: &[char]) -> Vec<usize> {
    let d = dict();
    let n = run.len();
    let mut best = vec![(0f64, 0usize); n + 1];
    for i in (0..n).rev() {
        best[i] = (f64::NEG_INFINITY, 1);
        let mut w = String::new();
        for j in i..n.min(i + d.freq_longest) {
            w.push(run[j]);
            let p = match d.freq.get(&w) { Some(p) => *p, None if j == i => d.floor, None => continue };
            let score = p + best[j + 1].0;
            if score > best[i].0 { best[i] = (score, j + 1 - i); }
        }
    }
    let mut out = vec![];
    let mut i = 0;
    while i < n { out.push(best[i].1); i += best[i].1; }
    out
}

/// The pinyin of a word: the longest phrases of the pinyin data inside it, else each character's first reading.
fn readings(w: &[char]) -> Vec<String> {
    let d = dict();
    let mut out = vec![];
    let mut i = 0;
    while i < w.len() {
        let mut found = None;
        for n in (2..=d.longest.min(w.len() - i)).rev() {
            let s: String = w[i..i + n].iter().collect();
            if let Some(p) = d.words.get(&s) { if p.len() == n { found = Some(p.clone()); break } }
        }
        let p = found.unwrap_or_else(|| vec![d.chars.get(&w[i]).cloned().unwrap_or_default()]);
        i += p.len();
        out.extend(p);
    }
    // the tones of 一 and 不 themselves, not their changes
    for (k, c) in w.iter().enumerate() {
        match c { '一' => out[k] = "yi1".into(), '不' => out[k] = "bu4".into(), _ => {} }
    }
    out
}

/// Syllables that join the word before them: the suffix 们 and the aspect particles 着 过 after a verb
/// (汉语拼音正词法). 的 地 得 了 and the modal particles 吗 呢 吧 啊 are words of their own, as in braille
/// books (草地 上 的 花 是 风 吹开 的。).
const ATTACHED: &str = "们着过";
/// Complements of result joined to a one-syllable verb before them (动结式: 吹开 打完 找到 看懂).
const RESULT: &str = "开完到掉住懂见";

fn words(run: &[char]) -> Vec<(Vec<char>, Vec<String>)> {
    let mut out: Vec<(Vec<char>, Vec<String>)> = vec![];
    let mut i = 0;
    for n in segment(run) {
        let w: Vec<char> = run[i..i + n].to_vec();
        let p = readings(&w);
        let result = n == 1 && RESULT.contains(run[i]) && out.last().is_some_and(|w| w.0.len() == 1);
        if n == 1 && (ATTACHED.contains(run[i]) || result) && !out.is_empty() {
            let last = out.last_mut().unwrap();
            last.0.extend(w);
            last.1.extend(p);
        } else { out.push((w, p)); }
        i += n;
    }
    out
}

const INITIALS: &[(&str, &str)] = &[("zh", "34"), ("ch", "12345"), ("sh", "156"), ("b", "12"), ("p", "1234"), ("m", "134"), ("f", "124"), ("d", "145"), ("t", "2345"),
    ("n", "1345"), ("l", "123"), ("g", "1245"), ("k", "13"), ("h", "125"), ("j", "1245"), ("q", "13"), ("x", "125"), ("r", "245"), ("z", "1356"), ("c", "14"), ("s", "234")];

fn final_cell(f: &str) -> Option<&'static str> {
    Some(match f {
        "a" => "35", "o" | "e" => "26", "i" => "24", "u" => "136", "v" => "346", "er" => "1235", "ai" => "246", "ei" => "2346", "ao" => "235", "ou" => "12356",
        "ia" => "1246", "iao" => "345", "ie" => "15", "iu" | "iou" => "1256", "ua" => "123456", "uai" => "13456", "ui" | "uei" => "2456", "uo" => "135", "ve" => "23456",
        "an" => "1236", "en" => "356", "ang" => "236", "eng" => "3456", "ian" => "146", "iang" => "1346", "in" => "126", "ing" => "16", "uan" => "12456",
        "un" | "uen" => "25", "uang" => "2356", "ong" | "ueng" => "256", "van" => "12346", "vn" => "456", "iong" => "1456", "ê" => "26",
        _ => return None,
    })
}

/// (initial, final) of a pinyin syllable without its tone; zero-initial forms (yi wu yu …) as their finals.
fn split(s: &str) -> Option<(&'static str, String)> {
    let (ini, rest) = INITIALS.iter().find(|(i, _)| s.starts_with(i)).map(|(i, _)| (*i, &s[i.len()..])).unwrap_or(("", s));
    let mut f = rest.to_string();
    if ini.is_empty() {
        f = match s {
            "yi" => "i".into(), "wu" => "u".into(), "yu" => "v".into(), "yue" => "ve".into(), "yuan" => "van".into(), "yun" => "vn".into(),
            "you" => "iu".into(), "yin" => "in".into(), "ying" => "ing".into(), "yong" => "iong".into(), "weng" => "ueng".into(), "wei" => "ui".into(), "wen" => "un".into(),
            _ if s.starts_with('y') => format!("i{}", &s[1..]),
            _ if s.starts_with('w') => format!("u{}", &s[1..]),
            _ => s.to_string(),
        };
    } else if matches!(ini, "j" | "q" | "x") && f.starts_with('u') { f = format!("v{}", &f[1..]); }
    if matches!(ini, "zh" | "ch" | "sh" | "r" | "z" | "c" | "s") && f == "i" { f.clear(); }
    if !f.is_empty() && final_cell(&f).is_none() { return None }
    Some((ini, f))
}

/// The cells of one syllable ("zhong1"); `next_zero` when the next syllable of the word has no initial.
pub fn syllable(p: &str, next_zero: bool) -> Option<String> {
    let (body, tone) = match p.chars().last() { Some(t @ '1'..='5') => (&p[..p.len() - 1], t), _ => (p, '5') };
    let body = body.replace('ü', "v");
    let (ini, f) = split(&body)?;
    let mut dots: Vec<&str> = vec![];
    if let Some((_, c)) = INITIALS.iter().find(|(i, _)| *i == ini) { dots.push(c); }
    if !f.is_empty() { dots.push(final_cell(&f)?); }
    let left_out = match ini {
        "f" => Some('1'),
        "p" | "m" | "t" | "n" | "h" | "q" | "ch" | "r" | "c" => if body == "tou" { None } else { Some('2') },
        "b" | "d" | "l" | "g" | "k" | "j" | "x" | "zh" | "sh" | "z" | "s" => if body == "le" || body == "zi" { None } else { Some('4') },
        _ => match body.as_str() {
            "yi" => Some('1'), "er" => Some('2'), "wo" | "ye" | "you" => Some('3'),
            "o" => Some(tone), "e" => None,
            _ => Some('4'),
        },
    };
    let whole = f.is_empty();
    let keep = whole && next_zero;
    if tone != '5' && (keep || left_out != Some(tone)) {
        dots.push(match tone { '1' => "1", '2' => "2", '3' => "3", _ => "23" });
    }
    Some(dots.iter().map(|d| crate::cells::cell(d).unwrap()).collect())
}

/// Chinese characters in braille cells, words apart; other characters as they are. Each cell points at its
/// character (the space between words at the first character of the next word).
pub fn prepare(text: &[char]) -> (Vec<char>, Vec<usize>) {
    let mut out = vec![];
    let mut map = vec![];
    let mut i = 0;
    while i < text.len() {
        if !han(text[i]) { out.push(text[i]); map.push(i); i += 1; continue }
        let s = i;
        while i < text.len() && han(text[i]) { i += 1; }
        // a word before this run, written right before it: a space between
        if s > 0 && (text[s - 1].is_alphanumeric()) { out.push(' '); map.push(s); }
        let mut at = s;
        for (k, (w, ps)) in words(&text[s..i]).into_iter().enumerate() {
            if k > 0 { out.push(' '); map.push(at); }
            let zero = |p: &String| { let (b, _) = p.split_at(p.len().saturating_sub(1)); split(b).is_some_and(|x| x.0.is_empty()) };
            for (j, c) in w.iter().enumerate() {
                let p = &ps[j];
                // 的 in its own short form (简写): d
                let cells = if *c == '的' && p == "de5" { Some(crate::cells::cell("145").unwrap().to_string()) }
                    else { syllable(p, ps.get(j + 1).is_some_and(zero)) };
                match cells {
                    Some(cs) => for ch in cs.chars() { out.push(ch); map.push(at + j); },
                    None => { out.push(*c); map.push(at + j); }
                }
            }
            at += w.len();
        }
        if i < text.len() && text[i].is_alphanumeric() { out.push(' '); map.push(i); }
    }
    (out, map)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dots(p: &str) -> String { crate::cells::dots_of(&syllable(p, false).unwrap()) }
    #[test]
    fn syllables_and_tones() {
        assert_eq!(dots("ma1"), "134-35-1");            // 妈
        assert_eq!(dots("ba4"), "12-35");               // 爸: the fourth tone left out after b
        assert_eq!(dots("fa1"), "124-35");              // f: the first
        assert_eq!(dots("ping2"), "1234-16");           // p: the second
        assert_eq!(dots("tou2"), "2345-12356-2");       // not tóu
        assert_eq!(dots("le4"), "123-26-23");           // not lè
        assert_eq!(dots("le5"), "123-26");              // neutral: no tone
        assert_eq!(dots("zhi4"), "34");                 // zhi: the initial alone
        assert_eq!(crate::cells::dots_of(&syllable("zhi4", true).unwrap()), "34-23"); // before a zero initial
        assert_eq!(dots("zi4"), "1356-23");             // not zì
        assert_eq!(dots("ju4"), "1245-346");            // j + ü
        assert_eq!(dots("xue2"), "125-23456-2");
        assert_eq!(dots("yi1"), "24");                  // yī: left out
        assert_eq!(dots("yi4"), "24-23");               // yì written
        assert_eq!(dots("an4"), "1236");                // zero initial: the fourth
        assert_eq!(dots("wo3"), "135");
        assert_eq!(dots("e4"), "26-23");                // e always
        assert_eq!(dots("o4"), "26");                   // o never
        assert_eq!(dots("zhong1"), "34-256-1");
        assert_eq!(dots("guo2"), "1245-135-2");
        assert_eq!(dots("yong3"), "1456-3");
        assert!(syllable("xyz1", false).is_none());
    }
    #[test]
    fn words_apart() {
        let (o, m) = prepare(&"我们的中国。".chars().collect::<Vec<_>>());
        let s: String = o.iter().collect();
        // 我们 的 中国: 的 a word of its own (d, 简写), 中国 zhōng guó
        assert_eq!(crate::cells::dots_of(&s.trim_end_matches('。').replace(' ', "\u{2800}")), "135-134-356-0-145-0-34-256-1-1245-135-2");
        assert!(s.ends_with('。'));
        assert_eq!(m.len(), o.len());
        assert_eq!(m.last(), Some(&5));
        // 银行 is yín háng, not xíng
        let (o, _) = prepare(&"银行".chars().collect::<Vec<_>>());
        assert_eq!(crate::cells::dots_of(&o.iter().collect::<String>()), "126-2-125-236");
    }
}
