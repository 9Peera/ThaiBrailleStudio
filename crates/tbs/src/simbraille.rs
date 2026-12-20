//! Simulated braille (ซิมเบรลล์): braille drawn as dots for people who read it by eye (teachers, proofreaders,
//! parents), on screen at a size chosen for reading and on an ordinary printer. A page may show the braille
//! alone, with the print of each line under it, or with the print beside it. The places of a cell with no dot
//! can be drawn faintly, so that a reader can count the dots.

use crate::paper::Geometry;

/// Where the print goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// The braille alone.
    Braille,
    /// The print of each line under the line.
    Under,
    /// The braille on the left, the print of each line beside it on the right.
    Beside,
}

pub const LAYOUTS: &[(Layout, &str, &str)] = &[
    (Layout::Braille, "braille", "อักษรเบรลล์อย่างเดียว"),
    (Layout::Under, "under", "อักษรเบรลล์และตัวพิมพ์ใต้บรรทัด"),
    (Layout::Beside, "beside", "อักษรเบรลล์และตัวพิมพ์ข้างกัน"),
];

impl Layout {
    pub fn parse(s: &str) -> Layout { LAYOUTS.iter().find(|l| l.1 == s).map_or(Layout::Under, |l| l.0) }
    pub fn id(self) -> &'static str { LAYOUTS.iter().find(|l| l.0 == self).unwrap().1 }
}

/// Sizes of the drawing: times the real size of braille (the dots on paper of the settings' dot size).
pub const SCALES: &[(f64, &str)] = &[(1.0, "เท่าของจริง"), (1.5, "1.5 เท่า"), (2.0, "2 เท่า"), (3.0, "3 เท่า"), (4.0, "4 เท่า")];

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub layout: Layout,
    /// Times the real size (SCALES).
    pub scale: f64,
    /// Draw the places of a cell that have no dot, faintly.
    pub shadow: bool,
    /// Real braille: dot to dot, cell to cell, line to line, the dot's diameter (mm).
    pub geometry: Geometry,
    /// Size of the print (pt).
    pub print_pt: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options { layout: Layout::Under, scale: 1.0, shadow: true, geometry: crate::paper::DotSize::Standard.geometry(), print_pt: 11.0 }
    }
}

fn esc(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

/// One line of braille as an SVG drawing in mm (`scale` times real size). Cells of 8 dots draw dots 7 and 8.
pub fn line_svg(line: &str, o: &Options) -> String { line_svg_with(line, o, None) }

/// As `line_svg`, with the print of the line written under it, starting under the line's first cell that
/// is not blank (attributes only: no inline style, which a strict content policy refuses).
pub fn line_svg_with(line: &str, o: &Options, print: Option<&str>) -> String {
    let g = o.geometry;
    let k = o.scale.max(0.25);
    let (dot, cell, r) = (g.dot * k, g.cell * k, g.diameter * k / 2.0);
    let cells: Vec<char> = line.trim_end_matches('\u{2800}').chars().collect();
    let eight = cells.iter().any(|&c| (c as u32).wrapping_sub(0x2800) & 0xC0 != 0 && ('\u{2800}'..='\u{28FF}').contains(&c));
    let rows = if eight { 4.0 } else { 3.0 };
    let pad = r * 1.6;
    let braille_h = pad * 2.0 + dot * (rows - 1.0);
    let text_mm = o.print_pt * 0.3528;
    let h = braille_h + if print.is_some() { text_mm * 1.45 } else { 0.0 };
    let w = (cells.len().max(1) as f64) * cell;
    let mut s = String::new();
    const POS: [(f64, f64); 8] = [(0., 0.), (0., 1.), (0., 2.), (1., 0.), (1., 1.), (1., 2.), (0., 3.), (1., 3.)];
    for (i, &c) in cells.iter().enumerate() {
        let n = (c as u32).wrapping_sub(0x2800);
        if n > 0xFF { continue }
        for (d, (x, y)) in POS.iter().enumerate() {
            if d >= 6 && !eight { break }
            let (cx, cy) = (i as f64 * cell + pad + x * dot, pad + y * dot);
            if n & (1 << d) != 0 {
                s.push_str(&format!(r#"<circle cx="{cx:.2}" cy="{cy:.2}" r="{r:.2}"/>"#));
            } else if o.shadow {
                s.push_str(&format!(r##"<circle cx="{cx:.2}" cy="{cy:.2}" r="{:.2}" fill="#b8b8b8"/>"##, (r * 0.3).max(0.15)));
            }
        }
    }
    if let Some(t) = print {
        let lead = cells.iter().take_while(|&&c| c == '\u{2800}').count() as f64 * cell;
        s.push_str(&format!(r##"<text x="{lead:.2}" y="{:.2}" font-size="{text_mm:.2}" fill="#000">{}</text>"##, braille_h + text_mm * 1.05, esc(t)));
    }
    let over = if print.is_some() { r#" overflow="visible""# } else { "" };
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w:.2}mm" height="{h:.2}mm" viewBox="0 0 {w:.2} {h:.2}"{over} aria-hidden="true">{s}</svg>"#)
}

/// Pages as HTML (the body: one `<section class="sim-page">` a page); `print` holds the print of each line
/// for the layouts that show it. Leading blank cells of a line move its print along with it.
pub fn body(title: &str, labels: &[String], pages: &[Vec<String>], print: Option<&[Vec<String>]>, o: &Options) -> String {
    let mut out = String::new();
    for (i, page) in pages.iter().enumerate() {
        let label = match labels.get(i).map(String::as_str) { Some("") => "ปก".to_string(), Some(l) => l.to_string(), None => (i + 1).to_string() };
        out.push_str(&format!("<section class=\"sim-page sim-{}\"><h2>{} · หน้าอักษรเบรลล์ {}</h2>", o.layout.id(), esc(title), esc(&label)));
        for (k, line) in page.iter().enumerate() {
            let text = print.and_then(|p| p.get(i)).and_then(|p| p.get(k)).map(String::as_str).unwrap_or("");
            match o.layout {
                Layout::Braille => out.push_str(&format!("<div class=\"sim-line\">{}</div>", line_svg(line, o))),
                Layout::Under => out.push_str(&format!("<div class=\"sim-line\">{}</div>", line_svg_with(line, o, Some(text)))),
                Layout::Beside => out.push_str(&format!("<div class=\"sim-line sim-row\"><div class=\"sim-cells\">{}</div><div class=\"sim-print\">{}</div></div>", line_svg(line, o), esc(text))),
            }
        }
        out.push_str("</section>");
    }
    out
}

/// The CSS of `body` (screen and paper).
pub const CSS: &str = "\
.sim-page{margin:0 0 8mm}\
.sim-page h2{font-size:10pt;font-weight:600;color:#555;margin:0 0 3mm}\
.sim-line{margin:0 0 1.2mm;break-inside:avoid}\
.sim-line svg{display:block;fill:#000}\
.sim-print{font-size:11pt;line-height:1.25;color:#000;white-space:pre-wrap;min-height:1em}\
.sim-row{display:flex;gap:6mm;align-items:center}\
.sim-cells{flex:0 0 auto}\
.sim-row .sim-print{flex:1 1 auto}\
@media print{.sim-page{page-break-after:always;break-after:page;margin:0}}";

/// A whole HTML document of simulated braille (for a file to print or to keep).
pub fn document(title: &str, labels: &[String], pages: &[Vec<String>], print: Option<&[Vec<String>]>, o: &Options) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"th\"><head><meta charset=\"utf-8\"><title>{} — ซิมเบรลล์</title><style>body{{font-family:\"Leelawadee UI\",\"Noto Sans Thai\",sans-serif;margin:12mm}}{CSS}@page{{margin:12mm}}</style></head><body>{}</body></html>\n",
        esc(title), body(title, labels, pages, print, o))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dots_and_places() {
        let o = Options { shadow: true, ..Default::default() };
        let s = line_svg("⠁", &o);
        // dot 1 drawn, dots 2–6 as faint places
        assert_eq!(s.matches("<circle").count(), 6);
        assert_eq!(s.matches("#b8b8b8").count(), 5);
        let plain = line_svg("⠁⠀", &Options { shadow: false, ..o });
        assert_eq!(plain.matches("<circle").count(), 1);
        // trailing blank cells are not drawn; the width is one cell of 6.2 mm (standard)
        assert!(plain.contains("width=\"6.20mm\""));
        // twice the size
        assert!(line_svg("⠁", &Options { scale: 2.0, shadow: false, ..o }).contains("width=\"12.40mm\""));
        // 8 dots: four rows
        assert_eq!(line_svg("⡀", &Options { shadow: false, ..o }).matches("<circle").count(), 1);
    }
    #[test]
    fn layouts() {
        let pages = vec![vec!["⠀⠀⠁".to_string()]];
        let print = vec![vec!["ก".to_string()]];
        let labels = vec!["1".to_string()];
        let under = body("ชื่อ", &labels, &pages, Some(&print), &Options::default());
        // the print under the line starts under its first cell that is not blank (2 cells of 6.2 mm)
        assert!(under.contains(r#"<text x="12.40""#) && under.contains(">ก<") && !under.contains("style="));
        let alone = body("ชื่อ", &labels, &pages, Some(&print), &Options { layout: Layout::Braille, ..Default::default() });
        assert!(!alone.contains("<text"));
        let beside = body("ชื่อ", &labels, &pages, Some(&print), &Options { layout: Layout::Beside, ..Default::default() });
        assert!(beside.contains("sim-row"));
        assert!(document("a<b", &labels, &pages, None, &Options::default()).contains("a&lt;b"));
        assert_eq!(Layout::parse("beside"), Layout::Beside);
    }
}
