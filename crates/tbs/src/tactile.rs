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

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub mode: Mode,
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
        Options { mode: Mode::Auto, threshold: None, invert: false, thicken: 0, min_speck: 2, crop: true, cells: None, lines: None, center: false, new_page: false }
    }
}

impl Options {
    /// Leading words of a [[ภาพนูน …]] marker: แบบ=เส้น|พื้นที่|อัตโนมัติ, เข้ม=n, หนา=n, กลับสี, ลบจุด=n,
    /// กว้าง=n, สูง=n, กลาง, หน้าใหม่ (or mode=, threshold=, thicken=, invert, speck=, cells=, lines=, center,
    /// newpage). Returns the options and the description after them.
    pub fn parse(text: &str) -> Result<(Options, String), String> {
        let mut o = Options::default();
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut i = 0;
        while i < words.len() {
            let (k, v) = match words[i].split_once('=') { Some((k, v)) => (k.to_lowercase(), Some(v.to_lowercase())), None => (words[i].to_lowercase(), None) };
            let num = |v: &Option<String>| v.as_deref().and_then(|x| x.parse::<i64>().ok());
            match (k.as_str(), &v) {
                ("กลับสี" | "invert", None) => o.invert = true,
                ("กลาง" | "center" | "centre", None) => o.center = true,
                ("หน้าใหม่" | "newpage", None) => o.new_page = true,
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
        match self.mode { Mode::Lines => w.push("แบบ=เส้น".to_string()), Mode::Areas => w.push("แบบ=พื้นที่".into()), Mode::Auto => {} }
        if let Some(t) = self.threshold { w.push(format!("เข้ม={t}")); }
        if self.thicken > 0 { w.push(format!("หนา={}", self.thicken)); }
        if self.invert { w.push("กลับสี".into()); }
        if self.min_speck != 2 { w.push(format!("ลบจุด={}", self.min_speck)); }
        if let Some(c) = self.cells { w.push(format!("กว้าง={c}")); }
        if let Some(l) = self.lines { w.push(format!("สูง={l}")); }
        if self.center { w.push("กลาง".into()); }
        if self.new_page { w.push("หน้าใหม่".into()); }
        w.join(" ")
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
        let img = image::load_from_memory(bytes).map_err(|e| format!("อ่านภาพไม่ได้: {e}"))?.to_rgba8();
        let (w, h) = (img.width() as usize, img.height() as usize);
        if w == 0 || h == 0 || w * h > 64_000_000 { return Err("ขนาดภาพไม่ถูกต้อง".into()); }
        let pixels = img.pixels().map(|p| {
            let [r, g, b, a] = p.0;
            let luma = ((r as u32 * 299 + g as u32 * 587 + b as u32 * 114 + 500) / 1000) as u32;
            ((luma * a as u32 + 255 * (255 - a as u32) + 127) / 255) as u8
        }).collect();
        Ok(Gray { width: w, height: h, pixels })
    }

    pub fn load(path: &std::path::Path) -> Result<Gray, String> {
        Gray::decode(&std::fs::read(path).map_err(|e| format!("เปิด {} ไม่ได้: {e}", path.display()))?)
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
        if !any { return "ไม่มีจุดนูนเลย: ลองลดความเข้ม (threshold) หรือเปลี่ยนเป็นแบบพื้นที่".into(); }
        let size = if pitch_mm > 0.0 {
            format!("กว้าง {:.1} ซม. สูง {:.1} ซม.", (x1 - x0 + 1) as f64 * pitch_mm / 10.0, (y1 - y0 + 1) as f64 * pitch_mm / 10.0)
        } else { format!("กว้าง {} จุด สูง {} จุด", x1 - x0 + 1, y1 - y0 + 1) };
        let pct = self.coverage() * 100.0;
        let density = if pct > 45.0 { " (จุดแน่นมาก อาจคลำยาก ลองแบบลายเส้น)" } else if pct < 1.0 { " (จุดน้อยมาก ลองเพิ่มความเข้มหรือความหนาเส้น)" } else { "" };
        format!("{size} จุดนูน {} จุด {:.1}% ของพื้นที่{density}", self.count(), pct)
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
pub struct Page { pub width_mm: f64, pub height_mm: f64, pub margin_mm: f64, pub pitch_mm: f64, pub dots: Vec<PageDot> }

pub const DOT_MM: f64 = 2.5;

impl Page {
    pub fn new(width_mm: f64, height_mm: f64, pitch_mm: f64) -> Page { Page { width_mm, height_mm, margin_mm: 12.7, pitch_mm, dots: vec![] } }
    pub fn area_width(&self) -> f64 { self.width_mm - 2.0 * self.margin_mm }

    /// Braille cells as dots, the first cell's top-left at (x, y) mm; returns the next line's y.
    pub fn add_braille(&mut self, cells: &str, x: f64, y: f64) -> f64 {
        let (mut cx, mut cy) = (x, y);
        for ch in cells.chars() {
            if ch == '\n' { cx = x; cy += crate::paper::LINE_MM; continue; }
            if !('\u{2800}'..='\u{28ff}').contains(&ch) { cx += crate::paper::CELL_MM; continue; }
            let b = ch as u32 - 0x2800;
            if cx + DOT_MM > self.width_mm - self.margin_mm + 0.01 { cx = x; cy += crate::paper::LINE_MM; }
            for (bit, col, row) in [(0x01, 0, 0), (0x02, 0, 1), (0x04, 0, 2), (0x08, 1, 0), (0x10, 1, 1), (0x20, 1, 2), (0x40, 0, 3), (0x80, 1, 3)] {
                if b & bit != 0 { self.dots.push(PageDot { x: cx + col as f64 * DOT_MM, y: cy + row as f64 * DOT_MM, braille: true }); }
            }
            cx += crate::paper::CELL_MM;
        }
        cy + crate::paper::LINE_MM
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
        let mut p = Page::new(width_mm, height_mm, pitch_mm);
        let top = if caption_cells.is_empty() { p.margin_mm } else { p.add_braille(caption_cells, p.margin_mm, p.margin_mm) + 2.0 };
        let (w, h) = p.grid_size(top);
        let g = to_dots(img, o, w, h, pitch_mm, pitch_mm);
        let m = p.margin_mm;
        p.add_grid(&g, m, top);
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
        let mut line = |g: &mut Dots, ax: f64, ay: f64, bx: f64, by: f64, step: usize| {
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
    let rows = to_cells(&img, &o, cells, h, false);
    if rows.is_empty() { return Err(format!("{}: ไม่มีจุดนูนเลย ลองลดความเข้มหรือเปลี่ยนแบบ", path.display())); }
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
        assert!(pic.dots.iter().any(|d| !d.braille));
        assert!(Gray::decode(&picture().png()).is_ok());
    }
}
