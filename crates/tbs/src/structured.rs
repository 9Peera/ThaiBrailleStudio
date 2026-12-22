//! Documents that carry their structure (Word now; .docx, HTML and EPUB files later) turned into the text the
//! format engine reads. Every paragraph is a line; its format, when the document says it, is forced with a
//! [[รูปแบบ …]] marker; tables become pipe tables; foot- and endnotes [[เชิงอรรถ …]] at their reference; pictures
//! are described by their alternative text. `Doc::sources` gives back, for every line of the text, the block it
//! came from, so a point to proofread leads to its paragraph in the document.
//!
//! Paragraph text is Word's: \u{2} marks a note reference, \u{1} a picture, \u{13} \u{14} \u{15} a field (its code
//! goes, its result stays), \u{b} a line break, \u{1e} a non-breaking hyphen, \u{1f} an optional hyphen.

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A paragraph of text; formatted as a paragraph when the document uses heading or list styles, else the
    /// program guesses (documents formatted by hand).
    Body,
    Heading(u8),
    /// A list item: level 1–9 and its number or bullet as shown ("1.", "ก)", "•").
    List { level: u8, label: String },
    Quote,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// `pictures` the descriptions of the pictures (\u{1} in the text), `images` their bytes when known (for
    /// tactile graphics, tbs::pictures).
    Para { text: String, kind: Kind, notes: Vec<String>, pictures: Vec<String>, images: Vec<Option<Vec<u8>>> },
    Table { rows: Vec<Vec<String>>, header: bool },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub text: String,
    /// The block of every line of `text`.
    pub sources: Vec<usize>,
    /// Things the document lacks (pictures without a description).
    pub warnings: Vec<String>,
}

/// Word's characters made plain: fields keep their result, notes and pictures are cut out (`\u{2}` and `\u{1}`
/// are kept for the caller), line ends are not touched.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth: Vec<bool> = vec![]; // per open field: still in its code
    for c in text.chars() {
        match c {
            '\u{13}' => depth.push(true),
            '\u{14}' => { if let Some(d) = depth.last_mut() { *d = false; } }
            '\u{15}' => { depth.pop(); }
            _ if depth.last() == Some(&true) => {}
            '\u{1e}' => out.push('-'),
            '\u{1f}' | '\u{7}' | '\u{8}' | '\u{5}' => {}
            '\u{a0}' | '\t' | '\u{c}' => out.push(' '),
            '\r' => out.push('\n'),
            '\u{f000}'..='\u{f0ff}' => out.push('•'), // symbol-font bullets
            c => out.push(c),
        }
    }
    out
}

fn note_text(s: &str) -> String {
    clean(s).replace(['\n', '\u{b}', '\u{1}', '\u{2}'], " ").replace("]]", "] ]").split_whitespace().collect::<Vec<_>>().join(" ")
}

fn cell_text(s: &str) -> String {
    clean(s).replace(['\n', '\u{b}', '\u{1}', '\u{2}', '\r'], " ").replace('|', "¦").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text for the format engine (with Profile::line_paragraphs on).
pub fn build(blocks: &[Block]) -> Doc { build_with(blocks, &|_, _| None) }

/// As `build`, `picture` giving a picture's line (a [[ภาพนูน …]] marker) from its bytes and description, or
/// None for its description.
pub fn build_with(blocks: &[Block], picture: &dyn Fn(&[u8], &str) -> Option<String>) -> Doc {
    let styled = blocks.iter().any(|b| matches!(b, Block::Para { kind: Kind::Heading(_) | Kind::List { .. } | Kind::Quote, .. }));
    let mut d = Doc::default();
    let push = |d: &mut Doc, line: String, src: usize| { d.text.push_str(&line); d.text.push('\n'); d.sources.push(src); };
    for (i, b) in blocks.iter().enumerate() {
        match b {
            Block::Table { rows, header } => {
                let rows: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| cell_text(c)).collect()).filter(|r: &Vec<String>| r.iter().any(|c| !c.is_empty())).collect();
                if rows.is_empty() { continue }
                push(&mut d, String::new(), i);
                if rows.len() == 1 || rows.iter().all(|r| r.len() <= 1) {
                    // a table of one row or one column is text laid out with a table
                    for r in &rows { for c in r.iter().filter(|c| !c.is_empty()) { push(&mut d, format!("[[รูปแบบ ชิดซ้าย]]{c}"), i); } }
                } else {
                    for (k, r) in rows.iter().enumerate() {
                        push(&mut d, format!("| {} |", r.join(" | ")), i);
                        if k == 0 && *header { push(&mut d, format!("|{}|", vec!["---"; r.len()].join("|")), i); }
                    }
                }
                push(&mut d, String::new(), i);
            }
            Block::Para { text, kind, notes, pictures, images } => {
                let mut notes = notes.iter();
                let mut pics = vec![];
                let mut t = String::new();
                for c in clean(text).chars() {
                    match c {
                        '\u{2}' => if let Some(n) = notes.next() { let n = note_text(n); if !n.is_empty() { t.push_str(&format!("[[เชิงอรรถ {n}]]")); } },
                        '\u{1}' => { let k = pics.len(); pics.push((pictures.get(k).cloned().unwrap_or_default(), images.get(k).cloned().flatten())); }
                        '\n' => {}
                        c => t.push(c),
                    }
                }
                let (format, prefix) = match kind {
                    Kind::Heading(n) => (format!("หัวเรื่อง{}", (*n).clamp(1, 3)), String::new()),
                    Kind::List { level, label } => {
                        let label = label.trim();
                        (format!("รายการ{}", (*level).clamp(1, 3)), if label.is_empty() { String::new() } else { format!("{label} ") })
                    }
                    Kind::Quote => ("ชิดซ้าย".into(), String::new()),
                    Kind::Body => (if styled { "ย่อหน้า".into() } else { String::new() }, String::new()),
                };
                let parts: Vec<&str> = t.split('\u{b}').collect();
                let mut first = true;
                for part in parts {
                    let part = part.split_whitespace().collect::<Vec<_>>().join(" ");
                    if part.is_empty() { continue }
                    let f = if first { format.clone() } else { "ชิดซ้าย".to_string() };
                    let body = if first { format!("{prefix}{part}") } else { part };
                    // a line of markers only (a print page) takes no format
                    let only_marks = { let mut r = body.as_str(); loop { r = r.trim_start(); if r.is_empty() { break true } match (r.starts_with("[["), r.find("]]")) { (true, Some(e)) => r = &r[e + 2..], _ => break false } } };
                    push(&mut d, if f.is_empty() || only_marks { body } else { format!("[[รูปแบบ {f}]]{body}") }, i);
                    first = false;
                }
                for (alt, image) in pics {
                    let alt = note_text(&alt);
                    if let Some(m) = image.as_deref().and_then(|b| picture(b, &alt)) {
                        if alt.is_empty() { d.warnings.push(crate::tr!("ภาพนูนในย่อหน้าที่ {} ไม่มีคำอธิบาย (ข้อความแสดงแทน)", "The tactile graphic in paragraph {} has no description (alternative text)", i + 1)); }
                        push(&mut d, m, i);
                    } else if alt.is_empty() {
                        d.warnings.push(crate::tr!("ภาพในย่อหน้าที่ {} ไม่มีคำอธิบาย (ข้อความแสดงแทน)", "The picture in paragraph {} has no description (alternative text)", i + 1));
                        push(&mut d, "[[รูปแบบ ชิดซ้าย]]ภาพ".into(), i);
                    } else {
                        push(&mut d, format!("[[รูปแบบ ชิดซ้าย]]ภาพ: {alt}"), i);
                    }
                }
                if first && t.trim().is_empty() && pictures.is_empty() && matches!(kind, Kind::Body) { push(&mut d, String::new(), i); }
            }
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    fn para(text: &str, kind: Kind) -> Block { Block::Para { text: text.into(), kind, notes: vec![], pictures: vec![], images: vec![] } }
    #[test]
    fn word_structure() {
        let blocks = vec![
            para("บทที่ 1 เริ่มต้น", Kind::Heading(1)),
            Block::Para { text: "ข้อความ\u{2} มีเชิงอรรถ \u{13} PAGE \u{14}5\u{15}\u{1}".into(), kind: Kind::Body, notes: vec!["หมายเหตุ ]] หนึ่ง".into()], pictures: vec!["แผนที่ประเทศไทย".into()], images: vec![] },
            para("แรก", Kind::List { level: 1, label: "1.".into() }),
            para("บรรทัด\u{b}ที่สอง", Kind::Quote),
            Block::Table { rows: vec![vec!["ชื่อ".into(), "อายุ".into()], vec!["ก|ข".into(), "12\r\u{7}".into()]], header: true },
            para("\u{1}", Kind::Body),
        ];
        let d = build(&blocks);
        let lines: Vec<&str> = d.text.lines().collect();
        assert_eq!(lines[0], "[[รูปแบบ หัวเรื่อง1]]บทที่ 1 เริ่มต้น");
        assert_eq!(lines[1], "[[รูปแบบ ย่อหน้า]]ข้อความ[[เชิงอรรถ หมายเหตุ ] ] หนึ่ง]] มีเชิงอรรถ 5");
        assert_eq!(lines[2], "[[รูปแบบ ชิดซ้าย]]ภาพ: แผนที่ประเทศไทย");
        assert_eq!(lines[3], "[[รูปแบบ รายการ1]]1. แรก");
        assert_eq!(&lines[4..6], ["[[รูปแบบ ชิดซ้าย]]บรรทัด", "[[รูปแบบ ชิดซ้าย]]ที่สอง"]);
        assert_eq!(&lines[7..10], ["| ชื่อ | อายุ |", "|---|---|", "| ก¦ข | 12 |"]);
        assert_eq!(d.sources.len(), lines.len());
        assert_eq!(d.sources[3], 2);
        assert_eq!(d.warnings.len(), 1);
    }
}
