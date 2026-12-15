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
    /// Part of a triplet (sounds 2/3 of its written value).
    pub triplet: bool,
    /// Fingering by pitch (diatonic number of the note or of a chord note): 1–5.
    pub fingers: Vec<(i32, u8)>,
    /// Start and length in the part's divisions when the source gives them (MusicXML), else 0.
    pub start: u32,
    pub duration: u32,
    /// A lyric syllable (first verse) and whether its word goes on after it (begin, middle).
    pub lyric: Option<(String, bool)>,
    /// Syllabic slur written after the note: 1 single, 2 doubled.
    pub syllable_slur: u8,
}

impl Default for Note {
    fn default() -> Self {
        Note { rest: false, step: 0, octave: 4, accidental: None, value: 2, dots: 0, chord: vec![], tie: false, slur: false,
               triplet_start: false, staccato: false, accent: false, measure_rest: false,
               triplet: false, fingers: vec![], start: 0, duration: 0, lyric: None, syllable_slur: 0 }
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
    /// Notes carry their start times (MusicXML), so voices may have gaps.
    pub timed: bool,
    /// A print page turn before this measure: the number of the print page it begins.
    pub turn: Option<u32>,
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
    /// The organ pedal staff; empty if none.
    pub pedal: Vec<Measure>,
    /// Divisions of a quarter note (MusicXML `divisions`); 0 means 384.
    pub quarter: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub title: String,
    /// The source numbers its print pages (page turns are shown, and the print page on every braille page).
    pub print_pages: bool,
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

fn pitch_of(n: &Note) -> i32 { n.octave * 7 + n.step as i32 }
fn finger_cell(f: u8) -> String { d(match f { 1 => "1", 2 => "12", 3 => "123", 4 => "2", _ => "13" }) }

/// Length of an event in the part's divisions.
fn ev_len(e: &Event, quarter: u32) -> u32 {
    match e {
        Event::Dynamic(_) => 0,
        Event::Note(n) if n.duration > 0 => n.duration,
        Event::Note(n) => {
            let whole = 4 * quarter;
            let v = if n.measure_rest { 0 } else { n.value };
            let base = whole >> v.min(7);
            let mut len = base;
            for k in 1..=n.dots { len += base >> k; }
            if n.triplet { len * 2 / 3 } else { len }
        }
    }
}

/// Start time of each event (a word sign takes the time of the note after it) and the end of the list.
fn times(list: &[Event], timed: bool, quarter: u32) -> (Vec<u32>, u32) {
    let mut t = 0;
    let mut v: Vec<u32> = Vec::with_capacity(list.len());
    for e in list {
        if let (true, Event::Note(n)) = (timed, e) { t = n.start; }
        v.push(t);
        t += ev_len(e, quarter);
    }
    // a word sign stands at the time of the next note
    for k in (0..list.len()).rev() {
        if matches!(list[k], Event::Dynamic(_)) { v[k] = if k + 1 < list.len() { v[k + 1] } else { t }; }
    }
    (v, t)
}

/// The braille of one measure; `prev` is the last pitch written (diatonic number), None at a line start.
fn measure_cells(m: &Measure, prev: &mut Option<i32>, up: bool, quarter: u32) -> String {
    measure_slice(m, 0, m.events.len(), prev, up, quarter)
}

/// Events `from..to` of the main voice of a measure (a measure with more voices is written whole).
fn measure_slice(m: &Measure, from: usize, to: usize, prev: &mut Option<i32>, up: bool, quarter: u32) -> String {
    let mut s = String::new();
    if from == 0 && m.repeat_start { s.push_str(&d("126-2356")); }
    if m.voices.is_empty() {
        events_cells(&m.events[from..to], prev, up, &mut s);
    } else if !part_measure(m, prev, up, quarter, &mut s) {
        // full-measure in-accord: treble voices from the highest, bass voices from the lowest
        let mut voices: Vec<&Vec<Event>> = std::iter::once(&m.events).chain(m.voices.iter()).collect();
        order_voices(&mut voices, up);
        for (k, v) in voices.iter().enumerate() {
            if k > 0 { s.push_str(&d("126-345")); *prev = None; }
            events_cells(v, prev, up, &mut s);
        }
        // the first note of the next measure takes an octave mark
        *prev = None;
    }
    if to == m.events.len() {
        if m.repeat_end { s.push_str(&d("126-23")); }
        match m.double_bar { 3 => s.push_str(&d("126-13")), 2 => s.push_str(&d("126-13-3")), _ => {} }
    }
    s
}

fn mean_pitch(v: &[Event]) -> Option<f64> {
    let p: Vec<i32> = v.iter().filter_map(|e| match e { Event::Note(n) if !n.rest && !n.measure_rest => Some(pitch_of(n)), _ => None }).collect();
    (!p.is_empty()).then(|| p.iter().sum::<i32>() as f64 / p.len() as f64)
}

fn order_voices(v: &mut Vec<&Vec<Event>>, up: bool) {
    v.sort_by(|a, b| {
        let (pa, pb) = (mean_pitch(a), mean_pitch(b));
        match (pa, pb) {
            (Some(x), Some(y)) => if up { x.partial_cmp(&y).unwrap() } else { y.partial_cmp(&x).unwrap() },
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            _ => std::cmp::Ordering::Equal,
        }
    });
}

/// Part-measure in-accord: when another voice sounds in only part of the measure, the measure is cut into
/// sections at the points where voices begin or end; sections are joined by the measure-division sign
/// (46-13) and the voices of a section by the part-measure in-accord sign (5-2). Returns false (and writes
/// nothing) when every voice fills the measure, or when the main voice has no note boundary at a cut.
fn part_measure(m: &Measure, prev: &mut Option<i32>, up: bool, quarter: u32, s: &mut String) -> bool {
    if !m.timed { return false; }
    let (mt, end) = times(&m.events, true, quarter);
    let mut cuts = vec![0, end];
    let mut partial = false;
    let mut spans: Vec<Vec<(u32, u32, usize, usize)>> = vec![];
    for v in &m.voices {
        let (vt, _) = times(v, true, quarter);
        let mut sp: Vec<(u32, u32, usize, usize)> = vec![];
        for (k, e) in v.iter().enumerate() {
            let (st, en) = (vt[k], vt[k] + ev_len(e, quarter));
            match sp.last_mut() {
                Some(last) if last.1 == st => { last.1 = en; last.3 = k + 1; }
                _ => sp.push((st, en, k, k + 1)),
            }
        }
        if !(sp.len() == 1 && sp[0].0 == 0 && sp[0].1 >= end) { partial = true; }
        for x in &sp { cuts.push(x.0); cuts.push(x.1.min(end)); }
        spans.push(sp);
    }
    if !partial { return false; }
    cuts.sort();
    cuts.dedup();
    // the main voice must have a note boundary at every cut
    let starts_at = |t: u32| -> Option<usize> {
        if t == end { return Some(m.events.len()); }
        (0..m.events.len()).find(|&k| mt[k] == t && (k == 0 || !matches!(m.events[k - 1], Event::Dynamic(_)) || mt[k - 1] != t))
            .map(|k| { let mut k = k; while k > 0 && matches!(m.events[k - 1], Event::Dynamic(_)) && mt[k - 1] == t { k -= 1; } k })
    };
    let idx: Vec<Option<usize>> = cuts.iter().map(|&t| starts_at(t)).collect();
    if idx.iter().any(|x| x.is_none()) { return false; }
    let mut out = String::new();
    let mut p = *prev;
    for w in 0..cuts.len() - 1 {
        let (a, b) = (cuts[w], cuts[w + 1]);
        let main = &m.events[idx[w].unwrap()..idx[w + 1].unwrap()];
        let mut parts: Vec<Vec<Event>> = vec![main.to_vec()];
        for (vi, v) in m.voices.iter().enumerate() {
            let (vt, _) = times(v, true, quarter);
            let inside: Vec<Event> = v.iter().enumerate().filter(|(k, _)| vt[*k] >= a && vt[*k] < b).map(|(_, e)| e.clone()).collect();
            if inside.is_empty() { continue; }
            // a voice must fill the section exactly
            let len: u32 = inside.iter().map(|e| ev_len(e, quarter)).sum();
            if len != b - a || !spans[vi].iter().any(|x| x.0 <= a && x.1 >= b) { return false; }
            parts.push(inside);
        }
        if w > 0 { out.push_str(&d("46-13")); p = None; }
        let mut refs: Vec<&Vec<Event>> = parts.iter().collect();
        order_voices(&mut refs, up);
        for (k, v) in refs.iter().enumerate() {
            if k > 0 { out.push_str(&d("5-2")); p = None; }
            events_cells(v, &mut p, up, &mut out);
        }
    }
    s.push_str(&out);
    *prev = None;
    true
}

/// Notes of one voice. In a chord the written note is the top one and intervals read down, or with `up`
/// (left hand, bass clef, pedal) the bottom one and intervals read up. Signs before a note: triplet,
/// staccato, accent, accidental, octave mark; after it: dots, fingering, intervals (each with its
/// accidental, octave mark and fingering), tie, slur.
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
                let finger = |pitch: i32| n.fingers.iter().find(|f| f.0 == pitch).map(|f| finger_cell(f.1)).unwrap_or_default();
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
                s.push_str(&finger(pitch));
                for &(st, o, a) in &all[1..] {
                    if let Some(a) = a { s.push_str(&accidental(a)); }
                    let q = o * 7 + st as i32;
                    let dist = (pitch - q).abs();
                    if dist > 7 { s.push_str(&octave_mark(o)); }
                    s.push_str(&interval(dist));
                    s.push_str(&finger(q));
                }
                // a syllabic slur comes before a tie
                if n.syllable_slur > 0 { s.push_str(&d(if n.syllable_slur == 2 { "14-14" } else { "14" })); }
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
/// key and time signature, and the music. A single staff is written line by line; two or three staves
/// (keyboard, organ) bar over bar.
pub fn braille(score: &Score, width: usize, title: &dyn Fn(&str) -> String) -> String {
    blocks(score, width, title).into_iter().flat_map(|b| b.lines).collect::<Vec<_>>().join("\n").trim_end().to_string()
}

/// Lines that stay together on one braille page (a parallel, a heading); `center` for headings and
/// signatures, which are centred on the line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub lines: Vec<String>,
    pub center: bool,
    /// The print page in effect where the block begins.
    pub print: u32,
    /// Print page turns inside the block: (part, measure, new print page).
    pub turns: Vec<(usize, usize, u32)>,
}

/// Print page state while blocks are written: the part, the current print page, and the turns that take a
/// page number (on a braille page with two or more turns).
struct Print<'a> { part: usize, cur: u32, numbered: &'a std::collections::HashSet<(usize, usize)> }

impl Print<'_> {
    /// The turnover sign 5-25 before measure `k` (with the new page number, numeric indicator and upper
    /// digits, when `number`), then a space.
    fn sign(&self, m: Option<&Measure>, k: usize, always_number: bool) -> String {
        match m.and_then(|m| m.turn) {
            Some(pg) => {
                let num = if always_number || self.numbered.contains(&(self.part, k)) { format!("{}{}", d("3456"), upper_num(pg)) } else { String::new() };
                format!("{}{num}\u{2800}", d("5-25"))
            }
            None => String::new(),
        }
    }
}

/// The score as blocks: the title, then for each part its name, its key and time signature, and its music.
pub fn blocks(score: &Score, width: usize, title: &dyn Fn(&str) -> String) -> Vec<Block> {
    blocks_numbered(score, width, title, &Default::default())
}

/// Blocks, with the turnover signs of the measures in `numbered` ((part, measure)) followed by the page number.
fn blocks_numbered(score: &Score, width: usize, title: &dyn Fn(&str) -> String, numbered: &std::collections::HashSet<(usize, usize)>) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    let head = |out: &mut Vec<Block>, t: String, print: u32| out.push(Block { lines: vec![t], center: true, print, ..Default::default() });
    if !score.title.is_empty() { head(&mut out, title(&score.title), 1); }
    for (pi, p) in score.parts.iter().enumerate() {
        // every part starts again from the first print page
        let mut pr = Print { part: pi, cur: 1, numbered };
        if score.parts.len() > 1 && !p.name.is_empty() { head(&mut out, title(&p.name), pr.cur); }
        let sig = signature(p.key, p.time);
        if !sig.is_empty() { head(&mut out, sig, pr.cur); }
        if p.lower.is_empty() && p.measures.iter().any(|m| m.events.iter().any(|e| matches!(e, Event::Note(n) if n.lyric.is_some()))) {
            vocal(p, width, title, &mut out, &mut pr);
            continue;
        }
        let mut staves = vec![Staff { ms: &p.measures, sign: String::new(), up: p.bass }];
        if !p.lower.is_empty() {
            staves[0] = Staff { ms: &p.measures, sign: d("46-345"), up: false };
            staves.push(Staff { ms: &p.lower, sign: d("456-345"), up: true });
            if !p.pedal.is_empty() { staves.push(Staff { ms: &p.pedal, sign: d("45-345"), up: true }); }
        }
        layout(p, &staves, width, &mut out, &mut pr);
    }
    out
}

/// Braille pages of `lines` lines of `width` cells, as in braille music: the first line of every page
/// carries the braille page number at the right (numeric indicator, upper digits) and, from page 2, the
/// title as a running head centred with at least three blank cells on each side; headings and signatures
/// are centred; a block (a parallel) is never divided between pages.
///
/// When the source numbers its print pages, the first line also carries the print page at the left (5-25,
/// numeric indicator, upper digits; two or more print pages joined by a hyphen, the numeric indicator not
/// repeated), and a turnover sign stands at each page turn: with the new page number only when the braille
/// page has two turns or more (in vocal music always).
pub fn pages(score: &Score, width: usize, lines: usize, title: &dyn Fn(&str) -> String) -> Vec<Vec<String>> {
    let running = if score.title.is_empty() { String::new() } else { title(&score.title) };
    let mut numbered = std::collections::HashSet::new();
    let mut last = vec![];
    // the numbers lengthen lines, which can move turns to other braille pages: repeat until it settles
    for _ in 0..4 {
        let (pg, turns) = paginate_ex(blocks_numbered(score, width, title, &numbered), width, lines, &running, score.print_pages);
        let next: std::collections::HashSet<(usize, usize)> = turns.iter().filter(|t| t.len() >= 2).flatten().map(|t| (t.0, t.1)).collect();
        last = pg;
        if next == numbered { break; }
        numbered = next;
    }
    last
}

/// Puts blocks on pages (see [`pages`]); `running` is the running head from page 2; `print` shows the print
/// page of each braille page.
pub fn paginate(blocks: Vec<Block>, width: usize, lines: usize, running: &str, print: bool) -> Vec<Vec<String>> {
    paginate_ex(blocks, width, lines, running, print).0
}

fn paginate_ex(blocks: Vec<Block>, width: usize, lines: usize, running: &str, print: bool) -> (Vec<Vec<String>>, Vec<Vec<(usize, usize, u32)>>) {
    let cap = lines.max(2) - 1;
    // per page: lines, print page at the top, turns
    let mut body: Vec<(Vec<String>, u32, Vec<(usize, usize, u32)>)> = vec![(vec![], blocks.first().map_or(1, |b| b.print.max(1)), vec![])];
    for b in blocks {
        let ls: Vec<String> = b.lines.iter().map(|l| if b.center { center(l, width) } else { l.clone() }).collect();
        for (ci, chunk) in ls.chunks(cap).enumerate() {
            if body.last().unwrap().0.len() + chunk.len() > cap { body.push((vec![], b.print.max(1), vec![])); }
            let pg = body.last_mut().unwrap();
            if pg.0.is_empty() { pg.1 = b.print.max(1); }
            pg.0.extend(chunk.iter().cloned());
            if ci == 0 { pg.2.extend(b.turns.iter().cloned()); }
        }
    }
    if body.len() > 1 && body.last().unwrap().0.is_empty() { body.pop(); }
    let turns: Vec<Vec<(usize, usize, u32)>> = body.iter().map(|b| b.2.clone()).collect();
    let pages = body.into_iter().enumerate().map(|(i, (b, first, t))| {
        let print_ref = if print {
            let last = t.iter().map(|x| x.2).max().unwrap_or(first).max(first);
            let mut s = format!("{}{}{}", d("5-25"), d("3456"), upper_num(first));
            if last > first { s.push_str(&d("36")); s.push_str(&upper_num(last)); }
            s
        } else { String::new() };
        let mut page = vec![top_line(i as u32 + 1, if i == 0 { "" } else { running }, &print_ref, width)];
        page.extend(b);
        page
    }).collect();
    (pages, turns)
}

fn center(l: &str, width: usize) -> String {
    let n = l.chars().count();
    if n >= width { return l.to_string(); }
    format!("{}{}", "\u{2800}".repeat((width - n) / 2), l)
}

/// The first line of a braille page: the print page reference at the left (if any), the running head
/// centred with at least three blank cells on either side, the braille page number at the right.
fn top_line(page: u32, head: &str, print_ref: &str, width: usize) -> String {
    let num = format!("{}{}", d("3456"), upper_num(page));
    let (nl, ll) = (num.chars().count(), print_ref.chars().count());
    let left_gap = if ll == 0 { 3 } else { ll + 3 };
    let room = width.saturating_sub(nl + 3 + left_gap);
    let head: String = head.chars().take(room).collect();
    let hl = head.chars().count();
    let mut line = print_ref.to_string();
    if hl > 0 {
        let start = ((width.saturating_sub(hl)) / 2).max(left_gap).min(width.saturating_sub(nl + 3 + hl));
        line.push_str(&"\u{2800}".repeat(start.saturating_sub(ll)));
        line.push_str(&head);
    }
    let pad = width.saturating_sub(line.chars().count() + nl).max(1);
    format!("{line}{}{num}", "\u{2800}".repeat(pad))
}

/// North American braille ASCII for braille cells (dots 1-6); other characters stay as they are.
pub fn to_brf(cells: &str) -> String {
    const A: &[u8] = b" A1B'K2L@CIF/MSP\"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\\0Z7(_?W]#Y)=";
    cells.chars().map(|c| if ('\u{2800}'..'\u{2840}').contains(&c) { A[c as usize - 0x2800] as char } else { c }).collect()
}

/// Vocal music: parallels of a word line (cell 1: marginal measure number, a space, the words of those
/// measures in literary braille, syllables joined into words) over a music line (cell 3). A syllable sung
/// on several notes takes the syllabic slur after each of its notes but the last; with more than four
/// notes a doubled slur after the first note and a single one after the next-to-last. A word that goes on
/// into the next parallel ends with a hyphen. Thai syllables are joined without a space, as Thai is printed.
fn vocal(p: &Part, width: usize, words: &dyn Fn(&str) -> String, out: &mut Vec<Block>, pr: &mut Print) {
    let quarter = if p.quarter == 0 { 384 } else { p.quarter };
    let mut ms: Vec<Measure> = p.measures.clone();
    // syllabic slurs: a note without a syllable after a sung note belongs to that syllable
    let mut groups: Vec<Vec<(usize, usize)>> = vec![];
    for (mi, m) in ms.iter().enumerate() {
        for (ei, e) in m.events.iter().enumerate() {
            let Event::Note(n) = e else { continue };
            if n.rest || n.measure_rest { groups.push(vec![]); continue; }
            match (n.lyric.is_some(), groups.last_mut()) {
                (false, Some(g)) if !g.is_empty() => g.push((mi, ei)),
                _ => groups.push(vec![(mi, ei)]),
            }
        }
    }
    for g in groups.iter().filter(|g| g.len() > 1) {
        let marks: Vec<(usize, u8)> = if g.len() > 4 { vec![(0, 2), (g.len() - 2, 1)] } else { (0..g.len() - 1).map(|k| (k, 1)).collect() };
        for (k, kind) in marks {
            let (mi, ei) = g[k];
            if let Event::Note(n) = &mut ms[mi].events[ei] { n.syllable_slur = kind; n.slur = false; }
        }
    }
    let text_of = |m: &Measure| -> Vec<(String, bool)> {
        m.events.iter().filter_map(|e| match e { Event::Note(n) => n.lyric.clone(), _ => None }).collect()
    };
    let n = ms.len();
    let number = |k: usize| if ms[k].number > 0 { ms[k].number } else { k as u32 + 1 };
    let digits = (0..n).map(|k| number(k).to_string().len()).max().unwrap_or(1);
    let thai = |c: char| ('\u{0e00}'..='\u{0e7f}').contains(&c);
    let join = |syl: &[(String, bool)], open_end: bool| -> String {
        let mut t = String::new();
        let mut cont = false;
        for (x, more) in syl {
            let glue = cont || (t.chars().last().map_or(false, thai) && x.chars().next().map_or(false, thai));
            if !t.is_empty() && !glue { t.push(' '); }
            t.push_str(x);
            cont = *more;
        }
        if open_end && cont { t.push('-'); }
        t
    };
    let mut k = 0;
    while k < n {
        let num = number(k).to_string();
        let margin = format!("{}{}\u{2800}", "\u{2800}".repeat(digits - num.len()), lower_num(number(k)));
        let mut music = String::from("\u{2800}\u{2800}");
        let mut syl: Vec<(String, bool)> = vec![];
        let mut prev = None;
        let mut first = true;
        let print = pr.cur;
        let mut turns = vec![];
        while k < n {
            let mut tp = prev;
            // a page turn is shown in the music line only, always with the new page number
            let cells = pr.sign(Some(&ms[k]), k, true) + &measure_cells(&ms[k], &mut tp, p.bass, quarter);
            let mut s2 = syl.clone();
            s2.extend(text_of(&ms[k]));
            let wl = format!("{margin}{}", words(&join(&s2, k + 1 < n)));
            let fits = music.chars().count() + if first { 0 } else { 1 } + cells.chars().count() <= width && wl.chars().count() <= width;
            if !first && !fits { break; }
            if !first { music.push('\u{2800}'); }
            music.push_str(&cells);
            prev = tp; syl = s2; first = false;
            if let Some(pg) = ms[k].turn { turns.push((pr.part, k, pg)); pr.cur = pg; }
            k += 1;
        }
        // a word still open at the end of the parallel takes a hyphen
        let word_line = format!("{margin}{}", words(&join(&syl, k < n)));
        out.push(Block { lines: vec![word_line.trim_end_matches('\u{2800}').to_string(), music.trim_end_matches('\u{2800}').to_string()], center: false, print, turns });
    }
}

struct Staff<'a> { ms: &'a [Measure], sign: String, up: bool }

/// The length of a beat in divisions: the quarter, a dotted quarter in compound time, the half in cut time.
fn beat(p: &Part) -> u32 {
    let q = if p.quarter == 0 { 384 } else { p.quarter };
    match p.time {
        Some((0, 2)) => 2 * q,
        Some((b, 8)) if b > 3 && b % 3 == 0 => q * 3 / 2,
        Some((_, t)) if t > 0 => 4 * q / t,
        _ => q,
    }
}

/// Lines of music. With several staves every group of lines is a parallel: the first line starts with the
/// marginal measure number (lower-cell digits, no numeric indicator, right-aligned, then a space — or dot 3
/// when the parallel begins inside a measure) and its hand sign; the other lines are indented to the same
/// column; each measure begins in the same column in every line. Every line starts with an octave mark.
/// A measure that does not fit goes to the next line; a measure longer than a line, or the first measure
/// of a line that would not otherwise fit, is divided with the music hyphen (dot 5) at a point where every
/// staff has a note boundary, between beats if possible; a measure of six cells or fewer is not divided.
fn layout(p: &Part, staves: &[Staff], width: usize, out: &mut Vec<Block>, pr: &mut Print) {
    let quarter = if p.quarter == 0 { 384 } else { p.quarter };
    let parallel = staves.len() > 1;
    let n = staves.iter().map(|s| s.ms.len()).max().unwrap_or(0);
    let empty = Measure::default();
    let get = |si: usize, k: usize| staves[si].ms.get(k).unwrap_or(&empty);
    let number = |k: usize| staves[0].ms.get(k).map(|m| m.number).filter(|&x| x > 0).unwrap_or(k as u32 + 1);
    let digits = (0..n).map(|k| number(k).to_string().len()).max().unwrap_or(1);
    let bt = beat(p);
    let mut k = 0;
    let mut from = vec![0usize; staves.len()];
    while k < n {
        let mut lines: Vec<String> = vec![];
        if parallel {
            let num = number(k).to_string();
            let sep = if from.iter().any(|&f| f > 0) { d("3") } else { "\u{2800}".to_string() };
            let margin = format!("{}{}{}", "\u{2800}".repeat(digits - num.len()), lower_num(number(k)), sep);
            let indent = margin.chars().count();
            for (si, st) in staves.iter().enumerate() {
                lines.push(if si == 0 { format!("{margin}{}", st.sign) } else { format!("{}{}", "\u{2800}".repeat(indent), st.sign) });
            }
        } else {
            lines.push(String::new());
        }
        let head = lines[0].chars().count();
        let mut prevs: Vec<Option<i32>> = vec![None; staves.len()];
        let mut first = true;
        let print = pr.cur;
        let mut turns = vec![];
        while k < n {
            let cur = lines[0].chars().count();
            let sep = if first { 0 } else { 1 };
            // a page turn before the measure: the turnover sign in every line of the parallel, aligned
            let starting = from.iter().all(|&f| f == 0);
            let sign = if starting { pr.sign(staves[0].ms.get(k), k, false) } else { String::new() };
            let turn = if starting { staves[0].ms.get(k).and_then(|m| m.turn) } else { None };
            let render = |prevs: &mut Vec<Option<i32>>, from: &[usize], to: Option<&[usize]>| -> Vec<String> {
                (0..staves.len()).map(|si| {
                    let m = get(si, k);
                    let t = to.map(|t| t[si]).unwrap_or(m.events.len());
                    sign.clone() + &measure_slice(m, from[si], t, &mut prevs[si], staves[si].up, quarter)
                }).collect()
            };
            let mut record = |turns: &mut Vec<(usize, usize, u32)>| if let Some(pg) = turn { turns.push((pr.part, k, pg)); pr.cur = pg; };
            let mut tp = prevs.clone();
            let whole = render(&mut tp, &from, None);
            let w = whole.iter().map(|c| c.chars().count()).max().unwrap_or(0);
            if cur + sep + w <= width {
                push_aligned(&mut lines, &whole, w, first, None);
                record(&mut turns);
                prevs = tp; from.iter_mut().for_each(|f| *f = 0); k += 1; first = false;
                continue;
            }
            // would the measure fit at the start of a fresh line?
            let mut fp = vec![None; staves.len()];
            let fresh = render(&mut fp, &from, None).iter().map(|c| c.chars().count()).max().unwrap_or(0);
            let short = fresh <= 6;
            if !first && (fresh <= width - head || short) { break; }
            // divide the measure
            let room = width.saturating_sub(cur + sep + 1 + sign.chars().count());
            let split = if short { None } else { split_point(staves, k, &from, &prevs, room, bt, quarter, &empty) };
            if let Some(to) = split {
                let mut tp = prevs.clone();
                let part = render(&mut tp, &from, Some(&to));
                let w = part.iter().map(|c| c.chars().count()).max().unwrap_or(0);
                push_aligned(&mut lines, &part, w, first, Some(d("5")));
                record(&mut turns);
                from = to;
                break;
            }
            if first {
                // nothing better: the measure runs past the line width
                push_aligned(&mut lines, &whole, w, first, None);
                record(&mut turns);
                prevs = tp; from.iter_mut().for_each(|f| *f = 0); k += 1; first = false;
                continue;
            }
            break;
        }
        out.push(Block { lines: lines.iter().map(|l| l.trim_end_matches('\u{2800}').to_string()).collect(), center: false, print, turns });
    }
}

/// Appends a measure (or part of one) to each line, padding every line to the same width; `hyphen` ends
/// each non-empty part.
fn push_aligned(lines: &mut [String], cells: &[String], w: usize, first: bool, hyphen: Option<String>) {
    for (line, c) in lines.iter_mut().zip(cells) {
        if !first { line.push('\u{2800}'); }
        line.push_str(c);
        if let (Some(h), false) = (&hyphen, c.is_empty()) { line.push_str(h); }
        else { for _ in c.chars().count()..w { line.push('\u{2800}'); } }
    }
}

/// The latest point of measure `k` after `from` where every staff has a note boundary and the parts up to
/// it fit in `room` cells; beat points first.
fn split_point<'a>(staves: &[Staff<'a>], k: usize, from: &[usize], prevs: &[Option<i32>], room: usize, beat: u32, quarter: u32,
               empty: &'a Measure) -> Option<Vec<usize>> {
    let get = |si: usize, k: usize| -> &'a Measure { staves[si].ms.get(k).unwrap_or(empty) };
    let mut maps: Vec<Option<Vec<(u32, usize)>>> = vec![];
    let mut start = 0;
    for si in 0..staves.len() {
        let m = get(si, k);
        if m.events.is_empty() { maps.push(None); continue; }
        if !m.voices.is_empty() { return None; }
        let (t, _) = times(&m.events, m.timed, quarter);
        if from[si] < t.len() { start = start.max(t[from[si]]); }
        let pts: Vec<(u32, usize)> = (from[si] + 1..m.events.len())
            .filter(|&j| !matches!(m.events[j - 1], Event::Dynamic(_)))
            .map(|j| (t[j], j)).collect();
        maps.push(Some(pts));
    }
    let mut common: Vec<u32> = match maps.iter().flatten().next() { Some(m) => m.iter().map(|x| x.0).filter(|&t| t > start).collect(), None => return None };
    for m in maps.iter().flatten() { common.retain(|t| m.iter().any(|x| x.0 == *t)); }
    common.sort();
    common.dedup();
    common.reverse();
    let on_beat: Vec<u32> = common.iter().cloned().filter(|t| beat > 0 && t % beat == 0).collect();
    for t in on_beat.iter().chain(common.iter()) {
        let to: Vec<usize> = (0..staves.len()).map(|si| match &maps[si] {
            Some(m) => m.iter().find(|x| x.0 == *t).map(|x| x.1).unwrap(),
            None => 0,
        }).collect();
        let fits = (0..staves.len()).all(|si| {
            let mut p = prevs[si];
            measure_slice(get(si, k), from[si], to[si], &mut p, staves[si].up, quarter).chars().count() <= room
        });
        if fits { return Some(to); }
    }
    None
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
    let mut finger: Option<u8> = None;
    let mut page = 1u32;
    let mut pending_turn: Option<u32> = None;
    for raw in src.lines() {
        // %%newpage: a print page turn before the next measure
        if raw.trim_start().starts_with("%%newpage") {
            page = raw.trim_start()[9..].trim().parse().unwrap_or(page + 1);
            pending_turn = Some(page);
            score.print_pages = true;
            continue;
        }
        let line = raw.split('%').next().unwrap_or("");
        let t = line.trim();
        if t.len() > 1 && t.as_bytes()[1] == b':' && t.as_bytes()[0].is_ascii_alphabetic() && !t.starts_with("|:") {
            let (k, v) = (t.as_bytes()[0] as char, t[2..].trim());
            match k {
                'T' if score.title.is_empty() => score.title = v.to_string(),
                'M' => part.time = match v { "C" => Some((0, 1)), "C|" => Some((0, 2)), _ => v.split_once('/').and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))) },
                'L' => if let Some((a, b)) = v.split_once('/') { unit = (a.trim().parse().unwrap_or(1), b.trim().parse().unwrap_or(8)); },
                'w' => abc_words(&mut part, &mut m, v),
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
                    else if let Ok(f @ 1..=5) = w.parse::<u8>() { finger = Some(f); }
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
                    if m.events.is_empty() { if let Some(t) = pending_turn.take() { m.turn = Some(t); } }
                    for w in pending_dyn.drain(..) { m.events.push(Event::Dynamic(w)); }
                    let (mut n, j) = abc_note(&c, i, unit);
                    if tuplet_left > 0 {
                        n.triplet_start = tuplet_left == 3 && !m.events.iter().rev().take(2).any(|e| matches!(e, Event::Note(x) if x.triplet_start));
                        n.triplet = true;
                        tuplet_left -= 1;
                    }
                    if let Some(f) = finger.take() { n.fingers.push((pitch_of(&n), f)); }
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
    // 255 marked notes already given a place in the lyrics
    for m in part.measures.iter_mut() { for e in m.events.iter_mut() { if let Event::Note(n) = e { if n.syllable_slur == 255 { n.syllable_slur = 0; } } } }
    score.parts.push(part);
    score
}

/// ABC `w:` lyrics, given to the notes written so far that have no syllable yet: words split by spaces,
/// syllables by '-'; '_' holds the previous syllable on, '*' skips a note.
fn abc_words(part: &mut Part, cur: &mut Measure, v: &str) {
    let mut toks: Vec<(String, bool)> = vec![];
    for word in v.split_whitespace() {
        let parts: Vec<&str> = word.split('-').collect();
        for (i, s) in parts.iter().enumerate() {
            let more = i + 1 < parts.len();
            for (j, piece) in s.split('_').enumerate() {
                if j > 0 { toks.push(("_".into(), false)); }
                if !piece.is_empty() { toks.push((piece.to_string(), more)); }
            }
        }
    }
    let mut it = toks.into_iter();
    for m in part.measures.iter_mut().chain(std::iter::once(cur)) {
        for e in m.events.iter_mut() {
            let Event::Note(n) = e else { continue };
            if n.rest || n.measure_rest || n.lyric.is_some() || n.syllable_slur == 255 { continue; }
            match it.next() {
                Some((t, _)) if t == "_" || t == "*" => n.syllable_slur = 255,
                Some(x) => { n.lyric = Some(x); n.syllable_slur = 255; }
                None => return,
            }
        }
    }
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
        let mut page = 1u32;
        for mx in p.all("measure") {
            // <print new-page="yes" page-number="n"/>: a print page turn before this measure
            let mut turn = None;
            for pe in mx.all("print") {
                let num = pe.attr("page-number").and_then(|x| x.trim().parse::<u32>().ok());
                if pe.attr("new-page") == Some("yes") && !first_measure {
                    page = num.unwrap_or(page + 1);
                    turn = Some(page);
                    score.print_pages = true;
                } else if let Some(n) = num {
                    page = n;
                    score.print_pages = true;
                }
            }
            // one measure per staff; per staff the first voice met is the main one
            let num: u32 = mx.attr("number").and_then(|x| x.parse().ok()).unwrap_or(0);
            let mut ms = vec![Measure { number: num, timed: true, ..Default::default() }; 3];
            let mut voice_ids: [Vec<String>; 3] = [vec![], vec![], vec![]];
            // time cursor in divisions
            let mut cursor: u32 = 0;
            let mut last_start: u32 = 0;
            for e in &mx.kids {
                let staff = e.text_of("staff").and_then(|x| x.parse::<usize>().ok()).unwrap_or(1).clamp(1, 3) - 1;
                let dur: u32 = e.text_of("duration").and_then(|x| x.parse().ok()).unwrap_or(0);
                match e.name.as_str() {
                    "backup" => cursor = cursor.saturating_sub(dur),
                    "forward" => cursor += dur,
                    "attributes" => {
                        if let Some(q) = e.text_of("divisions").and_then(|x| x.parse().ok()) { part.quarter = q; }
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
                        let is_chord = e.child("chord").is_some();
                        let start = if is_chord { last_start } else { last_start = cursor; cursor += dur; last_start };
                        // an invisible note or rest leaves a gap in its voice
                        if e.attr("print-object") == Some("no") { continue; }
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
                        let finger: Option<u8> = notations.and_then(|n| n.find(&["technical", "fingering"])).and_then(|f| f.text.trim().chars().next()).and_then(|c| c.to_digit(10)).map(|x| x as u8).filter(|x| (1..=5).contains(x));
                        if is_chord {
                            if let (Some(Event::Note(prev)), Some((s, o))) = (list.last_mut(), pitch) {
                                prev.chord.push((s, o, acc));
                                if let Some(f) = finger { prev.fingers.push((o * 7 + s as i32, f)); }
                            }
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
                        n.start = start; n.duration = dur; n.triplet = triplet;
                        if let Some(l) = e.all("lyric").find(|l| l.attr("number").map_or(true, |x| x == "1")) {
                            let more = matches!(l.text_of("syllabic").as_deref(), Some("begin") | Some("middle"));
                            if let Some(t) = l.text_of("text") { n.lyric = Some((t, more)); }
                        }
                        if let Some(f) = finger { n.fingers.push((pitch_of(&n), f)); }
                        // a slur sign between slurred notes: on each note that a slur continues from
                        let open = list.iter().rev().find_map(|ev| if let Event::Note(x) = ev { Some(x.slur) } else { None }).unwrap_or(false);
                        n.slur = (slur_start || open) && !slur_stop;
                        list.push(Event::Note(n));
                    }
                    _ => {}
                }
            }
            first_measure = false;
            for m in ms.iter_mut() { m.turn = turn; }
            let pedal = ms.pop().unwrap();
            let lower = ms.pop().unwrap();
            part.measures.push(ms.pop().unwrap());
            if staves > 1 { part.lower.push(lower); }
            if staves > 2 { part.pedal.push(pedal); }
        }
        score.parts.push(part);
    }
    score
}

// ───────────────────────────── In the translator ─────────────────────────────

/// Which notation a text holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation { Abc, MusicXml, Thai }

impl Notation {
    pub fn parse(s: &str) -> Option<Notation> {
        match s.to_ascii_lowercase().as_str() { "abc" => Some(Notation::Abc), "musicxml" | "xml" => Some(Notation::MusicXml), "thai" => Some(Notation::Thai), _ => None }
    }
}

/// Music in a rule set (`[music]`): the whole text is music, or music stands between delimiters in ordinary
/// text (an ABC tune in a lesson). Words of the music (titles, lyrics) are written with the set's own rules.
#[derive(Clone, Debug, Default)]
pub struct MusicConf {
    pub whole: Option<Notation>,
    pub delimiters: Vec<(String, String, Notation)>,
    /// Cells per line (40 when 0).
    pub width: usize,
}

impl MusicConf {
    /// Music spans: (open, start, end, close, notation) in characters.
    pub fn spans(&self, text: &[char]) -> Vec<(usize, usize, usize, usize, Notation)> {
        let mut out = Vec::new();
        let mut i = 0;
        'outer: while i < text.len() {
            for (o, c, n) in &self.delimiters {
                let o: Vec<char> = o.chars().collect();
                let c: Vec<char> = c.chars().collect();
                if text[i..].starts_with(&o) {
                    let s = i + o.len();
                    if let Some(e) = (s..text.len()).find(|&e| text[e..].starts_with(&c)) {
                        out.push((i, s, e, e + c.len(), *n));
                        i = e + c.len();
                        continue 'outer;
                    }
                }
            }
            i += 1;
        }
        out
    }

    pub fn line_width(&self) -> usize { if self.width == 0 { 40 } else { self.width } }
}

/// Music text in a notation as braille lines joined by '\n'.
pub fn render(src: &str, notation: Notation, width: usize, words: &dyn Fn(&str) -> String) -> String {
    let src = src.trim_matches(|c| c == '\n' || c == '\r');
    match notation {
        Notation::Thai => thai_notation(src, words),
        Notation::Abc => braille(&parse_abc(src), width, words),
        Notation::MusicXml => braille(&parse_musicxml(src), width, words),
    }
}

/// Reads a music file: compressed MusicXML (.mxl), MusicXML, or ABC (by its name, else by its content).
pub fn read(bytes: &[u8], name: &str) -> Result<Score, String> {
    let lower = name.to_ascii_lowercase();
    if bytes.starts_with(b"PK\x03\x04") || lower.ends_with(".mxl") {
        return Ok(parse_musicxml(&mxl_root(bytes)?));
    }
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    if lower.ends_with(".abc") || (!text.trim_start().starts_with('<') && text.lines().any(|l| l.starts_with("K:"))) {
        Ok(parse_abc(text))
    } else if text.contains("<score-partwise") {
        Ok(parse_musicxml(text))
    } else if text.contains("<score-timewise") {
        Err("score-timewise MusicXML is not supported; save the score as partwise MusicXML".into())
    } else {
        Err(format!("{name}: not MusicXML or ABC"))
    }
}

/// The score file inside a compressed MusicXML (.mxl) zip: the rootfile named in META-INF/container.xml,
/// else the first .xml or .musicxml file outside META-INF.
fn mxl_root(zip: &[u8]) -> Result<String, String> {
    let files = unzip(zip)?;
    let get = |n: &str| files.iter().find(|(k, _)| k == n).map(|(_, v)| String::from_utf8_lossy(v).into_owned());
    if let Some(c) = get("META-INF/container.xml") {
        let x = parse_xml(&c);
        fn find(x: &X) -> Option<String> {
            if x.name == "rootfile" { return x.attr("full-path").map(|s| s.to_string()); }
            x.kids.iter().find_map(find)
        }
        if let Some(t) = find(&x).and_then(|path| get(&path)) { return Ok(t); }
    }
    files.iter().find(|(k, _)| !k.starts_with("META-INF/") && (k.ends_with(".xml") || k.ends_with(".musicxml")))
        .map(|(_, v)| String::from_utf8_lossy(v).into_owned()).ok_or_else(|| "no score in the .mxl file".to_string())
}

/// The files of a zip archive (stored or deflated), from its central directory.
fn unzip(z: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    use std::io::Read;
    let u16_at = |o: usize| -> Option<usize> { z.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize) };
    let u32_at = |o: usize| -> Option<usize> { z.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) };
    let bad = || "damaged .mxl (zip) file".to_string();
    let eocd = (0..z.len().saturating_sub(21)).rev().find(|&i| z[i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let count = u16_at(eocd + 10).ok_or_else(bad)?;
    let mut at = u32_at(eocd + 16).ok_or_else(bad)?;
    let mut out = vec![];
    for _ in 0..count {
        if !z.get(at..).map_or(false, |r| r.starts_with(b"PK\x01\x02")) { return Err(bad()); }
        let method = u16_at(at + 10).ok_or_else(bad)?;
        let csize = u32_at(at + 20).ok_or_else(bad)?;
        let (nlen, xlen, clen) = (u16_at(at + 28).ok_or_else(bad)?, u16_at(at + 30).ok_or_else(bad)?, u16_at(at + 32).ok_or_else(bad)?);
        let local = u32_at(at + 42).ok_or_else(bad)?;
        let name = String::from_utf8_lossy(z.get(at + 46..at + 46 + nlen).ok_or_else(bad)?).into_owned();
        at += 46 + nlen + xlen + clen;
        let data_at = local + 30 + u16_at(local + 26).ok_or_else(bad)? + u16_at(local + 28).ok_or_else(bad)?;
        let data = z.get(data_at..data_at + csize).ok_or_else(bad)?;
        let bytes = match method {
            0 => data.to_vec(),
            8 => { let mut v = vec![]; flate2::read::DeflateDecoder::new(data).read_to_end(&mut v).map_err(|_| bad())?; v }
            _ => continue,
        };
        out.push((name, bytes));
    }
    Ok(out)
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
    fn abc(s: &str) -> String { abc_w(s, 40) }
    fn abc_w(s: &str, w: usize) -> String { dots(&braille(&parse_abc(s), w, &|t| t.to_string())) }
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
    fn music_hyphen_single_staff() {
        // 16 sixteenths divided between beats 2 and 3 with dot 5; the next line starts with an octave mark;
        // the following measure does not fit and goes whole to the next line
        assert_eq!(abc_w("M:4/4\nL:1/16\nK:C\nCDEFGABc BAGFEDCD|C4 E4 G4 c4|]", 12),
            "3456-145-256\n5-13456-1356-12346-123456-12356-2346-23456-13456-5\n\
             5-23456-2346-12356-123456-12346-1356-13456-1356\n5-1456-1246-1256-46-1456-126-13");
    }
    #[test]
    fn music_hyphen_bar_over_bar() {
        // both hands divided at the same time; the next parallel's measure number takes dot 3
        let x = r#"<score-partwise><part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list><part id="P1">
<measure number="1"><attributes><divisions>4</divisions><time><beats>4</beats><beat-type>4</beat-type></time><staves>2</staves></attributes>
<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>F</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>G</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>A</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>B</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>C</step><octave>6</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>B</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>A</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>G</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>F</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>E</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<note><pitch><step>D</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>16th</type><staff>1</staff></note>
<backup><duration>16</duration></backup>
<note><pitch><step>C</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>quarter</type><staff>2</staff></note>
<note><pitch><step>E</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>quarter</type><staff>2</staff></note>
<note><pitch><step>G</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>quarter</type><staff>2</staff></note>
<note><pitch><step>C</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>quarter</type><staff>2</staff></note>
<barline><bar-style>light-heavy</bar-style></barline></measure></part></score-partwise>
"#;
        assert_eq!(dots(&braille(&parse_musicxml(x), 16, &|t| t.to_string())),
            "3456-145-256\n2-0-46-345-46-13456-1356-12346-123456-12356-2346-23456-13456-5\n0-0-456-345-456-1456-1246-5\n\
             2-3-46-345-46-23456-2346-12356-123456-12346-1356-13456-1356-126-13\n0-0-456-345-456-1256-1456-126-13");
    }
    #[test]
    fn fingering_after_note() {
        assert_eq!(abc("L:1/4\nK:C\n!1!C !3!E !5!G2|]"), "5-1456-1-1246-123-1235-13-126-13");
    }
    #[test]
    fn part_measure_in_accord() {
        // a second voice only in beats 3-4: section 1 alone, measure-division sign, then the higher voice,
        // part-measure in-accord, the lower voice; octave marks after each sign
        let x = r#"<score-partwise><part-list><score-part id="P1"><part-name>P</part-name></score-part></part-list><part id="P1">
<measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
<note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>half</type></note>
<note><pitch><step>A</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><type>half</type></note>
<backup><duration>4</duration></backup><forward><duration>2</duration><voice>2</voice></forward>
<note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice><type>quarter</type></note>
<note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice><type>quarter</type></note>
<barline><bar-style>light-heavy</bar-style></barline></measure></part></score-partwise>
"#;
        assert_eq!(dots(&braille(&parse_musicxml(x), 40, &|t| t.to_string())), "3456-145-256\n5-1235-46-13-5-234-5-2-5-1246-12456-126-13");
    }
    #[test]
    fn organ_pedal_line() {
        let x = r#"<score-partwise><part-list><score-part id="P1"><part-name>Organ</part-name></score-part></part-list><part id="P1">
<measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time><staves>3</staves></attributes>
<note><pitch><step>E</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type><staff>1</staff></note><backup><duration>4</duration></backup>
<note><pitch><step>G</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>whole</type><staff>2</staff></note><backup><duration>4</duration></backup>
<note><pitch><step>C</step><octave>2</octave></pitch><duration>4</duration><voice>9</voice><type>whole</type><staff>3</staff></note>
<barline><bar-style>light-heavy</bar-style></barline></measure></part></score-partwise>
"#;
        assert_eq!(dots(&braille(&parse_musicxml(x), 40, &|t| t.to_string())),
            "3456-145-256\n2-0-46-345-46-12346-126-13\n0-0-456-345-456-12356-126-13\n0-0-45-345-45-13456-126-13");
    }
    #[test]
    fn vocal_parallels() {
        // words for the test: letters as plain braille letters, space blank, hyphen 36
        let w = |t: &str| t.chars().map(|c| match c { ' ' => "\u{2800}".to_string(), '-' => d("36"), c => d(letter(c)) }).collect::<String>();
        let v = |src: &str, width: usize| dots(&braille(&parse_abc(src), width, &w));
        // word line from cell 1 (measure number, space, words), music line from cell 3 with an octave mark;
        // a syllable on several notes: slur after each but the last
        assert_eq!(v("L:1/8\nK:C\nC2 DEFGA2|c4 z4|]\nw:glo_ ri-a\n", 40),
            "2-0-1245-123-135-0-1235-24-1\n0-0-5-1456-14-15-124-1245-14-125-14-246-14-0-1345-136-126-13");
        // more than four notes: doubled slur after the first, single after the next-to-last
        assert_eq!(v("L:1/8\nK:C\nCDEFGA2z|]\nw:o\n", 40), "2-0-135\n0-0-5-145-14-14-15-124-1245-125-14-246-1346-126-13");
        // a word cut between parallels ends with a hyphen
        assert_eq!(v("L:1/4\nK:C\nCDEF|GABc|]\nw:ab-cd-ef-gh-ij-kl-mn-op\n", 14).lines().next().unwrap(), "2-0-1-12-14-145-15-124-1245-125-36");
    }
    #[test]
    fn braille_pages() {
        let w = |t: &str| t.chars().map(|c| match c { ' ' => "\u{2800}".to_string(), c => d(letter(c)) }).collect::<String>();
        let score = parse_abc("T:ab\nM:4/4\nL:1/4\nK:C\nCDEF|GABc|cBAG|FEDC|]\nw:a b c d e f g h i j k l m n o p\n");
        let pg = pages(&score, 16, 6, &w);
        let brf: Vec<Vec<String>> = pg.iter().map(|p| p.iter().map(|l| to_brf(l)).collect()).collect();
        // page 1: page number at the right; the title and signature centred; parallels whole
        assert_eq!(brf[0], vec!["              #A", "       AB", "      #D4", "1 A B C D", "  \"?:$]"]);
        // page 2: running head centred with three blanks at least on either side of it
        assert_eq!(brf[1][0], "       AB     #B");
        assert!(brf.iter().all(|p| p.len() <= 6));
        // no parallel is divided: every page body has whole pairs of lines after the headings
        assert_eq!(brf[1].len(), 5);
        assert_eq!(brf.len(), 3);
    }
    #[test]
    fn print_page_turns() {
        let w = |t: &str| t.chars().map(|c| match c { ' ' => "\u{2800}".to_string(), c => d(letter(c)) }).collect::<String>();
        let src = "M:4/4\nL:1/4\nK:C\nCDEF|GABc|\n%%newpage\ncBAG|FEDC|\n%%newpage\nCEGc|cGEC|]\n";
        let brf = |lines: usize| -> Vec<Vec<String>> { pages(&parse_abc(src), 30, lines, &w).iter().map(|p| p.iter().map(|l| to_brf(l)).collect()).collect() };
        // one braille page with two turns: print pages 1-3 at the upper left (numeric indicator not repeated),
        // every turnover sign followed by its page number
        let one = brf(8);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0][0], "\"3#A-C                      #A");
        assert_eq!(one[0][2], "\"?:$] \\[W? \"3#B ?W[\\ ]$:?");
        assert_eq!(one[0][3], "\"3#C \"?$\\.? ?\"\\$?<K");
        // a braille page with one turn: no number with the sign; the print page range of each braille page
        let two = brf(3);
        assert_eq!(two[0][0], "\"3#A-B                      #A");
        assert_eq!(two[0][2], "\"?:$] \\[W? \"3 ?W[\\ ]$:?");
        assert_eq!(two[1][0], "\"3#B-C                      #B");
        assert_eq!(two[1][1], "\"3 \"?$\\.? ?\"\\$?<K");
    }
    #[test]
    fn thai_notation_measures() {
        let g = |t: &str| t.chars().map(|c| match c { '-' => '\u{2824}', 'ด' => '\u{2819}', _ => '\u{283F}' }).collect::<String>();
        assert_eq!(thai_notation("---ด ---ด|-ด-ด", &g), "⠤⠤⠤⠙⠀⠤⠤⠤⠙⠀⠤⠙⠤⠙");
        assert_eq!(thai_notation("ท่อน", &g), "⠿⠿⠿⠿");
    }
}
