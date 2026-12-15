//! Braille music.
//!
//! Western music follows the international braille music code (New International Manual of Braille Music
//! Notation, WBU 1996; Music Braille Code 2015, BANA, endorsed by ICEB): note cells that carry pitch and
//! value, octave marks by the interval rule, accidentals, dots, key and time signatures, a blank cell
//! between measures, intervals for chords, ties, slurs, triplets, repeats, dynamics as word signs.
//! Keyboard music (two staves) is written bar over bar: parallels of a right-hand and a left-hand line with
//! hand signs, measures aligned, the measure number in the margin; right-hand chords read down, left-hand
//! (and bass clef) chords read up. More voices in a staff are joined with the full-measure in-accord sign.
//! Input: MusicXML (every staff and voice of each part) or ABC notation.
//!
//! Thai traditional notation (โน้ตไทย ด ร ม ฟ ซ ล ท, four beats to a measure, - for a beat with no new
//! note, a dot above or below for the octave) has no published braille standard; it is written letter by
//! letter as Thai braille grade 1 shows those signs, a measure per group, measures separated by a blank.

use std::fmt::Write as _;

fn d(dots: &str) -> String { crate::cells::cells(dots).unwrap_or_default() }

/// Note value: 0 whole, 1 half, 2 quarter, 3 eighth, 4 16th, 5 32nd, 6 64th, 7 128th.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub rest: bool,
    /// 0 = C … 6 = B
    pub step: u8,
    pub octave: i32,
    /// A printed accidental: -2 double flat … 2 double sharp, Some(0) natural.
    pub accidental: Option<i8>,
    pub value: u8,
    pub dots: u8,
    /// Other notes sounding with this one (chord): (step, octave, accidental).
    pub chord: Vec<(u8, i32, Option<i8>)>,
    pub tie: bool,
    pub slur: bool,
    pub triplet_start: bool,
    pub staccato: bool,
    pub accent: bool,
    /// A rest filling the whole measure.
    pub measure_rest: bool,
}

impl Default for Note {
    fn default() -> Self {
        Note { rest: false, step: 0, octave: 4, accidental: None, value: 2, dots: 0, chord: vec![], tie: false, slur: false,
               triplet_start: false, staccato: false, accent: false, measure_rest: false }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event { Note(Note), Dynamic(String) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measure {
    pub events: Vec<Event>,
    pub repeat_start: bool,
    pub repeat_end: bool,
    /// light-light (2) or final light-heavy (3) bar line at the end.
    pub double_bar: u8,
    /// Further voices of the same staff (written after a full-measure in-accord sign).
    pub voices: Vec<Vec<Event>>,
    /// The printed measure number (0: count from the start).
    pub number: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    /// Sharps (+) or flats (−) in the key signature.
    pub key: i32,
    /// (beats, beat type); (0, 1) common time, (0, 2) cut time.
    pub time: Option<(u32, u32)>,
    pub measures: Vec<Measure>,
    /// The second staff (left hand of keyboard music); empty for a single staff.
    pub lower: Vec<Measure>,
    /// A single staff in bass clef: chords read up.
    pub bass: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub title: String,
    pub parts: Vec<Part>,
}

const STEP_8TH: [&str; 7] = ["145", "15", "124", "1245", "125", "24", "245"];
const UPPER: [&str; 10] = ["245", "1", "12", "14", "145", "15", "124", "1245", "125", "24"];
const LOWER: [&str; 10] = ["356", "2", "23", "25", "256", "26", "235", "2356", "236", "35"];

fn value_dots(v: u8) -> &'static str { match v % 4 { 0 => "36", 1 => "3", 2 => "6", _ => "" } }
fn note_cell(step: u8, v: u8) -> String {
    let base = STEP_8TH[step as usize];
    let add = value_dots(v);
    let mut s: Vec<char> = base.chars().chain(add.chars()).collect();
    s.sort();
    s.dedup();
    d(&s.into_iter().collect::<String>())
}
fn rest_cell(v: u8) -> String { d(match v % 4 { 0 => "134", 1 => "136", 2 => "1236", _ => "1346" }) }
fn octave_mark(o: i32) -> String {
    d(match o { i32::MIN..=0 => "4-4", 1 => "4", 2 => "45", 3 => "456", 4 => "5", 5 => "46", 6 => "56", 7 => "6", _ => "6-6" })
}
fn accidental(a: i8) -> String { d(match a { -2 => "126-126", -1 => "126", 0 => "16", 1 => "146", _ => "146-146" }) }
fn upper_num(n: u32) -> String { n.to_string().chars().map(|c| d(UPPER[c as usize - '0' as usize])).collect() }
fn lower_num(n: u32) -> String { n.to_string().chars().map(|c| d(LOWER[c as usize - '0' as usize])).collect() }
fn interval(steps: i32) -> String {
    d(match steps.rem_euclid(7) { 1 => "34", 2 => "346", 3 => "3456", 4 => "35", 5 => "356", 6 => "25", _ => "36" })
}

/// Key and time signature as braille (written on the line before the music).
pub fn signature(key: i32, time: Option<(u32, u32)>) -> String {
    let mut s = String::new();
    let n = key.unsigned_abs();
    let acc = if key > 0 { d("146") } else { d("126") };
    if n > 0 && n <= 3 { for _ in 0..n { s.push_str(&acc); } }
    else if n > 3 { s.push_str(&d("3456")); s.push_str(&upper_num(n)); s.push_str(&acc); }
    match time {
        Some((0, 1)) => s.push_str(&d("46-14")),
        Some((0, 2)) => s.push_str(&d("456-14")),
        Some((b, t)) => { s.push_str(&d("3456")); s.push_str(&upper_num(b)); s.push_str(&lower_num(t)); }
        None => {}
    }
    s
}

/// The braille of one measure; `prev` is the last pitch written (diatonic number), None at a line start.
fn measure_cells(m: &Measure, prev: &mut Option<i32>, up: bool) -> String {
    let mut s = String::new();
    if m.repeat_start { s.push_str(&d("126-2356")); }
    events_cells(&m.events, prev, up, &mut s);
    for v in &m.voices {
        // full-measure in-accord: each voice starts with an octave mark, and so does the next measure
        s.push_str(&d("126-345"));
        *prev = None;
        events_cells(v, prev, up, &mut s);
        *prev = None;
    }
    if m.repeat_end { s.push_str(&d("126-23")); }
    match m.double_bar { 3 => s.push_str(&d("126-13")), 2 => s.push_str(&d("126-13-3")), _ => {} }
    s
}

/// Notes of one voice. In a chord the written note is the top one and intervals read down, or with `up`
/// (left hand, bass clef) the bottom one and intervals read up.
fn events_cells(events: &[Event], prev: &mut Option<i32>, up: bool, s: &mut String) {
    for e in events {
        match e {
            Event::Dynamic(w) => {
                s.push_str(&d("345"));
                s.push_str(&w.chars().map(|c| d(letter(c))).collect::<String>());
                *prev = None; // a word sign is followed by an octave mark
            }
            Event::Note(n) => {
                if n.triplet_start { s.push_str(&d("23")); }
                if n.staccato { s.push_str(&d("236")); }
                if n.accent { s.push_str(&d("46-236")); }
                if n.rest || n.measure_rest {
                    s.push_str(&rest_cell(if n.measure_rest { 0 } else { n.value }));
                    for _ in 0..n.dots { s.push_str(&d("3")); }
                    continue;
                }
                let mut all = vec![(n.step, n.octave, n.accidental)];
                all.extend(n.chord.iter().cloned());
                all.sort_by_key(|&(st, o, _)| { let p = o * 7 + st as i32; if up { p } else { -p } });
                let (step, oct, acc) = all[0];
                let pitch = oct * 7 + step as i32;
                if let Some(a) = acc { s.push_str(&accidental(a)); }
                let need = match *prev {
                    None => true,
                    Some(p) => {
                        let dist = (pitch - p).abs();
                        dist >= 5 || (dist >= 3 && (p.div_euclid(7) != oct))
                    }
                };
                if need { s.push_str(&octave_mark(oct)); }
                s.push_str(&note_cell(step, n.value));
                for _ in 0..n.dots { s.push_str(&d("3")); }
                for &(st, o, a) in &all[1..] {
                    if let Some(a) = a { s.push_str(&accidental(a)); }
                    let dist = (pitch - (o * 7 + st as i32)).abs();
                    if dist > 7 { s.push_str(&octave_mark(o)); }
                    s.push_str(&interval(dist));
                }
                if n.tie { s.push_str(&d(if all.len() > 1 { "46-14" } else { "4-14" })); }
                if n.slur { s.push_str(&d("14")); }
                *prev = Some(pitch);
            }
        }
    }
}

fn letter(c: char) -> &'static str {
    match c.to_ascii_lowercase() {
        'a' => "1", 'b' => "12", 'c' => "14", 'd' => "145", 'e' => "15", 'f' => "124", 'g' => "1245", 'h' => "125", 'i' => "24", 'j' => "245",
        'k' => "13", 'l' => "123", 'm' => "134", 'n' => "1345", 'o' => "135", 'p' => "1234", 'q' => "12345", 'r' => "1235", 's' => "234", 't' => "2345",
        'u' => "136", 'v' => "1236", 'w' => "2456", 'x' => "1346", 'y' => "13456", _ => "1356",
    }
}

/// Writes a score as braille lines of at most `width` cells: the title, then for each part its name, the
/// key and time signature, and the measures (a blank between measures; a measure is not split; the first
/// note of every line takes an octave mark).
pub fn braille(score: &Score, width: usize, title: &dyn Fn(&str) -> String) -> String {
    let mut out = String::new();
    if !score.title.is_empty() { let _ = writeln!(out, "{}", title(&score.title)); }
    for p in &score.parts {
        if score.parts.len() > 1 && !p.name.is_empty() { let _ = writeln!(out, "{}", title(&p.name)); }
        let sig = signature(p.key, p.time);
        if !sig.is_empty() { let _ = writeln!(out, "{sig}"); }
        if !p.lower.is_empty() { bar_over_bar(p, width, &mut out); continue; }
        let mut line = String::new();
        let mut prev: Option<i32> = None;
        for m in &p.measures {
            let mut try_prev = prev;
            let cells = measure_cells(m, &mut try_prev, p.bass);
            let len = line.chars().count() + if line.is_empty() { 0 } else { 1 } + cells.chars().count();
            if !line.is_empty() && len > width {
                let _ = writeln!(out, "{line}");
                line.clear();
                // a new line starts with an octave mark
                let mut fresh = None;
                let cells = measure_cells(m, &mut fresh, p.bass);
                line.push_str(&cells);
                prev = fresh;
                continue;
            }
            if !line.is_empty() { line.push('\u{2800}'); }
            line.push_str(&cells);
            prev = try_prev;
        }
        if !line.is_empty() { let _ = writeln!(out, "{line}"); }
    }
    out.trim_end().to_string()
}

/// Keyboard music bar over bar. Each parallel is a right-hand line (measure number in the margin, then the
/// right-hand sign) over a left-hand line (left-hand sign under the right-hand sign); each measure begins
/// in the same column in both lines; every line of a parallel starts with an octave mark.
fn bar_over_bar(p: &Part, width: usize, out: &mut String) {
    let n = p.measures.len().max(p.lower.len());
    let empty = Measure::default();
    let (rh, lh) = (d("46-345"), d("456-345"));
    // marginal measure numbers: lower-cell digits without numeric indicator, right-aligned so that the
    // hand signs of every parallel stand in the same column, then a space
    let number = |k: usize| p.measures.get(k).map(|m| m.number).filter(|&x| x > 0).unwrap_or(k as u32 + 1);
    let digits = (0..n).map(|k| number(k).to_string().len()).max().unwrap_or(1);
    let mut k = 0;
    while k < n {
        let num = number(k).to_string();
        let margin = format!("{}{}\u{2800}", "\u{2800}".repeat(digits - num.len()), lower_num(number(k)));
        let indent = margin.chars().count();
        let (mut top, mut bottom) = (format!("{margin}{rh}"), format!("{}{lh}", "\u{2800}".repeat(indent)));
        let (mut pr, mut pl) = (None, None);
        let mut first = true;
        while k < n {
            let (mut tr, mut tl) = (pr, pl);
            let a = measure_cells(p.measures.get(k).unwrap_or(&empty), &mut tr, false);
            let b = measure_cells(p.lower.get(k).unwrap_or(&empty), &mut tl, true);
            let w = a.chars().count().max(b.chars().count());
            let sep = if first { 0 } else { 1 };
            if !first && top.chars().count() + sep + w > width { break; }
            for (line, cells) in [(&mut top, &a), (&mut bottom, &b)] {
                if !first { line.push('\u{2800}'); }
                line.push_str(cells);
                for _ in cells.chars().count()..w { line.push('\u{2800}'); }
            }
            pr = tr; pl = tl; first = false;
            k += 1;
        }
        let _ = writeln!(out, "{}", top.trim_end_matches('\u{2800}'));
        let _ = writeln!(out, "{}", bottom.trim_end_matches('\u{2800}'));
    }
}

// ───────────────────────────── ABC notation ─────────────────────────────

fn frac_value(num: u32, den: u32) -> (u8, u8) {
    // num/den of a whole note → (value, dots)
    for v in 0u8..8 {
        let base = (1u32 << v) as f64;
        let f = num as f64 / den as f64;
        for dots in 0u8..3 {
            let len = (1.0 / base) * (2.0 - 1.0 / (1u32 << dots) as f64);
            if (len - f).abs() < 1e-9 { return (v, dots); }
        }
    }
    (2, 0)
}

/// Reads ABC notation (header fields X T M L K; notes, rests, bars, ties, chords, triplets, slurs, !p! dynamics).
pub fn parse_abc(src: &str) -> Score {
    let mut score = Score::default();
    let mut part = Part::default();
    let mut unit = (1u32, 8u32);
    let mut m = Measure::default();
    let mut tuplet_left = 0;
    let mut pending_dyn: Vec<String> = vec![];
    let mut staccato = false;
    let mut accent = false;
    for raw in src.lines() {
        let line = raw.split('%').next().unwrap_or("");
        let t = line.trim();
        if t.len() > 1 && t.as_bytes()[1] == b':' && t.as_bytes()[0].is_ascii_alphabetic() && !t.starts_with("|:") {
            let (k, v) = (t.as_bytes()[0] as char, t[2..].trim());
            match k {
                'T' if score.title.is_empty() => score.title = v.to_string(),
                'M' => part.time = match v { "C" => Some((0, 1)), "C|" => Some((0, 2)), _ => v.split_once('/').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))) },
                'L' => if let Some((a, b)) = v.split_once('/') { unit = (a.trim().parse().unwrap_or(1), b.trim().parse().unwrap_or(8)); },
                'K' => { part.key = abc_key(v); if v.contains("clef=bass") || v.contains("bass") { part.bass = true; } }
                _ => {}
            }
            continue;
        }
        let c: Vec<char> = line.chars().collect();
        let mut i = 0;
        let mut slur_open = false;
        while i < c.len() {
            let ch = c[i];
            match ch {
                '|' | ':' | '[' if !(ch == '[' && c.get(i + 1).map_or(false, |x| "ABCDEFGabcdefg^_=".contains(*x))) => {
                    // bar lines: | || |] [| |: :| ::
                    let mut j = i;
                    while j < c.len() && "|:[]".contains(c[j]) { j += 1; }
                    let bar: String = c[i..j].iter().collect();
                    if bar.contains(':') && bar.ends_with(':') && !bar.starts_with(':') {
                        if !m.events.is_empty() { part.measures.push(std::mem::take(&mut m)); }
                        m.repeat_start = true;
                    } else {
                        if bar.starts_with(':') { m.repeat_end = true; }
                        if bar.contains("|]") { m.double_bar = 3; } else if bar.contains("||") { m.double_bar = 2; }
                        if !m.events.is_empty() || m.repeat_end { part.measures.push(std::mem::take(&mut m)); }
                        if bar.ends_with(':') && bar.len() > 1 && bar.starts_with(':') { m.repeat_start = true; }
                    }
                    i = j;
                }
                '!' => {
                    let j = c[i + 1..].iter().position(|&x| x == '!').map(|p| i + 1 + p).unwrap_or(c.len());
                    let w: String = c[i + 1..j.min(c.len())].iter().collect();
                    if w == "accent" || w == ">" { accent = true; }
                    else if ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff", "sfz"].contains(&w.as_str()) { pending_dyn.push(w); }
                    i = j + 1;
                }
                '.' => { staccato = true; i += 1; }
                '(' => {
                    if c.get(i + 1).map_or(false, |x| x.is_ascii_digit()) { tuplet_left = c[i + 1].to_digit(10).unwrap_or(3); i += 2; }
                    else { slur_open = true; i += 1; }
                }
                ')' => {
                    if let Some(Event::Note(n)) = m.events.last_mut() { n.slur = false; }
                    slur_open = false;
                    i += 1;
                }
                '-' => { if let Some(Event::Note(n)) = m.events.last_mut() { n.tie = true; } i += 1; }
                '"' => { let j = c[i + 1..].iter().position(|&x| x == '"').map(|p| i + 2 + p).unwrap_or(c.len()); i = j; }
                _ if "ABCDEFGabcdefg^_=zZx[".contains(ch) => {
                    for w in pending_dyn.drain(..) { m.events.push(Event::Dynamic(w)); }
                    let (mut n, j) = abc_note(&c, i, unit);
                    if tuplet_left > 0 {
                        n.triplet_start = tuplet_left == 3 && !m.events.iter().rev().take(2).any(|e| matches!(e, Event::Note(x) if x.triplet_start));
                        tuplet_left -= 1;
                    }
                    n.staccato = std::mem::take(&mut staccato);
                    n.accent = std::mem::take(&mut accent);
                    if slur_open { n.slur = true; }
                    m.events.push(Event::Note(n));
                    i = j;
                }
                _ => i += 1,
            }
        }
        // a slur spans notes: the last slurred note carries no slur sign
    }
    if !m.events.is_empty() { part.measures.push(m); }
    if let Some(last) = part.measures.last_mut() { if last.double_bar == 0 { last.double_bar = 3; } }
    score.parts.push(part);
    score
}

fn abc_key(v: &str) -> i32 {
    let v = v.split_whitespace().next().unwrap_or("C");
    let minor = v.len() > 1 && (v.ends_with('m') && !v.ends_with("maj")) || v.ends_with("min");
    let tonic: String = v.chars().take_while(|c| c.is_ascii_alphabetic() && *c != 'm' || *c == '#' || (*c == 'b' && v.len() > 1)).take(2).collect();
    let tonic = tonic.trim_end_matches('m');
    let majors = ["Cb", "Gb", "Db", "Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#"];
    let minors = ["Ab", "Eb", "Bb", "F", "C", "G", "D", "A", "E", "B", "F#", "C#", "G#", "D#", "A#"];
    let list = if minor { &minors } else { &majors };
    list.iter().position(|k| k.eq_ignore_ascii_case(tonic) && k.chars().next() == tonic.chars().next().map(|c| c.to_ascii_uppercase()))
        .map(|p| p as i32 - 7).unwrap_or(0)
}

fn abc_note(c: &[char], mut i: usize, unit: (u32, u32)) -> (Note, usize) {
    let mut n = Note::default();
    let mut pitches = vec![];
    let chord = c[i] == '[';
    if chord { i += 1; }
    loop {
        let mut acc = None;
        while i < c.len() && "^_=".contains(c[i]) {
            acc = Some(match (c[i], acc) { ('^', Some(1)) => 2, ('^', _) => 1, ('_', Some(-1)) => -2, ('_', _) => -1, _ => 0 });
            i += 1;
        }
        if i >= c.len() { break; }
        let ch = c[i];
        if "zxZ".contains(ch) { n.rest = true; n.measure_rest = ch == 'Z'; i += 1; }
        else if ch.is_ascii_alphabetic() {
            let step = "CDEFGAB".find(ch.to_ascii_uppercase()).unwrap_or(0) as u8;
            let mut oct = if ch.is_ascii_lowercase() { 5 } else { 4 };
            i += 1;
            while i < c.len() && (c[i] == '\'' || c[i] == ',') { oct += if c[i] == '\'' { 1 } else { -1 }; i += 1; }
            pitches.push((step, oct, acc));
        }
        if !chord || i >= c.len() || c[i] == ']' { if chord && i < c.len() { i += 1; } break; }
    }
    // length: [num][/[den]]
    let mut num = 0u32;
    while i < c.len() && c[i].is_ascii_digit() { num = num * 10 + c[i].to_digit(10).unwrap(); i += 1; }
    let mut den = 1u32;
    while i < c.len() && c[i] == '/' {
        i += 1;
        let mut dd = 0u32;
        while i < c.len() && c[i].is_ascii_digit() { dd = dd * 10 + c[i].to_digit(10).unwrap(); i += 1; }
        den *= if dd == 0 { 2 } else { dd };
    }
    let num = if num == 0 { 1 } else { num };
    let (v, dots) = frac_value(unit.0 * num, unit.1 * den);
    n.value = v;
    n.dots = dots;
    if let Some(&(s, o, a)) = pitches.first() { n.step = s; n.octave = o; n.accidental = a; }
    n.chord = pitches.into_iter().skip(1).collect();
    (n, i)
}

// ───────────────────────────── MusicXML ─────────────────────────────

#[derive(Debug, Default, Clone)]
struct X { name: String, attrs: Vec<(String, String)>, kids: Vec<X>, text: String }

impl X {
    fn child(&self, n: &str) -> Option<&X> { self.kids.iter().find(|k| k.name == n) }
    fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a X> + 'a { self.kids.iter().filter(move |k| k.name == n) }
    fn attr(&self, n: &str) -> Option<&str> { self.attrs.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str()) }
    fn text_of(&self, n: &str) -> Option<String> { self.child(n).map(|c| c.text.trim().to_string()) }
    fn find(&self, path: &[&str]) -> Option<&X> {
        let mut x = self;
        for p in path { x = x.child(p)?; }
        Some(x)
    }
}

fn unescape(s: &str) -> String { s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") }

fn parse_xml(src: &str) -> X {
    let b = src.as_bytes();
    let mut stack: Vec<X> = vec![X { name: "#root".into(), ..Default::default() }];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'<' {
            if src[i..].starts_with("<!--") { i = src[i..].find("-->").map(|p| i + p + 3).unwrap_or(b.len()); continue; }
            if src[i..].starts_with("<![CDATA[") {
                let e = src[i..].find("]]>").map(|p| i + p).unwrap_or(b.len());
                stack.last_mut().unwrap().text.push_str(&src[i + 9..e]);
                i = e + 3; continue;
            }
            if src[i..].starts_with("<?") || src[i..].starts_with("<!") { i = src[i..].find('>').map(|p| i + p + 1).unwrap_or(b.len()); continue; }
            let e = src[i..].find('>').map(|p| i + p).unwrap_or(b.len());
            let tag = &src[i + 1..e];
            i = e + 1;
            if let Some(name) = tag.strip_prefix('/') {
                let name = name.trim();
                if stack.len() > 1 && stack.last().map_or(false, |x| x.name == name) {
                    let x = stack.pop().unwrap();
                    stack.last_mut().unwrap().kids.push(x);
                }
                continue;
            }
            let selfclose = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let mut parts = tag.splitn(2, char::is_whitespace);
            let name = parts.next().unwrap_or("").to_string();
            let mut attrs = vec![];
            if let Some(rest) = parts.next() {
                let r: Vec<char> = rest.chars().collect();
                let mut k = 0;
                while k < r.len() {
                    while k < r.len() && r[k].is_whitespace() { k += 1; }
                    let s = k;
                    while k < r.len() && r[k] != '=' && !r[k].is_whitespace() { k += 1; }
                    let key: String = r[s..k].iter().collect();
                    while k < r.len() && (r[k] == '=' || r[k].is_whitespace()) { k += 1; }
                    if k < r.len() && (r[k] == '"' || r[k] == '\'') {
                        let q = r[k];
                        k += 1;
                        let s2 = k;
                        while k < r.len() && r[k] != q { k += 1; }
                        attrs.push((key, unescape(&r[s2..k].iter().collect::<String>())));
                        k += 1;
                    } else if !key.is_empty() { attrs.push((key, String::new())); }
                }
            }
            let x = X { name, attrs, ..Default::default() };
            if selfclose { stack.last_mut().unwrap().kids.push(x); } else { stack.push(x); }
        } else {
            let e = src[i..].find('<').map(|p| i + p).unwrap_or(b.len());
            stack.last_mut().unwrap().text.push_str(&unescape(&src[i..e]));
            i = e;
        }
    }
    while stack.len() > 1 { let x = stack.pop().unwrap(); stack.last_mut().unwrap().kids.push(x); }
    stack.pop().unwrap()
}

/// Reads a MusicXML score-partwise file: each part's first voice (first staff).
pub fn parse_musicxml(src: &str) -> Score {
    let root = parse_xml(src);
    let mut score = Score::default();
    let Some(sp) = root.kids.iter().find(|k| k.name == "score-partwise") else { return score };
    score.title = sp.find(&["work", "work-title"]).map(|x| x.text.trim().to_string())
        .or_else(|| sp.text_of("movement-title")).unwrap_or_default();
    let names: Vec<(String, String)> = sp.child("part-list").map(|pl| pl.all("score-part").map(|p| (p.attr("id").unwrap_or("").to_string(), p.text_of("part-name").unwrap_or_default())).collect()).unwrap_or_default();
    for p in sp.all("part") {
        let mut part = Part { name: names.iter().find(|(id, _)| Some(id.as_str()) == p.attr("id")).map(|x| x.1.clone()).unwrap_or_default(), ..Default::default() };
        let mut tuplet_count = 0;
        let mut staves = 1;
        let mut first_measure = true;
        for mx in p.all("measure") {
            // one measure per staff; per staff the first voice met is the main one
            let mut ms = vec![Measure::default(), Measure::default()];
            let num: u32 = mx.attr("number").and_then(|x| x.parse().ok()).unwrap_or(0);
            ms[0].number = num; ms[1].number = num;
            let mut voice_ids: [Vec<String>; 2] = [vec![], vec![]];
            for e in &mx.kids {
                let staff = e.text_of("staff").and_then(|x| x.parse::<usize>().ok()).unwrap_or(1).clamp(1, 2) - 1;
                match e.name.as_str() {
                    "attributes" => {
                        if let Some(st) = e.text_of("staves").and_then(|x| x.parse().ok()) { staves = st; }
                        if first_measure {
                            if let Some(f) = e.find(&["key", "fifths"]) { part.key = f.text.trim().parse().unwrap_or(0); }
                            if let Some(t) = e.child("time") {
                                part.time = match t.attr("symbol") {
                                    Some("common") => Some((0, 1)), Some("cut") => Some((0, 2)),
                                    _ => Some((t.text_of("beats").and_then(|x| x.parse().ok()).unwrap_or(4), t.text_of("beat-type").and_then(|x| x.parse().ok()).unwrap_or(4))),
                                };
                            }
                            for c in e.all("clef") {
                                if c.attr("number").map_or(true, |n| n == "1") && c.text_of("sign").as_deref() == Some("F") { part.bass = true; }
                            }
                        }
                    }
                    "direction" => {
                        if let Some(dy) = e.find(&["direction-type", "dynamics"]) {
                            if let Some(k) = dy.kids.first() { ms[staff].events.push(Event::Dynamic(k.name.clone())); }
                        }
                    }
                    "barline" => {
                        for m in ms.iter_mut() {
                            if let Some(r) = e.child("repeat") {
                                if r.attr("direction") == Some("forward") { m.repeat_start = true; } else { m.repeat_end = true; }
                            }
                            match e.text_of("bar-style").as_deref() { Some("light-heavy") => m.double_bar = 3, Some("light-light") => m.double_bar = 2, _ => {} }
                        }
                    }
                    "note" => {
                        if e.child("grace").is_some() { continue; }
                        let v = e.text_of("voice").unwrap_or_else(|| "1".into());
                        let ids = &mut voice_ids[staff];
                        let vi = match ids.iter().position(|x| *x == v) { Some(i) => i, None => { ids.push(v); ids.len() - 1 } };
                        let m = &mut ms[staff];
                        while m.voices.len() + 1 <= vi { m.voices.push(vec![]); }
                        let list = if vi == 0 { &mut m.events } else { &mut m.voices[vi - 1] };
                        let pitch = e.child("pitch").map(|p| {
                            let step = "CDEFGAB".find(p.text_of("step").unwrap_or_default().as_str()).unwrap_or(0) as u8;
                            (step, p.text_of("octave").and_then(|x| x.parse().ok()).unwrap_or(4))
                        });
                        let acc = e.text_of("accidental").map(|a| match a.as_str() {
                            "sharp" => 1, "flat" => -1, "natural" => 0, "double-sharp" | "sharp-sharp" => 2, "flat-flat" | "double-flat" => -2, _ => 0,
                        });
                        let value = match e.text_of("type").as_deref() {
                            Some("whole") => 0, Some("half") => 1, Some("quarter") => 2, Some("eighth") => 3, Some("16th") => 4,
                            Some("32nd") => 5, Some("64th") => 6, Some("128th") => 7, _ => 0,
                        };
                        let notations = e.child("notations");
                        let tie = e.all("tie").any(|t| t.attr("type") == Some("start")) || notations.map_or(false, |n| n.all("tied").any(|t| t.attr("type") == Some("start")));
                        let slur_start = notations.map_or(false, |n| n.all("slur").any(|t| t.attr("type") == Some("start")));
                        let slur_stop = notations.map_or(false, |n| n.all("slur").any(|t| t.attr("type") == Some("stop")));
                        let triplet = e.find(&["time-modification", "actual-notes"]).map(|x| x.text.trim() == "3").unwrap_or(false);
                        let measure_rest = e.child("rest").map_or(false, |r| r.attr("measure") == Some("yes")) || (e.child("rest").is_some() && e.child("type").is_none());
                        if e.child("chord").is_some() {
                            if let (Some(Event::Note(prev)), Some((s, o))) = (list.last_mut(), pitch) { prev.chord.push((s, o, acc)); }
                            continue;
                        }
                        let triplet_start = triplet && tuplet_count % 3 == 0;
                        if triplet { tuplet_count += 1; } else { tuplet_count = 0; }
                        let arts = notations.and_then(|n| n.child("articulations"));
                        let mut n = Note {
                            rest: e.child("rest").is_some(), accidental: acc, value, dots: e.all("dot").count() as u8, tie, triplet_start,
                            measure_rest, staccato: arts.map_or(false, |a| a.child("staccato").is_some()), accent: arts.map_or(false, |a| a.child("accent").is_some()),
                            ..Default::default()
                        };
                        if let Some((s, o)) = pitch { n.step = s; n.octave = o; }
                        // a slur sign between slurred notes: on each note that a slur continues from
                        let open = list.iter().rev().find_map(|ev| if let Event::Note(x) = ev { Some(x.slur) } else { None }).unwrap_or(false);
                        n.slur = (slur_start || open) && !slur_stop;
                        list.push(Event::Note(n));
                    }
                    _ => {}
                }
            }
            first_measure = false;
            let lower = ms.pop().unwrap();
            part.measures.push(ms.pop().unwrap());
            if staves > 1 { part.lower.push(lower); }
        }
        score.parts.push(part);
    }
    score
}

// ───────────────────────────── Thai notation ─────────────────────────────

/// Thai traditional notation (ด ร ม ฟ ซ ล ท, - for a beat without a new note; ห้อง separated by spaces or |)
/// written measure by measure. Notes and signs are written as Thai braille grade 1 writes them, through
/// `thai` (so ดํ, ดฺ keep the sign for the dot above or below); measures are separated by a blank cell, lines
/// of the source stay lines.
pub fn thai_notation(src: &str, thai: &dyn Fn(&str) -> String) -> String {
    let mut out = Vec::new();
    for line in src.lines() {
        let t = line.trim();
        if t.is_empty() { out.push(String::new()); continue; }
        // a line with no note letters is a heading or a word (ท่อน ๑, มือขวา, กลับต้น)
        let is_music = t.chars().all(|c| "ดรมฟซลท-ํฺ ·|".contains(c) || c.is_whitespace())
            && t.chars().any(|c| "ดรมฟซลท-".contains(c));
        if !is_music { out.push(thai(t)); continue; }
        let measures: Vec<String> = t.split(|c: char| c == '|' || c == '·' || c.is_whitespace())
            .filter(|m| !m.is_empty()).map(|m| thai(m)).collect();
        out.push(measures.join("\u{2800}"));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dots(s: &str) -> String { s.lines().map(crate::cells::dots_of).collect::<Vec<_>>().join("\n") }
    fn abc(s: &str) -> String { dots(&braille(&parse_abc(s), 40, &|t| t.to_string())) }
    #[test]
    fn scale_quarter_notes() {
        // octave 4 mark, C D E F quarters, blank between measures, G A B C (a 2nd: no mark), final bar
        assert_eq!(abc("M:4/4\nL:1/4\nK:C\nCDEF|GABc|]"),
            "3456-145-256\n5-1456-156-1246-12456-0-1256-246-2456-1456-126-13");
    }
    #[test]
    fn octave_marks_by_interval() {
        // a 6th up takes a mark; a 3rd, and a 4th that stays in the octave, do not
        assert_eq!(abc("L:1/4\nK:C\nCA FC|]"), "5-1456-5-246-12456-1456-126-13");
        // a new line always starts with a mark
        let s = parse_abc("L:1/4\nK:C\nCDEF|GABc|cBAG|]");
        assert_eq!(dots(&braille(&s, 12, &|t| t.to_string())).lines().nth(1).unwrap().split('-').next(), Some("46"));
    }
    #[test]
    fn accidentals_rests_chords_keys() {
        assert_eq!(abc("M:3/4\nL:1/8\nK:G\n^F2 z2 G2|]"), "146-3456-14-256\n146-5-12456-1236-1256-126-13");
        // top note, intervals downward (3rd, 5th); the next mark is reckoned from the written note
        assert_eq!(abc("L:1/4\nK:C\n[CEG]2 c2|]"), "5-1235-346-35-46-1345-126-13");
        assert_eq!(crate::cells::dots_of(&signature(-4, Some((6, 8)))), "3456-145-126-3456-124-236");
        assert_eq!(crate::cells::dots_of(&signature(0, Some((0, 1)))), "46-14");
    }
    #[test]
    fn musicxml_reader() {
        let x = r#"<score-partwise><part-list><score-part id="P1"><part-name>A</part-name></score-part></part-list><part id="P1"><measure>
          <attributes><key><fifths>-2</fifths></key><time symbol="common"><beats>4</beats><beat-type>4</beat-type></time></attributes>
          <direction><direction-type><dynamics><mf/></dynamics></direction-type></direction>
          <note><pitch><step>B</step><alter>-1</alter><octave>4</octave></pitch><type>quarter</type><dot/><notations><slur type="start"/></notations></note>
          <note><pitch><step>C</step><octave>5</octave></pitch><type>eighth</type><notations><slur type="stop"/></notations></note>
          <note><pitch><step>D</step><octave>5</octave></pitch><type>half</type><tie type="start"/></note></measure>
          <measure><note><pitch><step>D</step><octave>5</octave></pitch><type>quarter</type></note><note><rest/><type>quarter</type></note>
          <note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><type>half</type><accidental>sharp</accidental>
          <notations><articulations><staccato/></articulations></notations></note>
          <barline><bar-style>light-heavy</bar-style></barline></measure></part></score-partwise>"#;
        assert_eq!(dots(&braille(&parse_musicxml(x), 40, &|t| t.to_string())),
            "126-126-46-14\n345-134-124-5-2456-3-14-145-135-4-14-0-156-1236-236-146-5-12345-126-13");
    }
    #[test]
    fn keyboard_bar_over_bar() {
        let note = |st: u8, o: i32, v: u8, ch: Vec<(u8, i32, Option<i8>)>| Event::Note(Note { step: st, octave: o, value: v, chord: ch, ..Default::default() });
        let mut v2 = Measure::default();
        v2.events = vec![note(3, 4, 0, vec![])];
        v2.voices = vec![vec![note(0, 4, 1, vec![]), note(1, 4, 1, vec![])]];
        v2.double_bar = 3;
        let mut lh2 = Measure::default();
        lh2.events = vec![note(3, 2, 0, vec![])];
        lh2.double_bar = 3;
        let p = Part {
            time: Some((4, 4)),
            measures: vec![Measure { events: vec![note(2, 5, 1, vec![(0, 5, None)]), note(4, 4, 1, vec![])], ..Default::default() }, v2],
            lower: vec![Measure { events: vec![note(0, 3, 0, vec![(4, 3, None)])], ..Default::default() }, lh2],
            ..Default::default()
        };
        let got = dots(&braille(&Score { parts: vec![p], ..Default::default() }, 40, &|t| t.to_string()));
        // RH: E5 over C5 (3rd down), G4 a 6th below → mark; in-accord F4 / C4 D4. LH: C3 with G3 a 5th up; F2 a 5th
        // below into another octave → mark. Measure 2 starts in the same column in both lines.
        assert_eq!(got, "3456-145-256\n\
            2-0-46-345-46-1234-346-5-1235-0-123456-126-345-5-1345-135-126-13\n\
            0-0-456-345-456-13456-35-0-0-0-45-123456-126-13");
    }
    #[test]
    fn thai_notation_measures() {
        let g = |t: &str| t.chars().map(|c| match c { '-' => '\u{2824}', 'ด' => '\u{2819}', _ => '\u{283F}' }).collect::<String>();
        assert_eq!(thai_notation("---ด ---ด|-ด-ด", &g), "⠤⠤⠤⠙⠀⠤⠤⠤⠙⠀⠤⠙⠤⠙");
        assert_eq!(thai_notation("ท่อน", &g), "⠿⠿⠿⠿");
    }
}
