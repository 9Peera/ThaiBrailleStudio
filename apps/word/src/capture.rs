//! The structure of a Word document, read through its object model: heading levels, lists, quotes, tables,
//! foot- and endnotes, pictures and their alternative text. tbs::structured turns it into text for the page
//! layout; `paras` leads each block back to its Word paragraph.

use windows::core::Result;
use windows::Win32::System::Com::IDispatch;

use tbs::structured::{Block, Kind};
use crate::word::{self, as_i32, as_object, as_string, get, int, object};

pub struct Captured {
    pub blocks: Vec<Block>,
    /// The Word paragraph (1-based) where each block starts.
    pub paras: Vec<i32>,
}

fn i32_of(obj: &IDispatch, name: &str) -> Option<i32> { get(obj, name, vec![]).ok().and_then(|v| as_i32(&v.0).ok()) }
fn text_of(obj: &IDispatch, name: &str) -> String { get(obj, name, vec![]).ok().and_then(|v| as_string(&v.0).ok()).unwrap_or_default() }
fn item(coll: &IDispatch, i: i32) -> Option<IDispatch> { get(coll, "Item", vec![int(i)]).ok().and_then(|v| as_object(&v.0).ok()) }

/// (position of the reference, text) of the foot- and endnotes, in document order.
fn notes(doc: &IDispatch) -> Vec<(i32, String)> {
    let mut out = vec![];
    for name in ["Footnotes", "Endnotes"] {
        let Ok(coll) = object(doc, name, vec![]) else { continue };
        for i in 1..=i32_of(&coll, "Count").unwrap_or(0) {
            let Some(n) = item(&coll, i) else { continue };
            let at = object(&n, "Reference", vec![]).ok().and_then(|r| i32_of(&r, "Start"));
            let text = object(&n, "Range", vec![]).map(|r| text_of(&r, "Text")).unwrap_or_default();
            if let Some(at) = at { out.push((at, text)); }
        }
    }
    out.sort_by_key(|x| x.0);
    out
}

/// (position, alternative text, the picture's file when asked for) of the pictures in the text.
fn pictures(doc: &IDispatch, images: bool) -> Vec<(i32, String, Option<Vec<u8>>)> {
    let mut out = vec![];
    let Ok(coll) = object(doc, "InlineShapes", vec![]) else { return out };
    for i in 1..=i32_of(&coll, "Count").unwrap_or(0) {
        let Some(s) = item(&coll, i) else { continue };
        let Ok(r) = object(&s, "Range", vec![]) else { continue };
        let Some(at) = i32_of(&r, "Start") else { continue };
        let mut alt = text_of(&s, "AlternativeText").trim().to_string();
        if alt.is_empty() { alt = text_of(&s, "Title").trim().to_string(); }
        let image = if images { picture_bytes(&text_of(&r, "WordOpenXML")) } else { None };
        out.push((at, alt, image));
    }
    out.sort_by_key(|x| x.0);
    out
}

/// The picture file in a range's Word XML.
pub fn picture_bytes(xml: &str) -> Option<Vec<u8>> { tbs::pictures::from_word_xml(xml) }

/// The first picture in Word's selection.
pub fn selected_picture(app: &IDispatch) -> Option<Vec<u8>> {
    let sel = object(app, "Selection", vec![]).ok()?;
    let shapes = object(&sel, "InlineShapes", vec![]).ok()?;
    if i32_of(&shapes, "Count").unwrap_or(0) < 1 { return None }
    let s = item(&shapes, 1)?;
    let r = object(&s, "Range", vec![]).ok()?;
    picture_bytes(&text_of(&r, "WordOpenXML"))
}

/// The local names of Word's built-in styles (the names differ by Office language).
fn style_name(doc: &IDispatch, builtin: i32) -> Option<String> {
    let styles = object(doc, "Styles", vec![]).ok()?;
    let s = item(&styles, builtin)?;
    Some(text_of(&s, "NameLocal"))
}

struct Table { start: i32, end: i32, obj: IDispatch }

fn tables(doc: &IDispatch) -> Vec<Table> {
    let mut out = vec![];
    let Ok(coll) = object(doc, "Tables", vec![]) else { return out };
    for i in 1..=i32_of(&coll, "Count").unwrap_or(0) {
        let Some(t) = item(&coll, i) else { continue };
        let Ok(r) = object(&t, "Range", vec![]) else { continue };
        if let (Some(start), Some(end)) = (i32_of(&r, "Start"), i32_of(&r, "End")) { out.push(Table { start, end, obj: t }); }
    }
    out
}

fn table_block(t: &IDispatch) -> Block {
    let mut rows: Vec<Vec<String>> = vec![];
    // the cells one by one (rows with merged cells cannot be read row by row)
    if let Ok(cells) = object(t, "Range", vec![]).and_then(|r| object(&r, "Cells", vec![])) {
        for i in 1..=i32_of(&cells, "Count").unwrap_or(0) {
            let Some(c) = item(&cells, i) else { continue };
            let row = i32_of(&c, "RowIndex").unwrap_or(1).max(1) as usize;
            let text = object(&c, "Range", vec![]).map(|r| text_of(&r, "Text")).unwrap_or_default();
            while rows.len() < row { rows.push(vec![]); }
            rows[row - 1].push(text);
        }
    }
    // the first row is the column headings (Word marks it only when "repeat as header row" is on)
    Block::Table { rows, header: true }
}

/// The document's blocks, with the notes and pictures of each paragraph.
pub fn capture(doc: &IDispatch) -> Result<Captured> { capture_with(doc, false) }

/// As `capture`, with the pictures' files when `images` (for tactile graphics).
pub fn capture_with(doc: &IDispatch, images: bool) -> Result<Captured> {
    let notes = notes(doc);
    let all = pictures(doc, images);
    let pics: Vec<(i32, String)> = all.iter().map(|x| (x.0, x.1.clone())).collect();
    let tables = tables(doc);
    let quotes: Vec<String> = [-181, -182, -85].iter().filter_map(|&b| style_name(doc, b)).collect(); // Quote, Intense Quote, Block Text
    let title = style_name(doc, -63); // Title
    let subtitle = style_name(doc, -75); // Subtitle
    let mut out = Captured { blocks: vec![], paras: vec![] };
    let paras = object(doc, "Paragraphs", vec![])?;
    let mut p = object(&paras, "First", vec![]).ok();
    let mut number = 0i32;
    let mut table_done = -1i32;
    while let Some(para) = p {
        number += 1;
        let next = object(&para, "Next", vec![]).ok();
        let Ok(r) = object(&para, "Range", vec![]) else { p = next; continue };
        let start = i32_of(&r, "Start").unwrap_or(0);
        let end = i32_of(&r, "End").unwrap_or(start);
        if let Some(t) = tables.iter().find(|t| start >= t.start && start < t.end) {
            if t.start != table_done {
                table_done = t.start;
                out.blocks.push(table_block(&t.obj));
                out.paras.push(number);
            }
            p = next;
            continue;
        }
        let text = text_of(&r, "Text");
        let outline = i32_of(&para, "OutlineLevel").unwrap_or(10);
        let style = object(&para, "Style", vec![]).map(|s| text_of(&s, "NameLocal")).unwrap_or_default();
        let list = object(&r, "ListFormat", vec![]).ok();
        let list_type = list.as_ref().and_then(|l| i32_of(l, "ListType")).unwrap_or(0);
        let kind = if (1..=9).contains(&outline) { Kind::Heading(outline.min(3) as u8) }
            else if title.as_deref() == Some(style.as_str()) && !style.is_empty() { Kind::Heading(1) }
            else if subtitle.as_deref() == Some(style.as_str()) && !style.is_empty() { Kind::Heading(2) }
            else if list_type != 0 {
                let l = list.as_ref().unwrap();
                Kind::List { level: i32_of(l, "ListLevelNumber").unwrap_or(1).clamp(1, 9) as u8, label: text_of(l, "ListString") }
            }
            else if quotes.iter().any(|q| !q.is_empty() && *q == style) { Kind::Quote }
            else { Kind::Body };
        let in_para = |list: &[(i32, String)]| -> Vec<String> { list.iter().filter(|(at, _)| *at >= start && *at < end).map(|x| x.1.clone()).collect() };
        let images = all.iter().filter(|(at, _, _)| *at >= start && *at < end).map(|x| x.2.clone()).collect();
        out.blocks.push(Block::Para { text, kind, notes: in_para(&notes), pictures: in_para(&pics), images });
        out.paras.push(number);
        p = next;
    }
    Ok(out)
}

/// The number of the Word paragraph where the selection starts.
pub fn selection_paragraph(app: &IDispatch, doc: &IDispatch) -> Result<i32> {
    let sel = object(app, "Selection", vec![])?;
    let at = i32_of(&sel, "Start").unwrap_or(0);
    let r = as_object(&word::call(doc, "Range", vec![int(0), int(at)])?.0)?;
    let n = object(&r, "Paragraphs", vec![]).ok().and_then(|p| i32_of(&p, "Count")).unwrap_or(1);
    // a range that ends at the start of a paragraph counts that paragraph too
    let ends_paragraph = at == 0 || text_of(&r, "Text").ends_with('\r');
    Ok(if ends_paragraph && at > 0 { n + 1 } else { n.max(1) })
}

/// Selects a Word paragraph (the screen reader reads it).
pub fn select_paragraph(doc: &IDispatch, n: i32) -> Result<()> {
    let paras = object(doc, "Paragraphs", vec![])?;
    let p = as_object(&get(&paras, "Item", vec![int(n.max(1))])?.0)?;
    let r = object(&p, "Range", vec![])?;
    word::call(&r, "Select", vec![])?;
    Ok(())
}

/// A document variable (kept in the .docx), "" when it is not there.
pub fn variable(doc: &IDispatch, name: &str) -> String {
    object(doc, "Variables", vec![]).ok()
        .and_then(|v| get(&v, "Item", vec![word::text_var(name)]).ok())
        .and_then(|v| as_object(&v.0).ok())
        .map(|v| text_of(&v, "Value")).unwrap_or_default()
}

pub fn set_variable(doc: &IDispatch, name: &str, value: &str) -> Result<()> {
    let vars = object(doc, "Variables", vec![])?;
    if let Some(v) = get(&vars, "Item", vec![word::text_var(name)]).ok().and_then(|v| as_object(&v.0).ok()) {
        if value.is_empty() { word::call(&v, "Delete", vec![])?; } else { word::put(&v, "Value", word::text_var(value))?; }
    } else if !value.is_empty() {
        word::call(&vars, "Add", vec![word::text_var(name), word::text_var(value)])?;
    }
    Ok(())
}
