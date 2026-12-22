//! Braille page layout of a whole text: automatic formatting (paragraphs, headings, lists, lines broken in
//! the middle of a paragraph), markers in the text, tables, footnotes, page numbers, running heads, print
//! page references, books (cover, contents, volumes). Ported from version 0.3 (AutoFormatter, LineFormatter,
//! LineFormatter.Book, Tables, Proofing); the rules and the layout are the same.
//!
//! The pages are the text area only ("as you see"): line 1 cell 1 is the top left of the text. Margins are
//! added when embossing (paper::with_margins).
//!
//! Markers in the text (Thai or English):
//! `[[หน้า 12]]` `[[p 12]]` a print page begins · `[[หัวกระดาษ ชื่อบท]]` `[[header …]]` the running head from
//! the next braille page (empty: none) · `[[หน้าใหม่]]` `[[newpage]]` · `[[เล่มใหม่]]` `[[newvolume]]` ·
//! `[[เชิงอรรถ ข้อความ]]` `[[note …]]` a footnote · `[[ภาพนูน ไฟล์ คำอธิบาย]]` `[[graphic …]]` a tactile graphic.

use crate::RuleSet;

const BLANK: char = '\u{2800}';

// ───────────────────────────── settings ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageNumbers { None, TopLeft, TopRight, BottomRight }

/// Where print page references appear: a line of dots 3-6 ending with the print page number where the print
/// page begins (Line), the print page each braille page begins on in its top line (Corner), or both (the
/// line is left out where the print page begins at the top of a braille page).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintPages { None, Line, Corner, Both }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notes { Paragraph, Chapter, End, Inline }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tables { Auto, Columns, Listed }

/// Automatic formatting (every rule) or the text as typed (every line a paragraph).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Auto, Original }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub cover: bool,
    pub contents: bool,
    /// Heading levels in the contents (1–3).
    pub contents_levels: usize,
    /// Braille pages of text per volume (0: one volume unless [[เล่มใหม่]]).
    pub volume_pages: usize,
    /// Each volume's text starts at page 1.
    pub restart_numbers: bool,
    pub title: String,
    pub author: String,
    pub producer: String,
    pub transcriber: String,
    pub proofreader: String,
    pub year: String,
    /// Transcriber's notes, a page after the cover of the first volume.
    pub note: String,
}

impl Book {
    pub fn enabled(&self) -> bool { self.cover || self.contents || self.volume_pages > 0 || !self.note.trim().is_empty() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// The text area: cells per line, lines per page.
    pub cells: usize,
    pub lines: usize,
    /// Blank cells at the start of a paragraph.
    pub indent: usize,
    pub page_numbers: PageNumbers,
    pub print_pages: PrintPages,
    pub running_head: String,
    pub running_head_first_page: bool,
    pub mode: Mode,
    /// Lines starting with # are headings (Markdown).
    pub markdown: bool,
    pub tables: Tables,
    pub notes: Notes,
    pub book: Book,
    /// Prefix of preliminary page numbers (cover, contents, notes): ก2, ก3…
    pub prelim_prefix: String,
    /// Every line of the text is a paragraph of its own (Word, a word processor): lines are never joined.
    pub line_paragraphs: bool,
    /// What the automatic formatting may do (the "custom" formatting mode turns each on or off).
    pub auto: Auto,
}

/// The automatic formatting rules, each on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Auto {
    /// Collapse runs of spaces and tidy the spaces around punctuation.
    pub spaces: bool,
    /// Join lines broken at a fixed width back into paragraphs.
    pub join: bool,
    /// Guess headings (บทที่…, 1.2 ชื่อ, a title).
    pub headings: bool,
    /// Guess list items (1. ก. - •).
    pub lists: bool,
    /// Short lines that are not paragraphs start at the margin.
    pub short_lines: bool,
}

impl Default for Auto {
    fn default() -> Self { Auto { spaces: true, join: true, headings: true, lists: true, short_lines: true } }
}

/// A paragraph format chosen by hand (F4), kept with the document and applied to the line that starts with
/// `text` (the first line of the paragraph, trimmed, at most 100 characters).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Override { pub text: String, pub format: String }

/// The words of the [[รูปแบบ …]] marker, as offered to people (F4).
pub const FORMATS: &[(&str, &str)] = &[
    ("ย่อหน้า", "ย่อหน้า"), ("ชิดซ้าย", "ไม่ใช่ย่อหน้า (ชิดซ้าย)"), ("หัวเรื่อง1", "หัวเรื่องระดับ 1"), ("หัวเรื่อง2", "หัวเรื่องระดับ 2"),
    ("หัวเรื่อง3", "หัวเรื่องระดับ 3"), ("รายการ1", "รายการข้อ"), ("รายการ2", "รายการข้อ ระดับ 2"), ("รายการ3", "รายการข้อ ระดับ 3"),
    ("ย่อหน้าใหม่", "เริ่มย่อหน้าใหม่ที่บรรทัดนี้"), ("รวม", "รวมกับย่อหน้าด้านบน"), ("อัตโนมัติ", "ให้โปรแกรมจัดเอง"),
];

/// English names of [`FORMATS`], in the same order.
const FORMATS_EN: &[&str] = &[
    "Paragraph", "Not a paragraph (flush left)", "Heading level 1", "Heading level 2", "Heading level 3", "List item",
    "List item level 2", "List item level 3", "Start a new paragraph at this line", "Join with the paragraph above", "Let the program decide",
];

/// The name of the format `k` of [`FORMATS`] in the interface language.
pub fn format_label(k: usize) -> &'static str {
    if crate::i18n::english() { FORMATS_EN.get(k).copied().unwrap_or("") } else { FORMATS.get(k).map(|f| f.1).unwrap_or("") }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Forced { Style(Style), New, Join }

fn forced(word: &str) -> Option<Option<Forced>> {
    let w = word.trim().to_lowercase().replace(' ', "");
    Some(Some(match w.as_str() {
        "ย่อหน้า" | "body" => Forced::Style(Style::Body),
        "ชิดซ้าย" | "block" | "คำพูด" | "quote" => Forced::Style(Style::Block),
        "หัวเรื่อง1" | "หัวเรื่อง" | "heading1" => Forced::Style(Style::Heading1),
        "หัวเรื่อง2" | "heading2" => Forced::Style(Style::Heading2),
        "หัวเรื่อง3" | "heading3" => Forced::Style(Style::Heading3),
        "รายการ1" | "รายการ" | "list1" | "list" => Forced::Style(Style::List1),
        "รายการ2" | "list2" => Forced::Style(Style::List2),
        "รายการ3" | "list3" => Forced::Style(Style::List3),
        "ย่อหน้าใหม่" | "newpara" => Forced::New,
        "รวม" | "join" => Forced::Join,
        "อัตโนมัติ" | "auto" => return Some(None),
        _ => return None,
    }))
}

/// A leading [[รูปแบบ …]] marker: (the format, the rest of the line).
fn strip_format(line: &str) -> (Option<Forced>, &str) {
    let t = line.trim_start();
    for w in ["[[รูปแบบ", "[[format"] {
        if let Some(r) = t.strip_prefix(w) {
            if let Some(end) = r.find("]]") {
                if let Some(f) = forced(&r[..end]) { return (f, &r[end + 2..]); }
            }
        }
    }
    (None, line)
}

/// The print page number that comes after the last [[หน้า …]] marker in `before` ("12" → "13", "๑๒" → "๑๓",
/// "xii" → "xiii", "12ก" → "13"), "1" when there is none.
pub fn next_print_page(before: &str) -> String {
    let mut last: Option<&str> = None;
    let mut rest = before;
    while let Some(i) = rest.find("[[") {
        let Some(j) = rest[i..].find("]]") else { break };
        if let Some(Mark::Print(p)) = marker(&rest[i + 2..i + j]) { let _ = p; last = Some(rest[i + 2..i + j].trim()); }
        rest = &rest[i + j + 2..];
    }
    let Some(m) = last else { return "1".into() };
    let label = m.split_once(char::is_whitespace).map(|x| x.1.trim()).unwrap_or("");
    let thai = label.chars().any(|c| ('๐'..='๙').contains(&c));
    let ascii: String = label.chars().map(|c| if ('๐'..='๙').contains(&c) { char::from(b'0' + (c as u32 - '๐' as u32) as u8) } else { c }).collect();
    let digits: String = ascii.chars().take_while(|c| c.is_ascii_digit()).collect();
    if let Ok(n) = digits.parse::<u64>() {
        let next = (n + 1).to_string();
        return if thai { next.chars().map(|c| char::from_u32('๐' as u32 + c.to_digit(10).unwrap()).unwrap()).collect() } else { next };
    }
    // roman numerals
    let roman = |s: &str| -> Option<u32> {
        let v = |c| match c { 'i' => 1, 'v' => 5, 'x' => 10, 'l' => 50, 'c' => 100, 'd' => 500, 'm' => 1000, _ => 0 };
        let cs: Vec<u32> = s.to_lowercase().chars().map(v).collect();
        if cs.is_empty() || cs.contains(&0) { return None }
        Some(cs.iter().enumerate().map(|(i, &x)| if cs.get(i + 1).map_or(false, |&y| y > x) { -(x as i64) } else { x as i64 }).sum::<i64>() as u32)
    };
    if let Some(n) = roman(label) {
        let mut n = n + 1;
        let mut out = String::new();
        for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] {
            while n >= v { out.push_str(r); n -= v; }
        }
        return if label.chars().next().map_or(false, |c| c.is_uppercase()) { out.to_uppercase() } else { out };
    }
    "1".into()
}

/// A line without its leading format marker (whole, not cut to 100 characters).
pub fn override_key_full(line: &str) -> String { strip_format(line).1.to_string() }

/// The key of a line for an override: the line trimmed, without a format marker, at most 100 characters.
pub fn override_key(line: &str) -> String {
    strip_format(line).1.trim().chars().take(100).collect()
}

/// The text with the overrides put in as [[รูปแบบ …]] markers on the lines they name (an earlier marker on that
/// line is replaced; "อัตโนมัติ" takes it away).
pub fn apply_overrides(text: &str, overrides: &[Override]) -> String {
    if overrides.is_empty() { return text.to_string(); }
    let mut out = String::with_capacity(text.len() + overrides.len() * 20);
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 { out.push('\n'); }
        let key = override_key(line);
        match overrides.iter().rev().find(|o| !key.is_empty() && o.text == key) {
            Some(o) => {
                let rest = strip_format(line).1;
                let lead: String = rest.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                if forced(&o.format).map_or(false, |f| f.is_some()) { out.push_str(&format!("{lead}[[รูปแบบ {}]]{}", o.format, rest.trim_start())); }
                else { out.push_str(rest); }
            }
            None => out.push_str(line),
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ParaInfo { pub line: usize, pub key: String, pub text: String, pub format: String }

/// Something the program decided by itself, or a line to look at, for proofreading (F8): where it is in the
/// braille and in the source.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Review {
    /// Index in Formatted::pages, and the line on that page.
    pub page: usize,
    pub row: usize,
    /// The source line (0-based) where the paragraph starts.
    pub line: usize,
    /// The key for an override of this paragraph (override_key of its first line).
    pub key: String,
    /// The start of the paragraph's print text.
    pub text: String,
    pub what: String,
    /// The format the paragraph got: a FORMATS word.
    pub format: String,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            cells: 40, lines: 25, indent: 2, page_numbers: PageNumbers::TopLeft, print_pages: PrintPages::Corner,
            running_head: String::new(), running_head_first_page: false, mode: Mode::Auto, markdown: false,
            tables: Tables::Auto, notes: Notes::Paragraph, book: Book { contents_levels: 2, ..Default::default() },
            prelim_prefix: "ก".into(), line_paragraphs: false, auto: Auto::default(),
        }
    }
}

// ───────────────────────────── result ─────────────────────────────

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub lines: Vec<String>,
    /// The page number as shown ("12", "ก2"; "" for a cover).
    pub label: String,
    pub volume: usize,
    pub prelim: bool,
    /// For each line, the paragraph it shows (-1 for page numbers, heads and layout lines).
    pub paras: Vec<isize>,
    /// Lines where a word had to be split.
    pub splits: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Volume {
    pub number: usize,
    pub first_page: usize,
    pub pages: usize,
    pub first_braille: usize,
    pub last_braille: usize,
    pub first_print: Option<String>,
    pub last_print: Option<String>,
}

/// Something to check before printing.
#[derive(Clone, Debug, PartialEq)]
pub struct Check { pub page: String, pub what: String }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Formatted {
    pub pages: Vec<Page>,
    pub volumes: Vec<Volume>,
    pub checks: Vec<Check>,
    /// Points to proofread (F8), in reading order.
    pub review: Vec<Review>,
    /// Every paragraph (Page::paras indexes this): where it starts in the source, its override key, the start of
    /// its text and the format it got.
    pub paragraphs: Vec<ParaInfo>,
    /// What the automatic formatting did: "ยุบช่องว่าง 14 · รวมบรรทัด 6 · หัวเรื่อง 3 · รายการ 5 · ชิดซ้าย 2"
    pub report: String,
}

/// A tactile graphic: (caption lines, graphic rows) for a [[ภาพนูน …]] marker's arguments at a width.
pub type Graphics<'a> = &'a dyn Fn(&str, usize) -> Result<(Vec<String>, Vec<String>, bool, bool), String>;

// ───────────────────────────── source: markers, tables, paragraphs ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Break { None, Page, Volume }

#[derive(Clone, Debug, PartialEq)]
enum Mark { Print(String), Head(String), Break(Break), Note(String), Graphic(String), Table(usize), Block(usize) }

#[derive(Clone, Debug, PartialEq)]
enum Piece { Text(String), Mark(Mark) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style { Body, Heading1, Heading2, Heading3, Block, List1, List2, List3 }

impl Style {
    fn heading(self) -> u8 { match self { Style::Heading1 => 1, Style::Heading2 => 2, Style::Heading3 => 3, _ => 0 } }
    /// (first line, runover) indents.
    fn indents(self, indent: usize) -> (usize, usize) {
        match self {
            Style::Body => (indent, 0),
            Style::Heading2 => (4, 4),
            Style::List1 => (0, 2),
            Style::List2 => (2, 4),
            Style::List3 => (4, 6),
            _ => (0, 0),
        }
    }
}

#[derive(Clone, Debug)]
struct Para { style: Style, pieces: Vec<Piece>, src: usize, key: String, guess: Option<String> }

impl Style {
    pub fn word(self) -> &'static str {
        match self { Style::Body => "ย่อหน้า", Style::Block => "ชิดซ้าย", Style::Heading1 => "หัวเรื่อง1", Style::Heading2 => "หัวเรื่อง2", Style::Heading3 => "หัวเรื่อง3",
            Style::List1 => "รายการ1", Style::List2 => "รายการ2", Style::List3 => "รายการ3" }
    }
}

#[derive(Clone, Debug)]
struct TableData { rows: Vec<Vec<String>>, header: bool }

/// Splits a line into text and markers.
fn pieces(line: &str) -> Vec<Piece> {
    let mut out = vec![];
    let mut rest = line;
    while let Some(i) = rest.find("[[") {
        let Some(j) = rest[i..].find("]]") else { break };
        let inner = &rest[i + 2..i + j];
        match marker(inner) {
            Some(m) => {
                if i > 0 { out.push(Piece::Text(rest[..i].to_string())); }
                out.push(Piece::Mark(m));
            }
            None => out.push(Piece::Text(rest[..i + j + 2].to_string())),
        }
        rest = &rest[i + j + 2..];
    }
    if !rest.is_empty() { out.push(Piece::Text(rest.to_string())); }
    // join neighbouring texts
    let mut joined: Vec<Piece> = vec![];
    for p in out {
        match (joined.last_mut(), p) {
            (Some(Piece::Text(a)), Piece::Text(b)) => a.push_str(&b),
            (_, p) => joined.push(p),
        }
    }
    joined
}

fn marker(inner: &str) -> Option<Mark> {
    let t = inner.trim();
    let (word, rest) = match t.find(char::is_whitespace) { Some(k) => (&t[..k], t[k..].trim()), None => (t, "") };
    let w = word.to_lowercase();
    match w.as_str() {
        "หน้า" | "p" | "page" if !rest.is_empty() => Some(Mark::Print(rest.to_string())),
        "หัวกระดาษ" | "header" => Some(Mark::Head(rest.to_string())),
        "หน้าใหม่" | "newpage" => Some(Mark::Break(Break::Page)),
        "เล่มใหม่" | "newvolume" => Some(Mark::Break(Break::Volume)),
        "เชิงอรรถ" | "note" | "footnote" if !rest.is_empty() => Some(Mark::Note(rest.to_string())),
        "ภาพนูน" | "graphic" if !rest.is_empty() => Some(Mark::Graphic(rest.to_string())),
        _ => None,
    }
}

fn only_markers(line: &str) -> bool {
    let p = pieces(line);
    !p.is_empty() && p.iter().all(|x| match x { Piece::Mark(_) => true, Piece::Text(t) => t.trim().is_empty() })
}

fn is_thai(c: char) -> bool { ('\u{0e00}'..='\u{0e7f}').contains(&c) }

fn list_start(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    let space_after = |k: usize| c.get(k).map_or(false, |x| x.is_whitespace()) && c.get(k + 1).map_or(false, |x| !x.is_whitespace());
    let digit = |x: char| x.is_ascii_digit() || ('๐'..='๙').contains(&x);
    // 1.  1)  ๑.  (1)  ก.  a.  -  •  *  –  ▪  ●  ○  ◦
    let mut k = 0;
    while k < c.len() && k < 3 && digit(c[k]) { k += 1; }
    if k > 0 && c.get(k).map_or(false, |x| *x == '.' || *x == ')') && space_after(k + 1) { return true; }
    if c.first() == Some(&'(') {
        let mut j = 1;
        while c.get(j) == Some(&' ') { j += 1; }
        let s = j;
        while j < c.len() && j - s < 3 && digit(c[j]) { j += 1; }
        while c.get(j) == Some(&' ') { j += 1; }
        if j > s && c.get(j) == Some(&')') && space_after(j + 1) { return true; }
    }
    if c.len() > 1 && (('ก'..='ฮ').contains(&c[0]) || c[0].is_ascii_alphabetic()) && (c[1] == '.' || c[1] == ')') && space_after(2) { return true; }
    if c.first().map_or(false, |x| "-•*–▪●○◦".contains(*x)) && space_after(1) { return true; }
    false
}

const HEADING_WORDS: &[&str] = &["บทที่", "ภาคที่", "ส่วนที่", "หมวดที่", "ตอนที่", "บทนำ", "บทสรุป", "คำนำ", "สารบัญ", "ภาคผนวก", "บรรณานุกรม", "chapter", "part", "appendix"];

fn heading_word(s: &str) -> bool {
    let l = s.to_lowercase();
    HEADING_WORDS.iter().any(|w| l.starts_with(w) && (w.chars().next().map_or(false, is_thai) || l[w.len()..].chars().next().map_or(true, |c| !c.is_alphanumeric())))
}

/// 1.2 ชื่อหัวข้อ, ๑.๒. ชื่อ
fn section_number(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    let digit = |x: char| x.is_ascii_digit() || ('๐'..='๙').contains(&x);
    let mut k = 0;
    let mut groups = 0;
    loop {
        let st = k;
        while k < c.len() && digit(c[k]) { k += 1; }
        if k == st { return false; }
        groups += 1;
        if c.get(k) == Some(&'.') && c.get(k + 1).map_or(false, |x| digit(*x)) { k += 1; continue; }
        break;
    }
    if c.get(k) == Some(&'.') { k += 1; }
    groups >= 2 && c.get(k).map_or(false, |x| x.is_whitespace()) && c.get(k + 1).map_or(false, |x| !x.is_whitespace())
}

fn ends_sentence(s: &str) -> bool { s.trim_end().chars().last().map_or(false, |c| ".!?:".contains(c)) }

#[derive(Default)]
struct Stats { spaces: usize, joined: usize, headings: usize, lists: usize, blocks: usize }

/// Collapses spaces and tidies spaces around punctuation.
fn tidy(s: &str, stats: &mut Stats) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in s.chars() {
        if c == ' ' || c == '\t' || c == '\u{a0}' {
            if space || out.is_empty() { stats.spaces += 1; }
            space = true;
            continue;
        }
        if space {
            if ",.;:!?)]}".contains(c) || out.ends_with(['(', '[', '{']) { stats.spaces += 1; } else { out.push(' '); }
            space = false;
        }
        out.push(c);
    }
    out
}

/// Markdown pipe tables and multi-line music blocks are taken out of the text first: each becomes a marker.
fn extract(text: &str, set: &RuleSet, tables: &mut Vec<TableData>, blocks: &mut Vec<String>) -> Vec<(String, usize)> {
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let delims: Vec<(String, String)> = set.music.as_ref().map(|m| m.delimiters.iter().map(|(o, c, _)| (o.clone(), c.clone())).collect()).unwrap_or_default();
    let pipe = |l: &str| { let t = l.trim(); t.len() >= 2 && t.starts_with('|') && t.ends_with('|') };
    let sep = |l: &str| { let t = l.trim().trim_matches('|'); !t.is_empty() && t.split('|').all(|c| { let c = c.trim().trim_matches(':'); c.len() >= 2 && c.chars().all(|x| x == '-') }) };
    let mut out = vec![];
    let mut i = 0;
    while i < lines.len() {
        // a music block over several lines (```abc … ```), translated as one
        if let Some((o, c)) = delims.iter().find(|(o, _)| lines[i].trim_start().starts_with(o.as_str())) {
            let start = lines[i].trim_start();
            if !start[o.len()..].contains(c.as_str()) {
                if let Some(j) = (i + 1..lines.len()).find(|&j| lines[j].contains(c.as_str())) {
                    blocks.push(lines[i..=j].join("\n"));
                    out.push((format!("[[\u{1}block {}]]", blocks.len() - 1), i));
                    i = j + 1;
                    continue;
                }
            }
        }
        if pipe(lines[i]) {
            let mut j = i;
            while j < lines.len() && pipe(lines[j]) { j += 1; }
            if j - i >= 2 {
                let mut rows = vec![];
                let mut header = false;
                for l in &lines[i..j] {
                    if sep(l) { if rows.len() == 1 { header = true; } continue; }
                    let t = l.trim();
                    let inner = &t[1..t.len() - 1];
                    rows.push(inner.split('|').map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ")).collect());
                }
                tables.push(TableData { rows, header });
                out.push((format!("[[\u{1}table {}]]", tables.len() - 1), i));
                i = j;
                continue;
            }
        }
        out.push((lines[i].to_string(), i));
        i += 1;
    }
    out
}

/// Automatic formatting: paragraphs (lines broken at a fixed width are joined), headings, lists, short lines
/// that are not paragraphs; or every line a paragraph (Original).
fn paragraphs(lines: &[(String, usize)], p: &Profile, stats: &mut Stats) -> Vec<Para> {
    struct Raw { text: String, lead: usize, lines: usize, list: bool, blank_before: bool, blank_after: bool, markers: bool, src: usize, key: String, forced: Option<Style> }
    let a = p.auto;
    // (lead, text, source line, forced format, override key)
    let content: Vec<(usize, String, usize, Option<Forced>, String)> = lines.iter().map(|(l, src)| {
        let key = override_key(l);
        let (f, l) = strip_format(l);
        let lead = l.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum();
        (lead, l.trim().to_string(), *src, f, key)
    }).collect();
    if p.mode == Mode::Original {
        return content.into_iter().filter(|x| !x.1.is_empty()).map(|(lead, t, src, f, key)| {
            let t = format!("{}{t}", " ".repeat(lead));
            let style = match f { Some(Forced::Style(st)) => st, _ => Style::Block };
            Para { style, pieces: pieces(&t), src, key, guess: None }
        }).collect();
    }
    let lens: Vec<usize> = { let mut v: Vec<usize> = content.iter().filter(|x| !x.1.is_empty() && !only_markers(&x.1)).map(|x| x.1.chars().count()).collect(); v.sort(); v };
    let typical = if lens.len() >= 4 { lens[(lens.len() as f64 * 0.9) as usize] } else { 0 };
    let in_band = lens.iter().filter(|&&n| n as f64 >= typical as f64 * 0.8 && n as f64 <= typical as f64 * 1.05).count();
    let wrapped = a.join && !p.line_paragraphs && (30..=160).contains(&typical) && in_band as f64 >= (3f64).max(lens.len() as f64 * 0.35);
    let full_line = (typical as f64 * 0.7) as usize;
    let min_lead = content.iter().filter(|x| !x.1.is_empty() && !only_markers(&x.1)).map(|x| x.0).min().unwrap_or(0);
    let mut raws: Vec<Raw> = vec![];
    let mut cur: Option<usize> = None;
    let mut blank_before = true;
    let mut prev_len = 0;
    for (lead, t, src, f, key) in &content {
        if t.is_empty() {
            if let Some(c) = cur { raws[c].blank_after = true; }
            cur = None;
            blank_before = true;
            continue;
        }
        if only_markers(t) && f.is_none() {
            raws.push(Raw { text: t.clone(), lead: 0, lines: 1, list: false, blank_before: false, blank_after: false, markers: true, src: *src, key: key.clone(), forced: None });
            continue;
        }
        let md = if p.markdown { t.chars().take_while(|c| *c == '#').count().min(6) as u8 } else { 0 };
        let md = if md > 0 && t.chars().nth(md as usize).map_or(false, |c| c == ' ') { md } else { 0 };
        let style = match f { Some(Forced::Style(st)) => Some(*st), _ => None };
        let list = md == 0 && style.is_none() && a.lists && list_start(t);
        let n = t.chars().count();
        let starts_new = match f {
            Some(Forced::Join) => cur.is_none(),
            Some(_) => true,
            None => cur.is_none() || blank_before || *lead > min_lead || list || md > 0 || !wrapped || prev_len < full_line
                || cur.map_or(false, |c| ends_sentence(&raws[c].text) || raws[c].forced.is_some()) || (a.headings && heading_word(t)),
        };
        if !starts_new {
            let c = cur.unwrap();
            let x = raws[c].text.chars().last().unwrap_or(' ');
            let y = t.chars().next().unwrap_or(' ');
            if !(is_thai(x) && is_thai(y)) { raws[c].text.push(' '); }
            raws[c].text.push_str(t);
            raws[c].lines += 1;
            stats.joined += 1;
        } else {
            let text = if md > 0 { t.chars().skip(md as usize + 1).collect() } else { t.clone() };
            raws.push(Raw { text, lead: *lead, lines: 1, list, blank_before, blank_after: false, markers: false, src: *src, key: key.clone(), forced: style.or(if md > 0 { Some(match md { 1 => Style::Heading1, 2 => Style::Heading2, _ => Style::Heading3 }) } else { None }) });
            cur = Some(raws.len() - 1);
        }
        blank_before = false;
        prev_len = n;
    }
    let real: Vec<usize> = (0..raws.len()).filter(|&i| !raws[i].markers).collect();
    let list_lead = real.iter().filter(|&&i| raws[i].list).map(|&i| raws[i].lead).min().unwrap_or(0);
    let lead_unit = real.iter().filter(|&&i| raws[i].list && raws[i].lead > list_lead).map(|&i| raws[i].lead - list_lead).min().unwrap_or(2).max(1);
    let mut out = vec![];
    for (ri, r) in raws.iter().enumerate() {
        let text = if a.spaces { tidy(&r.text, stats) } else { r.text.clone() };
        if r.markers { out.push(Para { style: Style::Block, pieces: pieces(&text), src: r.src, key: r.key.clone(), guess: None }); continue; }
        let pos = real.iter().position(|&x| x == ri).unwrap();
        let next = real.get(pos + 1).map(|&x| &raws[x]);
        let t = &text;
        let n = t.chars().count();
        let mut guess: Option<String> = None;
        let style = if let Some(st) = r.forced {
            if st.heading() > 0 { stats.headings += 1; }
            st
        } else if r.list {
            stats.lists += 1;
            guess = Some(crate::tr!("โปรแกรมเดาว่าเป็นรายการข้อ", "The program guessed a list item").into());
            match (1 + (r.lead - list_lead) / lead_unit).clamp(1, 3) { 1 => Style::List1, 2 => Style::List2, _ => Style::List3 }
        } else {
            let alone = r.blank_before || pos == 0;
            let title = pos == 0 && real.len() > 1 && n < p.cells && !ends_sentence(t) && !next.map_or(true, |x| x.list)
                && (r.blank_after || next.map_or(false, |x| x.lines > 1 || x.text.chars().count() > n * 2));
            if a.headings && r.lines == 1 && n <= p.cells.max(40) && (heading_word(t) || title) {
                stats.headings += 1;
                guess = Some(if heading_word(t) { crate::tr!("โปรแกรมเดาว่าเป็นหัวเรื่อง (ขึ้นต้นด้วยคำอย่าง บทที่)", "The program guessed a heading (starts with a word such as บทที่)").into() } else { crate::tr!("โปรแกรมเดาว่าเป็นชื่อเรื่อง", "The program guessed the title").into() });
                Style::Heading1
            }
            else if a.headings && r.lines == 1 && n <= p.cells.max(40) && section_number(t) && alone && (r.blank_after || next.map_or(true, |x| x.lines > 1)) {
                stats.headings += 1;
                guess = Some(crate::tr!("โปรแกรมเดาว่าเป็นหัวเรื่องระดับ 2 (มีเลขหัวข้อ)", "The program guessed a level 2 heading (it has a section number)").into());
                Style::Heading2
            }
            else if a.short_lines && r.lines == 1 && (n as f64) < (12f64).max(p.cells as f64 * 0.8) && r.lead <= min_lead && !p.line_paragraphs {
                stats.blocks += 1;
                guess = Some(crate::tr!("บรรทัดสั้น โปรแกรมเดาว่าไม่ใช่ย่อหน้า (ชิดซ้าย)", "A short line: the program guessed it is not a paragraph (flush left)").into());
                Style::Block
            }
            else { Style::Body }
        };
        if r.lines > 1 && r.forced.is_none() {
            let j = crate::tr!("รวม {} บรรทัดเป็นย่อหน้าเดียว", "Joined {} lines into one paragraph", r.lines);
            guess = Some(match guess { Some(g) => format!("{g}; {j}"), None => j });
        }
        out.push(Para { style, pieces: pieces(&text), src: r.src, key: r.key.clone(), guess });
    }
    out
}

// ───────────────────────────── lines ─────────────────────────────

#[derive(Clone, Debug, Default)]
struct Line {
    cells: String,
    /// Paragraph index; -1 for layout lines.
    para: isize,
    heading: u8,
    /// A layout line kept although it has no text (blank line before a heading, notes, graphics).
    fixed: bool,
    print_line: bool,
    print: Option<String>,
    header: Option<String>,
    /// Lines of one graphic, table or music block share a group (kept on one page when they fit).
    group: usize,
    brk: Option<Break>,
    hard_split: bool,
    /// Blank cells of indent at the start (the line is empty when it has nothing more).
    indent: usize,
}

impl Line {
    fn len(&self) -> usize { self.cells.chars().count() }
    fn empty(&self) -> bool { self.cells.chars().all(|c| c == BLANK) }
}

struct Ctx<'a> {
    set: &'a RuleSet,
    words: &'a RuleSet,
    p: &'a Profile,
    graphics: Graphics<'a>,
    tables: Vec<TableData>,
    blocks: Vec<String>,
    lines: Vec<Line>,
    para: isize,
    style: Style,
    print: Option<String>,
    header: Option<String>,
    groups: usize,
    notes: Vec<(usize, String)>,
    all_notes: Vec<(usize, String)>,
    note_no: usize,
    checks: Vec<Check>,
    hard_splits: usize,
}

impl Ctx<'_> {
    /// Braille of a text, wrapped at `width` (Thai words joined; lines break at blanks and between words).
    fn wrap(&mut self, text: &str, width: usize, first: usize, runover: usize) -> Vec<String> {
        let units = self.units(text);
        let mut out = vec![];
        let mut cur = " ".repeat(0);
        let mut ind = first;
        let mut has = false;
        let push = |cur: &mut String, ind: usize, out: &mut Vec<String>| { out.push(format!("{}{}", BLANK.to_string().repeat(ind), cur.trim_end_matches(BLANK))); cur.clear(); };
        for (u, space) in units {
            let ul = u.chars().count();
            let cl = cur.chars().count();
            if space {
                if has && ind + cl + ul <= width { cur.push_str(&u); } else if has { push(&mut cur, ind, &mut out); ind = runover; has = false; }
                continue;
            }
            if ind + cl + ul <= width { cur.push_str(&u); has = true; continue; }
            if has && runover + ul <= width { push(&mut cur, ind, &mut out); ind = runover; cur.push_str(&u); continue; }
            let mut rest: Vec<char> = u.chars().collect();
            while !rest.is_empty() {
                let room = width.saturating_sub(ind + cur.chars().count()).max(1);
                if rest.len() <= room { cur.extend(rest.drain(..)); has = true; break; }
                if has { push(&mut cur, ind, &mut out); ind = runover; has = false; continue; }
                cur.extend(rest.drain(..room));
                push(&mut cur, ind, &mut out);
                ind = runover;
            }
        }
        if has || out.is_empty() { push(&mut cur, ind, &mut out); }
        out
    }

    /// Translated text as units: (cells, is a blank). Units end at blanks and between Thai words.
    fn units(&mut self, text: &str) -> Vec<(String, bool)> {
        let t = self.set.translate(text);
        if !t.unknown.is_empty() {
            let chars: Vec<char> = text.chars().collect();
            for &u in &t.unknown {
                if let Some(c) = chars.get(u) { self.checks.push(Check { page: String::new(), what: crate::tr!("อักขระที่แปลไม่ได้: {} (U+{:04X})", "A character that cannot be translated: {} (U+{:04X})", c, *c as u32) }); }
            }
        }
        let chars: Vec<char> = text.chars().collect();
        let breaks = self.words.word_breaks(&chars);
        let cells: Vec<char> = t.cells.chars().collect();
        // a cell where a unit may start: its source begins at a word boundary and no cell spans the boundary
        let mut starts = vec![false; cells.len()];
        for &b in &breaks {
            if let Some(k) = (0..cells.len()).find(|&k| t.sources[k].0 >= b) {
                if k > 0 && t.sources[k - 1].1 <= b { starts[k] = true; }
            }
        }
        let mut out: Vec<(String, bool)> = vec![];
        for (k, &c) in cells.iter().enumerate() {
            let blank = c == BLANK || c == '\n';
            let c = if c == '\n' { BLANK } else { c };
            match out.last_mut() {
                Some((u, sp)) if *sp == blank && !(starts[k] && !blank) => u.push(c),
                _ => out.push((c.to_string(), blank)),
            }
        }
        out
    }

    fn new_line(&mut self, indent: usize) {
        let w = self.p.cells;
        let indent = indent.min(w.saturating_sub(1));
        self.lines.push(Line { cells: BLANK.to_string().repeat(indent), indent, para: self.para, heading: self.style.heading(), print: self.print.clone(), header: self.header.clone(), ..Default::default() });
    }

    fn cur(&mut self) -> &mut Line { self.lines.last_mut().unwrap() }

    fn paragraph(&mut self, idx: usize, para: &Para) {
        self.para = idx as isize;
        self.style = para.style;
        let (first, runover) = para.style.indents(self.p.indent);
        if para.style.heading() > 0 && !self.lines.is_empty() {
            // a blank line before a heading
            self.lines.push(Line { fixed: true, para: -1, print: self.print.clone(), header: self.header.clone(), ..Default::default() });
        }
        self.new_line(first);
        let w = self.p.cells;
        for piece in &para.pieces {
            match piece {
                Piece::Text(t) => {
                    for (u, space) in self.units(t) {
                        self.place(&u, space, runover, w);
                    }
                }
                Piece::Mark(m) => self.mark(m, runover),
            }
        }
        if self.p.notes == Notes::Paragraph { self.flush_notes(); }
    }

    fn place(&mut self, u: &str, space: bool, runover: usize, w: usize) {
        let ul = u.chars().count();
        let (len, empty) = { let l = self.cur(); (l.len(), l.empty()) };
        if space {
            if empty { return; }
            if len + ul <= w { self.cur().cells.push_str(u); } else { self.new_line(runover); }
            return;
        }
        if len + ul <= w { self.cur().cells.push_str(u); return; }
        if !empty && runover + ul <= w { self.new_line(runover); self.cur().cells.push_str(u); return; }
        // longer than a line: cut at the edge (to check before printing)
        let mut rest: Vec<char> = u.chars().collect();
        while !rest.is_empty() {
            let (len, empty) = { let l = self.cur(); (l.len(), l.empty()) };
            let room = w.saturating_sub(len);
            if rest.len() <= room { let s: String = rest.drain(..).collect(); self.cur().cells.push_str(&s); break; }
            if !empty || room == 0 { self.new_line(runover); continue; }
            let s: String = rest.drain(..room).collect();
            self.cur().cells.push_str(&s);
            self.cur().hard_split = true;
            self.hard_splits += 1;
            self.new_line(runover);
        }
    }

    fn mark(&mut self, m: &Mark, runover: usize) {
        let w = self.p.cells;
        match m {
            Mark::Print(label) => {
                self.print = Some(label.clone());
                let keep = self.end_line(runover);
                if matches!(self.p.print_pages, PrintPages::Line | PrintPages::Both) {
                    let num = self.set.translate(label).cells;
                    let dashes = w.saturating_sub(num.chars().count() + 1);
                    let mut cells = String::new();
                    if dashes > 0 { cells.push_str(&'\u{2824}'.to_string().repeat(dashes)); cells.push(BLANK); }
                    cells.extend(num.chars().take(w));
                    self.lines.push(Line { cells, fixed: true, print_line: true, para: -1, print: self.print.clone(), header: self.header.clone(), ..Default::default() });
                }
                self.new_line(keep);
            }
            Mark::Head(h) => {
                self.header = if h.trim().is_empty() { None } else { Some(h.trim().to_string()) };
                if self.cur().empty() { let h = self.header.clone(); self.cur().header = h; }
            }
            Mark::Break(kind) => {
                let keep = self.end_line(runover);
                self.new_line(keep);
                self.cur().brk = Some(*kind);
            }
            Mark::Note(text) => {
                self.note_no += 1;
                let n = self.note_no;
                if self.p.notes == Notes::Inline {
                    for (u, sp) in self.units(&format!(" (เชิงอรรถ {n}: {})", text.trim())) { self.place(&u, sp, runover, w); }
                    return;
                }
                if self.p.notes == Notes::End { self.all_notes.push((n, text.clone())); } else { self.notes.push((n, text.clone())); }
                for (u, sp) in self.units(&format!("({n})")) { self.place(&u, sp, runover, w); }
            }
            Mark::Graphic(args) => {
                match (self.graphics)(args, w) {
                    Ok((caption, rows, centre, new_page)) => {
                        let keep = self.end_line(runover);
                        self.groups += 1;
                        let g = self.groups;
                        let n = caption.len() + rows.len();
                        if n > self.p.lines.saturating_sub(1) { self.checks.push(Check { page: String::new(), what: crate::trf!("ภาพนูนยาว {n} บรรทัด เกินหนึ่งหน้า", "A tactile graphic of {n} lines is longer than a page") }); }
                        for (i, r) in caption.iter().chain(rows.iter()).enumerate() {
                            let cells: String = r.chars().take(w).collect();
                            let pad = if centre { (w.saturating_sub(cells.chars().count())) / 2 } else { 0 };
                            self.lines.push(Line { cells: format!("{}{cells}", BLANK.to_string().repeat(pad)), fixed: true, group: g, para: self.para,
                                print: self.print.clone(), header: self.header.clone(), brk: if i == 0 && new_page { Some(Break::Page) } else { None }, ..Default::default() });
                        }
                        self.new_line(keep);
                    }
                    Err(e) => {
                        self.checks.push(Check { page: String::new(), what: crate::trf!("ภาพนูน: {e}", "Tactile graphic: {e}") });
                    }
                }
            }
            Mark::Table(i) => {
                let t = self.tables[*i].clone();
                let rows = self.table(&t);
                self.group_lines(rows, runover);
            }
            Mark::Block(i) => {
                let src = self.blocks[*i].clone();
                let cells = self.set.translate(&src).cells;
                let rows: Vec<String> = cells.split('\n').map(|s| s.trim_end_matches(BLANK).to_string()).filter(|s| !s.is_empty()).collect();
                self.group_lines(rows, runover);
            }
        }
    }

    fn group_lines(&mut self, rows: Vec<String>, runover: usize) {
        let keep = self.end_line(runover);
        self.groups += 1;
        let g = self.groups;
        for r in rows {
            self.lines.push(Line { cells: r, fixed: true, group: g, para: self.para, print: self.print.clone(), header: self.header.clone(), ..Default::default() });
        }
        self.new_line(keep);
    }

    /// Ends the current line (dropping it if it has only its indent) and returns the indent to go on with.
    fn end_line(&mut self, runover: usize) -> usize {
        let l = self.lines.last().unwrap();
        if l.empty() && !l.fixed && l.group == 0 && l.brk.is_none() {
            let keep = l.indent;
            self.lines.pop();
            keep
        } else { runover }
    }

    fn flush_notes(&mut self) {
        let notes = std::mem::take(&mut self.notes);
        for (n, t) in notes { self.note(n, &t); }
    }

    /// A note: "(n) text", first line at cell 5, runover at cell 3 (apart from paragraphs at 3/1).
    fn note(&mut self, n: usize, text: &str) {
        if self.lines.last().map_or(false, |l| l.empty() && !l.fixed && l.group == 0) { self.lines.pop(); }
        let w = self.p.cells;
        for row in self.wrap(&format!("({n}) {}", text.trim()), w, 4, 2) {
            self.lines.push(Line { cells: row, fixed: true, para: -1, print: self.print.clone(), header: self.header.clone(), ..Default::default() });
        }
        self.new_line(0);
    }

    /// A table: columns when it fits the line (dots 2-5 under the headings), else each row listed.
    fn table(&mut self, t: &TableData) -> Vec<String> {
        let w = self.p.cells;
        let cols = t.rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let tr = |c: &mut Self, s: &str| -> String { c.wrap(s, 10_000, 0, 0).join(&BLANK.to_string()) };
        let cells: Vec<Vec<String>> = t.rows.iter().map(|r| (0..cols).map(|c| r.get(c).filter(|x| !x.is_empty()).map(|x| tr(self, x)).unwrap_or_default()).collect()).collect();
        let widths: Vec<usize> = (0..cols).map(|c| cells.iter().map(|r| r[c].chars().count()).max().unwrap_or(0)).collect();
        let total: usize = widths.iter().sum::<usize>() + 2 * cols.saturating_sub(1);
        let fits = total <= w && cols > 1;
        if self.p.tables != Tables::Listed && fits {
            let mut lines = vec![];
            for (r, row) in cells.iter().enumerate() {
                let mut s = String::new();
                for c in 0..cols {
                    s.push_str(&row[c]);
                    if c + 1 < cols { s.push_str(&BLANK.to_string().repeat(widths[c] - row[c].chars().count() + 2)); }
                }
                lines.push(s.trim_end_matches(BLANK).to_string());
                if r == 0 && t.header {
                    let rule: Vec<String> = widths.iter().map(|&n| '\u{2812}'.to_string().repeat(n.max(1))).collect();
                    lines.push(rule.join(&BLANK.to_string().repeat(2)));
                }
            }
            return lines;
        }
        if self.p.tables == Tables::Columns && cols > 1 { self.checks.push(Check { page: String::new(), what: crate::tr!("ตารางกว้างเกินบรรทัด จึงเรียงเป็นรายการ", "A table wider than the line was written as a list").into() }); }
        let mut out = vec![];
        let skip = if t.header { 1 } else { 0 };
        for row in t.rows.iter().skip(skip) {
            if let Some(first) = row.first().filter(|x| !x.is_empty()) { out.extend(self.wrap(first, w, 0, 0)); }
            for c in 1..cols {
                let Some(v) = row.get(c).filter(|x| !x.is_empty()) else { continue };
                let head = if t.header { t.rows[0].get(c).filter(|x| !x.is_empty()).cloned() } else { None }.unwrap_or_else(|| format!("คอลัมน์ {}", c + 1));
                out.extend(self.wrap(&format!("{head}: {v}"), w, 2, 4));
            }
        }
        out
    }
}

/// Lays out a text on braille pages.
///
/// `set` translates; `words` finds Thai word boundaries for line breaks (a set with a lexicon, often `set`
/// itself); `graphics` makes a tactile graphic for a [[ภาพนูน …]] marker.
pub fn layout(set: &RuleSet, words: &RuleSet, text: &str, p: &Profile, graphics: Graphics) -> Formatted {
    let p = &Profile { cells: p.cells.max(8), lines: p.lines.max(3), ..p.clone() };
    let mut stats = Stats::default();
    let mut tables = vec![];
    let mut blocks = vec![];
    let lines = extract(&text.replace("\r\n", "\n"), set, &mut tables, &mut blocks);
    let mut paras = paragraphs(&lines, p, &mut stats);
    // internal markers for tables and blocks
    for para in paras.iter_mut() {
        for piece in para.pieces.iter_mut() {
            if let Piece::Text(t) = piece {
                if let Some(rest) = t.trim().strip_prefix("[[\u{1}table ").and_then(|r| r.strip_suffix("]]")) {
                    if let Ok(i) = rest.parse() { *piece = Piece::Mark(Mark::Table(i)); }
                } else if let Some(rest) = t.trim().strip_prefix("[[\u{1}block ").and_then(|r| r.strip_suffix("]]")) {
                    if let Ok(i) = rest.parse() { *piece = Piece::Mark(Mark::Block(i)); }
                }
            }
        }
    }
    let mut c = Ctx {
        set, words, p, graphics, tables, blocks, lines: vec![], para: -1, style: Style::Body, print: None,
        header: if p.running_head.trim().is_empty() { None } else { Some(p.running_head.trim().to_string()) },
        groups: 0, notes: vec![], all_notes: vec![], note_no: 0, checks: vec![], hard_splits: 0,
    };
    for (i, para) in paras.iter().enumerate() {
        // notes of the chapter go before the next main heading
        if p.notes == Notes::Chapter && para.style == Style::Heading1 { c.flush_notes(); }
        c.paragraph(i, para);
    }
    if p.notes != Notes::End { c.flush_notes(); }
    if !c.all_notes.is_empty() {
        let all = std::mem::take(&mut c.all_notes);
        c.lines.push(Line { fixed: true, para: -1, ..Default::default() });
        for row in c.wrap("เชิงอรรถ", p.cells - 2, 0, 0) {
            let pad = p.cells.saturating_sub(row.chars().count()) / 2;
            c.lines.push(Line { cells: format!("{}{row}", BLANK.to_string().repeat(pad)), fixed: true, para: -1, ..Default::default() });
        }
        for (n, t) in all { c.note(n, &t); }
    }
    // tidy: a page / volume break on an empty line moves to the next line with text; empty lines go; headings
    // of level 1 are centred
    let mut lines = std::mem::take(&mut c.lines);
    for i in 0..lines.len() {
        if lines[i].brk.is_some() && lines[i].empty() && !lines[i].fixed {
            let b = lines[i].brk;
            if let Some(j) = (i + 1..lines.len()).find(|&j| !lines[j].empty() || lines[j].group > 0) {
                if lines[j].brk < b { lines[j].brk = b; }
            }
        }
    }
    lines.retain(|l| !(l.empty() && !l.fixed));
    while lines.last().map_or(false, |l| l.empty() || l.print_line) { lines.pop(); }
    for l in lines.iter_mut().filter(|l| l.heading == 1 && l.group == 0) {
        let t = l.cells.trim_matches(BLANK).to_string();
        let pad = p.cells.saturating_sub(t.chars().count()) / 2;
        l.cells = format!("{}{t}", BLANK.to_string().repeat(pad));
    }
    let mut pager = Pager { set, p, corner: matches!(p.print_pages, PrintPages::Corner | PrintPages::Both) && lines.iter().any(|l| l.print.is_some()) };
    let mut f = Formatted::default();
    if p.book.enabled() || lines.iter().any(|l| l.brk == Some(Break::Volume)) {
        pager.book(&mut c, &mut f, &lines, &paras);
    } else {
        let pages = pager.paginate(&mut c, &lines, 1);
        let (fp, lp) = print_range(&pages);
        f.volumes.push(Volume { number: 1, first_page: 0, pages: pages.len(), first_braille: 1, last_braille: pages.len(), first_print: fp, last_print: lp });
        f.pages = pages.into_iter().map(|x| x.page).collect();
    }
    // checks
    let mut checks = std::mem::take(&mut c.checks);
    checks.dedup();
    if c.hard_splits > 0 { checks.push(Check { page: String::new(), what: crate::tr!("คำที่ถูกตัดกลางคำ {} แห่ง", "{} words split in the middle", c.hard_splits) }); }
    let mut seen: Vec<String> = vec![];
    for l in lines.iter().filter(|l| l.print_line) {
        if let Some(pg) = &l.print {
            if seen.contains(pg) { checks.push(Check { page: pg.clone(), what: crate::trf!("เลขหน้าตาดี {pg} ซ้ำ", "Print page {pg} appears twice") }); }
            if let (Some(prev), Ok(a)) = (seen.last().and_then(|x| x.parse::<i64>().ok()), pg.parse::<i64>()) {
                if a < prev { checks.push(Check { page: pg.clone(), what: crate::trf!("เลขหน้าตาดี {pg} ย้อนหลัง", "Print page {pg} goes backwards") }); }
            }
            seen.push(pg.clone());
        }
    }
    if p.book.contents && !paras.iter().any(|x| x.style.heading() > 0) { checks.push(Check { page: String::new(), what: crate::tr!("ตั้งให้มีสารบัญ แต่เอกสารไม่มีหัวเรื่อง", "Contents are on, but the document has no headings").into() }); }
    if p.book.volume_pages > 0 {
        for v in &f.volumes {
            let text = v.last_braille + 1 - v.first_braille;
            if text > p.book.volume_pages * 13 / 10 { checks.push(Check { page: String::new(), what: crate::tr!("เล่ม {} ยาว {} หน้า เกินขนาดที่ตั้ง", "Volume {} has {} pages, more than the size set", v.number, text) }); }
            if v.number < f.volumes.len() && text < p.book.volume_pages / 2 { checks.push(Check { page: String::new(), what: crate::tr!("เล่ม {} สั้นเพียง {} หน้า", "Volume {} has only {} pages", v.number, text) }); }
        }
    }
    f.checks = checks;
    f.review = review(&f.pages, &paras);
    f.paragraphs = paras.iter().map(|x| ParaInfo {
        line: x.src, key: x.key.clone(), format: x.style.word().into(),
        text: x.pieces.iter().filter_map(|y| if let Piece::Text(t) = y { Some(t.as_str()) } else { None }).collect::<String>().trim().chars().take(80).collect(),
    }).collect();
    let mut parts = vec![];
    if stats.spaces > 0 { parts.push(crate::tr!("ยุบช่องว่าง {}", "spaces collapsed {}", stats.spaces)); }
    if stats.joined > 0 { parts.push(crate::tr!("รวมบรรทัด {}", "lines joined {}", stats.joined)); }
    if stats.headings > 0 { parts.push(crate::tr!("หัวเรื่อง {}", "headings {}", stats.headings)); }
    if stats.lists > 0 { parts.push(crate::tr!("รายการ {}", "list items {}", stats.lists)); }
    if stats.blocks > 0 { parts.push(crate::tr!("ชิดซ้าย {}", "flush left {}", stats.blocks)); }
    f.report = parts.join(" · ");
    f
}

/// The points to proofread: what the program guessed, and words split across lines.
fn review(pages: &[Page], paras: &[Para]) -> Vec<Review> {
    let text = |i: usize| -> String {
        paras[i].pieces.iter().filter_map(|x| if let Piece::Text(t) = x { Some(t.as_str()) } else { None }).collect::<String>().trim().chars().take(80).collect()
    };
    let mut first: Vec<Option<(usize, usize)>> = vec![None; paras.len()];
    let mut out = vec![];
    for (pi, page) in pages.iter().enumerate() {
        for (row, &k) in page.paras.iter().enumerate() {
            if k >= 0 && (k as usize) < paras.len() && first[k as usize].is_none() { first[k as usize] = Some((pi, row)); }
        }
        for &row in &page.splits {
            let k = page.paras.get(row).copied().unwrap_or(-1);
            if k < 0 || k as usize >= paras.len() { continue }
            let para = &paras[k as usize];
            out.push(Review { page: pi, row, line: para.src, key: para.key.clone(), text: text(k as usize), what: crate::tr!("คำถูกตัดกลางคำ", "A word split in the middle").into(), format: para.style.word().into() });
        }
    }
    for (i, para) in paras.iter().enumerate() {
        let (Some(g), Some((page, row))) = (&para.guess, first[i]) else { continue };
        out.push(Review { page, row, line: para.src, key: para.key.clone(), text: text(i), what: g.clone(), format: para.style.word().into() });
    }
    out.sort_by_key(|r| (r.page, r.row));
    out
}

fn print_range(pages: &[Paged]) -> (Option<String>, Option<String>) {
    (pages.iter().find_map(|p| p.first_print.clone()), pages.iter().rev().find_map(|p| p.last_print.clone()))
}

// ───────────────────────────── pages ─────────────────────────────

struct Paged { page: Page, start: usize, end: usize, first_print: Option<String>, last_print: Option<String>, first_heading: u8 }

struct Pager<'a> { set: &'a RuleSet, p: &'a Profile, corner: bool }

impl Pager<'_> {
    fn num(&self, n: usize) -> String { self.set.translate(&n.to_string()).cells }
    fn label_cells(&self, l: &str) -> String { self.set.translate(l).cells }

    fn place(row: &mut Vec<char>, cells: &str, at: usize) {
        for (i, c) in cells.chars().enumerate() { if at + i < row.len() { row[at + i] = c; } }
    }

    /// Pages for `lines`, numbered from `first`.
    fn paginate(&mut self, c: &mut Ctx, lines: &[Line], first: usize) -> Vec<Paged> {
        let p = self.p;
        let w = p.cells;
        let numbered = p.page_numbers != PageNumbers::None && p.lines > 1;
        let num_top = numbered && matches!(p.page_numbers, PageNumbers::TopLeft | PageNumbers::TopRight);
        let bottom = numbered && p.page_numbers == PageNumbers::BottomRight;
        let any_header = !p.running_head.trim().is_empty() || lines.iter().any(|l| l.header.is_some());
        let mut pages = vec![];
        let mut k = 0;
        let mut n = first;
        while k < lines.len() || pages.is_empty() {
            let start = k;
            while k < lines.len() && ((lines[k].fixed && lines[k].empty() && lines[k].group == 0) || (self.corner && lines[k].print_line)) { k += 1; }
            let first_line = lines.get(k);
            let braille = if num_top { self.num(n) } else { String::new() };
            let label = if self.corner { first_line.and_then(|l| l.print.clone()) } else { None };
            let print = label.as_deref().map(|l| self.label_cells(l)).unwrap_or_default();
            let braille_left = num_top && p.page_numbers == PageNumbers::TopLeft;
            let (left, right) = if braille_left { (braille.clone(), print.clone()) } else if num_top { (print.clone(), braille.clone()) } else { (String::new(), print.clone()) };
            let show_head = any_header && (n > first || first > 1 || p.running_head_first_page);
            let head_text = if show_head { first_line.and_then(|l| l.header.clone()) } else { None };
            let mut head: Vec<String> = vec![];
            if num_top || (self.corner && p.lines > 2) || head_text.is_some() {
                let side = left.chars().count().max(right.chars().count());
                let middle = if side == 0 { w } else { w.saturating_sub(2 * (side + 2)) };
                let hl = match &head_text { Some(h) if middle >= 4 => c.wrap(h, middle, 0, 0), _ => vec![] };
                let mut row = vec![BLANK; w];
                if let Some(h0) = hl.first() { Self::place(&mut row, h0, w.saturating_sub(h0.chars().count()) / 2); }
                Self::place(&mut row, &left, 0);
                if !right.is_empty() { Self::place(&mut row, &right, w.saturating_sub(right.chars().count())); }
                head.push(row.into_iter().collect::<String>().trim_end_matches(BLANK).to_string());
                for r in hl.iter().skip(1) { head.push(format!("{}{r}", BLANK.to_string().repeat(w.saturating_sub(r.chars().count()) / 2))); }
            }
            let body = p.lines.saturating_sub(head.len() + if bottom { 1 } else { 0 }).max(1);
            let mut take = body.min(lines.len() - k);
            // [[หน้าใหม่]] / [[เล่มใหม่]]: the page ends before the line that breaks
            if let Some(b) = (k + 1..k + take).find(|&i| lines[i].brk.is_some()) { take = b - k; }
            let more = k + take < lines.len();
            // a print page change line is never the last line of a page
            if more && take > 1 && lines[k + take - 1].print_line { take -= 1; }
            // a heading is never left at the foot of a page
            if more {
                let mut cut = take;
                while cut > 1 && ((lines[k + cut - 1].heading > 0 && !lines[k + cut - 1].empty()) || (lines[k + cut - 1].fixed && lines[k + cut - 1].empty() && lines[k + cut - 1].group == 0)) { cut -= 1; }
                if cut < take && (k..k + cut).any(|i| !lines[i].empty()) { take = cut; }
            }
            // a graphic, table or music block stays on one page when it fits on a page
            if k + take < lines.len() && take > 0 {
                let g = lines[k + take - 1].group;
                if g > 0 && lines[k + take].group == g {
                    let gstart = (k..k + take).find(|&i| lines[i].group == g).unwrap();
                    let size = lines.iter().filter(|l| l.group == g).count();
                    if gstart > k && size <= body { take = gstart - k; }
                }
            }
            let body_lines = &lines[k..k + take];
            k += take;
            let mut page = Page { label: n.to_string(), volume: 1, prelim: false, paras: vec![-1; head.len()], splits: vec![], lines: head };
            for l in body_lines {
                if l.hard_split { page.splits.push(page.lines.len()); }
                page.paras.push(l.para);
                page.lines.push(l.cells.trim_end_matches(BLANK).to_string());
            }
            if bottom {
                while page.lines.len() < p.lines - 1 { page.lines.push(String::new()); }
                let num = self.num(n);
                page.lines.push(format!("{}{num}", BLANK.to_string().repeat(w.saturating_sub(num.chars().count()))));
                page.paras.resize(page.lines.len(), -1);
            }
            for l in body_lines.iter().filter(|l| l.hard_split) {
                c.checks.push(Check { page: n.to_string(), what: crate::trf!("หน้า {n}: คำถูกตัดกลางคำ", "Page {n}: a word split in the middle") });
                let _ = l;
            }
            let first_text = body_lines.iter().find(|l| !l.empty() && l.para >= 0);
            pages.push(Paged {
                page, start, end: k,
                first_print: body_lines.iter().find_map(|l| l.print.clone()),
                last_print: body_lines.iter().rev().find_map(|l| l.print.clone()),
                first_heading: first_text.map_or(0, |l| l.heading),
            });
            n += 1;
            if lines.is_empty() { break; }
        }
        pages
    }

    /// A book: volumes split at chapters near the wanted size (or at [[เล่มใหม่]]); each volume with its cover,
    /// the transcriber's notes (first volume), its contents; preliminary pages numbered ก2, ก3… (the cover none).
    fn book(&mut self, c: &mut Ctx, f: &mut Formatted, lines: &[Line], _paras: &[Para]) {
        let b = self.p.book.clone();
        let all = self.paginate(c, lines, 1);
        let mut starts = vec![0usize];
        let target = b.volume_pages;
        for i in 1..all.len() {
            let first_brk = lines.get(all[i].start..).and_then(|ls| ls.iter().find(|l| !l.empty() && l.para >= 0 || l.group > 0)).and_then(|l| l.brk);
            if first_brk == Some(Break::Volume) { starts.push(i); continue; }
            if target == 0 { continue; }
            let last = *starts.last().unwrap();
            if i - last < target { continue; }
            let earliest = last + ((target as f64 * 0.7).ceil() as usize).max(1);
            let mut best = i;
            for lvl in [1u8, 3] {
                if best != i { break; }
                for j in (earliest..=i).rev() { if all[j].first_heading > 0 && all[j].first_heading <= lvl { best = j; break; } }
            }
            if best > last { starts.push(best); }
        }
        starts.dedup();
        let volumes = starts.len();
        let mut next = 1;
        for v in 0..volumes {
            let from = all[starts[v]].start;
            let to = if v + 1 < volumes { all[starts[v + 1]].start } else { lines.len() };
            let mut vol: Vec<Line> = lines[from..to].to_vec();
            if let Some(l) = vol.first_mut() { l.brk = None; }
            let first = if b.restart_numbers { 1 } else { next };
            let text = self.paginate(c, &vol, first);
            next = first + text.len();
            let (fp, lp) = print_range(&text);
            let mut prelim: Vec<Vec<String>> = vec![];
            if b.cover { prelim.extend(self.pages_of(self.cover(c, v + 1, volumes, first, first + text.len() - 1, fp.as_deref(), lp.as_deref()))); }
            if v == 0 && !b.note.trim().is_empty() { let t = self.text_page(c, "หมายเหตุผู้แปลและตัดต่ออักษรเบรลล์", &b.note); prelim.extend(self.pages_of(t)); }
            if b.contents {
                let entries = self.entries(&text, &vol, b.contents_levels.clamp(1, 3) as u8);
                if !entries.is_empty() {
                    let title = if volumes > 1 { format!("สารบัญ เล่ม {}", v + 1) } else { "สารบัญ".into() };
                    let t = self.contents(c, &entries, &title);
                    prelim.extend(self.pages_of(t));
                }
            }
            let first_page = f.pages.len();
            for (i, body) in prelim.into_iter().enumerate() {
                let cover = b.cover && i == 0;
                let label = format!("{}{}", self.p.prelim_prefix, i + 1);
                let mut page = Page { lines: vec![], label: if cover { String::new() } else { label.clone() }, volume: v + 1, prelim: true, ..Default::default() };
                if !cover && self.p.page_numbers != PageNumbers::None {
                    // the preliminary page number at the right of the first line
                    let num = self.label_cells(&label);
                    let mut row = vec![BLANK; self.p.cells];
                    Self::place(&mut row, &num, self.p.cells.saturating_sub(num.chars().count()));
                    page.lines.push(row.into_iter().collect::<String>());
                    page.lines.extend(body.into_iter().take(self.p.lines - 1));
                } else { page.lines = body; }
                page.paras = vec![-1; page.lines.len()];
                f.pages.push(page);
            }
            for mut t in text { t.page.volume = v + 1; f.pages.push(t.page); }
            f.volumes.push(Volume { number: v + 1, first_page, pages: f.pages.len() - first_page, first_braille: first, last_braille: next - 1, first_print: fp, last_print: lp });
        }
    }

    fn pages_of(&self, lines: Vec<String>) -> Vec<Vec<String>> {
        let body = self.p.lines - if self.p.page_numbers != PageNumbers::None { 1 } else { 0 };
        lines.chunks(body.max(1)).map(|c| c.to_vec()).collect()
    }

    fn centred(&self, c: &mut Ctx, out: &mut Vec<String>, text: &str) {
        let w = self.p.cells;
        for r in c.wrap(text, w - 2, 0, 0) { out.push(format!("{}{r}", BLANK.to_string().repeat(w.saturating_sub(r.chars().count()) / 2))); }
    }

    fn cover(&self, c: &mut Ctx, volume: usize, volumes: usize, fb: usize, lb: usize, fp: Option<&str>, lp: Option<&str>) -> Vec<String> {
        let b = &self.p.book;
        let mut page = vec![String::new()];
        self.centred(c, &mut page, if b.title.trim().is_empty() { "หนังสืออักษรเบรลล์" } else { b.title.trim() });
        if !b.author.trim().is_empty() { page.push(String::new()); self.centred(c, &mut page, b.author.trim()); }
        page.push(String::new());
        if volumes > 1 { self.centred(c, &mut page, &format!("เล่ม {volume} จาก {volumes} เล่ม")); }
        self.centred(c, &mut page, &format!("หน้าอักษรเบรลล์ {fb} ถึง {lb}"));
        if let Some(f) = fp { self.centred(c, &mut page, &if Some(f) == lp { format!("หน้าตาดี {f}") } else { format!("หน้าตาดี {f} ถึง {}", lp.unwrap_or(f)) }); }
        let made: Vec<String> = [("ผลิตโดย ", &b.producer), ("แปลและตัดต่ออักษรเบรลล์โดย ", &b.transcriber), ("ตรวจพิสูจน์อักษรเบรลล์โดย ", &b.proofreader), ("ปีที่ผลิต ", &b.year)]
            .iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| format!("{k}{}", v.trim())).collect();
        if !made.is_empty() { page.push(String::new()); for m in made { self.centred(c, &mut page, &m); } }
        page
    }

    fn text_page(&self, c: &mut Ctx, title: &str, text: &str) -> Vec<String> {
        let mut lines = vec![];
        self.centred(c, &mut lines, title);
        lines.push(String::new());
        for para in text.lines().filter(|t| !t.trim().is_empty()) { lines.extend(c.wrap(para.trim(), self.p.cells, self.p.indent, 0)); }
        lines
    }

    /// Headings of the volume with the braille page each starts on.
    fn entries(&self, pages: &[Paged], lines: &[Line], levels: u8) -> Vec<(u8, String, String)> {
        let mut out = vec![];
        let mut seen = std::collections::HashSet::new();
        for pg in pages {
            for l in &lines[pg.start..pg.end] {
                if l.heading == 0 || l.heading > levels || l.para < 0 || l.empty() || !seen.insert(l.para) { continue; }
                let cells: Vec<String> = lines.iter().filter(|x| x.para == l.para && !x.empty() && x.heading > 0).map(|x| x.cells.trim_matches(BLANK).to_string()).collect();
                out.push((l.heading, cells.join(&BLANK.to_string()), pg.page.label.clone()));
            }
        }
        out
    }

    /// Contents: entry, guide dots (dot 5), braille page number at the right; levels indented by 2 cells.
    fn contents(&self, c: &mut Ctx, entries: &[(u8, String, String)], title: &str) -> Vec<String> {
        let w = self.p.cells;
        let mut lines = vec![];
        self.centred(c, &mut lines, title);
        lines.push(String::new());
        for (level, cells, label) in entries {
            let number = self.label_cells(label);
            let indent = 2 * (*level as usize - 1);
            let runover = indent + 2;
            let mut words: Vec<String> = cells.split(BLANK).filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
            let mut cur = String::new();
            let mut at = indent;
            let mut out: Vec<String> = vec![];
            while !words.is_empty() {
                let wd = words.remove(0);
                let cl = cur.chars().count();
                if cl > 0 && at + cl + 1 + wd.chars().count() > w - number.chars().count() - 3 && !words.is_empty() || (cl > 0 && at + cl + 1 + wd.chars().count() > w) {
                    out.push(format!("{}{cur}", BLANK.to_string().repeat(at)));
                    cur.clear();
                    at = runover;
                }
                if !cur.is_empty() { cur.push(BLANK); }
                cur.push_str(&wd);
            }
            // the last line: entry, a blank, guide dots, a blank, the page number at the right
            let used = at + cur.chars().count();
            let nl = number.chars().count();
            let mut last = format!("{}{cur}", BLANK.to_string().repeat(at));
            if used + 2 + nl < w {
                let dots = w - used - 2 - nl;
                last.push(BLANK);
                last.push_str(&'\u{2810}'.to_string().repeat(dots));
                last.push(BLANK);
                last.push_str(&number);
            } else {
                out.push(last);
                last = format!("{}{number}", BLANK.to_string().repeat(w.saturating_sub(nl)));
            }
            out.push(last);
            lines.extend(out);
        }
        lines
    }
}

/// Pages as braille ASCII (BRF): CR LF after every line, a form feed between pages.
pub fn to_brf(pages: &[Page]) -> String {
    let mut s = String::new();
    for (i, p) in pages.iter().enumerate() {
        if i > 0 { s.push('\x0c'); }
        for l in &p.lines { s.push_str(&crate::music::to_brf(l.trim_end_matches(BLANK))); s.push_str("\r\n"); }
    }
    s
}

/// Pages as PEF 1.0 (Portable Embosser Format): one PEF volume per volume.
pub fn to_pef(f: &Formatted, cells: usize, lines: usize, title: &str, language: &str, duplex: bool, date: &str) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<pef version=\"2008-1\" xmlns=\"http://www.daisy.org/ns/2008/pef\">\n  <head>\n    <meta xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n");
    s.push_str("      <dc:format>application/x-pef+xml</dc:format>\n");
    s.push_str(&format!("      <dc:identifier>tbs-{}</dc:identifier>\n", date.replace('-', "")));
    s.push_str(&format!("      <dc:title>{}</dc:title>\n      <dc:language>{}</dc:language>\n      <dc:date>{}</dc:date>\n      <dc:creator>Thai Braille Studio</dc:creator>\n", esc(title), esc(language), esc(date)));
    s.push_str("    </meta>\n  </head>\n  <body>\n");
    let vols: Vec<(usize, usize)> = if f.volumes.is_empty() { vec![(0, f.pages.len())] } else { f.volumes.iter().map(|v| (v.first_page, v.pages)).collect() };
    for (first, n) in vols {
        s.push_str(&format!("    <volume cols=\"{cells}\" rows=\"{lines}\" rowgap=\"0\" duplex=\"{duplex}\">\n      <section>\n"));
        for p in f.pages.iter().skip(first).take(n) {
            s.push_str("        <page>\n");
            for l in &p.lines { s.push_str(&format!("          <row>{}</row>\n", l.trim_end_matches(BLANK))); }
            s.push_str("        </page>\n");
        }
        s.push_str("      </section>\n    </volume>\n");
    }
    s.push_str("  </body>\n</pef>\n");
    s
}

/// The default tactile graphics maker: graphics are not available (a check is listed).
pub fn no_graphics(_args: &str, _w: usize) -> Result<(Vec<String>, Vec<String>, bool, bool), String> {
    Err(crate::tr!("ยังไม่ได้ตั้งตัวทำภาพนูน", "No tactile graphics maker is set").into())
}
