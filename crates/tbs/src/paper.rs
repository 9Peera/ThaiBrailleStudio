//! Paper types and braille embossers: what fits on a page, the default margins, the embosser models (Index
//! Braille of every generation, Braillo, Enabling Technologies, ViewPlus, Harpo, Nippon Telesoft, Thiel) and
//! the bytes of a print job. Ported from version 0.3 (BrailleProfile.cs, Embossers.cs), values unchanged.

/// Braille cell pitch and line pitch (mm): standard braille spacing.
pub const CELL_MM: f64 = 6.2;
pub const LINE_MM: f64 = 10.0;
const INCH: f64 = 25.4;

/// The size of braille dots and cells on paper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotSize {
    /// Dots 2.5 mm apart: standard braille.
    Standard,
    /// Dots 2.2 mm apart (Index: Japanese braille): smaller cells.
    Small,
    /// Dots 3.2 mm apart (Index: Jumbo): large braille for readers who need it, fewer cells on a page.
    Jumbo,
}

/// Distances of braille on paper (mm): dots in a cell, cell to cell, line to line, and the dot's diameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry { pub dot: f64, pub cell: f64, pub line: f64, pub diameter: f64 }

pub const DOT_SIZES: &[(DotSize, &str, &str)] = &[
    (DotSize::Standard, "standard", "มาตรฐาน (จุดห่าง 2.5 มม.)"),
    (DotSize::Small, "small", "เล็ก (จุดห่าง 2.2 มม.)"),
    (DotSize::Jumbo, "jumbo", "ใหญ่ Jumbo (จุดห่าง 3.2 มม. ช่องน้อยลง)"),
];

impl DotSize {
    pub fn parse(s: &str) -> DotSize { DOT_SIZES.iter().find(|d| d.1 == s).map_or(DotSize::Standard, |d| d.0) }
    pub fn id(self) -> &'static str { DOT_SIZES.iter().find(|d| d.0 == self).unwrap().1 }
    pub fn label(self) -> &'static str {
        if crate::i18n::english() {
            return match self { DotSize::Standard => "Standard (dots 2.5 mm apart)", DotSize::Small => "Small (dots 2.2 mm apart)", DotSize::Jumbo => "Jumbo (dots 3.2 mm apart, fewer cells)" };
        }
        DOT_SIZES.iter().find(|d| d.0 == self).unwrap().2
    }
    pub fn geometry(self) -> Geometry {
        match self {
            DotSize::Standard => Geometry { dot: 2.5, cell: CELL_MM, line: LINE_MM, diameter: 1.5 },
            DotSize::Small => Geometry { dot: 2.2, cell: 5.5, line: 8.8, diameter: 1.3 },
            DotSize::Jumbo => Geometry { dot: 3.2, cell: 7.9, line: 12.8, diameter: 1.8 },
        }
    }
    /// Index's text dot distance (ESC D "TD"): 0 = 2.5 mm, 1 = 2.2 mm, 2 = 3.2 mm.
    pub fn index_td(self) -> u8 { match self { DotSize::Standard => 0, DotSize::Small => 1, DotSize::Jumbo => 2 } }
    /// A paper's cells and lines at this size: fewer for jumbo, as many as standard for small (the paper's
    /// counts are the embosser's own at standard size).
    pub fn fit(self, p: &Paper) -> Paper {
        if self != DotSize::Jumbo { return p.clone() }
        let g = self.geometry();
        let cells = ((p.cells as f64 * CELL_MM / g.cell).floor() as usize).max(8);
        let lines = ((p.lines as f64 * LINE_MM / g.line).floor() as usize).max(4);
        Paper::new(p.id, p.name, p.width_mm, p.height_mm, cells, lines, p.booklet)
    }
}

impl Default for Geometry { fn default() -> Self { DotSize::Standard.geometry() } }

impl Embosser {
    /// Whether the size of braille is sent in the job (Index V3–V5 except the 4X4 PRO, ESC D "TD").
    pub fn sends_dot_size(&self) -> bool { self.sends_layout() && !self.id.contains("4x4") }
}

/// A paper type: one page (for a booklet, half of the landscape sheet, folded), how many cells and lines fit
/// on it, and margins (lines top/bottom, cells left/right) that centre a well-proportioned text area.
#[derive(Clone, Debug, PartialEq)]
pub struct Paper {
    pub id: &'static str,
    pub name: &'static str,
    pub width_mm: f64,
    pub height_mm: f64,
    pub cells: usize,
    pub lines: usize,
    pub booklet: bool,
    pub top: usize,
    pub bottom: usize,
    pub left: usize,
    pub right: usize,
}

impl Paper {
    pub fn new(id: &'static str, name: &'static str, w: f64, h: f64, cells: usize, lines: usize, booklet: bool) -> Paper {
        let (top, bottom, left, right) = nice_margins(w, h, cells, lines, booklet);
        Paper { id, name, width_mm: w, height_mm: h, cells, lines, booklet, top, bottom, left, right }
    }
    pub fn landscape(&self) -> bool { self.width_mm > self.height_mm }
    pub fn text_cells(&self) -> usize { self.cells - self.left - self.right }
    pub fn text_lines(&self) -> usize { self.lines - self.top - self.bottom }

    /// "A4 (210 × 297 มม.) — แนวตั้ง — 29 ตัวอักษร × 27 บรรทัด"
    pub fn label(&self) -> String {
        let orientation = if self.booklet { crate::tr!("บุ๊กเล็ต (แผ่นแนวนอน พับครึ่ง)", "booklet (landscape sheet folded in half)") }
            else if self.landscape() { crate::tr!("แนวนอน", "landscape") } else { crate::tr!("แนวตั้ง", "portrait") };
        crate::tr!("{} — {} — {} ตัวอักษร × {} บรรทัด", "{} — {} — {} cells × {} lines", display(self.name), orientation, self.text_cells(), self.text_lines())
    }
}

/// A paper, embosser or maker name for menus, in the interface language.
pub fn display(name: &str) -> String {
    if !crate::i18n::english() { return name.to_string() }
    const PHRASES: &[(&str, &str)] = &[
        ("ส่งออกเป็นไฟล์อักษรเบรลล์", "Save as a braille file"),
        ("เครื่องพิมพ์อักษรเบรลล์อื่นที่รับไฟล์ BRF (ตั้งขนาดหน้าที่เครื่อง)", "Other embosser that takes BRF files (set the page size on it)"),
        ("เครื่องพิมพ์อักษรเบรลล์อื่นที่พิมพ์ผ่านไดรเวอร์ Windows (วาดจุด)", "Other embosser printing through a Windows driver (draws the dots)"),
        ("กระดาษอักษรเบรลล์", "Braille paper"), ("กระดาษต่อเนื่อง", "Continuous paper"), ("กระดาษแผ่น", "Sheet"),
        ("(สีและอักษรเบรลล์)", "(color and braille)"), ("(รุ่นอื่น)", "(other models)"), ("อื่นๆ", "Other"),
        ("พับครึ่ง", "folded"), ("หน้าละ", "page"), ("แผ่น", "sheet"), ("มม.", "mm"), ("นิ้ว", "in"),
    ];
    let mut s = name.to_string();
    for (th, en) in PHRASES { s = s.replace(th, en); }
    s
}

/// Default margins: the text area centred with about half an inch (12.7 mm) on every side — 10 mm on the
/// small pages of a booklet, with one cell more on the binding side.
pub fn nice_margins(w: f64, h: f64, cells: usize, lines: usize, booklet: bool) -> (usize, usize, usize, usize) {
    let side = if booklet { 10.0 } else { 12.7 };
    let tc = (((w - 2.0 * side) / CELL_MM).floor() as i64 - if booklet { 1 } else { 0 }).min(cells as i64).max(1) as usize;
    let tl = (((h - 2.0 * side) / LINE_MM).floor() as i64).min(lines as i64).max(1) as usize;
    let (ex, ey) = (cells - tc, lines - tl);
    let (mut left, mut right) = ((ex + 1) / 2, ex - (ex + 1) / 2);
    if booklet && right > 0 { left += 1; right -= 1; }
    let top = (ey + 1) / 2;
    (top, ey - top, left, right)
}

/// Cells and lines that fit on a page of `w` × `h` mm with `margin` mm on every side.
pub fn fit(w: f64, h: f64, margin: f64) -> (usize, usize) {
    (((w - 2.0 * margin) / CELL_MM).floor().max(0.0) as usize, ((h - 2.0 * margin) / LINE_MM).floor().max(0.0) as usize)
}

/// Paper types for a braille file (BRF/PEF): cells × lines that fit at standard spacing.
pub fn file_papers() -> Vec<Paper> {
    vec![
        Paper::new("a4", "A4 (210 × 297 มม.)", 210.0, 297.0, 32, 28, false),
        Paper::new("a4-landscape", "A4 (297 × 210 มม.)", 297.0, 210.0, 46, 19, false),
        Paper::new("a3", "A3 (297 × 420 มม.)", 297.0, 420.0, 46, 41, false),
        Paper::new("a3-landscape", "A3 (420 × 297 มม.)", 420.0, 297.0, 66, 28, false),
        Paper::new("letter", "Letter (8.5 × 11 นิ้ว)", 8.5 * INCH, 11.0 * INCH, 33, 26, false),
        Paper::new("letter-landscape", "Letter (11 × 8.5 นิ้ว)", 11.0 * INCH, 8.5 * INCH, 43, 20, false),
        Paper::new("braille-11x11.5", "กระดาษอักษรเบรลล์ 11 × 11.5 นิ้ว", 11.0 * INCH, 11.5 * INCH, 43, 27, false),
        Paper::new("braille-11.5x11", "กระดาษอักษรเบรลล์ 11.5 × 11 นิ้ว", 11.5 * INCH, 11.0 * INCH, 45, 26, false),
        Paper::new("tractor-11x8.5", "กระดาษต่อเนื่อง 11 × 8.5 นิ้ว", 11.0 * INCH, 8.5 * INCH, 43, 20, false),
        Paper::new("a4-booklet", "A4 (แผ่น 297 × 210 มม. หน้าละ 148 × 210 มม.)", 148.5, 210.0, 23, 19, true),
        Paper::new("a3-booklet", "A3 (แผ่น 420 × 297 มม. หน้าละ 210 × 297 มม.)", 210.0, 297.0, 33, 29, true),
        Paper::new("letter-booklet", "Letter (แผ่น 11 × 8.5 นิ้ว หน้าละ 5.5 × 8.5 นิ้ว)", 5.5 * INCH, 8.5 * INCH, 21, 19, true),
        Paper::new("tabloid-booklet", "11 × 17 นิ้ว (หน้าละ 8.5 × 11 นิ้ว)", 8.5 * INCH, 11.0 * INCH, 33, 26, true),
        Paper::new("braille-booklet", "กระดาษอักษรเบรลล์ (แผ่น 11.5 × 11 นิ้ว หน้าละ 5.75 × 11 นิ้ว)", 146.0, 11.0 * INCH, 22, 26, true),
    ]
}

fn tractor() -> Vec<Paper> {
    vec![
        Paper::new("11.5x11", "กระดาษต่อเนื่อง 11.5 × 11 นิ้ว", 11.5 * INCH, 11.0 * INCH, 40, 25, false),
        Paper::new("11.5x12", "กระดาษต่อเนื่อง 11.5 × 12 นิ้ว", 11.5 * INCH, 12.0 * INCH, 40, 28, false),
        Paper::new("8.5x11", "กระดาษต่อเนื่อง 8.5 × 11 นิ้ว", 8.5 * INCH, 11.0 * INCH, 32, 25, false),
        Paper::new("8.5x12", "กระดาษต่อเนื่อง 8.5 × 12 นิ้ว", 8.5 * INCH, 12.0 * INCH, 32, 28, false),
        Paper::new("a4", "A4 (210 × 297 มม.)", 210.0, 297.0, 30, 27, false),
    ]
}

fn sheet() -> Vec<Paper> {
    vec![
        Paper::new("a4", "A4 (210 × 297 มม.)", 210.0, 297.0, 30, 27, false),
        Paper::new("a4-landscape", "A4 (297 × 210 มม.)", 297.0, 210.0, 40, 18, false),
        Paper::new("letter", "Letter 8.5 × 11 นิ้ว", 8.5 * INCH, 11.0 * INCH, 32, 25, false),
        Paper::new("11.5x11", "กระดาษแผ่น 11.5 × 11 นิ้ว", 11.5 * INCH, 11.0 * INCH, 40, 25, false),
        Paper::new("a3", "A3 (297 × 420 มม.)", 297.0, 420.0, 40, 40, false),
        Paper::new("a5", "A5 (148 × 210 มม.)", 148.0, 210.0, 21, 18, false),
        Paper::new("a4-booklet", "A4 พับครึ่ง (หน้าละ 148 × 210 มม.)", 148.5, 210.0, 21, 18, true),
        Paper::new("a3-booklet", "A3 พับครึ่ง (หน้าละ 210 × 297 มม.)", 210.0, 297.0, 28, 27, true),
        Paper::new("tabloid-booklet", "11 × 17 นิ้ว พับครึ่ง (หน้าละ 8.5 × 11 นิ้ว)", 8.5 * INCH, 11.0 * INCH, 29, 25, true),
        Paper::new("letter-booklet", "Letter พับครึ่ง (หน้าละ 5.5 × 8.5 นิ้ว)", 5.5 * INCH, 8.5 * INCH, 19, 18, true),
    ]
}

fn braille_box() -> Vec<Paper> {
    vec![
        Paper::new("11.5x11", "กระดาษแผ่น 11.5 × 11 นิ้ว", 11.5 * INCH, 11.0 * INCH, 40, 25, false),
        Paper::new("a4-landscape", "A4 (297 × 210 มม.)", 297.0, 210.0, 40, 18, false),
        Paper::new("a3", "A3 (297 × 420 มม.)", 297.0, 420.0, 47, 40, false),
        Paper::new("a3-booklet", "A3 พับครึ่ง (หน้าละ 210 × 297 มม.)", 210.0, 297.0, 28, 27, true),
        Paper::new("tabloid-booklet", "11 × 17 นิ้ว พับครึ่ง (หน้าละ 8.5 × 11 นิ้ว)", 8.5 * INCH, 11.0 * INCH, 29, 25, true),
        Paper::new("a4-booklet", "A4 พับครึ่ง (หน้าละ 148 × 210 มม.)", 148.5, 210.0, 21, 18, true),
    ]
}

fn four_by_four() -> Vec<Paper> {
    vec![
        Paper::new("a4", "A4 (210 × 297 มม.)", 210.0, 297.0, 32, 27, false),
        Paper::new("letter", "Letter 8.5 × 11 นิ้ว", 8.5 * INCH, 11.0 * INCH, 32, 25, false),
    ]
}

fn driver_paper() -> Vec<Paper> {
    vec![
        Paper::new("letter", "Letter 8.5 × 11 นิ้ว", 8.5 * INCH, 11.0 * INCH, 32, 25, false),
        Paper::new("a4", "A4 (210 × 297 มม.)", 210.0, 297.0, 30, 27, false),
        Paper::new("11.5x11", "กระดาษอักษรเบรลล์ 11.5 × 11 นิ้ว", 11.5 * INCH, 11.0 * INCH, 40, 25, false),
        Paper::new("11x11.5", "กระดาษอักษรเบรลล์ 11 × 11.5 นิ้ว", 11.0 * INCH, 11.5 * INCH, 40, 26, false),
        Paper::new("legal", "Legal 8.5 × 14 นิ้ว", 8.5 * INCH, 14.0 * INCH, 32, 32, false),
        Paper::new("tabloid", "11 × 17 นิ้ว", 11.0 * INCH, 17.0 * INCH, 40, 40, false),
        Paper::new("a3", "A3 (297 × 420 มม.)", 297.0, 420.0, 44, 40, false),
    ]
}

/// Tractor and sheet papers together (embossers that take both), without booklets.
fn any_paper() -> Vec<Paper> {
    let mut v = tractor();
    for p in sheet().into_iter().filter(|p| !p.booklet) {
        if !v.iter().any(|q| q.id == p.id) { v.push(p); }
    }
    v
}

fn sheet_only() -> Vec<Paper> { sheet().into_iter().filter(|p| !p.booklet).collect() }

/// How a job reaches an embosser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    /// BRF with the Index ESC D layout command (generations 3, 4, 5).
    Index,
    /// BRF as text; the page size is set on the embosser's own panel.
    Panel,
    /// Braille drawn as dots through the Windows printer driver (ViewPlus and others).
    Driver,
}

#[derive(Clone, Debug)]
pub struct Embosser {
    pub id: &'static str,
    pub name: &'static str,
    pub maker: &'static str,
    /// Index generation: 5, 4, 3 send their layout; 2 and 0 are set on the panel.
    pub generation: u8,
    pub max_cells: usize,
    pub max_lines: usize,
    pub duplex: bool,
    pub papers: Vec<Paper>,
    pub protocol: Protocol,
}

impl Embosser {
    pub fn sends_layout(&self) -> bool { self.generation >= 3 && self.protocol == Protocol::Index }
    pub fn through_driver(&self) -> bool { self.protocol == Protocol::Driver }
    pub fn booklet(&self) -> bool { self.papers.iter().any(|p| p.booklet) }
    pub fn paper(&self, id: &str) -> &Paper { self.papers.iter().find(|p| p.id == id).unwrap_or(&self.papers[0]) }
}

fn index(id: &'static str, name: &'static str, generation: u8, max_cells: usize, max_lines: usize, duplex: bool, papers: Vec<Paper>) -> Embosser {
    Embosser { id, name, maker: "Index Braille", generation, max_cells, max_lines, duplex, papers, protocol: Protocol::Index }
}
fn panel(maker: &'static str, id: &'static str, name: &'static str, max_cells: usize, max_lines: usize, duplex: bool, papers: Vec<Paper>) -> Embosser {
    Embosser { id, name, maker, generation: 0, max_cells, max_lines, duplex, papers, protocol: Protocol::Panel }
}
fn driver(maker: &'static str, id: &'static str, name: &'static str, duplex: bool) -> Embosser {
    Embosser { id, name, maker, generation: 0, max_cells: 80, max_lines: 60, duplex, papers: driver_paper(), protocol: Protocol::Driver }
}

/// Every embosser model; the first ("generic") only writes braille files.
pub fn embossers() -> Vec<Embosser> {
    let mut generic = index("generic", "ส่งออกเป็นไฟล์อักษรเบรลล์", 0, 200, 200, false, file_papers());
    generic.maker = "";
    vec![
        generic,
        index("index-basic-d-v5", "Index Basic-D V5", 5, 49, 41, true, tractor()),
        index("index-everest-d-v5", "Index Everest-D V5", 5, 48, 41, true, sheet()),
        index("index-braillebox-v5", "Index BrailleBox V5", 5, 48, 41, true, braille_box()),
        index("index-fanfold-d-v5", "Index FanFold-D V5", 5, 49, 41, true, tractor()),
        index("index-basic-d-v4", "Index Basic-D V4", 4, 49, 41, true, tractor()),
        index("index-everest-d-v4", "Index Everest-D V4", 4, 48, 41, true, sheet()),
        index("index-braillebox-v4", "Index BrailleBox V4", 4, 48, 41, true, braille_box()),
        index("index-basic-d-v3", "Index Basic-D V3", 3, 42, 30, true, tractor()),
        index("index-basic-s-v3", "Index Basic-S V3", 3, 42, 30, false, tractor()),
        index("index-everest-d-v3", "Index Everest-D V3", 3, 42, 41, true, sheet()),
        index("index-4x4-pro-v3", "Index 4X4 PRO V3", 3, 42, 30, true, four_by_four()),
        index("index-4waves-pro-v3", "Index 4Waves PRO", 3, 42, 30, true, tractor()),
        index("index-basic-d-v2", "Index Basic-D V2", 2, 42, 30, true, tractor()),
        index("index-basic-s-v2", "Index Basic-S V2", 2, 42, 30, false, tractor()),
        index("index-everest-d-v2", "Index Everest-D V2", 2, 42, 41, true, sheet()),
        index("index-4x4-pro-v2", "Index 4X4 PRO V2", 2, 42, 30, true, four_by_four()),
        index("index-basic-blue-bar", "Index Basic (Blue-Bar)", 0, 42, 30, false, tractor()),
        panel("Braillo", "braillo-200", "Braillo 200", 42, 40, true, tractor()),
        panel("Braillo", "braillo-270", "Braillo 270", 42, 40, true, tractor()),
        panel("Braillo", "braillo-300-s2", "Braillo 300 S2", 42, 40, true, tractor()),
        panel("Braillo", "braillo-400-s", "Braillo 400 S", 42, 40, true, tractor()),
        panel("Braillo", "braillo-400-sr", "Braillo 400 SR", 42, 40, true, tractor()),
        panel("Braillo", "braillo-440-sw", "Braillo 440 SW / SWSF", 42, 40, true, tractor()),
        panel("Braillo", "braillo-650-sf", "Braillo 650 SF / PE", 42, 40, true, tractor()),
        panel("Braillo", "braillo-other", "Braillo (รุ่นอื่น)", 42, 40, true, tractor()),
        panel("Enabling Technologies", "et-romeo-60", "Enabling Technologies Romeo 60", 44, 40, false, any_paper()),
        panel("Enabling Technologies", "et-romeo-attache", "Enabling Technologies Romeo Attaché / Attaché Pro", 44, 40, false, sheet_only()),
        panel("Enabling Technologies", "et-juliet-120", "Enabling Technologies Juliet 120", 44, 40, true, any_paper()),
        panel("Enabling Technologies", "et-juliet-classic", "Enabling Technologies Juliet Classic / Pro 60", 44, 40, true, any_paper()),
        panel("Enabling Technologies", "et-trident", "Enabling Technologies Trident", 44, 40, true, any_paper()),
        panel("Enabling Technologies", "et-bookmaker", "Enabling Technologies BookMaker", 44, 40, true, sheet_only()),
        panel("Enabling Technologies", "et-thomas", "Enabling Technologies Thomas / Thomas Pro", 44, 40, false, any_paper()),
        panel("Enabling Technologies", "et-marathon", "Enabling Technologies Marathon", 44, 40, true, any_paper()),
        panel("Enabling Technologies", "et-phoenix", "Enabling Technologies Phoenix Gold / Silver", 44, 40, true, any_paper()),
        driver("ViewPlus", "viewplus-columbia", "ViewPlus Columbia", true),
        driver("ViewPlus", "viewplus-delta", "ViewPlus Delta", true),
        driver("ViewPlus", "viewplus-elite", "ViewPlus Elite 150 / 200", true),
        driver("ViewPlus", "viewplus-premier", "ViewPlus Premier 80 / 100", false),
        driver("ViewPlus", "viewplus-max", "ViewPlus Max / Pro Gen II", false),
        driver("ViewPlus", "viewplus-spotdot", "ViewPlus SpotDot (สีและอักษรเบรลล์)", true),
        driver("ViewPlus", "viewplus-emfuse", "ViewPlus EmFuse (สีและอักษรเบรลล์)", true),
        driver("ViewPlus", "viewplus-emprint", "ViewPlus EmPrint", false),
        panel("Harpo", "harpo-mountbatten", "Harpo Mountbatten Brailler", 42, 40, false, sheet_only()),
        panel("Nippon Telesoft", "nippon-esa721", "Nippon Telesoft ESA721 / ESA600G", 42, 40, true, any_paper()),
        panel("Thiel", "thiel-impacto", "Thiel Impacto / Beta-X3", 42, 40, true, tractor()),
        panel("อื่นๆ", "other-brf", "เครื่องพิมพ์อักษรเบรลล์อื่นที่รับไฟล์ BRF (ตั้งขนาดหน้าที่เครื่อง)", 60, 60, true, any_paper()),
        driver("อื่นๆ", "other-driver", "เครื่องพิมพ์อักษรเบรลล์อื่นที่พิมพ์ผ่านไดรเวอร์ Windows (วาดจุด)", true),
    ]
}

/// The embosser with this id (the generic one if there is none).
pub fn embosser(id: &str) -> Embosser {
    let mut all = embossers();
    let i = all.iter().position(|e| e.id == id).unwrap_or(0);
    all.swap_remove(i)
}

/// The Index ESC D layout command (V3/V4/V5; empty for other models).
/// V4/V5: braille table 0, 2.5 mm dots, 5 mm line spacing, page mode, copies, no embosser page numbers,
/// characters per line, lines per page, margins 0. V3: the same without CH/LP (V3 takes the line length
/// from the paper and margins set on the embosser). A booklet's print type is left to the embosser's panel
/// (Index does not publish its code); one binding cell is sent.
pub fn layout_command(e: &Embosser, cells: usize, lines: usize, duplex: bool, copies: usize, booklet: bool) -> String {
    layout_command_sized(e, cells, lines, duplex, copies, booklet, DotSize::Standard)
}

/// As `layout_command`, with the size of braille (TD) where the model takes it.
pub fn layout_command_sized(e: &Embosser, cells: usize, lines: usize, duplex: bool, copies: usize, booklet: bool, size: DotSize) -> String {
    if !e.sends_layout() { return String::new(); }
    let td = if e.sends_dot_size() { size.index_td() } else { 0 };
    let mut s = format!("\u{1b}DBT0,TD{td},LS50");
    if !booklet { s.push_str(if duplex && e.duplex { ",DP2" } else { ",DP1" }); }
    if copies > 1 { s.push_str(&format!(",MC{copies}")); }
    s.push_str(",PN0");
    if e.generation >= 4 {
        s.push_str(&format!(",CH{cells},LP{lines}{}", if booklet { ",BI1,TM0" } else { ",BI0,TM0" }));
    } else {
        s.push_str(&format!(",IM{},OM0,TM0,BM0", if e.id == "index-4x4-pro-v3" { "1" } else { "0" }));
    }
    s.push(';');
    s
}

/// Refuses a layout the embosser cannot emboss, before anything is sent.
pub fn check(e: &Embosser, brf: Option<&str>, cells: usize, lines: usize) -> Result<(), String> {
    if cells > e.max_cells { return Err(crate::tr!("{} พิมพ์ได้สูงสุด {} ช่องต่อบรรทัด แต่ตั้งไว้ {} ช่อง", "{} embosses at most {} cells per line, but {} are set", display(e.name), e.max_cells, cells)); }
    if lines > e.max_lines { return Err(crate::tr!("{} พิมพ์ได้สูงสุด {} บรรทัดต่อหน้า แต่ตั้งไว้ {} บรรทัด", "{} embosses at most {} lines per page, but {} are set", display(e.name), e.max_lines, lines)); }
    if let Some(brf) = brf {
        for line in brf.split('\n') {
            let n = line.trim_end_matches(['\r', '\x0c']).chars().count();
            if cells > 0 && n > cells { return Err(crate::trf!("มีบรรทัดยาว {n} ช่อง เกินที่ตั้งไว้ {cells} ช่อง — แปลใหม่ด้วยขนาดหน้านี้", "A line is {n} cells long, more than the {cells} set: translate again with this page size")); }
        }
    }
    Ok(())
}

/// The bytes of one print job and how many times to send them (copies the embosser cannot count itself).
pub fn job(e: &Embosser, brf: &str, cells: usize, lines: usize, duplex: bool, copies: usize, booklet: bool) -> Result<(Vec<u8>, usize), String> {
    job_sized(e, brf, cells, lines, duplex, copies, booklet, DotSize::Standard)
}

#[allow(clippy::too_many_arguments)]
pub fn job_sized(e: &Embosser, brf: &str, cells: usize, lines: usize, duplex: bool, copies: usize, booklet: bool, size: DotSize) -> Result<(Vec<u8>, usize), String> {
    if e.through_driver() { return Err(crate::tr!("{} พิมพ์ผ่านไดรเวอร์ Windows", "{} prints through a Windows driver", display(e.name))); }
    let copies = copies.max(1);
    check(e, Some(brf), cells, lines)?;
    let mut s = layout_command_sized(e, cells, lines, duplex, copies, booklet, size);
    s.push_str(brf);
    if e.sends_layout() { s.push('\u{1a}'); }   // end of document (Ctrl+Z), as Index V3–V5 expect
    if !s.is_ascii() { return Err(crate::tr!("ข้อมูลที่จะส่งไม่ใช่ BRF", "The data to send is not BRF").into()); }
    Ok((s.into_bytes(), if e.sends_layout() { 1 } else { copies }))
}

/// Margins put around "as you see" pages when embossing: the text area of `cells` × `lines` placed on the
/// paper by `h` and `v`; what is left goes to the other side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place { Paper, Centre, Start, End, Custom(usize) }

/// (top, bottom, left, right) margins for a text area on a paper, and the text area clipped to the paper.
pub fn place(p: &Paper, cells: usize, lines: usize, h: Place, v: Place) -> (usize, usize, usize, usize, usize, usize) {
    let cells = if cells == 0 { p.text_cells() } else { cells.min(p.cells) };
    let lines = if lines == 0 { p.text_lines() } else { lines.min(p.lines) };
    let (fx, fy) = (p.cells - cells, p.lines - lines);
    let left = match h { Place::Paper => p.left.min(fx), Place::Centre => fx / 2, Place::Start => 0, Place::End => fx, Place::Custom(n) => n.min(fx) };
    let top = match v { Place::Paper => p.top.min(fy), Place::Centre => fy / 2, Place::Start => 0, Place::End => fy, Place::Custom(n) => n.min(fy) };
    (top, fy - top, left, fx - left, cells, lines)
}

/// Pages with margins added: blank lines on top, blank cells before each line, the page filled to its full
/// length (the bottom margin), as sent to an embosser.
pub fn with_margins(pages: &[Vec<String>], top: usize, left: usize, lines: usize) -> Vec<Vec<String>> {
    pages.iter().map(|p| {
        let mut out = vec![String::new(); top];
        out.extend(p.iter().map(|l| {
            let l = l.trim_end_matches('\u{2800}');
            if l.is_empty() { String::new() } else { format!("{}{l}", "\u{2800}".repeat(left)) }
        }));
        while out.len() < lines.max(top + p.len()) { out.push(String::new()); }
        out
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_papers_as_in_version_03() {
        // the table in 0.3's docs/layout.md: printable, margins top/bottom/left/right, text area
        let want = [
            ("a4", 1, 0, 2, 1, 29, 27), ("a4-landscape", 1, 0, 2, 1, 43, 18), ("a3", 1, 1, 2, 1, 43, 39),
            ("a3-landscape", 1, 0, 2, 1, 63, 27), ("letter", 1, 0, 2, 1, 30, 25), ("letter-landscape", 1, 0, 2, 1, 40, 19),
            ("braille-11x11.5", 1, 0, 2, 1, 40, 26), ("braille-11.5x11", 1, 0, 1, 1, 43, 25), ("tractor-11x8.5", 1, 0, 2, 1, 40, 19),
            ("a4-booklet", 0, 0, 3, 1, 19, 19), ("a3-booklet", 1, 1, 3, 1, 29, 27), ("letter-booklet", 0, 0, 3, 0, 18, 19),
            ("tabloid-booklet", 1, 0, 3, 0, 30, 25), ("braille-booklet", 1, 0, 3, 0, 19, 25),
        ];
        let papers = file_papers();
        assert_eq!(papers.len(), want.len());
        for (id, t, b, l, r, tc, tl) in want {
            let p = papers.iter().find(|p| p.id == id).unwrap();
            assert_eq!((p.top, p.bottom, p.left, p.right, p.text_cells(), p.text_lines()), (t, b, l, r, tc, tl), "{id}");
        }
    }
    #[test]
    fn embossers_and_index_commands() {
        let all = embossers();
        assert_eq!(all.len(), 48);   // the file export, 17 Index, 8 Braillo, 9 Enabling Technologies, 8 ViewPlus, Harpo, Nippon, Thiel, 2 others
        assert_eq!(all.iter().filter(|e| e.maker == "Index Braille").count(), 17);
        let v5 = embosser("index-everest-d-v5");
        assert_eq!(layout_command(&v5, 30, 27, true, 2, false), "\u{1b}DBT0,TD0,LS50,DP2,MC2,PN0,CH30,LP27,BI0,TM0;");
        assert_eq!(layout_command(&v5, 21, 18, true, 1, true), "\u{1b}DBT0,TD0,LS50,PN0,CH21,LP18,BI1,TM0;");
        let v3 = embosser("index-4x4-pro-v3");
        assert_eq!(layout_command(&v3, 32, 27, false, 1, false), "\u{1b}DBT0,TD0,LS50,DP1,PN0,IM1,OM0,TM0,BM0;");
        assert_eq!(layout_command(&embosser("index-basic-d-v2"), 32, 27, true, 1, false), "");
        assert_eq!(layout_command_sized(&v5, 24, 21, true, 1, false, DotSize::Jumbo), "\u{1b}DBT0,TD2,LS50,DP2,PN0,CH24,LP21,BI0,TM0;");
        assert_eq!(layout_command_sized(&v5, 30, 27, false, 1, false, DotSize::Small), "\u{1b}DBT0,TD1,LS50,DP1,PN0,CH30,LP27,BI0,TM0;");
        let a4 = v5.paper("a4");
        let j = DotSize::Jumbo.fit(a4);
        assert!(j.cells < a4.cells && j.lines < a4.lines && j.text_cells() > 0, "{j:?}");
        assert_eq!(DotSize::Small.fit(a4), a4.clone());
        assert_eq!(DotSize::parse("jumbo"), DotSize::Jumbo);
        assert_eq!(DotSize::parse("x"), DotSize::Standard);
        // Index V3-V5 count copies; others get the job sent again
        let (bytes, sends) = job(&v5, "AB\r\n", 30, 27, false, 3, false).unwrap();
        assert!(bytes.ends_with(b"AB\r\n\x1a") && sends == 1);
        let (_, sends) = job(&embosser("braillo-200"), "AB\r\n", 30, 27, false, 3, false).unwrap();
        assert_eq!(sends, 3);
        assert!(job(&v5, "AB\r\n", 49, 27, false, 1, false).unwrap_err().contains("สูงสุด 48"));
        assert!(job(&v5, &"A".repeat(31), 30, 27, false, 1, false).unwrap_err().contains("ยาว 31"));
        assert!(job(&embosser("viewplus-delta"), "A", 30, 27, false, 1, false).is_err());
    }
    #[test]
    fn placing_the_text_area() {
        let a4 = file_papers().into_iter().next().unwrap();
        // docs/layout.md: A4, text 30 cells — centre 1/1, start 0/2, end 2/0
        assert_eq!(place(&a4, 30, 26, Place::Centre, Place::Centre), (1, 1, 1, 1, 30, 26));
        assert_eq!(place(&a4, 30, 26, Place::Start, Place::Start), (0, 2, 0, 2, 30, 26));
        assert_eq!(place(&a4, 30, 26, Place::End, Place::End), (2, 0, 2, 0, 30, 26));
        assert_eq!(place(&a4, 40, 40, Place::Paper, Place::Paper), (0, 0, 0, 0, 32, 28));
        let m = with_margins(&[vec!["⠁".into()]], 1, 2, 4);
        assert_eq!(m[0], vec!["".to_string(), "⠀⠀⠁".into(), "".into(), "".into()]);
    }
}
