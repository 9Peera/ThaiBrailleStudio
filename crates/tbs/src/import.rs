//! Documents with structure read into tbs::structured blocks: Word .docx, HTML/XHTML, EPUB 2/3, DAISY 2.02
//! and DAISY 3 (DTBook), from one file, a zip, or a book's folder. Headings, lists with their numbers, quotes,
//! tables, foot- and endnotes (at their reference), pictures' alternative text and the print page numbers
//! (as [[หน้า n]]) are kept; scripts, styles and navigation are left out.

use std::collections::HashMap;
use std::path::Path;

use crate::structured::{Block, Kind};
use crate::xml::{parse_xml, unescape, unzip, X};

/// A file of the book by its path inside the book (the zip, or the folder).
pub type Files<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// What kind of document a file is, if it is one this module reads.
pub fn recognise(name: &str, bytes: &[u8]) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    if bytes[..bytes.len().min(1024)].windows(5).any(|w| w == b"%PDF-") { return Some("pdf") }
    if !image_mime(bytes).is_empty() { return Some("image") }
    let zip = bytes.starts_with(b"PK\x03\x04");
    if zip {
        let names: Vec<String> = unzip(bytes).ok()?.into_iter().map(|f| f.0).collect();
        if names.iter().any(|f| f == "word/document.xml") { return Some("docx") }
        if names.iter().any(|f| f == "META-INF/container.xml") { return Some("epub") }
        if names.iter().any(|f| f.to_ascii_lowercase().ends_with("ncc.html")) { return Some("daisy2") }
        if names.iter().any(|f| f.to_ascii_lowercase().ends_with(".opf")) { return Some("daisy3") }
        return None;
    }
    if n.ends_with("ncc.html") || n.ends_with("ncc.htm") { return Some("daisy2") }
    if n.ends_with(".opf") { return Some("daisy3") }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_ascii_lowercase();
    if head.contains("<dtbook") { return Some("dtbook") }
    if n.ends_with(".html") || n.ends_with(".htm") || n.ends_with(".xhtml") || head.contains("<html") || head.contains("<!doctype html") { return Some("html") }
    None
}

/// The blocks of a document, and what the reader should know about it (scanned pages, a locked PDF).
pub fn read_with_warnings(name: &str, bytes: &[u8], base: Option<&Path>) -> Result<(Vec<Block>, Vec<String>), String> {
    if recognise(name, bytes) == Some("pdf") { return pdf(bytes) }
    Ok((read(name, bytes, base)?, vec![]))
}

/// A PDF's text: headings by size, paragraphs, Thai repaired (floating marks, spaces of the layout).
fn pdf(bytes: &[u8]) -> Result<(Vec<Block>, Vec<String>), String> {
    pdf_with(bytes, None, false)
}

/// What reads a picture (OCR): (picture, mime type) → paragraphs, one a line, # headings.
pub type Ocr<'a> = &'a dyn Fn(&[u8], &str) -> Result<String, String>;

/// A PDF with its scanned pages read by OCR (when given), in page order.
pub fn pdf_with(bytes: &[u8], ocr: Option<Ocr>, force_ocr: bool) -> Result<(Vec<Block>, Vec<String>), String> {
    let e = crate::pdf::extract_with(bytes, force_ocr && ocr.is_some())?;
    let mut warnings = vec![];
    let mut text = String::new();
    let mut ocr_pages = vec![];
    for (i, p) in e.pages.iter().enumerate() {
        let t = match (&p.text, &p.image, ocr) {
            (Some(t), _, _) => t.clone(),
            (None, Some(img), Some(read)) => match read(&img.data, img.mime) {
                Ok(t) => { ocr_pages.push(i + 1); crate::repair::repair(&t, true, false).text }
                Err(err) => { warnings.push(crate::tr!("หน้า {} อ่านด้วย OCR ไม่ได้: {}", "Page {} could not be read with OCR: {}", i + 1, err)); continue }
            },
            _ => continue,
        };
        if !text.is_empty() { text.push('\n'); }
        text.push_str(&t);
    }
    if !ocr_pages.is_empty() { warnings.push(crate::tr!("หน้า {} อ่านด้วย OCR ควรตรวจก่อนพิมพ์", "Pages {} were read with OCR: check them before embossing", list(&ocr_pages))); }
    let e_missing: Vec<usize> = e.pages.iter().enumerate().filter(|(i, p)| p.text.is_none() && !ocr_pages.contains(&(i + 1))).map(|(i, _)| i + 1).collect();
    let mut warnings_first = vec![];
    if e.encrypted { warnings_first.push(crate::tr!("PDF นี้ล็อกไว้ ข้อความอาจอ่านไม่ได้ ถ้าผลไม่ถูกต้อง ให้บันทึกเป็น PDF ใหม่ หรือใช้ OCR", "This PDF is locked and its text may not be readable. If the result is wrong, save it as a new PDF or use OCR.").to_string()); }
    if !e_missing.is_empty() && ocr.is_none() { warnings_first.push(crate::tr!("หน้า {} ของ PDF ไม่มีข้อความ (ภาพสแกน) ต้องใช้ OCR อ่าน ตั้งค่า OCR ได้ในหน้าตั้งค่า", "Pages {} of the PDF have no text (scanned) and need OCR. Set up OCR in Settings.", list(&e_missing))); }
    warnings_first.extend(warnings);
    let warnings = warnings_first;
    let blocks = markdown_blocks(&text);
    if blocks.is_empty() && !e_missing.is_empty() { return Err(crate::tr!("PDF นี้เป็นภาพสแกน ({} หน้า) ไม่มีข้อความให้อ่าน ต้องใช้ OCR ตั้งค่า OCR ได้ในหน้าตั้งค่า", "This PDF is scanned ({} pages) with no text to read. It needs OCR: set it up in Settings.", e_missing.len())) }
    Ok((blocks, warnings))
}

fn list(pages: &[usize]) -> String { pages.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", ") }

/// The mime type of a picture file, "" when it is not one.
pub fn image_mime(b: &[u8]) -> &'static str {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" }
    else if b.starts_with(&[0xFF, 0xD8, 0xFF]) { "image/jpeg" }
    else if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") { "image/tiff" }
    else if b.starts_with(b"BM") && b.len() > 26 { "image/bmp" }
    else if b.starts_with(b"GIF8") { "image/gif" }
    else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" { "image/webp" }
    else { "" }
}

/// A picture file read by OCR.
pub fn image_with(bytes: &[u8], mime: &str, ocr: Ocr) -> Result<(Vec<Block>, Vec<String>), String> {
    let t = ocr(bytes, mime)?;
    let t = crate::repair::repair(&t, true, false).text;
    Ok((markdown_blocks(&t), vec![crate::tr!("ข้อความนี้อ่านด้วย OCR ควรตรวจก่อนพิมพ์", "This text was read with OCR: check it before embossing").into()]))
}

/// Paragraphs one a line, # headings; Thai repaired. The biggest heading becomes level 1.
fn markdown_blocks(text: &str) -> Vec<Block> {
    let blocks: Vec<Block> = text.lines().filter(|l| !l.trim().is_empty()).map(|l| {
        let h = l.chars().take_while(|c| *c == '#').count();
        let t = if h > 0 { l[h..].trim() } else { l.trim() };
        let t = crate::repair::repair(t, false, true).text;
        Block::Para { text: t, kind: if h > 0 { Kind::Heading(h as u8) } else { Kind::Body }, notes: vec![], pictures: vec![], images: vec![] }
    }).collect();
    let top = blocks.iter().filter_map(|b| match b { Block::Para { kind: Kind::Heading(h), .. } => Some(*h), _ => None }).min().unwrap_or(1);
    blocks.into_iter().map(|b| match b { Block::Para { text, kind: Kind::Heading(h), notes, pictures, images } => Block::Para { text, kind: Kind::Heading(h - top + 1), notes, pictures, images }, b => b }).collect()
}

/// The blocks of a document. `base` is the folder of the file, for a book in a folder (DAISY).
pub fn read(name: &str, bytes: &[u8], base: Option<&Path>) -> Result<Vec<Block>, String> {
    let kind = recognise(name, bytes).ok_or(crate::tr!("ไม่ใช่เอกสารที่นำเข้าได้", "Not a document that can be imported"))?;
    if kind == "pdf" { return pdf(bytes).map(|x| x.0) }
    if kind == "image" { return Err(crate::tr!("ภาพต้องอ่านด้วย OCR", "Pictures must be read with OCR").into()) }
    let zip: HashMap<String, Vec<u8>> = if bytes.starts_with(b"PK\x03\x04") { unzip(bytes)?.into_iter().collect() } else { HashMap::new() };
    let folder = |p: &str| -> Option<Vec<u8>> { base.and_then(|b| std::fs::read(b.join(p)).ok()) };
    let in_zip = |p: &str| -> Option<Vec<u8>> {
        zip.get(p).cloned().or_else(|| zip.iter().find(|(k, _)| k.eq_ignore_ascii_case(p)).map(|x| x.1.clone()))
    };
    let files: Files = if zip.is_empty() { &folder } else { &in_zip };
    match kind {
        "docx" => docx(files),
        "epub" => epub(files),
        "daisy2" => {
            let ncc = if zip.is_empty() { bytes.to_vec() } else {
                let k = zip.keys().find(|k| k.to_ascii_lowercase().ends_with("ncc.html")).cloned().unwrap();
                let dir = k.rsplit_once('/').map(|x| format!("{}/", x.0)).unwrap_or_default();
                let inner = move |p: &str| in_zip(&format!("{dir}{p}"));
                return daisy2(&text(&zip[&k]), &inner);
            };
            daisy2(&text(&ncc), files)
        }
        "daisy3" => {
            if zip.is_empty() { return package(&text(bytes), "", files) }
            let k = zip.keys().find(|k| k.to_ascii_lowercase().ends_with(".opf")).cloned().unwrap();
            let dir = k.rsplit_once('/').map(|x| format!("{}/", x.0)).unwrap_or_default();
            package(&text(&zip[&k]), &dir, files)
        }
        "dtbook" | "html" => { let t = text(bytes); Ok(html_with_pictures(&t, page_css(&t), &|src: &str| files(&join("", src)))) }
        _ => unreachable!(),
    }
}

fn text(b: &[u8]) -> String { crate::document::decode(b) }

/// "a/b/../c.html#x" relative to "dir/" → "dir/a/c.html".
fn join(dir: &str, href: &str) -> String {
    let href = href.split('#').next().unwrap_or("");
    let href = percent(href);
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for p in href.split('/') {
        match p { "" | "." => {} ".." => { parts.pop(); } p => parts.push(p) }
    }
    parts.join("/")
}

fn percent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) { out.push(v); i += 3; continue }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn dir_of(path: &str) -> String { path.rsplit_once('/').map(|x| format!("{}/", x.0)).unwrap_or_default() }

// ───────────────────────────── EPUB and DAISY 3 ─────────────────────────────

fn epub(files: Files) -> Result<Vec<Block>, String> {
    let container = text(&files("META-INF/container.xml").ok_or(crate::tr!("EPUB ไม่มี META-INF/container.xml", "The EPUB has no META-INF/container.xml"))?);
    let c = parse_xml(&container);
    let root = find_all(&c, "rootfile").into_iter().find_map(|r| r.attr("full-path").map(|s| s.to_string())).ok_or(crate::tr!("EPUB ไม่บอกไฟล์ .opf", "The EPUB does not name its .opf file"))?;
    let opf = text(&files(&root).ok_or_else(|| crate::trf!("ไม่พบ {root}", "{root} not found"))?);
    package(&opf, &dir_of(&root), files)
}

/// An OPF package (EPUB or DAISY 3): its text documents in reading (spine) order.
fn package(opf: &str, dir: &str, files: Files) -> Result<Vec<Block>, String> {
    let p = parse_xml(opf);
    let items: Vec<&X> = find_all(&p, "item");
    let by_id: HashMap<&str, (&str, &str)> = items.iter().filter_map(|i| Some((i.attr("id")?, (i.attr("href")?, i.attr("media-type").unwrap_or(""))))).collect();
    let mut order: Vec<(String, String)> = find_all(&p, "itemref").iter().filter_map(|r| by_id.get(r.attr("idref")?).map(|(h, m)| (h.to_string(), m.to_string()))).collect();
    // DAISY 3: the spine lists SMIL files; the text is the DTBook of the manifest
    let dtbooks: Vec<(String, String)> = items.iter().filter(|i| i.attr("media-type") == Some("application/x-dtbook+xml")).filter_map(|i| Some((i.attr("href")?.to_string(), "dtbook".to_string()))).collect();
    if !dtbooks.is_empty() { order = dtbooks; }
    let mut css = HashMap::new();
    for i in &items {
        if i.attr("media-type") == Some("text/css") { if let Some(b) = i.attr("href").and_then(|h| files(&join(dir, h))) { css.extend(css_sizes(&text(&b))); } }
    }
    let mut blocks = vec![];
    for (href, media) in order {
        if !(media.contains("html") || media.contains("dtbook") || media.is_empty()) { continue }
        let Some(b) = files(&join(dir, &href)) else { continue };
        let page = text(&b);
        // and the page's own style
        let mut sheet = css.clone();
        let low = page.to_ascii_lowercase();
        if let (Some(a), Some(e)) = (low.find("<style"), low.find("</style>")) { if let Some(g) = low[a..].find('>') { if a + g + 1 < e { sheet.extend(css_sizes(&page[a + g + 1..e])); } } }
        let here = dir_of(&join(dir, &href));
        blocks.extend(html_with_pictures(&page, sheet, &|src: &str| files(&join(&here, src))));
    }
    if blocks.is_empty() { return Err(crate::tr!("ไม่พบเนื้อหาในหนังสือ", "No content found in the book").into()) }
    Ok(blocks)
}

fn find_all<'a>(x: &'a X, name: &str) -> Vec<&'a X> {
    let mut out = vec![];
    fn walk<'a>(x: &'a X, name: &str, out: &mut Vec<&'a X>) {
        for k in &x.kids {
            if k.name == name || k.name.rsplit(':').next() == Some(name) { out.push(k); }
            walk(k, name, out);
        }
    }
    walk(x, name, &mut out);
    out
}

// ───────────────────────────── DAISY 2.02 ─────────────────────────────

/// A DAISY 2.02 book from its ncc.html: the text files the SMIL files point to, in order; for a book with
/// audio only, its headings.
fn daisy2(ncc: &str, files: Files) -> Result<Vec<Block>, String> {
    let mut smils: Vec<String> = vec![];
    let mut headings = vec![];
    for (tag, attrs, inner) in elements(ncc) {
        if let Some(h) = tag.strip_prefix('h').and_then(|d| d.parse::<u8>().ok()) {
            let t = strip_tags(&inner);
            if !t.trim().is_empty() { headings.push(Block::Para { text: t.trim().to_string(), kind: Kind::Heading(h), notes: vec![], pictures: vec![], images: vec![] }); }
            if let Some(href) = href_in(&inner) { let f = join("", &href); if f.ends_with(".smil") && !smils.contains(&f) { smils.push(f); } }
        }
        let _ = attrs;
    }
    let mut texts: Vec<String> = vec![];
    for s in &smils {
        let Some(b) = files(s) else { continue };
        let x = parse_xml(&text(&b));
        for t in find_all(&x, "text") {
            if let Some(src) = t.attr("src") { let f = join("", src); if !texts.contains(&f) { texts.push(f); } }
        }
    }
    let mut blocks = vec![];
    for t in &texts {
        if let Some(b) = files(t) {
            let here = dir_of(t);
            blocks.extend(html_with_pictures(&text(&b), page_css(&text(&b)), &|src: &str| files(&join(&here, src))));
        }
    }
    if blocks.is_empty() { blocks = headings; }
    if blocks.is_empty() { return Err(crate::tr!("ไม่พบข้อความหรือหัวข้อในหนังสือ DAISY", "No text or headings found in the DAISY book").into()) }
    Ok(blocks)
}

/// (tag, attributes, inner html) of the top-level-ish elements h1–h6 in an html text (for ncc.html).
fn elements(src: &str) -> Vec<(String, String, String)> {
    let lower = src.to_ascii_lowercase();
    let mut out = vec![];
    let mut at = 0;
    while let Some(i) = lower[at..].find("<h").map(|p| p + at) {
        let tag: String = lower[i + 1..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if !(tag.len() == 2 && tag.as_bytes()[1].is_ascii_digit()) { at = i + 2; continue }
        let Some(gt) = lower[i..].find('>').map(|p| p + i) else { break };
        let close = format!("</{tag}");
        let Some(end) = lower[gt..].find(&close).map(|p| p + gt) else { at = gt; continue };
        out.push((tag, src[i..gt].to_string(), src[gt + 1..end].to_string()));
        at = end;
    }
    out
}

fn href_in(s: &str) -> Option<String> {
    let i = s.to_ascii_lowercase().find("href=")?;
    let r = &s[i + 5..];
    let q = r.chars().next()?;
    let r = &r[1..];
    Some(r[..r.find(q)?].to_string())
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.chars() { match c { '<' => inside = true, '>' => inside = false, c if !inside => out.push(c), _ => {} } }
    unescape(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

// ───────────────────────────── HTML, XHTML, DTBook ─────────────────────────────

/// `srcs` the pictures' src attributes (for their files).
struct Para { text: String, kind: Kind, notes: Vec<String>, pictures: Vec<String>, srcs: Vec<String>, size: Option<f32> }

struct List { ordered: bool, n: i64 }

#[derive(Default)]
struct Table { rows: Vec<Vec<String>>, cell: Option<String>, header: bool }

/// The blocks of an HTML, XHTML or DTBook document. Notes are found by id (epub:type footnote/endnote,
/// role doc-footnote, DTBook note) and put at their reference.
pub fn html(src: &str) -> Vec<Block> { html_with_css(src, page_css(src)) }

/// The font sizes of a page's own style sheets.
fn page_css(src: &str) -> HashMap<String, f32> {
    let low = src.to_ascii_lowercase();
    let mut css = HashMap::new();
    let mut at = 0;
    while let Some(a) = low[at..].find("<style").map(|p| p + at) {
        let Some(g) = low[a..].find('>').map(|p| p + a + 1) else { break };
        let Some(e) = low[g..].find("</style>").map(|p| p + g) else { break };
        css.extend(css_sizes(&src[g..e]));
        at = e;
    }
    css
}

#[derive(Default)]
struct HtmlReader {
    blocks: Vec<(Para, bool)>,
    cur: Option<Para>,
    kind: Option<Kind>,
    lists: Vec<List>,
    quote: usize,
    pre: usize,
    skip: Vec<String>,
    tables: Vec<Table>,
    level: u8,
    /// Notes being read: (id, text) and the depth of their element.
    note: Option<(String, String, usize)>,
    notes: HashMap<String, String>,
    noterefs: Vec<String>,
    /// A page number being read (DTBook pagenum, DAISY 2.02 span.page-*).
    page: Option<(String, usize)>,
    depth: usize,
    /// Tables, by the index of the placeholder they replace in `blocks`.
    tables_out: Vec<(usize, Block)>,
    /// Font sizes (pt) of the style sheets' classes, and of the open elements.
    css: HashMap<String, f32>,
    sizes: Vec<Option<f32>>,
}

/// Font sizes in points of a size value ("18pt", "24px", "1.5em", "150%").
fn font_size(v: &str) -> Option<f32> {
    let v = v.trim().trim_end_matches("!important").trim();
    let num: String = v.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let n: f32 = num.parse().ok()?;
    Some(match &v[num.len()..] { "pt" => n, "px" => n * 0.75, "em" | "rem" => n * 12.0, "%" => n * 0.12, "" => n, _ => return None })
}

fn style_size(style: &str) -> Option<f32> {
    style.split(';').find_map(|d| { let (k, v) = d.split_once(':')?; (k.trim().eq_ignore_ascii_case("font-size")).then(|| font_size(v)).flatten() })
}

/// Class → font size of a style sheet.
pub fn css_sizes(css: &str) -> HashMap<String, f32> {
    let mut out = HashMap::new();
    let mut css = css.to_string();
    while let Some(i) = css.find("/*") { let e = css[i..].find("*/").map(|e| i + e + 2).unwrap_or(css.len()); css.replace_range(i..e, ""); }
    for rule in css.split('}') {
        let Some((sel, body)) = rule.split_once('{') else { continue };
        let Some(size) = style_size(body) else { continue };
        for one in sel.split(',') {
            if let Some(class) = one.trim().rsplit('.').next().filter(|_| one.contains('.')) {
                let class: String = class.chars().take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
                if !class.is_empty() { out.insert(class.to_ascii_lowercase(), size); }
            }
        }
    }
    out
}

/// The blocks of an HTML document with its style sheets' font sizes (for documents whose headings are only
/// bigger text, as LibreOffice writes EPUB).
pub fn html_with_css(src: &str, css: HashMap<String, f32>) -> Vec<Block> { html_with_pictures(src, css, &|_| None) }

/// As `html_with_css`, the pictures' files found by their src (`data:` pictures read from the src itself).
pub fn html_with_pictures(src: &str, css: HashMap<String, f32>, picture: Files) -> Vec<Block> {
    let mut b = HtmlReader { css, ..Default::default() };
    b.run(&ruby_readings(src));
    let mut blocks = b.finish_srcs();
    for (block, srcs) in blocks.iter_mut() {
        if let Block::Para { images, .. } = block {
            *images = srcs.iter().map(|s| if s.is_empty() { None } else { data_uri(s).or_else(|| picture(s)) }).collect();
        }
    }
    blocks.into_iter().map(|x| x.0).collect()
}

/// Ruby (furigana) replaced by its reading: braille writes words as they are read. `<ruby>漢字<rt>かんじ</rt>
/// </ruby>` becomes かんじ; `<rp>` parentheses go; ruby without a reading keeps its base text.
fn ruby_readings(src: &str) -> String {
    let low = src.to_ascii_lowercase();
    if !low.contains("<ruby") { return src.to_string() }
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    while let Some(a) = low[at..].find("<ruby").map(|p| p + at) {
        let Some(e) = low[a..].find("</ruby>").map(|p| p + a) else { break };
        out.push_str(&src[at..a]);
        let inner_start = low[a..].find('>').map_or(e, |g| a + g + 1).min(e);
        let inner = &src[inner_start..e];
        let inner_low = &low[inner_start..e];
        // the readings: the text of each <rt>…</rt>
        let mut reading = String::new();
        let mut base = String::new();
        let mut i = 0;
        while i < inner.len() {
            if inner_low[i..].starts_with("<rt") {
                let g = inner_low[i..].find('>').map_or(inner.len(), |g| i + g + 1);
                let end = inner_low[g..].find("</rt>").map_or(inner.len(), |x| g + x);
                reading.push_str(&inner[g..end]);
                i = (end + 5).min(inner.len());
            } else if inner_low[i..].starts_with("<rp") {
                let end = inner_low[i..].find("</rp>").map_or(inner.len(), |x| i + x + 5);
                i = end.min(inner.len());
            } else {
                let ch = inner[i..].chars().next().unwrap();
                base.push(ch);
                i += ch.len_utf8();
            }
        }
        let strip = |s: &str| -> String { let mut o = String::new(); let mut tag = false; for c in s.chars() { match c { '<' => tag = true, '>' => tag = false, c if !tag => o.push(c), _ => {} } } o };
        let r = strip(&reading);
        out.push_str(if r.trim().is_empty() { &base } else { &r });
        at = e + "</ruby>".len();
    }
    out.push_str(&src[at..]);
    out
}

/// The bytes of a base64 data: URI picture.
fn data_uri(s: &str) -> Option<Vec<u8>> {
    let rest = s.strip_prefix("data:")?;
    let (head, data) = rest.split_once(',')?;
    if !head.ends_with(";base64") { return None }
    crate::report::unbase64(&data.chars().filter(|c| !c.is_whitespace()).collect::<String>()).ok()
}

const BLOCK: &[&str] = &["p", "div", "section", "article", "header", "footer", "main", "aside", "figure", "figcaption", "address", "center",
    "dt", "dd", "hr", "level", "level1", "level2", "level3", "level4", "level5", "level6", "sidebar", "prodnote", "imggroup", "caption", "linegroup",
    "poem", "frontmatter", "bodymatter", "rearmatter", "book", "doctitle", "docauthor", "author", "byline", "dateline", "epigraph", "body"];
const SKIP: &[&str] = &["script", "style", "head", "template", "noscript", "nav", "svg", "math", "object", "iframe", "select", "button"];

impl HtmlReader {
    fn para(&mut self) -> &mut Para {
        if self.cur.is_none() {
            let kind = self.kind.clone().unwrap_or(if self.quote > 0 { Kind::Quote } else { Kind::Body });
            self.cur = Some(Para { text: String::new(), kind, notes: vec![], pictures: vec![], srcs: vec![], size: None });
        }
        self.cur.as_mut().unwrap()
    }

    fn flush(&mut self) {
        if let Some(p) = self.cur.take() {
            if !p.text.trim().is_empty() || !p.pictures.is_empty() { self.blocks.push((p, false)); }
        }
        self.kind = None;
    }

    fn put(&mut self, s: &str) {
        if let Some((_, t, _)) = &mut self.note { t.push_str(s); return }
        if let Some((t, _)) = &mut self.page { t.push_str(s); return }
        if let Some(t) = self.tables.last_mut() { if let Some(c) = &mut t.cell { c.push_str(s); return } }
        if s.trim().is_empty() && self.cur.is_none() { return }
        let size = self.sizes.iter().rev().flatten().next().copied();
        let p = self.para();
        if p.size.is_none() && !s.trim().is_empty() { p.size = size; }
        p.text.push_str(s);
    }

    fn run(&mut self, src: &str) {
        let b = src.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] != b'<' {
                let e = src[i..].find('<').map(|p| p + i).unwrap_or(b.len());
                if self.skip.is_empty() {
                    let t = unescape(&src[i..e]);
                    let t = if self.pre > 0 { t.replace('\n', "\u{b}") } else { t.split_whitespace().collect::<Vec<_>>().join(" ") + if t.ends_with(char::is_whitespace) && !t.trim().is_empty() { " " } else { "" } };
                    let t = if self.pre == 0 && src[i..e].starts_with(char::is_whitespace) && !t.trim().is_empty() { format!(" {t}") } else { t };
                    let t = if t.trim().is_empty() && !t.is_empty() { " ".to_string() } else { t };
                    self.put(&t);
                }
                i = e;
                continue;
            }
            if src[i..].starts_with("<!--") { i = src[i..].find("-->").map(|p| i + p + 3).unwrap_or(b.len()); continue }
            if src[i..].starts_with("<![CDATA[") {
                let e = src[i..].find("]]>").map(|p| i + p).unwrap_or(b.len());
                if self.skip.is_empty() { let t = src[i + 9..e].to_string(); self.put(&t); }
                i = e + 3;
                continue;
            }
            if src[i..].starts_with("<?") || src[i..].starts_with("<!") { i = src[i..].find('>').map(|p| i + p + 1).unwrap_or(b.len()); continue }
            // a tag (quotes may hold '>')
            let mut e = i + 1;
            let mut q: Option<u8> = None;
            while e < b.len() { match (q, b[e]) { (None, b'"') | (None, b'\'') => q = Some(b[e]), (Some(x), y) if x == y => q = None, (None, b'>') => break, _ => {} } e += 1; }
            let tag = &src[i + 1..e.min(b.len())];
            i = (e + 1).min(b.len());
            if let Some(name) = tag.strip_prefix('/') { self.close(&name.trim().to_ascii_lowercase()); continue }
            let self_closing = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let name = tag.split(|c: char| c.is_whitespace()).next().unwrap_or("").to_ascii_lowercase();
            let attrs = attributes(tag);
            let void = matches!(name.as_str(), "br" | "img" | "hr" | "meta" | "link" | "input" | "col" | "area" | "base" | "wbr" | "source");
            self.open(&name, &attrs, self_closing || void);
            if self_closing || void { self.close_void(&name); }
        }
    }

    fn attr<'a>(attrs: &'a [(String, String)], n: &str) -> Option<&'a str> { attrs.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|x| x.1.as_str()) }

    fn open(&mut self, name: &str, attrs: &[(String, String)], empty: bool) {
        if !self.skip.is_empty() { if !empty { self.skip.push(name.to_string()); } return }
        let local = name.rsplit(':').next().unwrap_or(name);
        let etype = Self::attr(attrs, "epub:type").unwrap_or("").to_string() + " " + Self::attr(attrs, "role").unwrap_or("");
        let class = Self::attr(attrs, "class").unwrap_or("").to_ascii_lowercase();
        if SKIP.contains(&local) || (Self::attr(attrs, "aria-hidden") == Some("true") && !etype.contains("pagebreak")) || etype.contains("toc") && local == "nav" {
            if !empty { self.skip.push(name.to_string()); }
            return;
        }
        if !empty {
            self.depth += 1;
            let class_size = Self::attr(attrs, "class").and_then(|c| c.split_whitespace().rev().find_map(|k| self.css.get(&k.to_ascii_lowercase()).copied()));
            self.sizes.push(Self::attr(attrs, "style").and_then(style_size).or(class_size));
        }
        // a note's text
        let note_kind = etype.contains("footnote") || etype.contains("endnote") || etype.contains("rearnote") || local == "note" || etype.contains("doc-footnote") || etype.contains("doc-endnote");
        if note_kind && !etype.contains("noteref") && self.note.is_none() {
            if let Some(id) = Self::attr(attrs, "id") { self.note = Some((id.to_string(), String::new(), self.depth)); return }
        }
        if self.note.is_some() { return }
        // a print page number
        let pagebreak = etype.contains("pagebreak") || local == "pagenum" || class.starts_with("page-") || class.contains(" page-");
        if pagebreak {
            let label = Self::attr(attrs, "title").or_else(|| Self::attr(attrs, "aria-label")).map(|s| s.trim().to_string());
            match label {
                Some(l) if !l.is_empty() => self.page_marker(&l),
                _ if !empty => self.page = Some((String::new(), self.depth)),
                _ => {}
            }
            return;
        }
        // a note reference
        if etype.contains("noteref") || local == "noteref" {
            let id = Self::attr(attrs, "href").map(|h| h.trim_start_matches('#').rsplit('#').next().unwrap_or("").to_string()).or_else(|| Self::attr(attrs, "idref").map(|s| s.trim_start_matches('#').to_string()));
            if let Some(id) = id {
                self.noterefs.push(id.clone());
                if let Some(t) = self.tables.last_mut().and_then(|t| t.cell.as_mut()) { t.push(' '); }
                else { let p = self.para(); p.text.push('\u{2}'); p.notes.push(id); }
                if !empty { self.skip.push(name.to_string()); self.depth -= 1; self.sizes.pop(); }
            }
            return;
        }
        match local {
            "br" => { if self.tables.last().map_or(false, |t| t.cell.is_some()) { self.put(" ") } else if self.cur.is_some() { self.para().text.push('\u{b}') } }
            "img" => {
                let alt = Self::attr(attrs, "alt").or_else(|| Self::attr(attrs, "title")).unwrap_or("").trim().to_string();
                if let Some(t) = self.tables.last_mut().and_then(|t| t.cell.as_mut()) { t.push_str(&alt); return }
                let src = Self::attr(attrs, "src").or_else(|| Self::attr(attrs, "xlink:href")).unwrap_or("").trim().to_string();
                let p = self.para();
                p.text.push('\u{1}');
                p.pictures.push(alt);
                p.srcs.push(src);
            }
            "table" => { self.flush(); self.tables.push(Table::default()); }
            "tr" => { if let Some(t) = self.tables.last_mut() { t.rows.push(vec![]); } }
            "td" | "th" => {
                if let Some(t) = self.tables.last_mut() {
                    if t.rows.is_empty() { t.rows.push(vec![]); }
                    if local == "th" && t.rows.len() == 1 { t.header = true; }
                    t.cell = Some(String::new());
                }
            }
            "ul" | "ol" | "list" | "dl" => {
                self.flush();
                let ordered = local == "ol" || Self::attr(attrs, "type") == Some("ol");
                let start = Self::attr(attrs, "start").and_then(|s| s.parse().ok()).unwrap_or(1);
                self.lists.push(List { ordered, n: start - 1 });
            }
            "li" => {
                self.flush();
                let level = self.lists.len().clamp(1, 9) as u8;
                let label = match self.lists.last_mut() {
                    Some(l) if l.ordered => { l.n += 1; format!("{}.", Self::attr(attrs, "value").and_then(|v| v.parse::<i64>().ok()).map(|v| { l.n = v; v }).unwrap_or(l.n)) }
                    Some(_) => "•".to_string(),
                    None => String::new(),
                };
                self.kind = Some(Kind::List { level, label });
            }
            "blockquote" | "q" if local == "blockquote" => { self.flush(); self.quote += 1; }
            "pre" => { self.flush(); self.pre += 1; self.kind = Some(Kind::Quote); }
            "hd" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "doctitle" => {
                self.flush();
                let n = match local { "hd" => self.level.max(1), "doctitle" => 1, h => h[1..].parse().unwrap_or(1) };
                self.kind = Some(Kind::Heading(n.clamp(1, 6)));
            }
            "level1" | "level2" | "level3" | "level4" | "level5" | "level6" => { self.flush(); self.level = local[5..].parse().unwrap_or(1); }
            "level" => { self.flush(); self.level += 1; }
            "line" => { if self.cur.as_ref().map_or(false, |p| !p.text.trim().is_empty()) { self.para().text.push('\u{b}'); } }
            l if BLOCK.contains(&l) => { if self.tables.last().map_or(true, |t| t.cell.is_none()) { let keep = self.kind.clone(); self.flush(); if l == "dd" || l == "figcaption" || l == "caption" { self.kind = Some(Kind::Quote); } else if matches!(keep, Some(Kind::List { .. })) && self.cur.is_none() { self.kind = keep; } } }
            _ => {}
        }
    }

    fn page_marker(&mut self, label: &str) {
        let label = label.trim();
        if label.is_empty() { return }
        let m = format!("[[หน้า {label}]]");
        if let Some(t) = self.tables.last_mut().and_then(|t| t.cell.as_mut()) { t.push_str(&m); return }
        match &mut self.cur { Some(p) => p.text.push_str(&m), None => { self.blocks.push((Para { text: m, kind: Kind::Body, notes: vec![], pictures: vec![], srcs: vec![], size: None }, true)); } }
    }

    fn close_void(&mut self, _name: &str) {}

    fn close(&mut self, name: &str) {
        if !self.skip.is_empty() {
            if self.skip.last().map_or(false, |s| s == name) { self.skip.pop(); }
            return;
        }
        let local = name.rsplit(':').next().unwrap_or(name);
        self.sizes.pop();
        if let Some((id, t, d)) = &self.note {
            if *d == self.depth { self.notes.insert(id.clone(), t.clone()); self.note = None; }
            self.depth = self.depth.saturating_sub(1);
            return;
        }
        if let Some((t, d)) = &self.page {
            if *d == self.depth { let t = t.trim().to_string(); self.page = None; self.page_marker(&t); }
            self.depth = self.depth.saturating_sub(1);
            return;
        }
        self.depth = self.depth.saturating_sub(1);
        match local {
            "td" | "th" => { if let Some(t) = self.tables.last_mut() { if let Some(c) = t.cell.take() { if let Some(r) = t.rows.last_mut() { r.push(c.split_whitespace().collect::<Vec<_>>().join(" ")); } } } }
            "table" => {
                if let Some(t) = self.tables.pop() {
                    let header = t.header || t.rows.len() > 1;
                    let block = Block::Table { rows: t.rows, header };
                    if let Some(outer) = self.tables.last_mut() {
                        // a table in a cell: its text
                        if let (Block::Table { rows, .. }, Some(c)) = (&block, outer.cell.as_mut()) { for r in rows { c.push(' '); c.push_str(&r.join(" ")); } }
                    } else {
                        self.blocks.push((Para { text: String::new(), kind: Kind::Body, notes: vec![], pictures: vec![], srcs: vec![], size: None }, false));
                        self.tables_out.push((self.blocks.len() - 1, block));
                    }
                }
            }
            "ul" | "ol" | "list" | "dl" => { self.flush(); self.lists.pop(); }
            "blockquote" => { self.flush(); self.quote = self.quote.saturating_sub(1); }
            "pre" => { self.flush(); self.pre = self.pre.saturating_sub(1); }
            "level1" | "level2" | "level3" | "level4" | "level5" | "level6" => { self.flush(); self.level = local[5..].parse::<u8>().unwrap_or(1).saturating_sub(1); }
            "level" => { self.flush(); self.level = self.level.saturating_sub(1); }
            "li" | "hd" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "doctitle" => self.flush(),
            l if BLOCK.contains(&l) => { if self.tables.last().map_or(true, |t| t.cell.is_none()) { self.flush(); } }
            _ => {}
        }
    }


    /// The blocks, each with its pictures' src attributes.
    fn finish_srcs(mut self) -> Vec<(Block, Vec<String>)> {
        self.flush();
        let notes = std::mem::take(&mut self.notes);
        let tables: HashMap<usize, Block> = std::mem::take(&mut self.tables_out).into_iter().collect();
        // headings by font size, for a document with no heading tags
        if !self.blocks.iter().any(|(p, _)| matches!(p.kind, Kind::Heading(_))) {
            let mut by_size: HashMap<u32, usize> = HashMap::new();
            for (p, _) in &self.blocks { if let Some(z) = p.size { *by_size.entry((z * 10.0) as u32).or_default() += p.text.chars().count(); } }
            if let Some((&body, _)) = by_size.iter().max_by_key(|x| *x.1) {
                let body = body as f32 / 10.0;
                let mut bigger: Vec<u32> = by_size.keys().filter(|&&z| z as f32 / 10.0 >= body * 1.1).copied().collect();
                bigger.sort_by(|a, b| b.cmp(a));
                for (p, _) in &mut self.blocks {
                    let Some(z) = p.size else { continue };
                    let Some(rank) = bigger.iter().position(|&b| b == (z * 10.0) as u32) else { continue };
                    if p.text.chars().count() <= 120 && matches!(p.kind, Kind::Body) && !p.text.contains("[[หน้า") { p.kind = Kind::Heading((rank + 1).min(3) as u8); }
                }
            }
        }
        let mut out = vec![];
        for (i, (p, _)) in self.blocks.into_iter().enumerate() {
            if let Some(t) = tables.get(&i) { out.push((t.clone(), vec![])); continue }
            // the note text without its own number ("1. ", "[1]") and back link
            let texts = p.notes.iter().map(|id| {
                let t = notes.get(id).cloned().unwrap_or_default();
                let t = t.trim().trim_start_matches(|c: char| c.is_ascii_digit() || "[]().*†‡ ".contains(c)).trim().trim_end_matches(['↩', '↑']).trim().to_string();
                t
            }).collect();
            out.push((Block::Para { text: p.text, kind: p.kind, notes: texts, pictures: p.pictures, images: vec![] }, p.srcs));
        }
        out
    }
}

fn attributes(tag: &str) -> Vec<(String, String)> {
    let r: Vec<char> = tag.chars().skip_while(|c| !c.is_whitespace()).collect();
    let mut out = vec![];
    let mut k = 0;
    while k < r.len() {
        while k < r.len() && r[k].is_whitespace() { k += 1; }
        let s = k;
        while k < r.len() && r[k] != '=' && !r[k].is_whitespace() { k += 1; }
        let key: String = r[s..k].iter().collect();
        while k < r.len() && r[k].is_whitespace() { k += 1; }
        if k < r.len() && r[k] == '=' {
            k += 1;
            while k < r.len() && r[k].is_whitespace() { k += 1; }
            let v: String = if k < r.len() && (r[k] == '"' || r[k] == '\'') {
                let q = r[k];
                k += 1;
                let s2 = k;
                while k < r.len() && r[k] != q { k += 1; }
                let v = r[s2..k].iter().collect();
                k += 1;
                v
            } else { let s2 = k; while k < r.len() && !r[k].is_whitespace() { k += 1; } r[s2..k].iter().collect() };
            out.push((key, unescape(&v)));
        } else if !key.is_empty() { out.push((key, String::new())); }
    }
    out
}

// ───────────────────────────── Word .docx ─────────────────────────────

struct Numbering { formats: HashMap<(String, u8), (String, String, i64)>, counters: HashMap<(String, u8), i64> }

fn docx(files: Files) -> Result<Vec<Block>, String> {
    let doc = parse_xml(&text(&files("word/document.xml").ok_or(crate::tr!("ไม่พบ word/document.xml", "word/document.xml not found"))?));
    let styles = files("word/styles.xml").map(|b| parse_xml(&text(&b))).unwrap_or_default();
    // style id → (name, outline level, based on, numbering)
    let mut style: HashMap<String, (String, Option<u8>, Option<String>)> = HashMap::new();
    // numbering given by a style (List Number, List Bullet)
    let mut style_num: HashMap<String, (String, u8)> = HashMap::new();
    for s in find_all(&styles, "style") {
        let Some(id) = s.attr("w:styleId") else { continue };
        let name = s.child("w:name").and_then(|n| n.attr("w:val")).unwrap_or("").to_lowercase();
        let outline = s.find(&["w:pPr", "w:outlineLvl"]).and_then(|o| o.attr("w:val")).and_then(|v| v.parse::<u8>().ok());
        let based = s.child("w:basedOn").and_then(|b| b.attr("w:val")).map(|s| s.to_string());
        if let Some(np) = s.find(&["w:pPr", "w:numPr"]) {
            let nid = np.child("w:numId").and_then(|n| n.attr("w:val")).unwrap_or("0").to_string();
            let ilvl = np.child("w:ilvl").and_then(|n| n.attr("w:val")).and_then(|v| v.parse().ok()).unwrap_or(0);
            style_num.insert(id.to_string(), (nid, ilvl));
        }
        style.insert(id.to_string(), (name, outline, based));
    }
    let kind_of = |id: &str| -> Option<Kind> {
        let mut id = id.to_string();
        for _ in 0..8 {
            let (name, outline, based) = style.get(&id)?;
            if let Some(o) = outline { if *o < 9 { return Some(Kind::Heading(o + 1)) } }
            if let Some(n) = name.strip_prefix("heading ").and_then(|d| d.trim().parse::<u8>().ok()) { return Some(Kind::Heading(n)) }
            if name == "title" { return Some(Kind::Heading(1)) }
            if name == "subtitle" { return Some(Kind::Heading(2)) }
            if name.contains("quote") || name == "block text" { return Some(Kind::Quote) }
            id = based.clone()?;
        }
        None
    };
    let mut num = Numbering { formats: HashMap::new(), counters: HashMap::new() };
    if let Some(b) = files("word/numbering.xml") {
        let x = parse_xml(&text(&b));
        let mut abstracts: HashMap<String, Vec<(u8, String, String, i64)>> = HashMap::new();
        for a in find_all(&x, "abstractNum") {
            let Some(id) = a.attr("w:abstractNumId") else { continue };
            let levels = a.all("w:lvl").filter_map(|l| {
                let ilvl = l.attr("w:ilvl")?.parse().ok()?;
                let fmt = l.child("w:numFmt").and_then(|f| f.attr("w:val")).unwrap_or("decimal").to_string();
                let txt = l.child("w:lvlText").and_then(|f| f.attr("w:val")).unwrap_or("").to_string();
                let start = l.child("w:start").and_then(|f| f.attr("w:val")).and_then(|v| v.parse().ok()).unwrap_or(1);
                Some((ilvl, fmt, txt, start))
            }).collect();
            abstracts.insert(id.to_string(), levels);
        }
        for n in find_all(&x, "num") {
            let (Some(id), Some(a)) = (n.attr("w:numId"), n.child("w:abstractNumId").and_then(|a| a.attr("w:val"))) else { continue };
            for (ilvl, fmt, txt, start) in abstracts.get(a).cloned().unwrap_or_default() { num.formats.insert((id.to_string(), ilvl), (fmt, txt, start)); }
        }
    }
    // notes
    let mut notes: HashMap<(bool, String), String> = HashMap::new();
    for (file, end) in [("word/footnotes.xml", false), ("word/endnotes.xml", true)] {
        let Some(b) = files(file) else { continue };
        let x = parse_xml(&text(&b));
        for n in find_all(&x, if end { "endnote" } else { "footnote" }) {
            let Some(id) = n.attr("w:id") else { continue };
            let mut t = String::new();
            for p in find_all(n, "p") { let (pt, _, _) = runs(p); if !t.is_empty() { t.push(' '); } t.push_str(&pt); }
            notes.insert((end, id.to_string()), t.replace(['\u{2}', '\u{1}', '\u{b}'], " ").trim().to_string());
        }
    }
    let body = doc.find(&["w:document", "w:body"]).ok_or(crate::tr!("เอกสาร Word ไม่มีเนื้อหา", "The Word document has no content"))?;
    let mut blocks = vec![];
    fn walk(x: &X, out: &mut Vec<Block>, kind_of: &dyn Fn(&str) -> Option<Kind>, style_numbering: &dyn Fn(&str) -> Option<(String, u8)>, num: &mut Numbering, notes: &HashMap<(bool, String), String>, image: &dyn Fn(&str) -> Option<Vec<u8>>) {
        for k in &x.kids {
            match k.name.as_str() {
                "w:p" => {
                    let ppr = k.child("w:pPr");
                    let sid = ppr.and_then(|p| p.child("w:pStyle")).and_then(|s| s.attr("w:val")).unwrap_or("");
                    let outline = ppr.and_then(|p| p.child("w:outlineLvl")).and_then(|o| o.attr("w:val")).and_then(|v| v.parse::<u8>().ok()).filter(|o| *o < 9);
                    let numpr = ppr.and_then(|p| p.child("w:numPr"));
                    let (text, refs, pics) = runs_with_images(k);
                    let images = pics.iter().map(|(_, rid)| if rid.is_empty() { None } else { image(rid) }).collect();
                    let pics: Vec<String> = pics.into_iter().map(|x| x.0).collect();
                    let mut kind = outline.map(|o| Kind::Heading(o + 1)).or_else(|| kind_of(sid)).unwrap_or(Kind::Body);
                    let from_style = style_numbering(sid);
                    let list = numpr.map(|np| {
                        let id = np.child("w:numId").and_then(|n| n.attr("w:val")).map(|s| s.to_string()).or_else(|| from_style.clone().map(|x| x.0)).unwrap_or_else(|| "0".into());
                        let ilvl: u8 = np.child("w:ilvl").and_then(|n| n.attr("w:val")).and_then(|v| v.parse().ok()).or_else(|| from_style.clone().map(|x| x.1)).unwrap_or(0);
                        (id, ilvl)
                    }).or(from_style);
                    if let (Some((id, ilvl)), false) = (list, matches!(kind, Kind::Heading(_))) {
                        if id != "0" { kind = Kind::List { level: ilvl + 1, label: num.label(&id, ilvl) }; }
                    }
                    let notes_here = refs.iter().map(|r| notes.get(r).cloned().unwrap_or_default()).collect();
                    out.push(Block::Para { text, kind, notes: notes_here, pictures: pics, images });
                }
                "w:tbl" => {
                    let rows: Vec<Vec<String>> = k.all("w:tr").map(|r| r.all("w:tc").map(|c| {
                        let mut t = String::new();
                        for p in find_all(c, "p") { let (pt, _, pics) = runs(p); if !t.is_empty() { t.push(' '); } t.push_str(&pt.replace(['\u{2}', '\u{b}'], " ").replace('\u{1}', "")); for a in pics { t.push(' '); t.push_str(&a); } }
                        t
                    }).collect()).collect();
                    out.push(Block::Table { rows, header: true });
                }
                "w:sdt" | "w:sdtContent" | "w:customXml" | "w:ins" | "w:smartTag" => walk(k, out, kind_of, style_numbering, num, notes, image),
                _ => {}
            }
        }
    }
    let style_numbering = |id: &str| -> Option<(String, u8)> {
        let mut id = id.to_string();
        for _ in 0..8 { if let Some(n) = style_num.get(&id) { return Some(n.clone()) } id = style.get(&id)?.2.clone()?; }
        None
    };
    // pictures: relationship id → word/media/…
    let rels: HashMap<String, String> = files("word/_rels/document.xml.rels").map(|b| parse_xml(&text(&b))).map(|x| find_all(&x, "Relationship").iter()
        .filter_map(|r| Some((r.attr("Id")?.to_string(), r.attr("Target")?.to_string()))).collect()).unwrap_or_default();
    let image = |rid: &str| -> Option<Vec<u8>> {
        let t = rels.get(rid)?;
        files(&if let Some(abs) = t.strip_prefix('/') { abs.to_string() } else { format!("word/{t}") })
    };
    walk(body, &mut blocks, &kind_of, &style_numbering, &mut num, &notes, &image);
    Ok(blocks)
}

impl Numbering {
    /// The number or bullet of a list item, counting like Word.
    fn label(&mut self, id: &str, ilvl: u8) -> String {
        let Some((fmt, txt, start)) = self.formats.get(&(id.to_string(), ilvl)).cloned() else { return "•".into() };
        if fmt == "bullet" || fmt == "none" { return if fmt == "none" { String::new() } else { "•".into() } }
        let n = *self.counters.entry((id.to_string(), ilvl)).and_modify(|n| *n += 1).or_insert(start);
        // deeper levels start again
        self.counters.retain(|(i, l), _| !(i == id && *l > ilvl));
        let mut out = txt.clone();
        for l in 0..=ilvl {
            let v = if l == ilvl { n } else { self.counters.get(&(id.to_string(), l)).copied().unwrap_or(1) };
            let f = if l == ilvl { fmt.clone() } else { self.formats.get(&(id.to_string(), l)).map(|x| x.0.clone()).unwrap_or_default() };
            out = out.replace(&format!("%{}", l + 1), &number(v, &f));
        }
        out
    }
}

fn number(n: i64, fmt: &str) -> String {
    const THAI_LETTERS: &[&str] = &["ก", "ข", "ค", "ง", "จ", "ฉ", "ช", "ซ", "ฌ", "ญ", "ฎ", "ฏ", "ฐ", "ฑ", "ฒ", "ณ", "ด", "ต", "ถ", "ท", "ธ", "น", "บ", "ป", "ผ", "ฝ", "พ", "ฟ", "ภ", "ม", "ย", "ร", "ล", "ว", "ศ", "ษ", "ส", "ห", "ฬ", "อ", "ฮ"];
    let roman = |mut n: i64| { let mut s = String::new(); for (v, r) in [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")] { while n >= v { s.push_str(r); n -= v; } } s };
    let letter = |n: i64| ((b'a' + ((n - 1).rem_euclid(26)) as u8) as char).to_string();
    match fmt {
        "lowerLetter" => letter(n),
        "upperLetter" => letter(n).to_uppercase(),
        "lowerRoman" => roman(n),
        "upperRoman" => roman(n).to_uppercase(),
        "thaiLetters" => THAI_LETTERS[((n - 1).rem_euclid(THAI_LETTERS.len() as i64)) as usize].to_string(),
        "thaiNumbers" | "thaiCounting" => n.to_string().chars().map(|d| char::from_u32('๐' as u32 + d.to_digit(10).unwrap_or(0)).unwrap()).collect(),
        _ => n.to_string(),
    }
}

/// A Word paragraph's text: \u{2} at note references (with their (endnote, id)), \u{1} at pictures (with their
/// descriptions), \u{b} at line breaks; deleted text and field codes left out.
fn runs(p: &X) -> (String, Vec<(bool, String)>, Vec<String>) {
    let (t, refs, pics) = runs_with_images(p);
    (t, refs, pics.into_iter().map(|x| x.0).collect())
}

/// As `runs`, with the relationship id of each picture's image ("" when it has none).
fn runs_with_images(p: &X) -> (String, Vec<(bool, String)>, Vec<(String, String)>) {
    let mut t = String::new();
    let mut refs = vec![];
    let mut pics = vec![];
    let mut in_code = 0i32;
    fn go(x: &X, t: &mut String, refs: &mut Vec<(bool, String)>, pics: &mut Vec<(String, String)>, in_code: &mut i32) {
        for k in &x.kids {
            match k.name.as_str() {
                "w:t" if *in_code <= 0 => t.push_str(&k.text),
                "w:tab" | "w:ptab" => t.push(' '),
                "w:br" | "w:cr" => { if k.attr("w:type").map_or(true, |v| v == "textWrapping") { t.push('\u{b}') } }
                "w:noBreakHyphen" => t.push('-'),
                "w:sym" => { if let Some(c) = k.attr("w:char").and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32) { t.push(if ('\u{f000}'..='\u{f0ff}').contains(&c) { '•' } else { c }) } }
                "w:footnoteReference" | "w:endnoteReference" => { if let Some(id) = k.attr("w:id") { t.push('\u{2}'); refs.push((k.name == "w:endnoteReference", id.to_string())); } }
                "w:fldChar" => match k.attr("w:fldCharType") { Some("begin") => *in_code += 1, Some("separate") => *in_code -= 1, _ => {} },
                "w:instrText" | "w:del" | "w:delText" | "w:pPr" | "w:rPr" | "w:footnoteRef" | "w:endnoteRef" => {}
                // ruby (furigana): braille writes the reading, so the reading is taken when there is one
                "w:ruby" => {
                    let rt = k.kids.iter().find(|c| c.name == "w:rt");
                    let mut reading = String::new();
                    if let Some(rt) = rt { go(rt, &mut reading, refs, pics, in_code); }
                    if reading.trim().is_empty() { if let Some(b) = k.kids.iter().find(|c| c.name == "w:rubyBase") { go(b, t, refs, pics, in_code); } } else { t.push_str(&reading); }
                }
                "w:drawing" | "w:pict" | "w:object" => {
                    let alt = find_all(k, "docPr").first().and_then(|d| d.attr("descr").filter(|s| !s.trim().is_empty()).or_else(|| d.attr("title"))).unwrap_or("").trim().to_string();
                    let alt = if alt.is_empty() { find_all(k, "shape").first().and_then(|s| s.attr("alt")).unwrap_or("").to_string() } else { alt };
                    let rid = find_all(k, "blip").first().and_then(|b| b.attr("r:embed"))
                        .or_else(|| find_all(k, "imagedata").first().and_then(|b| b.attr("r:id"))).unwrap_or("").to_string();
                    t.push('\u{1}');
                    pics.push((alt, rid));
                }
                _ => go(k, t, refs, pics, in_code),
            }
        }
    }
    go(p, &mut t, &mut refs, &mut pics, &mut in_code);
    (t, refs, pics)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn paras(b: &[Block]) -> Vec<String> {
        b.iter().map(|x| match x { Block::Para { text, kind, .. } => format!("{kind:?}|{text}"), Block::Table { rows, .. } => format!("table|{rows:?}") }).collect()
    }
    #[test]
    fn html_structure() {
        let src = r##"<html><head><title>x</title><style>p{}</style></head><body>
<h1>บทที่ 1</h1><p>ข้อความ &amp; ภาพ<img src="a.png" alt="แผนที่">ต่อ<a epub:type="noteref" href="#n1">1</a></p>
<ol start="3"><li>สาม</li><li>สี่<ul><li>ย่อย</li></ul></li></ol>
<blockquote><p>คำพูด</p></blockquote>
<span epub:type="pagebreak" title="12"/>
<table><tr><th>ชื่อ</th><th>อายุ</th></tr><tr><td>ก</td><td>1</td></tr></table>
<aside epub:type="footnote" id="n1"><p>1. หมายเหตุ</p></aside>
<script>bad()</script></body></html>"##;
        let b = html(src);
        let p = paras(&b);
        assert_eq!(p[0], "Heading(1)|บทที่ 1");
        assert!(p[1].starts_with("Body|ข้อความ & ภาพ\u{1}ต่อ\u{2}"), "{p:?}");
        if let Block::Para { notes, pictures, .. } = &b[1] { assert_eq!(notes, &vec!["หมายเหตุ".to_string()]); assert_eq!(pictures, &vec!["แผนที่".to_string()]); }
        assert_eq!(p[2], "List { level: 1, label: \"3.\" }|สาม");
        assert_eq!(p[3], "List { level: 1, label: \"4.\" }|สี่");
        assert_eq!(p[4], "List { level: 2, label: \"•\" }|ย่อย");
        assert_eq!(p[5], "Quote|คำพูด");
        assert_eq!(p[6], "Body|[[หน้า 12]]");
        assert!(matches!(&b[7], Block::Table { rows, header: true } if rows == &vec![vec!["ชื่อ".to_string(), "อายุ".to_string()], vec!["ก".to_string(), "1".to_string()]]), "{p:?}");
        assert_eq!(p.len(), 8, "{p:?}");
    }
    #[test]
    fn ruby_reads() {
        assert_eq!(ruby_readings("<p><ruby>漢字<rp>(</rp><rt>かんじ</rt><rp>)</rp></ruby>を<RUBY>読<rt>よ</rt></RUBY>む</p>"), "<p>かんじを<RUBY>よむ</p>".replace("<RUBY>", ""));
        assert_eq!(ruby_readings("<ruby><rb>東</rb><rt>とう</rt><rb>京</rb><rt>きょう</rt></ruby>"), "とうきょう");
        assert_eq!(ruby_readings("<ruby>字</ruby>"), "字");
        let b = html("<p><ruby>日本<rt>にほん</rt></ruby>の<ruby>点字<rt>てんじ</rt></ruby></p>");
        assert_eq!(paras(&b), vec!["Body|にほんのてんじ"]);
    }
    #[test]
    fn dtbook() {
        let src = r##"<dtbook><book><bodymatter><level1><h1>เรื่อง</h1><pagenum>5</pagenum><p>ข้อความ<noteref idref="#f1">1</noteref></p>
<level2><hd>ย่อย</hd><list type="ol"><li>หนึ่ง</li></list></level2></level1><note id="f1"><p>โน้ต</p></note></bodymatter></book></dtbook>"##;
        let p = paras(&html(src));
        assert_eq!(p, vec!["Heading(1)|เรื่อง", "Body|[[หน้า 5]]", "Body|ข้อความ\u{2}", "Heading(2)|ย่อย", "List { level: 1, label: \"1.\" }|หนึ่ง"]);
    }
    #[test]
    fn numbers() {
        assert_eq!(number(3, "thaiLetters"), "ค");
        assert_eq!(number(12, "thaiNumbers"), "๑๒");
        assert_eq!(number(4, "upperRoman"), "IV");
        assert_eq!(join("OEBPS/", "../Text/a%20b.xhtml#x"), "Text/a b.xhtml");
    }
}
