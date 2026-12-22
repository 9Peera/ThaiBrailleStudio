//! The settings shared by the main program and the Word add-in (one JSON file): rules, embosser and paper,
//! where the text goes on the paper, page numbers, print pages, running head, formatting, tables, notes,
//! book, printer. Also choosing pages to print ("ทั้งหมด", "12-", "3, 7, 15-16", "ก2") and the print job.

use serde::{Deserialize, Serialize};

use crate::format::{self, Mode, Notes, PageNumbers, PrintPages, Tables};
use crate::paper::{self, Place};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookSettings {
    pub cover: bool,
    pub contents: bool,
    pub contents_levels: usize,
    pub volume_pages: usize,
    pub restart_numbers: bool,
    pub title: String,
    pub author: String,
    pub producer: String,
    pub transcriber: String,
    pub proofreader: String,
    pub year: String,
    pub note: String,
}

impl Default for BookSettings {
    fn default() -> Self {
        BookSettings { cover: false, contents: false, contents_levels: 2, volume_pages: 0, restart_numbers: false, title: String::new(),
            author: String::new(), producer: String::new(), transcriber: String::new(), proofreader: String::new(), year: String::new(), note: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The rule set (builtin::CHOICES).
    pub rules: String,
    /// Embosser model (paper::embossers) and its paper.
    pub embosser: String,
    pub paper: String,
    /// The text area; 0: what the paper takes.
    pub cells: usize,
    pub lines: usize,
    /// Where the text area goes: "paper", "centre", "start", "end", "custom" (with `left` / `top`).
    pub horizontal: String,
    pub left: usize,
    pub vertical: String,
    pub top: usize,
    /// Blank cells at the start of a paragraph.
    pub indent: usize,
    /// "topleft", "topright", "bottomright", "none".
    pub page_numbers: String,
    /// "corner", "line", "both", "none".
    pub print_pages: String,
    pub running_head: String,
    pub running_head_first_page: bool,
    /// "auto", "original" or "custom" (the rules in `auto` each on or off).
    pub formatting: String,
    pub auto: format::Auto,
    /// "auto", "columns", "listed".
    pub tables: String,
    /// "paragraph", "chapter", "end", "inline".
    pub notes: String,
    pub book: BookSettings,
    /// The Windows print queue of the embosser.
    pub printer: String,
    pub duplex: bool,
    pub copies: usize,
    /// High-resolution graphics: the queue (the embosser's Windows driver) and the dot pitch in mm.
    pub graphics_printer: String,
    pub graphics_pitch: f64,
    /// How the developers can answer a problem report (name, e-mail or phone), remembered for the next one.
    pub report_contact: String,
    /// OCR for scanned PDFs and pictures: "auto", "typhoon", "tesseract" or "none" (the API key is kept apart).
    pub ocr: String,
    /// A Typhoon OCR server of the school's own (vLLM, Ollama), empty for opentyphoon.ai.
    pub ocr_url: String,
    pub ocr_model: String,
    pub tesseract_path: String,
    /// The language of the menus and windows: "auto" (as the system), "th" or "en".
    pub ui_language: String,
    /// The language of picture descriptions Typhoon OCR writes: "Thai" or "English".
    pub ocr_figure_language: String,
    /// The team's shared folder of corrections ("" for none), the name proposals are sent under, and whether
    /// this person approves them.
    pub team_folder: String,
    /// Pictures of Word documents: "describe" (their description) or "tactile" (a tactile graphic with the
    /// description as its caption); single pictures can be chosen in the tactile dialog.
    pub pictures: String,
    /// The size of braille on paper: "standard", "small" or "jumbo" (paper::DotSize).
    pub dot_size: String,
    /// Simulated braille (simbraille.rs) on an ordinary printer and on screen: "braille", "under" or
    /// "beside"; times the real size; the empty places of a cell drawn faintly.
    pub sim_layout: String,
    pub sim_scale: f64,
    pub sim_shadow: bool,
    /// The height of graphic dots drawn through a driver: "high", "medium" or "low" (embossers that emboss
    /// shades as heights, such as ViewPlus).
    pub dot_height: String,
    /// Look for a new version once a day (GitHub releases), the day it was last done, and a version the
    /// person chose to skip.
    pub check_updates: bool,
    pub update_checked: String,
    pub skip_version: String,
    pub user_name: String,
    pub approver: bool,
}

impl Settings {
    /// The options of simulated braille (simbraille.rs) from these settings.
    pub fn simbraille(&self) -> crate::simbraille::Options {
        crate::simbraille::Options {
            layout: crate::simbraille::Layout::parse(&self.sim_layout),
            scale: if self.sim_scale > 0.0 { self.sim_scale.clamp(0.5, 6.0) } else { 1.0 },
            shadow: self.sim_shadow,
            geometry: crate::paper::DotSize::parse(&self.dot_size).geometry(),
            print_pt: 11.0,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            rules: crate::builtin::CHOICES[0].into(), embosser: "generic".into(), paper: "a4".into(), cells: 0, lines: 0,
            horizontal: "paper".into(), left: 0, vertical: "paper".into(), top: 0, indent: 2, page_numbers: "topleft".into(),
            print_pages: "corner".into(), running_head: String::new(), running_head_first_page: false, formatting: "auto".into(), auto: format::Auto::default(),
            tables: "auto".into(), notes: "paragraph".into(), book: BookSettings::default(), printer: String::new(), duplex: false,
            copies: 1, graphics_printer: String::new(), graphics_pitch: 2.0, report_contact: String::new(), ocr: "auto".into(), ocr_url: String::new(), ocr_model: String::new(), tesseract_path: String::new(), ocr_figure_language: "Thai".into(), ui_language: "auto".into(), team_folder: String::new(), pictures: "describe".into(), dot_size: "standard".into(), sim_layout: "under".into(), sim_scale: 1.0, sim_shadow: true, dot_height: "high".into(), check_updates: true, update_checked: String::new(), skip_version: String::new(), user_name: String::new(), approver: false,
        }
    }
}

/// Where the text goes on the paper and its size, worked out from the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Area { pub top: usize, pub bottom: usize, pub left: usize, pub right: usize, pub cells: usize, pub lines: usize, pub paper: paper::Paper }

impl Area {
    /// "ข้อความ 30 ตัวอักษร × 26 บรรทัด · ขอบซ้าย 0 ขวา 2 · ขอบบน 1 ล่าง 1 · กระดาษพิมพ์ได้ 32 × 28"
    pub fn summary(&self) -> String {
        crate::tr!("ข้อความ {} ตัวอักษร × {} บรรทัด · ขอบซ้าย {} ขวา {} · ขอบบน {} ล่าง {} · กระดาษพิมพ์ได้ {} × {}",
            "Text {} cells × {} lines · margins left {} right {} · top {} bottom {} · the paper takes {} × {}",
            self.cells, self.lines, self.left, self.right, self.top, self.bottom, self.paper.cells, self.paper.lines)
    }
}

fn place(s: &str, n: usize) -> Place {
    match s { "centre" | "center" => Place::Centre, "start" => Place::Start, "end" => Place::End, "custom" => Place::Custom(n), _ => Place::Paper }
}

impl Settings {
    /// The settings file: %APPDATA%\ThaiBrailleStudio\settings.json (Windows), $XDG_CONFIG_HOME or
    /// ~/.config/thai-braille-studio/settings.json elsewhere.
    pub fn default_path() -> Option<std::path::PathBuf> {
        if let Some(a) = std::env::var_os("APPDATA") { return Some(std::path::PathBuf::from(a).join("ThaiBrailleStudio").join("settings.json")); }
        let base = std::env::var_os("XDG_CONFIG_HOME").map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
        Some(base.join("thai-braille-studio").join("settings.json"))
    }

    /// The settings in one line for a problem report (no printer names or personal data).
    pub fn report_summary(&self) -> String {
        let a = self.area();
        format!("{} · {} · {} · ข้อความ {}×{} · เลขหน้า {:?} · ตาราง {:?} · เชิงอรรถ {:?}", self.rules, self.embosser().name, self.paper().label(), a.cells, a.lines, self.page_numbers, self.tables, self.notes)
    }

    pub fn load_from(path: &std::path::Path) -> Settings {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn load() -> Settings { Settings::default_path().map(|p| Settings::load_from(&p)).unwrap_or_default() }

    pub fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap()).map_err(|e| e.to_string())
    }

    pub fn save(&self) -> Result<(), String> {
        match Settings::default_path() { Some(p) => self.save_to(&p), None => Err(crate::tr!("ไม่มีที่เก็บการตั้งค่า", "There is nowhere to keep the settings").into()) }
    }

    pub fn embosser(&self) -> paper::Embosser { paper::embosser(&self.embosser) }

    /// The paper, among the embosser's papers.
    /// The paper, its cells and lines at the size of braille chosen.
    pub fn paper(&self) -> paper::Paper { self.dot_size().fit(self.embosser().paper(&self.paper)) }

    pub fn dot_size(&self) -> paper::DotSize { paper::DotSize::parse(&self.dot_size) }

    /// The braille distances on paper for pages drawn through a driver and for ink prints.
    pub fn geometry(&self) -> paper::Geometry { self.dot_size().geometry() }

    /// The grey that draws graphic dots through a driver: black for the highest dots.
    pub fn dot_shade(&self) -> u8 { match self.dot_height.as_str() { "medium" => 96, "low" => 160, _ => 0 } }

    /// The text area on the paper: the size asked for (or the paper's), placed as asked, clipped to the paper.
    pub fn area(&self) -> Area {
        let p = self.paper();
        let (top, bottom, left, right, cells, lines) = paper::place(&p, self.cells, self.lines, place(&self.horizontal, self.left), place(&self.vertical, self.top));
        Area { top, bottom, left, right, cells, lines, paper: p }
    }

    /// The page layout for the text area.
    pub fn profile(&self) -> format::Profile {
        let a = self.area();
        let b = &self.book;
        format::Profile {
            cells: a.cells, lines: a.lines, indent: self.indent,
            page_numbers: match self.page_numbers.as_str() { "topright" => PageNumbers::TopRight, "bottomright" => PageNumbers::BottomRight, "none" => PageNumbers::None, _ => PageNumbers::TopLeft },
            print_pages: match self.print_pages.as_str() { "line" => PrintPages::Line, "both" => PrintPages::Both, "none" => PrintPages::None, _ => PrintPages::Corner },
            running_head: self.running_head.clone(), running_head_first_page: self.running_head_first_page,
            mode: if self.formatting == "original" { Mode::Original } else { Mode::Auto },
            markdown: false,
            tables: match self.tables.as_str() { "columns" => Tables::Columns, "listed" => Tables::Listed, _ => Tables::Auto },
            notes: match self.notes.as_str() { "chapter" => Notes::Chapter, "end" => Notes::End, "inline" => Notes::Inline, _ => Notes::Paragraph },
            book: format::Book { cover: b.cover, contents: b.contents, contents_levels: b.contents_levels.clamp(1, 3), volume_pages: b.volume_pages,
                restart_numbers: b.restart_numbers, title: b.title.clone(), author: b.author.clone(), producer: b.producer.clone(),
                transcriber: b.transcriber.clone(), proofreader: b.proofreader.clone(), year: b.year.clone(), note: b.note.clone() },
            prelim_prefix: "ก".into(), line_paragraphs: false,
            auto: if self.formatting == "custom" { self.auto } else { format::Auto::default() },
        }
    }

    /// The document options for document::layout.
    pub fn options(&self, base: Option<std::path::PathBuf>, thai_music: bool) -> crate::document::Options {
        let a = self.area();
        crate::document::Options { width: a.cells, lines: a.lines, thai_music, profile: self.profile(), base, overrides: vec![], ocr: None, force_ocr: false, corrections: crate::corrections::active(None, &self.rules, &self.team_folder), pictures: self.picture_policy(&Default::default()) }
    }

    /// How pictures are given, with the choices kept in a document over the person's.
    pub fn picture_policy(&self, document: &crate::pictures::Choices) -> crate::pictures::Policy {
        crate::pictures::Policy { all: self.pictures == "tactile", chosen: crate::pictures::merged(document), cache: None }
    }

    /// The print job for pages: margins added, BRF, the embosser's commands. Returns the bytes, how many
    /// times to send them, and what to set on the embosser (for models set on their panel).
    pub fn job(&self, pages: &[Vec<String>]) -> Result<(Vec<u8>, usize, String), String> {
        let e = self.embosser();
        let a = self.area();
        let framed = paper::with_margins(pages, a.top, a.left, a.paper.lines);
        let brf = framed.iter().map(|p| p.iter().map(|l| crate::music::to_brf(l) + "\r\n").collect::<String>()).collect::<Vec<_>>().join("\x0c") + "\x0c";
        let (cells, lines) = (a.paper.cells, a.paper.lines);
        let size = self.dot_size();
        let (bytes, sends) = paper::job_sized(&e, &brf, cells, lines, self.duplex, self.copies, a.paper.booklet, size)?;
        let mut panel = if e.sends_layout() { String::new() } else { crate::trf!("ตั้งขนาดหน้าที่เครื่องเป็น {cells} ตัวอักษร × {lines} บรรทัด", "Set the page size on the embosser to {cells} cells × {lines} lines") };
        if size != paper::DotSize::Standard && !e.sends_dot_size() {
            if !panel.is_empty() { panel.push_str(crate::tr!(" และ", " and ")); }
            panel.push_str(&crate::tr!("ตั้งขนาดจุดอักษรเบรลล์ที่เครื่องเป็น {}", "set the braille dot size on the embosser to {}", size.label()));
        }
        Ok((bytes, sends, panel))
    }
}

/// The pages chosen by `spec` among pages labelled `labels` (as printed: "12", "ก2"): "ทั้งหมด" or empty for
/// all; numbers and labels separated by commas; "a-b" ranges; "12-" to the end.
pub fn select_pages(spec: &str, labels: &[String]) -> Result<Vec<usize>, String> {
    let s = spec.trim();
    if s.is_empty() || s == "ทั้งหมด" || s.eq_ignore_ascii_case("all") { return Ok((0..labels.len()).collect()); }
    let find = |l: &str| labels.iter().position(|x| x == l.trim()).ok_or_else(|| crate::tr!("ไม่มีหน้า {}", "There is no page {}", l.trim()));
    let mut out = vec![];
    for part in s.split([',', ' ']).filter(|p| !p.trim().is_empty()) {
        if let Some((a, b)) = part.split_once('-') {
            let i = find(a)?;
            let j = if b.trim().is_empty() { labels.len() - 1 } else { find(b)? };
            if j < i { return Err(crate::trf!("ช่วงหน้า {part} กลับด้าน", "The page range {part} is backwards")); }
            out.extend(i..=j);
        } else { out.push(find(part)?); }
    }
    out.dedup();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn areas_profiles_and_round_trip() {
        let mut s = Settings::default();
        let a = s.area();
        // A4 file paper: 29 × 27 placed as the paper suggests (docs/layout.md)
        assert_eq!((a.cells, a.lines, a.top, a.left), (29, 27, 1, 2));
        assert!(a.summary().contains("กระดาษพิมพ์ได้ 32 × 28"));
        s.cells = 30; s.lines = 26; s.horizontal = "centre".into(); s.vertical = "start".into();
        let a = s.area();
        assert_eq!((a.left, a.right, a.top, a.bottom), (1, 1, 0, 2));
        s.embosser = "index-everest-d-v5".into(); s.paper = "a4-booklet".into();
        assert!(s.paper().booklet);
        let p = s.profile();
        assert_eq!((p.cells, p.lines), (21.min(30), 18.min(26)));
        let path = std::env::temp_dir().join(format!("tbs-settings-{}.json", std::process::id()));
        s.save_to(&path).unwrap();
        assert_eq!(Settings::load_from(&path), s);
        std::fs::remove_file(path).ok();
    }
    #[test]
    fn choosing_pages() {
        let labels: Vec<String> = ["", "ก2", "1", "2", "3", "4"].iter().map(|x| x.to_string()).collect();
        assert_eq!(select_pages("ทั้งหมด", &labels).unwrap().len(), 6);
        assert_eq!(select_pages("3-", &labels).unwrap(), vec![4, 5]);
        assert_eq!(select_pages("1, 4", &labels).unwrap(), vec![2, 5]);
        assert_eq!(select_pages("ก2", &labels).unwrap(), vec![1]);
        assert_eq!(select_pages("2-3", &labels).unwrap(), vec![3, 4]);
        assert!(select_pages("9", &labels).is_err());
    }
    #[test]
    fn print_jobs() {
        let mut s = Settings { embosser: "index-basic-d-v5".into(), paper: "a4".into(), ..Default::default() };
        let pages = vec![vec!["\u{2801}".to_string()], vec!["\u{2803}".to_string()]];
        let (bytes, sends, panel) = s.job(&pages).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        // the layout command for the whole paper (the margins are in the pages), margins added, Ctrl+Z at the end
        assert!(text.starts_with("\u{1b}DBT0,TD0,LS50,DP1,PN0,CH30,LP27,BI0,TM0;"), "{text:?}");
        // Basic-D's A4 (30 × 27): margins top 0, left 1 — the first line follows the command directly
        assert!(text.contains(",TM0; A\r\n"), "{text:?}");
        assert!(text.ends_with("\x0c\u{1a}") && sends == 1 && panel.is_empty());
        s.embosser = "braillo-200".into(); s.copies = 2;
        let (_, sends, panel) = s.job(&pages).unwrap();
        assert_eq!(sends, 2);
        assert!(panel.contains("ตัวอักษร"));
    }
}
