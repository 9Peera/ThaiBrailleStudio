//! Text from OCR engines made into paragraphs (one a line, # headings) for tbs::import. The engines themselves
//! (Typhoon OCR over HTTP, Tesseract as a program) are in the tbs-ocr crate; this is what can be tested here.

/// The Typhoon OCR v1.5 prompt (Apache-2.0, SCB 10X; data/ocr/NOTICE.md). Typhoon OCR models are meant to be
/// used with this exact prompt.
pub fn typhoon_prompt(figure_language: &str) -> String {
    include_str!("../../../data/ocr/typhoon-ocr-prompt.txt").replace("{figure_language}", if figure_language == "English" { "English" } else { "Thai" })
}

fn is_thai(c: char) -> bool { ('\u{0E00}'..='\u{0E7F}').contains(&c) }
fn thai_consonant(c: char) -> bool { ('\u{0E01}'..='\u{0E2E}').contains(&c) }

fn join_line(p: &mut String, line: &str) {
    if let (Some(a), Some(b)) = (p.chars().last(), line.chars().next()) { if !(is_thai(a) && is_thai(b)) { p.push(' '); } }
    p.push_str(line);
}

/// Typhoon OCR's Markdown: headings kept, lists with their numbers, tables and figures flattened, page numbers
/// dropped, emphasis and links reduced to their text.
pub fn from_markdown(md: &str) -> String {
    let mut md = md.replace('\r', "");
    md = cut_tags(&md, "<page_number>", "</page_number>", |_| String::new());
    md = cut_tags(&md, "<figure>", "</figure>", |inner| format!("\n\n[ภาพ: {}]\n\n", inner.trim().replace('\n', " ")));
    md = cut_tags(&md, "<table", "</table>", |inner| {
        let blocks = crate::import::html(&format!("<table{inner}</table>"));
        let rows: Vec<String> = blocks.iter().flat_map(|b| match b { crate::structured::Block::Table { rows, .. } => rows.iter().map(|r| r.join(" ")).collect::<Vec<_>>(), _ => vec![] }).collect();
        format!("\n\n{}\n\n", rows.join("\n\n"))
    });
    let mut out = vec![];
    let mut para = String::new();
    let flush = |out: &mut Vec<String>, para: &mut String| { let p = para.trim().to_string(); if !p.is_empty() { out.push(p); } para.clear(); };
    for raw in md.split('\n') {
        let line = raw.trim();
        if line.starts_with("```") { continue }
        if line.is_empty() { flush(&mut out, &mut para); continue }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
            flush(&mut out, &mut para);
            out.push(format!("{} {}", &line[..hashes], inline(line[hashes..].trim())));
            continue;
        }
        let bullet = ["- ", "* ", "+ "].iter().find(|b| line.starts_with(*b)).is_some();
        let num = { let d = line.chars().take_while(|c| c.is_ascii_digit()).count(); d > 0 && matches!(line[d..].chars().next(), Some('.') | Some(')')) && line[d + 1..].starts_with(' ') };
        if bullet || num {
            flush(&mut out, &mut para);
            out.push(if bullet { inline(line[2..].trim()) } else { inline(line) });
            continue;
        }
        if line.starts_with('|') {
            if line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) { continue }
            flush(&mut out, &mut para);
            out.push(inline(&line.trim_matches('|').replace('|', " ")).split_whitespace().collect::<Vec<_>>().join(" "));
            continue;
        }
        join_line(&mut para, &inline(line));
    }
    flush(&mut out, &mut para);
    out.join("\n")
}

fn cut_tags(s: &str, open: &str, close: &str, f: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find(open) {
        let Some(e) = rest[i..].find(close).map(|e| i + e) else { break };
        out.push_str(&rest[..i]);
        let inner = &rest[i + open.len()..e];
        out.push_str(&f(inner));
        rest = &rest[e + close.len()..];
    }
    out.push_str(rest);
    out
}

/// Emphasis, images and links reduced to their text; <br> a space; entities decoded.
fn inline(s: &str) -> String {
    let mut t = s.replace("**", "").replace("__", "").replace("<br>", " ").replace("<br/>", " ").replace("<br />", " ");
    // ![alt](src) and [text](href)
    loop {
        let Some(i) = t.find("](") else { break };
        let Some(open) = t[..i].rfind('[') else { break };
        let Some(close) = t[i..].find(')').map(|c| i + c) else { break };
        let label = t[open + 1..i].to_string();
        let image = open > 0 && t.as_bytes()[open - 1] == b'!';
        let start = if image { open - 1 } else { open };
        let rep = if image { if label.is_empty() { String::new() } else { format!("[ภาพ: {label}]") } } else { label };
        t.replace_range(start..=close, &rep);
    }
    crate::xml::unescape(&t).trim().to_string()
}

struct Word { block: i32, par: i32, line: i32, left: i32, top: i32, width: i32, height: i32, conf: f64, text: String }

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v.get(v.len() / 2).copied().unwrap_or(0.0) }

/// Text from Tesseract's TSV word boxes (one box per Thai cluster, per Latin word). Rows of boxes much shorter
/// than the text (tone marks read as a line) and specks are dropped; gaps between Thai boxes of 0.55 line
/// heights or more are spaces (U+2002), 0.42–0.55 uncertain (U+2009, tbs::repair decides), smaller nothing;
/// lines of a paragraph join (Thai to Thai without a space). Thresholds measured on Thai pages at 150 and 300 dpi.
pub fn from_tesseract_tsv(tsv: &str) -> String {
    let words: Vec<Word> = tsv.replace('\r', "").split('\n').skip(1).filter_map(|row| {
        let f: Vec<&str> = row.split('\t').collect();
        if f.len() < 12 || f[0] != "5" || f[11].trim().is_empty() { return None }
        let i = |k: usize| f[k].trim().parse::<i32>().unwrap_or(0);
        Some(Word { block: i(2), par: i(3), line: i(4), left: i(6), top: i(7), width: i(8), height: i(9), conf: f[10].trim().parse().unwrap_or(0.0), text: f[11].trim().to_string() })
    }).collect();
    if words.is_empty() { return String::new() }
    let doc_h = median(words.iter().map(|w| w.height as f64).collect());
    let mut lines: Vec<Vec<&Word>> = vec![];
    for w in &words {
        match lines.last_mut() { Some(l) if (l[0].block, l[0].par, l[0].line) == (w.block, w.par, w.line) => l.push(w), _ => lines.push(vec![w]) }
    }
    for l in &mut lines { l.sort_by_key(|w| w.left); }
    let lines: Vec<Vec<&Word>> = lines.into_iter().filter(|l| {
        median(l.iter().map(|w| w.height as f64).collect()) >= 0.6 * doc_h && l.iter().any(|w| w.conf > 20.0)
            && !(l.len() <= 4 && l.iter().map(|w| w.conf).sum::<f64>() / l.len() as f64 > 0.0 && l.iter().map(|w| w.conf).sum::<f64>() / (l.len() as f64) < 60.0)
            && !(l.len() <= 4 && l.iter().all(|w| w.text.chars().count() == 1 && { let c = w.text.chars().next().unwrap(); !thai_consonant(c) && !c.is_alphabetic() }))
    }).collect();
    if lines.is_empty() { return String::new() }
    let min_left = lines.iter().map(|l| l[0].left).min().unwrap_or(0) as f64;
    let mut rights: Vec<f64> = lines.iter().map(|l| l.iter().map(|w| w.left + w.width).max().unwrap_or(0) as f64).collect();
    rights.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let right = rights[(rights.len() as f64 * 0.9) as usize];
    let (certain, uncertain) = (0.55, 0.42);
    let line_text = |l: &[&Word]| -> String {
        let h = median(l.iter().map(|w| w.height as f64).collect()).max(1.0);
        let gap = |l: &[&Word], k: usize| if k == 0 || k >= l.len() { f64::MAX } else { (l[k].left - (l[k - 1].left + l[k - 1].width)) as f64 / h };
        // specks: short isolated boxes (dust), not marks next to their consonant
        let keep: Vec<&Word> = l.iter().enumerate().filter(|(k, w)| {
            let c = w.text.chars().next().unwrap_or(' ');
            let small = (w.height as f64) < 0.55 * h && w.conf < 95.0 || (w.height as f64) < 0.7 * h && w.text.chars().count() == 1 && c != 'ๆ' && c != 'ฯ' && !c.is_alphabetic();
            !(small && gap(l, *k) > 0.8 && gap(l, k + 1) > 0.8)
        }).map(|(_, w)| *w).collect();
        let Some(first) = keep.first() else { return String::new() };
        let mut s = first.text.clone();
        for k in 1..keep.len() {
            let (a, b) = (keep[k - 1], keep[k]);
            let g = (b.left - (a.left + a.width)) as f64 / h;
            let (ca, cb) = (a.text.chars().last().unwrap_or(' '), b.text.chars().next().unwrap_or(' '));
            if is_thai(ca) && is_thai(cb) { if g >= certain { s.push('\u{2002}'); } else if g >= uncertain { s.push('\u{2009}'); } }
            else if g >= 0.3 && !".,:;!?)]}%ฯๆ".contains(cb) && !"([{".contains(ca) { s.push(' '); }
            s.push_str(&b.text);
        }
        s
    };
    let mut paras: Vec<String> = vec![];
    let mut last: Option<&Vec<&Word>> = None;
    for l in &lines {
        let text = line_text(l);
        if text.is_empty() { continue }
        let continues = last.map_or(false, |p| (p[0].block, p[0].par) == (l[0].block, l[0].par)
            || (p.iter().map(|w| w.left + w.width).max().unwrap_or(0) as f64 >= right - 2.0 * doc_h && l[0].left as f64 <= min_left + doc_h));
        match paras.last_mut() { Some(p) if continues => join_line(p, &text), _ => paras.push(text) }
        last = Some(l);
        let _ = l[0].top;
    }
    paras.iter().map(|p| p.trim().to_string()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markdown_from_typhoon() {
        let md = "# บทที่ 1\n\nย่อหน้าแรก\nต่อบรรทัด **หนา**\n\n- ข้อหนึ่ง\n1. ข้อสอง\n\n<figure>แผนภาพ\nวงจร</figure>\n\n| ก | ข |\n|---|---|\n| 1 | 2 |\n<page_number>5</page_number>";
        assert_eq!(from_markdown(md), "# บทที่ 1\nย่อหน้าแรกต่อบรรทัด หนา\nข้อหนึ่ง\n1. ข้อสอง\n[ภาพ: แผนภาพ วงจร]\nก ข\n1 2");
    }
    #[test]
    fn tesseract_boxes() {
        let head = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n";
        let row = |line: i32, left: i32, w: i32, t: &str| format!("5\t1\t1\t1\t{line}\t1\t{left}\t100\t{w}\t40\t90\t{t}\n");
        // ประ|ดิษฐ์ close (0.1), a real space (0.7), then a new line of the paragraph
        let tsv = format!("{head}{}{}{}{}", row(1, 0, 60, "ประ"), row(1, 64, 80, "ดิษฐ์"), row(1, 172, 50, "โดย"), row(2, 0, 50, "หลุยส์"));
        assert_eq!(from_tesseract_tsv(&tsv), "ประดิษฐ์\u{2002}โดยหลุยส์");
    }
}
