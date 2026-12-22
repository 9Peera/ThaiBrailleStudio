//! Whole documents for programs (the main program, the Word add-in): what a file holds, and its braille
//! pages.

use crate::music;
use crate::RuleSet;

/// What a file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Text (Thai, English, with music or mathematics between their markers).
    Text,
    /// A score: MusicXML, compressed MusicXML (.mxl) or ABC.
    Music,
    /// Thai traditional notation (ด ร ม …).
    ThaiMusic,
    /// A document with its structure: Word .docx, HTML, EPUB, DAISY (tbs::import).
    Document,
}

/// Page size, layout and how to read the file.
#[derive(Clone, Debug)]
pub struct Options {
    /// The text area: cells per line, lines per page (they replace the profile's).
    pub width: usize,
    pub lines: usize,
    /// Read a text file as Thai traditional notation.
    pub thai_music: bool,
    /// Page numbers, print pages, running head, formatting, tables, notes, book.
    pub profile: crate::format::Profile,
    /// The folder of the document: pictures of [[ภาพนูน …]] markers are found from it.
    pub base: Option<std::path::PathBuf>,
    /// Paragraph formats chosen by hand (F4), applied to the text before it is laid out.
    pub overrides: Vec<crate::format::Override>,
    /// OCR for scanned PDF pages and pictures (tbs-ocr), when set up.
    pub ocr: Option<OcrFn>,
    /// Read every page of a PDF with OCR (its text layer is wrong).
    pub force_ocr: bool,
    /// Corrections of words (tbs::corrections::active), the narrowest first.
    pub corrections: Vec<crate::corrections::Rule>,
    /// Pictures of Word documents: descriptions, or tactile graphics (tbs::pictures).
    pub pictures: crate::pictures::Policy,
}

/// What reads a picture: (picture, mime type) → paragraphs, one a line, # headings.
#[derive(Clone)]
pub struct OcrFn(pub std::sync::Arc<dyn Fn(&[u8], &str) -> Result<String, String> + Send + Sync>);

impl std::fmt::Debug for OcrFn { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("OcrFn") } }

impl Default for Options {
    fn default() -> Self { Options { width: 40, lines: 25, thai_music: false, profile: Default::default(), base: None, overrides: vec![], ocr: None, force_ocr: false, corrections: vec![], pictures: Default::default() } }
}

/// A document laid out: its pages, what to check before printing, what the formatting did.
#[derive(Clone, Debug, Default)]
pub struct Laid {
    pub pages: Vec<Vec<String>>,
    /// Page labels as printed ("12", "ก2", "" for a cover), one per page.
    pub labels: Vec<String>,
    pub volumes: usize,
    pub checks: Vec<String>,
    pub report: String,
    /// Points to proofread (F8).
    pub review: Vec<crate::format::Review>,
    /// For each page line, its paragraph (an index of `paragraphs`, -1 for none).
    pub paras: Vec<Vec<isize>>,
    pub paragraphs: Vec<crate::format::ParaInfo>,
    /// The volume (1-based) of each page.
    pub page_volumes: Vec<usize>,
    /// The text that was laid out (for the .brf.tbs file that lets the braille be read back exactly).
    pub source: String,
}

/// The kind of a file, by its name, else by its content.
pub fn kind_of(name: &str, bytes: &[u8], thai_music: bool) -> Kind {
    if thai_music { return Kind::ThaiMusic; }
    let n = name.to_ascii_lowercase();
    if !n.ends_with(".mxl") && crate::import::recognise(name, bytes).is_some() { return Kind::Document; }
    if [".mxl", ".musicxml", ".abc"].iter().any(|e| n.ends_with(e)) || bytes.starts_with(b"PK\x03\x04") { return Kind::Music; }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).into_owned();
    if head.contains("<score-partwise") || head.contains("<score-timewise") { return Kind::Music; }
    Kind::Text
}

/// The braille pages of a file with a rule set.
///
/// A score is laid out as braille music (music::pages: page number at the upper right, print pages,
/// parallels kept on one page). Thai notation the same way. Text is translated line by line, lines are
/// wrapped at a blank cell to the page width, and the braille page number stands at the right of the last
/// line of each page, as in literary braille; the music in a text is laid out to the same width.
pub fn pages(set: &mut RuleSet, name: &str, bytes: &[u8], opts: &Options) -> Result<Vec<Vec<String>>, String> {
    layout(set, name, bytes, opts).map(|l| l.pages)
}

/// A file laid out on braille pages (see [`pages`]), with the checks and the formatting report.
pub fn layout(set: &mut RuleSet, name: &str, bytes: &[u8], opts: &Options) -> Result<Laid, String> {
    let (width, lines) = (opts.width.max(10), opts.lines.max(3));
    set.set_music_width(width);
    let simple = |pages: Vec<Vec<String>>| Laid { labels: (1..=pages.len()).map(|n| n.to_string()).collect(), volumes: 1, page_volumes: vec![1; pages.len()], pages, ..Default::default() };
    match kind_of(name, bytes, opts.thai_music) {
        Kind::Music => {
            let score = music::read(bytes, name)?;
            Ok(simple(set.music_pages(&score, width, lines)))
        }
        Kind::ThaiMusic => {
            let text = String::from_utf8_lossy(bytes).replace("\r\n", "\n");
            let cells = set.translate(&format!("<โน้ตไทย>{text}</โน้ตไทย>")).cells;
            let blocks = cells.lines().map(|l| music::Block { lines: vec![l.to_string()], ..Default::default() }).collect();
            Ok(simple(music::paginate(blocks, width, lines, "", false)))
        }
        Kind::Document => {
            let ocr = opts.ocr.as_ref().map(|o| o.0.clone());
            let read = ocr.as_ref().map(|f| move |b: &[u8], m: &str| f(b, m));
            let (blocks, notes) = match crate::import::recognise(name, bytes) {
                Some("pdf") => crate::import::pdf_with(bytes, read.as_ref().map(|f| f as crate::import::Ocr), opts.force_ocr)?,
                Some("image") => match &read { Some(f) => crate::import::image_with(bytes, crate::import::image_mime(bytes), f)?, None => return Err(crate::tr!("ภาพต้องอ่านด้วย OCR ตั้งค่า OCR ได้ในหน้าตั้งค่า", "Pictures must be read with OCR: set it up in Settings").into()) },
                _ => crate::import::read_with_warnings(name, bytes, opts.base.as_deref())?,
            };
            let mut d = crate::structured::build_with(&blocks, &|b, alt| opts.pictures.marker(b, alt));
            d.warnings.extend(notes);
            let mut o = opts.clone();
            o.profile.line_paragraphs = true;
            let mut laid = text_layout(set, &d.text, &o);
            laid.checks.extend(d.warnings);
            Ok(laid)
        }
        Kind::Text => {
            let mut o = opts.clone();
            o.profile.markdown = o.profile.markdown || name.to_ascii_lowercase().ends_with(".md");
            Ok(text_layout(set, &decode(bytes), &o))
        }
    }
}

/// The braille pages of a text (with the music and mathematics in it).
pub fn text(set: &mut RuleSet, text: &str, opts: &Options) -> Vec<Vec<String>> {
    text_layout(set, text, opts).pages
}

/// A text laid out by the page layout (format::layout): paragraphs, headings, page numbers, print pages,
/// tables, notes, tactile graphics, books.
pub fn text_layout(set: &mut RuleSet, text: &str, opts: &Options) -> Laid {
    let (width, lines) = (opts.width.max(10), opts.lines.max(3));
    set.set_music_width(width);
    let p = crate::format::Profile { cells: width, lines, ..opts.profile.clone() };
    let set: &RuleSet = set;
    let words = if set.has_lexicon() { set } else { crate::builtin::lexicon().unwrap_or(set) };
    let base = opts.base.clone();
    let caption = |t: &str, w: usize| -> Vec<String> {
        let c: Vec<char> = set.translate(t).cells.chars().collect();
        c.chunks(w.max(1)).map(|x| x.iter().collect()).collect()
    };
    let graphics = |args: &str, w: usize| crate::tactile::marker_graphic(args, w, lines, base.as_deref(), &caption);
    let text = crate::format::apply_overrides(&text.replace("\r\n", "\n"), &opts.overrides);
    let corrected = crate::corrections::apply(&text, &opts.corrections, set);
    let f = crate::format::layout(set, words, &corrected, &p, &graphics);
    Laid {
        pages: f.pages.iter().map(|pg| pg.lines.clone()).collect(),
        labels: f.pages.iter().map(|pg| pg.label.clone()).collect(),
        volumes: f.volumes.len(),
        checks: f.checks.iter().map(|c| c.what.clone()).collect(),
        report: f.report,
        review: f.review,
        paras: f.pages.iter().map(|pg| pg.paras.clone()).collect(),
        paragraphs: f.paragraphs,
        page_volumes: f.pages.iter().map(|pg| pg.volume.max(1)).collect(),
        source: text.clone(),
    }
}

/// The file that keeps the paragraph formats chosen by hand for a document: "<name>.tbs-format.json" beside it.
pub fn overrides_path(document: &std::path::Path) -> std::path::PathBuf {
    let mut n = document.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    n.push(".tbs-format.json");
    document.with_file_name(n)
}

pub fn load_overrides(document: &std::path::Path) -> Vec<crate::format::Override> {
    std::fs::read(overrides_path(document)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// One paragraph format set (or, with "อัตโนมัติ", taken away) in a list of overrides.
pub fn set_override(list: &mut Vec<crate::format::Override>, key: &str, format: &str) {
    list.retain(|o| o.text != key);
    if format != "อัตโนมัติ" && !key.is_empty() { list.push(crate::format::Override { text: key.into(), format: format.into() }); }
}

pub fn save_overrides(document: &std::path::Path, list: &[crate::format::Override]) -> Result<(), String> {
    let path = overrides_path(document);
    if list.is_empty() { let _ = std::fs::remove_file(&path); return Ok(()); }
    std::fs::write(&path, serde_json::to_vec_pretty(list).unwrap()).map_err(|e| crate::trf!("บันทึกรูปแบบย่อหน้าไม่ได้: {e}", "Could not save the paragraph formats: {e}"))
}

/// Text from bytes: UTF-8 (with or without a byte order mark), UTF-16 with a byte order mark, else Thai
/// Windows-874 (TIS-620), as older Thai text files are.
pub fn decode(bytes: &[u8]) -> String {
    let t = if let Some(b) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(b).into_owned()
    } else if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        let le = bytes[0] == 0xFF;
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&units)
    } else {
        match std::str::from_utf8(bytes) {
            Ok(s) => s.to_string(),
            Err(_) => bytes.iter().map(|&b| match b {
                0xA1..=0xDA | 0xDF..=0xFB => char::from_u32(0x0E01 + (b as u32 - 0xA1)).unwrap_or('\u{FFFD}'),
                0x80..=0xFF => '\u{FFFD}',
                _ => b as char,
            }).collect(),
        }
    };
    t.replace("\r\n", "\n").replace('\r', "\n")
}

/// Text braille in lines of `width` cells (wrapped at blank cells; a longer word is cut) on pages of
/// `lines` lines, the last line of each page ending with the braille page number.
pub fn text_pages(cells: &str, width: usize, lines: usize) -> Vec<Vec<String>> {
    let mut wrapped: Vec<String> = vec![];
    for line in cells.split('\n') {
        let mut cur = String::new();
        for word in line.split('\u{2800}') {
            let wl = word.chars().count();
            let cl = cur.chars().count();
            if cl > 0 && cl + 1 + wl > width { wrapped.push(std::mem::take(&mut cur)); }
            if !cur.is_empty() { cur.push('\u{2800}'); }
            cur.push_str(word);
            while cur.chars().count() > width {
                let head: String = cur.chars().take(width).collect();
                cur = cur.chars().skip(width).collect();
                wrapped.push(head);
            }
        }
        wrapped.push(cur);
    }
    while wrapped.last().map_or(false, |l| l.is_empty()) && wrapped.len() > 1 { wrapped.pop(); }
    let body = lines - 1;
    let n = wrapped.len().div_ceil(body).max(1);
    (0..n).map(|i| {
        let mut page: Vec<String> = wrapped.iter().skip(i * body).take(body).cloned().collect();
        while page.len() < body { page.push(String::new()); }
        let num = format!("{}{}", crate::cells::cells("3456").unwrap(), upper_digits(i as u32 + 1));
        page.push(format!("{}{num}", "\u{2800}".repeat(width.saturating_sub(num.chars().count()))));
        page
    }).collect()
}

fn upper_digits(n: u32) -> String {
    const UPPER: [&str; 10] = ["245", "1", "12", "14", "145", "15", "124", "1245", "125", "24"];
    n.to_string().chars().map(|c| crate::cells::cells(UPPER[c as usize - '0' as usize]).unwrap()).collect()
}

/// Pages as a braille ASCII file (BRF): CR LF after every line, a form feed after every page.
pub fn to_brf(pages: &[Vec<String>]) -> String {
    pages.iter().map(|p| p.iter().map(|l| music::to_brf(l.trim_end_matches('\u{2800}')) + "\r\n").collect::<String>() + "\x0c").collect()
}

/// Pages as Unicode braille text: a form feed between pages.
pub fn to_unicode(pages: &[Vec<String>]) -> String {
    pages.iter().map(|p| p.join("\n")).collect::<Vec<_>>().join("\n\x0c\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraps_at_blanks_and_numbers_pages() {
        let c = |s: &str| crate::cells::cells(s).unwrap();
        let word = c("1-1-1");
        let text = vec![word.clone(); 5].join("\u{2800}");
        let pg = text_pages(&text, 8, 3);
        // two words a line; two lines and the page number a page
        assert_eq!(pg[0][0], format!("{word}\u{2800}{word}"));
        assert_eq!(pg[0].len(), 3);
        assert_eq!(pg.len(), 2);
        assert_eq!(pg[1][2], format!("{}{}", "\u{2800}".repeat(6), c("3456-12")));
    }
    #[test]
    fn decodes_thai_windows_874() {
        assert_eq!(decode(&[0xA1, 0xD2, 0x20, 0x41]), "กา A");
    }
}

/// The BRF of each volume: (volume number, BRF text), for a book of more than one volume.
pub fn volume_brfs(pages: &[Vec<String>], page_volumes: &[usize]) -> Vec<(usize, String)> {
    let n = page_volumes.iter().copied().max().unwrap_or(1);
    if n < 2 { return vec![] }
    (1..=n).map(|v| {
        let pv: Vec<Vec<String>> = pages.iter().zip(page_volumes).filter(|(_, &x)| x == v).map(|(p, _)| p.clone()).collect();
        (v, to_brf(&pv))
    }).collect()
}

/// The text kept beside a BRF ("name.brf.tbs") so that it reads back exactly: the source without the format
/// markers, and a checksum of the BRF it belongs to (an edited BRF is read back by back-translation instead).
pub fn sidecar(brf: &str, source: &str, rules: &str) -> String {
    let text: String = source.lines().map(|l| crate::format::override_key_full(l)).collect::<Vec<_>>().join("\n");
    serde_json::json!({ "version": 1, "rules": rules, "crc32": format!("{:08X}", crate::report::crc32(brf.as_bytes())), "text": text }).to_string()
}

/// The print text of a BRF from its .brf.tbs, when that belongs to this very BRF.
pub fn sidecar_text(brf_path: &std::path::Path, brf: &str) -> Option<String> {
    let mut n = brf_path.as_os_str().to_os_string();
    n.push(".tbs");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(std::path::PathBuf::from(n)).ok()?).ok()?;
    (v["crc32"].as_str()? == format!("{:08X}", crate::report::crc32(brf.as_bytes()))).then(|| v["text"].as_str().map(|s| s.to_string())).flatten()
}
