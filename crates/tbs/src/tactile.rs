//! Tactile graphics: a picture made into raised dots the way TactileView prepares an image (black and white,
//! line drawing, line thickness, removing specks, fitting to the page). Two results: braille-cell graphics
//! (any embosser, BRF, inside a document) and a page of dots at the embosser's graphics pitch (high
//! resolution, printed through the Windows driver of an Index embosser). Ported from version 0.3
//! (GrayImage, TactileGraphic, TactilePage); the picture formats come from the `image` crate: PNG, JPEG, BMP,
//! GIF, TIFF, WebP.

/// How the picture becomes raised dots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Lines stay lines; large dark areas become outlines (diagrams, maps).
    Auto,
    /// Only outlines and lines (photos, filled drawings).
    Lines,
    /// Dark areas filled with dots (silhouettes, bar charts).
    Areas,
}

/// How dark areas are filled (in the areas mode): solid, or a texture that reads apart from lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill { Solid, Sparse, Diagonal }

/// Kinds of pictures, each with settings that suit it; any setting can still be changed after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// Line drawings, outlines, diagrams drawn with lines.
    LineArt,
    /// Simple shapes with little detail (silhouettes, icons, clip art): areas with a sparse texture.
    Simple,
    /// Maps and diagrams: lines kept, large areas outlined, lines a little thicker.
    Map,
    /// Bar and pie charts: areas with a diagonal texture.
    Chart,
    /// Photographs: outlines only, small specks removed.
    Photo,
    /// Detailed drawings: everything kept.
    Detailed,
}

pub const PRESETS: &[(Preset, &str, &str)] = &[
    (Preset::LineArt, "ลายเส้น", "ภาพลายเส้น เส้นขอบ แผนภาพที่วาดด้วยเส้น"),
    (Preset::Simple, "ไม่ซับซ้อน", "ภาพที่มีรายละเอียดไม่ซับซ้อน รูปทรง ภาพเงา ไอคอน: พื้นที่เป็นจุดห่าง"),
    (Preset::Map, "แผนที่", "แผนที่และแผนผัง: คงเส้น พื้นที่ใหญ่เป็นเส้นขอบ เส้นหนาขึ้น"),
    (Preset::Chart, "แผนภูมิ", "แผนภูมิแท่งและวงกลม: พื้นที่เป็นลายทแยง"),
    (Preset::Photo, "ภาพถ่าย", "ภาพถ่าย: เฉพาะเส้นขอบ ลบจุดเล็ก ๆ"),
    (Preset::Detailed, "ละเอียด", "ภาพที่มีรายละเอียดมาก: เก็บทุกจุด"),
];

impl Preset {
    pub fn name(self) -> &'static str { PRESETS.iter().find(|p| p.0 == self).unwrap().1 }
    fn parse(s: &str) -> Option<Preset> {
        PRESETS.iter().find(|p| p.1 == s).map(|p| p.0).or(match s {
            "lineart" | "line-art" | "เส้น" => Some(Preset::LineArt), "simple" => Some(Preset::Simple), "map" | "diagram" | "แผนผัง" => Some(Preset::Map),
            "chart" | "graph" | "กราฟ" => Some(Preset::Chart), "photo" => Some(Preset::Photo), "detailed" | "detail" => Some(Preset::Detailed), _ => None })
    }
    /// The settings it gives: mode, fill, thicken, specks.
    fn settings(self) -> (Mode, Fill, usize, usize) {
        match self {
            Preset::LineArt => (Mode::Auto, Fill::Solid, 0, 3),
            Preset::Simple => (Mode::Areas, Fill::Sparse, 0, 6),
            Preset::Map => (Mode::Auto, Fill::Solid, 1, 2),
            Preset::Chart => (Mode::Areas, Fill::Diagonal, 0, 3),
            Preset::Photo => (Mode::Lines, Fill::Solid, 0, 8),
            Preset::Detailed => (Mode::Auto, Fill::Solid, 0, 1),
        }
    }
}

/// Braille on the graphic: its text at a cell (`col`) and line (`row`) from the graphic's top-left corner,
/// both counted from 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Label { pub col: usize, pub row: usize, pub text: String }

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub mode: Mode,
    pub preset: Option<Preset>,
    pub fill: Fill,
    /// Braille labels placed on the graphic.
    pub labels: Vec<Label>,
    /// The description under the graphic (above it by default).
    pub caption_below: bool,
    /// Grey level (1–254) below which a pixel is dark; None: chosen from the picture (Otsu).
    pub threshold: Option<u8>,
    /// Light lines on a dark background.
    pub invert: bool,
    /// Dots added around every line (0–5).
    pub thicken: usize,
    /// Groups of fewer dots than this go (0–50).
    pub min_speck: usize,
    /// Cut away the white border.
    pub crop: bool,
    /// In a document: width in cells (None: the text area), height in lines at most (None: a page).
    pub cells: Option<usize>,
    pub lines: Option<usize>,
    pub center: bool,
    pub new_page: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { mode: Mode::Auto, preset: None, fill: Fill::Solid, labels: vec![], caption_below: false, threshold: None, invert: false, thicken: 0, min_speck: 2, crop: true, cells: None, lines: None, center: false, new_page: false }
    }
}

impl Options {
    /// Leading words of a [[ภาพนูน …]] marker: แบบ=เส้น|พื้นที่|อัตโนมัติ, เข้ม=n, หนา=n, กลับสี, ลบจุด=n,
    /// กว้าง=n, สูง=n, กลาง, หน้าใหม่ (or mode=, threshold=, thicken=, invert, speck=, cells=, lines=, center,
    /// newpage). Returns the options and the description after them.
    pub fn parse(text: &str) -> Result<(Options, String), String> {
        let mut o = Options::default();
        let words = words_of(text);
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let mut i = 0;
        while i < words.len() {
            // ป้าย=คอลัมน์,บรรทัด:ข้อความ (the text in quotes when it has spaces)
            if let Some(l) = words[i].strip_prefix("ป้าย=").or_else(|| words[i].strip_prefix("label=")) {
                let (at, t) = l.split_once(':').ok_or_else(|| format!("[[ภาพนูน …]]: ป้าย={l} ใช้ ป้าย=คอลัมน์,บรรทัด:ข้อความ"))?;
                let (c, r) = at.split_once(',').ok_or_else(|| format!("[[ภาพนูน …]]: ป้าย={l} ใช้ ป้าย=คอลัมน์,บรรทัด:ข้อความ"))?;
                let n = |x: &str| x.trim().parse::<usize>().ok().filter(|v| (1..=200).contains(v)).ok_or_else(|| format!("[[ภาพนูน …]]: ตำแหน่งป้าย {at} ต้องเป็นตัวเลข 1–200"));
                let text = t.trim().trim_matches('"').to_string();
                if !text.is_empty() { o.labels.push(Label { col: n(c)?, row: n(r)?, text }); }
                i += 1;
                continue;
            }
            let (k, v) = match words[i].split_once('=') { Some((k, v)) => (k.to_lowercase(), Some(v.to_lowercase())), None => (words[i].to_lowercase(), None) };
            let num = |v: &Option<String>| v.as_deref().and_then(|x| x.parse::<i64>().ok());
            match (k.as_str(), &v) {
                ("กลับสี" | "invert", None) => o.invert = true,
                ("กลาง" | "center" | "centre", None) => o.center = true,
                ("หน้าใหม่" | "newpage", None) => o.new_page = true,
                ("ชนิด" | "kind" | "preset", Some(m)) => {
                    let p = Preset::parse(m).ok_or_else(|| format!("[[ภาพนูน …]]: ชนิด={m} ใช้ {}", PRESETS.iter().map(|p| p.1).collect::<Vec<_>>().join(", ")))?;
                    (o.mode, o.fill, o.thicken, o.min_speck) = p.settings();
                    o.preset = Some(p);
                }
                ("ลาย" | "fill", Some(m)) => o.fill = match m.as_str() {
                    "ทึบ" | "solid" => Fill::Solid, "ห่าง" | "จุดห่าง" | "sparse" | "dots" => Fill::Sparse, "ทแยง" | "diagonal" => Fill::Diagonal,
                    _ => return Err(format!("[[ภาพนูน …]]: ลาย={m} ใช้ ทึบ, ห่าง หรือ ทแยง")),
                },
                ("คำอธิบาย" | "caption", Some(m)) if m == "ล่าง" || m == "below" || m == "บน" || m == "above" => o.caption_below = m == "ล่าง" || m == "below",
                ("แบบ" | "mode", Some(m)) => o.mode = match m.as_str() {
                    "เส้น" | "ลายเส้น" | "lines" | "line" => Mode::Lines,
                    "พื้นที่" | "ทึบ" | "areas" | "area" => Mode::Areas,
                    "อัตโนมัติ" | "auto" => Mode::Auto,
                    _ => return Err(format!("[[ภาพนูน …]]: แบบ={m} ใช้ เส้น, พื้นที่ หรือ อัตโนมัติ")),
                },
                ("เข้ม" | "threshold", _) if num(&v).is_some() => o.threshold = Some(num(&v).unwrap().clamp(1, 254) as u8),
                ("หนา" | "thicken", _) if num(&v).is_some() => o.thicken = num(&v).unwrap().clamp(0, 5) as usize,
                ("ลบจุด" | "speck", _) if num(&v).is_some() => o.min_speck = num(&v).unwrap().clamp(0, 50) as usize,
                ("กว้าง" | "cells", _) if num(&v).is_some() => o.cells = Some(num(&v).unwrap().clamp(2, 200) as usize),
                ("สูง" | "lines", _) if num(&v).is_some() => o.lines = Some(num(&v).unwrap().clamp(1, 200) as usize),
                _ => break,
            }
            i += 1;
        }
        Ok((o, words[i..].join(" ")))
    }

    /// The options as marker words (defaults left out).
    pub fn words(&self) -> String {
        let mut w = vec![];
        let (mode, fill, thicken, speck) = self.preset.map(|p| p.settings()).unwrap_or((Mode::Auto, Fill::Solid, 0, 2));
        if let Some(p) = self.preset { w.push(format!("ชนิด={}", p.name())); }
        if self.mode != mode { w.push(match self.mode { Mode::Lines => "แบบ=เส้น", Mode::Areas => "แบบ=พื้นที่", Mode::Auto => "แบบ=อัตโนมัติ" }.to_string()); }
        if self.fill != fill { w.push(match self.fill { Fill::Solid => "ลาย=ทึบ", Fill::Sparse => "ลาย=ห่าง", Fill::Diagonal => "ลาย=ทแยง" }.to_string()); }
        if let Some(t) = self.threshold { w.push(format!("เข้ม={t}")); }
        if self.thicken != thicken { w.push(format!("หนา={}", self.thicken)); }
        if self.invert { w.push("กลับสี".into()); }
        if self.min_speck != speck { w.push(format!("ลบจุด={}", self.min_speck)); }
        if self.caption_below { w.push("คำอธิบาย=ล่าง".into()); }
        for l in &self.labels { w.push(format!("ป้าย={},{}:\"{}\"", l.col, l.row, l.text.replace('"', "'").replace("]]", "] ]"))); }
        if let Some(c) = self.cells { w.push(format!("กว้าง={c}")); }
        if let Some(l) = self.lines { w.push(format!("สูง={l}")); }
        if self.center { w.push("กลาง".into()); }
        if self.new_page { w.push("หน้าใหม่".into()); }
        w.join(" ")
    }
}

/// Words of marker options: split at spaces, but a ป้าย= word keeps its quoted text whole.
fn words_of(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut quoted = false;
    for c in text.chars() {
        if c == '"' && (cur.starts_with("ป้าย=") || cur.starts_with("label=")) { quoted = !quoted; cur.push(c); continue; }
        if c.is_whitespace() && !quoted { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } continue; }
        cur.push(c);
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

/// Braille labels (their cells, a line each) written over braille-cell graphic rows, a blank cell kept around
/// each so it reads apart from the graphic; rows added when a label is below them. `width` cells at most.
pub fn place_labels(rows: &mut Vec<String>, labels: &[(usize, usize, Vec<String>)], width: usize) {
    const B: char = '\u{2800}';
    for (col, row, lines) in labels {
        let (c0, r0) = (col.saturating_sub(1), row.saturating_sub(1));
        for (k, line) in lines.iter().enumerate() {
            let r = r0 + k;
            while rows.len() <= r { rows.push(String::new()); }
            let mut cells: Vec<char> = rows[r].chars().collect();
            let text: Vec<char> = line.chars().collect();
            let end = (c0 + text.len()).min(width);
            if cells.len() < end + 1 { cells.resize((end + 1).min(width.max(end)), B); }
            if c0 > 0 && c0 - 1 < cells.len() { cells[c0 - 1] = B; }
            for (i, ch) in text.iter().enumerate() { if c0 + i < width { if c0 + i < cells.len() { cells[c0 + i] = *ch; } else { cells.push(*ch); } } }
            if end < cells.len() { cells[end] = B; }
            rows[r] = cells.into_iter().collect::<String>().trim_end_matches(B).to_string();
        }
    }
}

/// An 8-bit grey picture: 0 black, 255 white; transparent pixels count as white paper.
#[derive(Clone, Debug)]
pub struct Gray { pub width: usize, pub height: usize, pub pixels: Vec<u8> }

impl Gray {
    pub fn new(width: usize, height: usize) -> Gray { Gray { width, height, pixels: vec![255; width * height] } }
    pub fn at(&self, x: usize, y: usize) -> u8 { self.pixels[y * self.width + x] }

    /// Reads a picture: PNG, JPEG, BMP, GIF, TIFF or WebP.
    pub fn decode(bytes: &[u8]) -> Result<Gray, String> {
        let img = image::load_from_memory(bytes).map_err(|e| crate::trf!("อ่านภาพไม่ได้: {e}", "Could not read the picture: {e}"))?.to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        if w == 0 || h == 0 || w * h > 64_000_000 { return Err(crate::tr!("ขนาดภาพไม่ถูกต้อง", "The picture size is not valid").into()); }
        let pixels = img.pixels().map(|p| {
            let [r, g, b, a] = p.0;
            let luma = ((r as u32 * 299 + g as u32 * 587 + b as u32 * 114 + 500) / 1000) as u32;
            ((luma * a as u32 + 255 * (255 - a as u32) + 127) / 255) as u8
        }).collect();
        Ok(Gray { width: w, height: h, pixels })
    }

    pub fn load(path: &std::path::Path) -> Result<Gray, String> {
        Gray::decode(&std::fs::read(path).map_err(|e| crate::tr!("เปิด {} ไม่ได้: {}", "Could not open {}: {}", path.display(), e))?)
    }

    /// The picture as an 8-bit grey PNG.
    pub fn png(&self) -> Vec<u8> {
        let mut out = std::io::Cursor::new(vec![]);
        let img = image::GrayImage::from_raw(self.width as u32, self.height as u32, self.pixels.clone()).unwrap();
        img.write_to(&mut out, image::ImageFormat::Png).ok();
        out.into_inner()
    }
}

/// A grid of raised and flat dots.
#[derive(Clone, Debug, PartialEq)]
pub struct Dots { pub width: usize, pub height: usize, d: Vec<bool> }

impl Dots {
    pub fn new(w: usize, h: usize) -> Dots { let (w, h) = (w.max(1), h.max(1)); Dots { width: w, height: h, d: vec![false; w * h] } }
    pub fn get(&self, x: isize, y: isize) -> bool { x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height && self.d[y as usize * self.width + x as usize] }
    pub fn set(&mut self, x: isize, y: isize, v: bool) { if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height { self.d[y as usize * self.width + x as usize] = v; } }
    pub fn count(&self) -> usize { self.d.iter().filter(|b| **b).count() }
    pub fn coverage(&self) -> f64 { self.count() as f64 / self.d.len() as f64 }

    /// A preview picture: each dot a black square in a `scale` × `scale` box.
    pub fn preview(&self, scale: usize) -> Gray {
        let scale = scale.max(1);
        let mut g = Gray::new(self.width * scale, self.height * scale);
        let (a, b) = if scale >= 4 { (scale / 4, scale - scale / 4) } else { (0, scale) };
        for y in 0..self.height { for x in 0..self.width {
            if self.get(x as isize, y as isize) {
                for dy in a..b { for dx in a..b { g.pixels[(y * scale + dy) * g.width + x * scale + dx] = 0; } }
            }
        } }
        g
    }

    /// Plain description for a reader who cannot see the preview.
    pub fn describe(&self, pitch_mm: f64) -> String {
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        let mut any = false;
        for y in 0..self.height { for x in 0..self.width { if self.get(x as isize, y as isize) { any = true; x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } } }
        if !any { return crate::tr!("ไม่มีจุดนูนเลย: ลองลดความเข้ม (threshold) หรือเปลี่ยนเป็นแบบพื้นที่", "No raised dots at all: lower the darkness threshold or use Areas").into(); }
        let size = if pitch_mm > 0.0 {
            crate::tr!("กว้าง {:.1} ซม. สูง {:.1} ซม.", "{:.1} cm wide, {:.1} cm high", (x1 - x0 + 1) as f64 * pitch_mm / 10.0, (y1 - y0 + 1) as f64 * pitch_mm / 10.0)
        } else { crate::tr!("กว้าง {} จุด สูง {} จุด", "{} dots wide, {} dots high", x1 - x0 + 1, y1 - y0 + 1) };
        let pct = self.coverage() * 100.0;
        let density = if pct > 45.0 { crate::tr!(" (จุดแน่นมาก อาจคลำยาก ลองแบบลายเส้น)", " (very dense, may be hard to feel: try line drawing)") } else if pct < 1.0 { crate::tr!(" (จุดน้อยมาก ลองเพิ่มความเข้มหรือความหนาเส้น)", " (very few dots: raise the darkness or thicken lines)") } else { "" };
        crate::tr!("{} จุดนูน {} จุด {:.1}% ของพื้นที่{}", "{}, {} raised dots, {:.1}% of the area{}", size, self.count(), pct, density)
    }
}

/// Otsu's threshold, kept between 40 and 220 so a nearly white or black page still works.
pub fn otsu(img: &Gray) -> u8 {
    let mut hist = [0u64; 256];
    for &p in &img.pixels { hist[p as usize] += 1; }
    let total = img.pixels.len() as u64;
    let sum_all: u64 = (0..256).map(|i| i as u64 * hist[i]).sum();
    let (mut wb, mut sb) = (0u64, 0u64);
    let mut best = -1.0;
    let mut t = 128usize;
    for i in 0..256 {
        wb += hist[i];
        if wb == 0 { continue; }
        let wf = total - wb;
        if wf == 0 { break; }
        sb += i as u64 * hist[i];
        let mb = sb as f64 / wb as f64;
        let mf = (sum_all - sb) as f64 / wf as f64;
        let between = wb as f64 * wf as f64 * (mb - mf) * (mb - mf);
        if between > best { best = between; t = i + 1; }
    }
    t.clamp(40, 220) as u8
}

/// Dark (true) and light pixels after threshold and inversion.
pub fn binarize(img: &Gray, o: &Options) -> (Vec<bool>, u8) {
    let t = o.threshold.unwrap_or_else(|| otsu(img));
    (img.pixels.iter().map(|&p| (p < t) ^ o.invert).collect(), t)
}

/// The dots for a grid of `w` × `h` dots, each `dot_w` × `dot_h` mm, keeping the picture's proportions on
/// paper (centred across).
pub fn to_dots(img: &Gray, o: &Options, w: usize, h: usize, dot_w: f64, dot_h: f64) -> Dots {
    let (dark, _) = binarize(img, o);
    let (iw0, ih0) = (img.width, img.height);
    let at = |x: usize, y: usize| dark[y * iw0 + x];
    let (mut x0, mut y0, mut x1, mut y1) = (0, 0, iw0 - 1, ih0 - 1);
    if o.crop {
        let (mut a, mut b, mut c, mut d) = (usize::MAX, usize::MAX, 0usize, 0usize);
        let mut any = false;
        for y in 0..ih0 { for x in 0..iw0 { if at(x, y) { any = true; a = a.min(x); b = b.min(y); c = c.max(x); d = d.max(y); } } }
        if !any { return Dots::new(w, h); }
        (x0, y0, x1, y1) = (a, b, c, d);
    }
    let (iw, ih) = (x1 - x0 + 1, y1 - y0 + 1);
    let scale = (w as f64 * dot_w / iw as f64).min(h as f64 * dot_h / ih as f64);
    let gw = ((iw as f64 * scale / dot_w).round() as usize).clamp(1, w.max(1));
    let gh = ((ih as f64 * scale / dot_h).round() as usize).clamp(1, h.max(1));
    let lines = o.mode == Mode::Lines;
    let auto = o.mode == Mode::Auto;
    let px_per_dot = (iw as f64 / gw as f64).max(ih as f64 / gh as f64);
    let src: Vec<bool> = if lines || auto {
        let r = ((px_per_dot * if lines { 0.6 } else { 1.2 }).round() as i64).max(1);
        outline(&dark, iw0, x0, y0, x1, y1, r)
    } else { dark.clone() };
    let mut g = Dots::new(gw, gh);
    for gy in 0..gh {
        for gx in 0..gw {
            let ax = x0 + gx * iw / gw;
            let bx = (x0 + (gx + 1) * iw / gw).max(ax + 1);
            let ay = y0 + gy * ih / gh;
            let by = (y0 + (gy + 1) * ih / gh).max(ay + 1);
            let (mut n, mut on) = (0usize, 0usize);
            for y in ay..by.min(y1 + 1) { for x in ax..bx.min(x1 + 1) { n += 1; if src[y * iw0 + x] { on += 1; } } }
            // a line thinner than a dot still raises the dots it crosses
            let v = n > 0 && ((if lines || auto { on * 6 >= n } else { on * 2 >= n }) || (on > 0 && on * 3 >= (bx - ax).min(by - ay)));
            g.set(gx as isize, gy as isize, v);
        }
    }
    for _ in 0..o.thicken { g = dilate(&g); }
    if o.min_speck > 1 { remove_specks(&mut g, o.min_speck); }
    if o.mode == Mode::Areas && o.fill != Fill::Solid { g = textured(&g, o.fill); }
    if gw == w && gh == h { return g; }
    let mut full = Dots::new(w, h);
    let ox = (w - gw) / 2;
    for y in 0..gh { for x in 0..gw { full.set((x + ox) as isize, y as isize, g.get(x as isize, y as isize)); } }
    full
}

/// Keeps the edge band (width `r`) of dark areas; thin parts (lines) stay whole. Chessboard distance to the
/// nearest light pixel, two passes.
fn outline(b: &[bool], w: usize, x0: usize, y0: usize, x1: usize, y1: usize, r: i64) -> Vec<bool> {
    const INF: i64 = 1 << 20;
    let mut dist = vec![0i64; b.len()];
    let idx = |x: usize, y: usize| y * w + x;
    for y in y0..=y1 {
        for x in x0..=x1 {
            if !b[idx(x, y)] { dist[idx(x, y)] = 0; continue; }
            let mut d = INF;
            d = if x > x0 { d.min(dist[idx(x - 1, y)] + 1) } else { 1 };
            d = if y > y0 { d.min(dist[idx(x, y - 1)] + 1) } else { 1 };
            if x > x0 && y > y0 { d = d.min(dist[idx(x - 1, y - 1)] + 1); }
            if x < x1 && y > y0 { d = d.min(dist[idx(x + 1, y - 1)] + 1); }
            dist[idx(x, y)] = d;
        }
    }
    for y in (y0..=y1).rev() {
        for x in (x0..=x1).rev() {
            if dist[idx(x, y)] == 0 { continue; }
            let mut d = dist[idx(x, y)];
            d = if x < x1 { d.min(dist[idx(x + 1, y)] + 1) } else { 1 };
            d = if y < y1 { d.min(dist[idx(x, y + 1)] + 1) } else { 1 };
            if x < x1 && y < y1 { d = d.min(dist[idx(x + 1, y + 1)] + 1); }
            if x > x0 && y < y1 { d = d.min(dist[idx(x - 1, y + 1)] + 1); }
            dist[idx(x, y)] = d;
        }
    }
    let mut o = vec![false; b.len()];
    for y in y0..=y1 { for x in x0..=x1 { let d = dist[idx(x, y)]; o[idx(x, y)] = d > 0 && d <= r; } }
    o
}

/// Areas filled with a texture: their edge kept, the inside sparse dots or diagonal lines.
fn textured(g: &Dots, fill: Fill) -> Dots {
    let mut o = Dots::new(g.width, g.height);
    for y in 0..g.height as isize { for x in 0..g.width as isize {
        if !g.get(x, y) { continue }
        let inside = g.get(x - 1, y) && g.get(x + 1, y) && g.get(x, y - 1) && g.get(x, y + 1);
        let keep = !inside || match fill { Fill::Solid => true, Fill::Sparse => x % 2 == 0 && y % 2 == 0, Fill::Diagonal => (x + y) % 3 == 0 };
        o.set(x, y, keep);
    } }
    o
}

fn dilate(g: &Dots) -> Dots {
    let mut o = Dots::new(g.width, g.height);
    for y in 0..g.height as isize { for x in 0..g.width as isize {
        o.set(x, y, g.get(x, y) || g.get(x - 1, y) || g.get(x + 1, y) || g.get(x, y - 1) || g.get(x, y + 1));
    } }
    o
}

fn remove_specks(g: &mut Dots, min: usize) {
    let mut seen = vec![false; g.width * g.height];
    for y in 0..g.height { for x in 0..g.width {
        if !g.get(x as isize, y as isize) || seen[y * g.width + x] { continue; }
        let mut group = vec![];
        let mut stack = vec![(x as isize, y as isize)];
        seen[y * g.width + x] = true;
        while let Some((cx, cy)) = stack.pop() {
            group.push((cx, cy));
            for dy in -1..=1 { for dx in -1..=1 {
                let (nx, ny) = (cx + dx, cy + dy);
                if g.get(nx, ny) && !seen[ny as usize * g.width + nx as usize] { seen[ny as usize * g.width + nx as usize] = true; stack.push((nx, ny)); }
            } }
        }
        if group.len() < min { for (gx, gy) in group { g.set(gx, gy, false); } }
    } }
}

/// A braille-cell graphic: `cells` × `lines` cells of 2 × 3 dots (2 × 4 with `eight_dot`), proportions of the
/// standard cell (6.2 mm × 10 mm); trailing blank lines dropped; one string of cells per line.
pub fn to_cells(img: &Gray, o: &Options, cells: usize, lines: usize, eight_dot: bool) -> Vec<String> {
    let rows = if eight_dot { 4 } else { 3 };
    let g = to_dots(img, o, cells * 2, lines * rows, 3.1, 10.0 / rows as f64);
    let mut out: Vec<String> = (0..lines).map(|l| {
        let s: String = (0..cells).map(|c| {
            let (x, y) = ((c * 2) as isize, (l * rows) as isize);
            let mut b = 0u32;
            if g.get(x, y) { b |= 0x01; }
            if g.get(x, y + 1) { b |= 0x02; }
            if g.get(x, y + 2) { b |= 0x04; }
            if g.get(x + 1, y) { b |= 0x08; }
            if g.get(x + 1, y + 1) { b |= 0x10; }
            if g.get(x + 1, y + 2) { b |= 0x20; }
            if eight_dot && g.get(x, y + 3) { b |= 0x40; }
            if eight_dot && g.get(x + 1, y + 3) { b |= 0x80; }
            char::from_u32(0x2800 + b).unwrap()
        }).collect();
        s.trim_end_matches('\u{2800}').to_string()
    }).collect();
    while out.last().map_or(false, |l| l.is_empty()) { out.pop(); }
    out
}

/// A dot on the page, in millimetres from the top-left corner of the paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageDot { pub x: f64, pub y: f64, pub braille: bool }

/// A high-resolution tactile page for an embosser driven through its Windows driver: graphic dots at the
/// graphics pitch, braille labels at standard braille spacing (dots 2.5 mm, cells 6.2 mm, lines 10 mm).
#[derive(Clone, Debug)]
pub struct Page {
    pub width_mm: f64, pub height_mm: f64, pub margin_mm: f64, pub pitch_mm: f64, pub dots: Vec<PageDot>,
    /// The size of the braille on the page.
    pub braille: crate::paper::Geometry,
    /// The grey of graphic dots (0 black: the highest dots on embossers that emboss shades as heights).
    pub shade: u8,
}

pub const DOT_MM: f64 = 2.5;

impl Page {
    pub fn new(width_mm: f64, height_mm: f64, pitch_mm: f64) -> Page { Page { width_mm, height_mm, margin_mm: 12.7, pitch_mm, dots: vec![], braille: Default::default(), shade: 0 } }
    pub fn area_width(&self) -> f64 { self.width_mm - 2.0 * self.margin_mm }

    /// Braille cells as dots, the first cell's top-left at (x, y) mm; returns the next line's y.
    pub fn add_braille(&mut self, cells: &str, x: f64, y: f64) -> f64 {
        let g = self.braille;
        let (mut cx, mut cy) = (x, y);
        for ch in cells.chars() {
            if ch == '\n' { cx = x; cy += g.line; continue; }
            if !('\u{2800}'..='\u{28ff}').contains(&ch) { cx += g.cell; continue; }
            let b = ch as u32 - 0x2800;
            if cx + g.dot > self.width_mm - self.margin_mm + 0.01 { cx = x; cy += g.line; }
            for (bit, col, row) in [(0x01, 0, 0), (0x02, 0, 1), (0x04, 0, 2), (0x08, 1, 0), (0x10, 1, 1), (0x20, 1, 2), (0x40, 0, 3), (0x80, 1, 3)] {
                if b & bit != 0 { self.dots.push(PageDot { x: cx + col as f64 * g.dot, y: cy + row as f64 * g.dot, braille: true }); }
            }
            cx += g.cell;
        }
        cy + g.line
    }

    pub fn add_grid(&mut self, g: &Dots, x: f64, y: f64) {
        for gy in 0..g.height { for gx in 0..g.width {
            if g.get(gx as isize, gy as isize) { self.dots.push(PageDot { x: x + gx as f64 * self.pitch_mm, y: y + gy as f64 * self.pitch_mm, braille: false }); }
        } }
    }

    /// Graphic dots that fit across and down below `top` mm.
    pub fn grid_size(&self, top: f64) -> (usize, usize) {
        ((self.area_width() / self.pitch_mm).floor() as usize + 1, ((self.height_mm - self.margin_mm - top) / self.pitch_mm).floor().max(0.0) as usize + 1)
    }

    /// A picture on a page: its braille caption, then the picture filling the rest of the page.
    pub fn picture(img: &Gray, o: &Options, caption_cells: &str, width_mm: f64, height_mm: f64, pitch_mm: f64) -> Page {
        Page::picture_with(img, o, caption_cells, &[], Default::default(), width_mm, height_mm, pitch_mm)
    }

    /// As `picture`, with braille labels (cells) at cell and line positions on the graphic (from 1, at the
    /// size of braille `braille`), the graphic's dots cleared around them, and the caption below the graphic
    /// when the options say so.
    #[allow(clippy::too_many_arguments)]
    pub fn picture_with(img: &Gray, o: &Options, caption_cells: &str, labels: &[(usize, usize, String)], braille: crate::paper::Geometry, width_mm: f64, height_mm: f64, pitch_mm: f64) -> Page {
        let mut p = Page::new(width_mm, height_mm, pitch_mm);
        p.braille = braille;
        let m = p.margin_mm;
        let cap_lines = if caption_cells.is_empty() { 0 } else { caption_cells.lines().count().max(1) };
        let below = o.caption_below && cap_lines > 0;
        let top = if caption_cells.is_empty() || below { m } else { p.add_braille(caption_cells, m, m) + 2.0 };
        let (w, mut h) = p.grid_size(top);
        if below { h = h.saturating_sub(((cap_lines as f64 * braille.line + 2.0) / pitch_mm).ceil() as usize).max(1); }
        let g = to_dots(img, o, w, h, pitch_mm, pitch_mm);
        p.add_grid(&g, m, top);
        for (col, row, cells) in labels {
            let x = m + (col.saturating_sub(1)) as f64 * braille.cell;
            let y = top + (row.saturating_sub(1)) as f64 * braille.line;
            let n = cells.chars().count() as f64;
            // a cell's room around the label kept free of graphic dots
            let (x0, x1, y0, y1) = (x - braille.cell * 0.6, x + n * braille.cell + braille.cell * 0.3, y - braille.dot, y + braille.line);
            p.dots.retain(|d| d.braille || d.x < x0 || d.x > x1 || d.y < y0 || d.y > y1);
            p.add_braille(cells, x, y);
        }
        if below {
            let y = top + (h.saturating_sub(1)) as f64 * pitch_mm + 2.0 + braille.dot;
            p.add_braille(caption_cells, m, y);
        }
        p
    }

    /// A test page: frame, horizontal, dotted, vertical and slanted lines, a circle, a filled square and a
    /// 5 cm scale with a tick every centimetre, under a braille title: to check the driver settings first.
    pub fn test(title_cells: &str, width_mm: f64, height_mm: f64, pitch_mm: f64) -> Page {
        let mut p = Page::new(width_mm, height_mm, pitch_mm);
        let top = p.add_braille(title_cells, p.margin_mm, p.margin_mm) + 2.0;
        let (w, h) = p.grid_size(top);
        let (wi, hi) = (w as isize, h as isize);
        let mut g = Dots::new(w, h);
        let line = |g: &mut Dots, ax: f64, ay: f64, bx: f64, by: f64, step: usize| {
            let n = (bx - ax).abs().max((by - ay).abs()) as usize;
            let mut i = 0;
            while i <= n {
                let t = i as f64 / n.max(1) as f64;
                g.set((ax + (bx - ax) * t).round() as isize, (ay + (by - ay) * t).round() as isize, true);
                i += step;
            }
        };
        let (wf, hf) = ((wi - 1) as f64, (hi - 1) as f64);
        line(&mut g, 0.0, 0.0, wf, 0.0, 1); line(&mut g, 0.0, hf, wf, hf, 1); line(&mut g, 0.0, 0.0, 0.0, hf, 1); line(&mut g, wf, 0.0, wf, hf, 1);
        let q = wi / 4;
        line(&mut g, 3.0, 4.0, (wi - 4) as f64, 4.0, 1);
        line(&mut g, 3.0, 7.0, (wi - 4) as f64, 7.0, 2);
        line(&mut g, 3.0, 10.0, 3.0, (hi / 2) as f64, 1);
        line(&mut g, 6.0, 10.0, (q * 2) as f64, (hi / 2) as f64, 1);
        let (cx, cy, r) = ((q * 3) as f64, (hi / 4 + 5) as f64, ((q - 2).min(hi / 6)) as f64);
        let mut a = 0;
        while a < 360 { let t = a as f64 * std::f64::consts::PI / 180.0; g.set((cx + r * t.cos()).round() as isize, (cy + r * t.sin()).round() as isize, true); a += 2; }
        let s = (r as isize).max(4);
        for y in hi / 2 + 4..(hi / 2 + 4 + s).min(hi - 2) { for x in 4..4 + s { g.set(x, y, true); } }
        let per_cm = (10.0 / pitch_mm).round() as isize;
        let sy = hi - 4;
        line(&mut g, (q * 2) as f64, sy as f64, ((wi - 4).min(q * 2 + per_cm * 5)) as f64, sy as f64, 1);
        for k in 0..=5 { let x = q * 2 + k * per_cm; if x < wi - 3 { line(&mut g, x as f64, (sy - 2) as f64, x as f64, sy as f64, 1); } }
        let m = p.margin_mm;
        p.add_grid(&g, m, top);
        p
    }
}

/// A [[ภาพนูน ไฟล์ ตัวเลือก คำอธิบาย]] marker's arguments: the picture's path (in quotes if it has spaces,
/// relative to `base`), the options and the description.
pub fn parse_marker(args: &str, base: Option<&std::path::Path>) -> Result<(std::path::PathBuf, Options, String), String> {
    let a = args.trim();
    let (path, rest) = if let Some(r) = a.strip_prefix('"') {
        let end = r.find('"').ok_or("[[ภาพนูน …]]: ไม่มีเครื่องหมายคำพูดปิดชื่อไฟล์")?;
        (r[..end].to_string(), &r[end + 1..])
    } else {
        match a.find(char::is_whitespace) { Some(k) => (a[..k].to_string(), &a[k..]), None => (a.to_string(), "") }
    };
    let mut p = std::path::PathBuf::from(&path);
    if p.is_relative() { if let Some(b) = base { p = b.join(p); } }
    let (o, description) = Options::parse(rest)?;
    Ok((p, o, description))
}

/// The graphic of a marker for the page layout: its caption (the description in braille, `caption` wraps it)
/// and its rows, `width` cells wide (or the marker's width), at most `lines` lines (or the marker's height).
pub fn marker_graphic(args: &str, width: usize, lines: usize, base: Option<&std::path::Path>, caption: &dyn Fn(&str, usize) -> Vec<String>) -> Result<(Vec<String>, Vec<String>, bool, bool), String> {
    let (path, o, description) = parse_marker(args, base)?;
    let img = Gray::load(&path)?;
    let cells = o.cells.unwrap_or(width).min(width).max(2);
    let cap = if description.trim().is_empty() { vec![] } else { caption(description.trim(), width) };
    let h = o.lines.unwrap_or(lines.saturating_sub(cap.len() + 1).max(1));
    let mut rows = to_cells(&img, &o, cells, h, false);
    if rows.is_empty() { return Err(crate::tr!("{}: ไม่มีจุดนูนเลย ลองลดความเข้มหรือเปลี่ยนแบบ", "{}: no raised dots at all; lower the darkness or change the mode", path.display())); }
    let labels: Vec<(usize, usize, Vec<String>)> = o.labels.iter().filter(|l| l.col <= cells)
        .map(|l| (l.col, l.row, caption(&l.text, cells + 1 - l.col))).collect();
    place_labels(&mut rows, &labels, cells);
    if o.caption_below && !cap.is_empty() {
        rows.push(String::new());
        rows.extend(cap);
        return Ok((vec![], rows, o.center, o.new_page));
    }
    Ok((cap, rows, o.center, o.new_page))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A black square with a one-pixel line below it, on white.
    fn picture() -> Gray {
        let mut g = Gray::new(60, 60);
        for y in 5..35 { for x in 10..50 { g.pixels[y * 60 + x] = 0; } }
        for x in 5..55 { g.pixels[50 * 60 + x] = 0; }
        g
    }
    #[test]
    fn options_round_trip() {
        let (o, d) = Options::parse("แบบ=เส้น เข้ม=100 หนา=1 กลับสี กว้าง=20 กลาง แผนที่ประเทศไทย").unwrap();
        assert_eq!((o.mode, o.threshold, o.thicken, o.invert, o.cells, o.center), (Mode::Lines, Some(100), 1, true, Some(20), true));
        assert_eq!(d, "แผนที่ประเทศไทย");
        assert_eq!(Options::parse(&o.words()).unwrap().0, o);
        assert!(Options::parse("แบบ=อื่น ก").is_err());
    }
    #[test]
    fn presets_labels_and_fills() {
        let (o, d) = Options::parse("ชนิด=ไม่ซับซ้อน หนา=1 ป้าย=3,2:\"แม่น้ำ ปิง\" ป้าย=10,1:ก คำอธิบาย=ล่าง แผนที่").unwrap();
        assert_eq!((o.preset, o.mode, o.fill, o.thicken, o.min_speck, o.caption_below), (Some(Preset::Simple), Mode::Areas, Fill::Sparse, 1, 6, true));
        assert_eq!(o.labels, vec![Label { col: 3, row: 2, text: "แม่น้ำ ปิง".into() }, Label { col: 10, row: 1, text: "ก".into() }]);
        assert_eq!(d, "แผนที่");
        assert_eq!(o.words(), "ชนิด=ไม่ซับซ้อน หนา=1 คำอธิบาย=ล่าง ป้าย=3,2:\"แม่น้ำ ปิง\" ป้าย=10,1:\"ก\"");
        assert_eq!(Options::parse(&o.words()).unwrap().0, o);
        assert!(Options::parse("ชนิด=อื่น").is_err() && Options::parse("ป้าย=ก:ข").is_err() && Options::parse("ลาย=x").is_err());
        for (p, name, _) in PRESETS { assert_eq!(Options::parse(&format!("ชนิด={name}")).unwrap().0.preset, Some(*p)); }
        // a sparse texture keeps the edge and fewer dots inside
        let img = picture();
        let solid = to_dots(&img, &Options { mode: Mode::Areas, ..Default::default() }, 40, 40, 1.0, 1.0);
        let sparse = to_dots(&img, &Options { mode: Mode::Areas, fill: Fill::Sparse, ..Default::default() }, 40, 40, 1.0, 1.0);
        assert!(sparse.count() * 2 < solid.count() && sparse.count() > 0);
        // labels over the graphic, a blank cell around, rows added below
        let mut rows = vec!["⠿⠿⠿⠿⠿⠿".to_string(), "⠿⠿⠿⠿⠿⠿".to_string()];
        place_labels(&mut rows, &[(3, 2, vec!["⠁⠃".into()]), (1, 4, vec!["⠉".into()])], 6);
        assert_eq!(rows, vec!["⠿⠿⠿⠿⠿⠿", "⠿⠀⠁⠃⠀⠿", "", "⠉"]);
        let mut rows = vec!["⠿⠿⠿".to_string()];
        place_labels(&mut rows, &[(2, 1, vec!["⠁⠃⠉⠙".into()])], 3);
        assert_eq!(rows, vec!["⠀⠁⠃"]);
    }
    #[test]
    fn areas_fill_and_lines_outline() {
        let img = picture();
        assert!((40..=220).contains(&otsu(&img)));
        let filled = to_dots(&img, &Options { mode: Mode::Areas, ..Default::default() }, 30, 30, 1.0, 1.0);
        let outlined = to_dots(&img, &Options { mode: Mode::Lines, ..Default::default() }, 30, 30, 1.0, 1.0);
        // the square's inside is raised in Areas, flat in Lines; the thin line is there in both
        assert!(filled.count() > outlined.count());
        let mid = |g: &Dots| g.get(15, 8);
        assert!(mid(&filled) && !mid(&outlined));
        // cropped to 50 × 46 pixels, fitted to 30 × 28 dots: the line (pixel row 50) is on dot row 27
        assert!((0..30).any(|x| outlined.get(x, 27)));
    }
    #[test]
    fn braille_cells_and_specks() {
        let img = picture();
        let rows = to_cells(&img, &Options { mode: Mode::Areas, ..Default::default() }, 10, 6, false);
        assert!(!rows.is_empty() && rows.iter().all(|r| r.chars().count() <= 10));
        assert!(rows.iter().any(|r| r.contains('\u{283f}')), "full cells inside the square: {rows:?}");
        let mut g = Dots::new(10, 10);
        g.set(1, 1, true);
        g.set(5, 5, true); g.set(5, 6, true); g.set(6, 6, true);
        remove_specks(&mut g, 2);
        assert!(!g.get(1, 1) && g.get(5, 5));
        assert!(dilate(&g).count() > g.count());
    }
    #[test]
    fn pages_of_dots() {
        let p = Page::test("\u{2801}\u{2803}", 210.0, 297.0, 2.0);
        assert!(p.dots.iter().filter(|d| d.braille).count() == 3);
        assert!(p.dots.iter().all(|d| d.x >= 12.0 && d.x <= 210.0 - 12.0 && d.y >= 12.0 && d.y <= 297.0 - 12.0));
        // the 5 cm scale: ticks 10 mm apart
        let pic = Page::picture(&picture(), &Options::default(), "\u{2801}", 210.0, 297.0, 2.0);
        // labels clear the graphic around them; jumbo braille is wider apart; the caption can go below
        let o = Options { caption_below: true, ..Default::default() };
        let jumbo = crate::paper::DotSize::Jumbo.geometry();
        let lp = Page::picture_with(&picture(), &o, "\u{2801}", &[(3, 2, "\u{2803}".into())], jumbo, 210.0, 297.0, 2.0);
        let b: Vec<&PageDot> = lp.dots.iter().filter(|d| d.braille).collect();
        assert_eq!(b.len(), 3);
        let label = b.iter().find(|d| (d.x - (12.7 + 2.0 * jumbo.cell)).abs() < 1e-9).expect("label at column 3");
        assert!(lp.dots.iter().all(|d| d.braille || (d.x - label.x).abs() > jumbo.cell * 0.5 || (d.y - label.y).abs() > jumbo.dot * 0.9));
        let cap = b.iter().find(|d| (d.x - 12.7).abs() < 1e-9).unwrap();
        assert!(cap.y > lp.dots.iter().filter(|d| !d.braille).map(|d| d.y).fold(0.0, f64::max), "caption below the graphic");
        assert!(pic.dots.iter().any(|d| !d.braille));
        assert!(Gray::decode(&picture().png()).is_ok());
    }
}
