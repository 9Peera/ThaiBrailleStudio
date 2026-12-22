//! Thai Braille Studio 1.0: open a text, a score (MusicXML, .mxl, ABC) or Thai notation, see its braille
//! pages, emboss them or save them as BRF/PEF; settings for the embosser, paper, layout and book; tactile
//! graphics from pictures. The rules are built into the program (tbs feature builtin-rules).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tbs::settings::{select_pages, Settings};
use tbs::{builtin, cells, document, paper, tactile, RuleSet};

/// Rule sets loaded so far (loading the lexicon takes a moment, so each set is loaded once).
#[derive(Default, Clone)]
struct Sets(Arc<Mutex<HashMap<String, RuleSet>>>);

#[derive(Serialize)]
struct Choice { name: String, label: String }

#[derive(Serialize)]
struct PaperView { id: String, label: String }

#[derive(Serialize)]
struct EmbosserView { id: String, name: String, maker: String, duplex: bool, driver: bool, papers: Vec<PaperView> }

#[derive(Serialize)]
struct SettingsView { settings: Settings, rules: Vec<Choice>, embossers: Vec<EmbosserView>, area: String, cells: usize, lines: usize }

fn view(s: Settings) -> SettingsView {
    let a = s.area();
    let (area, cells, lines) = (a.summary(), a.cells, a.lines);
    SettingsView {
        cells, lines,
        rules: builtin::CHOICES.iter().map(|n| Choice { name: n.to_string(), label: builtin::label(n) }).collect(),
        embossers: paper::embossers().into_iter().map(|e| EmbosserView {
            id: e.id.into(), name: paper::display(e.name), maker: paper::display(e.maker), duplex: e.duplex, driver: e.through_driver(),
            papers: e.papers.iter().map(|p| PaperView { id: p.id.into(), label: p.label() }).collect(),
        }).collect(),
        area, settings: s,
    }
}

#[tauri::command]
fn settings_get() -> SettingsView { view(Settings::load()) }

/// The interface language ("th" or "en") the window chose from the setting, for the program's messages.
#[tauri::command]
fn ui_language_set(lang: String) { tbs::i18n::set(&lang); }

#[derive(Serialize)]
struct Heading { level: usize, id: String, text: String }

#[derive(Serialize)]
struct Manual { html: String, toc: Vec<Heading> }

/// The user manual ("th" or "en") as HTML, with its headings for the table of contents.
#[tauri::command]
fn manual(lang: String) -> Manual {
    let md = tbs::i18n::manual(&lang);
    Manual {
        html: tbs::i18n::markdown_html(md),
        toc: tbs::i18n::markdown_headings(md).into_iter().map(|(level, id, text)| Heading { level, id, text }).collect(),
    }
}

/// Saves the settings; returns them with the text area worked out again.
#[tauri::command]
fn settings_set(settings: Settings) -> Result<SettingsView, String> {
    let mut s = settings;
    let e = s.embosser();
    if !e.papers.iter().any(|p| p.id == s.paper) { s.paper = e.papers[0].id.into(); }
    s.save()?;
    Ok(view(s))
}

#[derive(Serialize)]
struct Converted {
    /// "text", "music" or "thai-music"
    kind: &'static str,
    name: String,
    pages: Vec<Vec<String>>,
    dots: Vec<Vec<String>>,
    labels: Vec<String>,
    volumes: usize,
    checks: Vec<String>,
    report: String,
    area: String,
    review: Vec<tbs::format::Review>,
    paras: Vec<Vec<isize>>,
    paragraphs: Vec<tbs::format::ParaInfo>,
    /// The text area (cells per line, lines per page) of the settings.
    cells: usize,
    lines: usize,
    /// The volume of each page.
    page_volumes: Vec<usize>,
    /// The text laid out (kept for the .brf.tbs beside a saved BRF).
    source: String,
}

/// A braille file (BRF, PEF, Unicode braille text): shown as it is, not translated.
fn braille_file(name: &str, bytes: &[u8]) -> bool {
    let n = name.to_ascii_lowercase();
    if n.ends_with(".brf") || n.ends_with(".pef") { return true }
    if !(n.ends_with(".txt") || n.ends_with(".brl")) { return false }
    let t = document::decode(bytes);
    let cells = t.chars().filter(|c| ('\u{2800}'..='\u{28ff}').contains(c)).count();
    cells > 0 && cells * 2 > t.chars().filter(|c| !c.is_whitespace()).count()
}

fn with_set<T>(sets: &Sets, name: &str, f: impl FnOnce(&mut RuleSet) -> T) -> Result<T, String> {
    let mut cache = sets.0.lock().map_err(|_| tbs::tr!("ชุดกฎใช้งานไม่ได้", "The rule set cannot be used").to_string())?;
    if !cache.contains_key(name) {
        let rs = builtin::load(name).map_err(|e| tbs::trf!("โหลดชุดกฎ {name} ไม่ได้: {e}", "Could not load the rule set {name}: {e}"))?;
        cache.insert(name.to_string(), rs);
    }
    Ok(f(cache.get_mut(name).unwrap()))
}

/// Reads a file and lays it out on braille pages with the settings.
#[tauri::command]
async fn convert(sets: tauri::State<'_, Sets>, path: String, thai_music: bool) -> Result<Converted, String> {
    let sets = sets.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = Settings::load();
        let bytes = std::fs::read(&path).map_err(|e| tbs::trf!("เปิดไฟล์ไม่ได้: {e}", "Could not open the file: {e}"))?;
        let p = std::path::Path::new(&path);
        let file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let name = shown_name(&path).unwrap_or_else(|| file.clone());
        let mut opts = s.options(p.parent().map(|x| x.to_path_buf()), thai_music);
        // OCR for scanned PDF pages and pictures, when one is set up
        opts.ocr = tbs_ocr::engine(&tbs_ocr::Config::from_settings(&s)).ok().flatten().map(tbs_ocr::reader);
        opts.overrides = document::load_overrides(p);
        opts.corrections = tbs::corrections::active(Some(p), &s.rules, &s.team_folder);
        opts.pictures = s.picture_policy(&tbs::pictures::document(p));
        let kind = match document::kind_of(&file, &bytes, thai_music) {
            document::Kind::Text => "text",
            document::Kind::Music => "music",
            document::Kind::ThaiMusic => "thai-music",
            document::Kind::Document => "document",
        };
        let a = s.area();
        if braille_file(&file, &bytes) {
            let pages = tbs::back::read_pages(&bytes)?;
            let dots = pages.iter().map(|p| p.iter().map(|l| cells::dots_of(l.trim_end_matches('\u{2800}'))).collect()).collect();
            return Ok(Converted { kind: "braille", name, dots, labels: (1..=pages.len()).map(|n| n.to_string()).collect(), volumes: 1, checks: vec![], report: String::new(),
                area: a.summary(), review: vec![], paras: pages.iter().map(|p| vec![-1; p.len()]).collect(), paragraphs: vec![], page_volumes: vec![1; pages.len()], source: String::new(), pages, cells: a.cells, lines: a.lines });
        }
        let laid = with_set(&sets, &s.rules, |rs| document::layout(rs, &file, &bytes, &opts))??;
        // the back-translation index ready for Enter, F2 and Ctrl+T (it takes a few seconds to build)
        let rules = s.rules.clone();
        std::thread::spawn(move || { let _ = tbs::back::Back::of(&rules); });
        let dots = laid.pages.iter().map(|p| p.iter().map(|l| cells::dots_of(l.trim_end_matches('\u{2800}'))).collect()).collect();
        Ok(Converted { kind, name, dots, labels: laid.labels, volumes: laid.volumes, checks: laid.checks, report: laid.report, area: s.area().summary(), pages: laid.pages,
            review: laid.review, paras: laid.paras, paragraphs: laid.paragraphs, cells: a.cells, lines: a.lines, page_volumes: laid.page_volumes, source: laid.source })
    }).await.map_err(|e| e.to_string())?
}

// ───────── simulated braille ─────────

/// Braille pages drawn as dots (ซิมเบรลล์) for the screen or an ordinary printer: the settings' layout, size
/// and dot places unless given (`layout`, `scale`, `shadow`); `print` holds the print of each line.
#[tauri::command]
fn simbraille(pages: Vec<Vec<String>>, labels: Vec<String>, print: Option<Vec<Vec<String>>>, title: String, layout: Option<String>, scale: Option<f64>, shadow: Option<bool>) -> String {
    let s = Settings::load();
    let mut o = s.simbraille();
    if let Some(l) = layout { o.layout = tbs::simbraille::Layout::parse(&l); }
    if let Some(k) = scale { o.scale = k.clamp(0.5, 6.0); }
    if let Some(b) = shadow { o.shadow = b; }
    tbs::simbraille::body(&title, &labels, &pages, print.as_deref(), &o)
}

// ───────── back-translation ─────────

/// Each braille line as print (for the view with print under the braille, and the editor's F6).
#[tauri::command]
async fn back_lines(lines: Vec<String>) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let b = tbs::back::Back::of(&Settings::load().rules)?;
        let mut en = false;
        let mut r = tbs::back::Read::default();
        Ok(lines.iter().enumerate().map(|(i, l)| b.line(l.trim_end_matches('\u{2800}').trim_start_matches('\u{2800}'), i, &mut en, &mut r)).collect())
    }).await.map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct BackText { text: String, choices: Vec<tbs::back::Choice>, unread: usize }

/// Braille pages as print text: paragraphs joined, page numbers dropped; `english` holds the reader's choice
/// for words read both as Thai and as English.
#[tauri::command]
async fn back_pages(pages: Vec<Vec<String>>, english: HashMap<String, bool>, path: Option<String>) -> Result<BackText, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // a BRF saved with its text: read back exactly
        if let Some(p) = path.filter(|p| p.to_lowercase().ends_with(".brf")) {
            if let Some(t) = document::sidecar_text(std::path::Path::new(&p), &document::to_brf(&pages)) {
                return Ok(BackText { text: t, choices: vec![], unread: 0 });
            }
        }
        let b = tbs::back::Back::of(&Settings::load().rules)?;
        let s = Settings::load();
        let words = tbs::corrections::back_words(&tbs::corrections::active(None, &s.rules, &s.team_folder));
        let r = b.pages_corrected(&pages, english, words);
        let mut choices = r.choices;
        choices.dedup_by(|a, b| a.cells == b.cells);
        Ok(BackText { text: r.text, choices, unread: r.unread })
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn save_text(path: String, text: String) -> Result<(), String> {
    std::fs::write(&path, text.replace('\n', "\r\n")).map_err(|e| tbs::trf!("บันทึกไม่ได้: {e}", "Could not save: {e}"))
}

// ───────────────────────────── OCR ─────────────────────────────

/// The Typhoon API key: saved encrypted, apart from the settings (an empty key removes it).
#[tauri::command]
fn ocr_key_save(key: String) -> Result<String, String> {
    tbs_ocr::key::save(&key)?;
    Ok(match tbs_ocr::key::hint() { Some(h) => tbs::trf!("บันทึก API key ({h}) แล้ว", "API key ({h}) saved"), None => tbs::tr!("ลบ API key แล้ว", "API key deleted").into() })
}

/// Which OCR engine opening a scan would use now, and the key's last characters.
#[tauri::command]
fn ocr_status() -> String {
    let s = Settings::load();
    let key = tbs_ocr::key::hint().map(|h| tbs::trf!("มี API key ({h})", "API key ({h})")).unwrap_or_else(|| tbs::tr!("ยังไม่มี API key", "No API key").into());
    match tbs_ocr::engine(&tbs_ocr::Config::from_settings(&s)) {
        Ok(Some(e)) => tbs::tr!("PDF สแกนและภาพจะอ่านด้วย {} · {}", "Scanned PDFs and pictures will be read with {} · {}", e.name(), key),
        Ok(None) => tbs::trf!("ไม่มีตัวอ่าน OCR: ใส่ API key ของ Typhoon หรือติดตั้ง Tesseract · {key}", "No OCR reader: enter a Typhoon API key or install Tesseract · {key}"),
        Err(e) => format!("{e} · {key}"),
    }
}

/// Typhoon OCR: the key and the server answer, and which models it has.
#[tauri::command]
async fn ocr_test() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let s = Settings::load();
        let mut c = tbs_ocr::Config::from_settings(&s);
        if c.kind == "tesseract" || (c.kind != "typhoon" && tbs_ocr::key::load().is_none() && c.url.trim().is_empty()) {
            c.kind = "tesseract".into();
            let t = tbs_ocr::Tesseract::new(&c)?;
            return Ok(tbs::tr!("พบ {}", "Found {}", tbs_ocr::Engine::name(&t)));
        }
        let t = tbs_ocr::Typhoon::new(&c)?;
        let models = t.models()?;
        Ok(if models.is_empty() { tbs::tr!("เชื่อมต่อได้", "Connected").into() } else { tbs::tr!("เชื่อมต่อได้ โมเดลที่ใช้ได้: {}", "Connected. Models: {}", models.join(", ")) })
    }).await.map_err(|e| e.to_string())?
}

// ───────────────────────────── corrections ─────────────────────────────

/// A correction kept: "document" (beside the file), "user" (all my documents), "team" (mine, and sent to the
/// team for approval).
#[tauri::command]
fn correction_save(path: Option<String>, kind: String, source: String, result: String, scope: String) -> Result<String, String> {
    use tbs::corrections::{Kind, Rule};
    let s = Settings::load();
    let kind = match kind.as_str() { "text" => Kind::Text, "back" => Kind::Back, _ => Kind::Braille };
    let result = if kind == Kind::Braille { tbs::report::dots_to_cells(&result)? } else { result.trim().to_string() };
    let source = source.trim().to_string();
    if source.is_empty() || result.is_empty() { return Err(tbs::tr!("ใส่คำและสิ่งที่ถูกต้องก่อน", "Enter the word and the correct form first").into()) }
    let r = Rule { kind, source: source.clone(), result, rules: if kind == Kind::Text { "*".into() } else { s.rules.clone() }, by: s.user_name.clone(), date: today(), ..Default::default() };
    match scope.as_str() {
        "document" => { let p = path.ok_or(tbs::tr!("เอกสารนี้ยังไม่ได้บันทึกเป็นไฟล์", "This document is not saved as a file yet"))?; tbs::corrections::save_document(std::path::Path::new(&p), r)?; Ok(format!("จำคำแก้ \"{source}\" ไว้กับเอกสารนี้แล้ว")) }
        "team" => {
            tbs::corrections::save_user(r.clone())?;
            let t = tbs::corrections::Team::new(&s.team_folder).ok_or(tbs::tr!("ยังไม่ได้ตั้งโฟลเดอร์คำแก้ร่วมของทีม (หน้าคำแก้)", "The team corrections folder is not set (Corrections window)"))?;
            t.propose(&[r], &s.user_name)?;
            Ok(tbs::trf!("จำคำแก้ \"{source}\" และส่งให้ทีมพิจารณาแล้ว", "Remembered the correction \"{source}\" and sent it to the team"))
        }
        _ => { tbs::corrections::save_user(r)?; Ok(tbs::trf!("จำคำแก้ \"{source}\" สำหรับทุกเอกสารของคุณแล้ว", "Remembered the correction \"{source}\" for all your documents")) }
    }
}

#[derive(Serialize)]
struct CorrectionsView { user: Vec<tbs::corrections::Rule>, team: Vec<tbs::corrections::Rule>, pending: Vec<tbs::corrections::Proposal>, team_folder: String, user_name: String, approver: bool, team_reachable: bool }

#[tauri::command]
fn corrections_view() -> CorrectionsView {
    let s = Settings::load();
    let t = tbs::corrections::Team::new(&s.team_folder);
    CorrectionsView {
        user: tbs::corrections::user(),
        team: t.as_ref().map(|t| t.approved()).unwrap_or_default(),
        pending: if s.approver { t.as_ref().map(|t| t.pending()).unwrap_or_default() } else { vec![] },
        team_reachable: t.as_ref().map_or(false, |t| t.folder.is_dir()),
        team_folder: s.team_folder, user_name: s.user_name, approver: s.approver,
    }
}

#[tauri::command]
fn corrections_team(folder: String, name: String, approver: bool) -> Result<(), String> {
    let mut s = Settings::load();
    s.team_folder = folder.trim().to_string();
    s.user_name = name.trim().to_string();
    s.approver = approver;
    s.save()
}

#[tauri::command]
fn correction_remove(kind: tbs::corrections::Kind, source: String, team: bool) -> Result<(), String> {
    if team {
        let s = Settings::load();
        tbs::corrections::Team::new(&s.team_folder).ok_or(tbs::tr!("ยังไม่ได้ตั้งโฟลเดอร์ของทีม", "The team folder is not set"))?.remove(kind, &source)
    } else { tbs::corrections::remove_user(kind, &source) }
}

#[tauri::command]
fn corrections_propose_all() -> Result<String, String> {
    let s = Settings::load();
    let t = tbs::corrections::Team::new(&s.team_folder).ok_or(tbs::tr!("ยังไม่ได้ตั้งโฟลเดอร์คำแก้ร่วมของทีม", "The team corrections folder is not set"))?;
    let n = t.propose(&tbs::corrections::user(), &s.user_name)?;
    Ok(tbs::trf!("ส่งคำแก้ใหม่ {n} คำให้ทีมพิจารณาแล้ว", "Sent {n} new corrections to the team"))
}

#[tauri::command]
fn corrections_decide(items: Vec<(String, tbs::corrections::Rule)>, approve: bool) -> Result<String, String> {
    let s = Settings::load();
    let t = tbs::corrections::Team::new(&s.team_folder).ok_or(tbs::tr!("ยังไม่ได้ตั้งโฟลเดอร์ของทีม", "The team folder is not set"))?;
    let n = t.decide(&items, approve, &s.user_name)?;
    Ok(if approve { tbs::trf!("อนุมัติ {n} คำแล้ว", "Approved {n}") } else { tbs::trf!("ไม่อนุมัติ {n} คำแล้ว", "Rejected {n}") })
}

#[tauri::command]
fn corrections_export(path: String) -> Result<String, String> { tbs::corrections::export(std::path::Path::new(&path)).map(|n| tbs::trf!("ส่งออกคำแก้ {n} คำแล้ว", "Exported {n} corrections")) }

#[tauri::command]
fn corrections_import(path: String) -> Result<String, String> { tbs::corrections::import(std::path::Path::new(&path)).map(|n| tbs::trf!("เพิ่มคำแก้ใหม่ {n} คำแล้ว", "Added {n} new corrections")) }

/// The braille of a word with the rules of the settings (for the correction dialog).
#[tauri::command]
fn word_braille(sets: tauri::State<Sets>, text: String) -> Result<Live, String> {
    let rules = Settings::load().rules;
    let c = with_set(&sets, &rules, |s| s.translate(&text).cells)?;
    Ok(Live { dots: cells::dots_of(&c), cells: c })
}

#[derive(Serialize)]
struct FormatChoice { word: &'static str, label: &'static str }

/// The paragraph formats offered by F4.
#[tauri::command]
fn formats() -> Vec<FormatChoice> { tbs::format::FORMATS.iter().enumerate().map(|(k, (w, _))| FormatChoice { word: w, label: tbs::format::format_label(k) }).collect() }

/// Keeps a paragraph format chosen by hand beside the document (<name>.tbs-format.json); the source is not changed.
#[tauri::command]
fn format_set(path: String, key: String, format: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    let mut list = document::load_overrides(p);
    document::set_override(&mut list, &key, &format);
    document::save_overrides(p, &list)
}

/// Saves pages: "brf" (braille ASCII for embossers), "pef" (Portable Embosser Format) or "txt" (Unicode braille).
#[tauri::command]
fn save(path: String, pages: Vec<Vec<String>>, format: String, title: String, volumes: Option<Vec<usize>>, source: Option<String>) -> Result<String, String> {
    let text = match format.as_str() {
        "txt" => document::to_unicode(&pages),
        "pef" => {
            let s = Settings::load();
            let a = s.area();
            let f = tbs::format::Formatted { pages: pages.iter().map(|p| tbs::format::Page { lines: p.clone(), ..Default::default() }).collect(), ..Default::default() };
            tbs::format::to_pef(&f, a.cells, a.lines, &title, "th", s.duplex, "")
        }
        _ => document::to_brf(&pages),
    };
    std::fs::write(&path, &text).map_err(|e| tbs::trf!("บันทึกไม่ได้: {e}", "Could not save: {e}"))?;
    let mut done = vec![];
    if format == "brf" {
        // the text, so that the braille reads back exactly (not when the braille was edited)
        if let Some(src) = source.filter(|s| !s.is_empty()) {
            let _ = std::fs::write(format!("{path}.tbs"), document::sidecar(&text, &src, &Settings::load().rules));
        }
        // a BRF per volume
        if let Some(v) = volumes {
            let p = std::path::Path::new(&path);
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            for (n, b) in document::volume_brfs(&pages, &v) {
                let f = p.with_file_name(tbs::trf!("{stem} เล่ม {n}.brf", "{stem} volume {n}.brf"));
                std::fs::write(&f, b).map_err(|e| tbs::trf!("บันทึกเล่ม {n} ไม่ได้: {e}", "Could not save volume {n}: {e}"))?;
                done.push(f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            }
        }
    }
    Ok(if done.is_empty() { String::new() } else { tbs::tr!("และไฟล์แยกเล่ม {}", "and the volume files {}", done.join(", ")) })
}

#[tauri::command]
fn printers() -> Vec<String> { tbs_print::printers() }

#[derive(Serialize)]
struct PrintPlan { ready: bool, pages: usize, summary: String, panel: String }

/// What a print would do: the pages chosen, the paper and margins, what to set on the embosser.
#[tauri::command]
fn print_plan(labels: Vec<String>, selection: String) -> Result<PrintPlan, String> {
    let s = Settings::load();
    let chosen = select_pages(&selection, &labels)?;
    let e = s.embosser();
    let a = s.area();
    let how = if e.id == "generic" { tbs::tr!("ยังไม่ได้เลือกรุ่นเครื่องพิมพ์ในหน้าตั้งค่า", "No embosser model chosen in Settings").to_string() } else { tbs::tr!("{} บน {}", "{} on {}", tbs::paper::display(e.name), a.paper.label()) };
    let panel = if e.id == "generic" { tbs::tr!("เลือกรุ่นเครื่องพิมพ์และคิวพิมพ์ในหน้าตั้งค่าก่อน (Ctrl+,)", "Choose the embosser model and print queue in Settings first (Ctrl+,)").to_string() }
        else if s.printer.is_empty() { tbs::tr!("ยังไม่ได้เลือกเครื่องพิมพ์ใน Windows (คิวพิมพ์) ในหน้าตั้งค่า", "No Windows printer (print queue) chosen in Settings").to_string() }
        else if e.sends_layout() || e.through_driver() { String::new() }
        else { tbs::tr!("ตั้งขนาดหน้าที่เครื่องเป็น {} ตัวอักษร × {} บรรทัด", "Set the page size on the embosser to {} cells × {} lines", a.paper.cells, a.paper.lines) };
    let ready = e.id != "generic" && !s.printer.is_empty();
    Ok(PrintPlan { ready, pages: chosen.len(), summary: format!("{how} · {} · {}{}", a.summary(), tbs::tr!("{} ชุด", "{} copies", s.copies.max(1)), if s.duplex && e.duplex { tbs::tr!(" · สองหน้า", " · double-sided") } else { "" }), panel })
}

/// Embosses the chosen pages with the settings' embosser and print queue.
#[tauri::command]
async fn print(pages: Vec<Vec<String>>, labels: Vec<String>, selection: String, title: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let s = Settings::load();
        let chosen: Vec<Vec<String>> = select_pages(&selection, &labels)?.into_iter().map(|i| pages[i].clone()).collect();
        emboss(&s, &chosen, &title)
    }).await.map_err(|e| e.to_string())?
}

/// Pages sent to the embosser of the settings: a RAW job, or dots drawn through its driver.
fn emboss(s: &Settings, chosen: &[Vec<String>], title: &str) -> Result<String, String> {
    {
        let e = s.embosser();
        if e.id == "generic" { return Err(tbs::tr!("เลือกรุ่นเครื่องพิมพ์ในหน้าตั้งค่าก่อน", "Choose the embosser model in Settings first").into()); }
        if e.through_driver() {
            let a = s.area();
            let p = &a.paper;
            let g = s.geometry();
            let left = (p.width_mm - p.cells as f64 * g.cell) / 2.0 + a.left as f64 * g.cell;
            let top = (p.height_mm - p.lines as f64 * g.line) / 2.0 + a.top as f64 * g.line;
            let dots = tbs_print::braille_dot_pages_sized(chosen, p.width_mm, p.height_mm, left, top, g);
            for _ in 0..s.copies.max(1) { tbs_print::draw(&s.printer, title, &dots)?; }
        } else {
            let (bytes, times, _) = s.job(chosen)?;
            tbs_print::send_raw(&s.printer, title, &bytes, times)?;
        }
        Ok(tbs::tr!("ส่ง {} หน้าไปที่ {} แล้ว", "Sent {} pages to {}", chosen.len(), s.printer))
    }
}

// ───────────────────────────── a whole folder ─────────────────────────────

static BATCH_STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Serialize)]
struct BatchList { output: String, items: Vec<tbs::batch::Item> }

/// The documents of a folder, with what the list in the output folder says of them (from an earlier day).
#[tauri::command]
fn batch_scan(folder: String, subfolders: bool, output: Option<String>) -> Result<BatchList, String> {
    let input = std::path::PathBuf::from(&folder);
    if !input.is_dir() { return Err(tbs::tr!("ไม่พบโฟลเดอร์นี้", "This folder was not found").into()) }
    let out = output.filter(|o| !o.trim().is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| tbs::batch::default_output(&input));
    let old = tbs::batch::load_list(&out);
    let items = tbs::batch::files(&input, subfolders, &out).into_iter().map(|f| {
        let name = f.display().to_string();
        old.iter().find(|i| i.file == name).cloned().unwrap_or(tbs::batch::Item { file: name, status: "รอ".into(), ..Default::default() })
    }).collect();
    Ok(BatchList { output: out.display().to_string(), items })
}

#[derive(Clone, Serialize)]
struct BatchProgress { index: usize, total: usize, item: tbs::batch::Item }

/// The files translated one by one (progress as "batch-progress" events); the list saved after each.
#[tauri::command]
async fn batch_run(app: tauri::AppHandle, sets: tauri::State<'_, Sets>, folder: String, output: String, files: Vec<String>) -> Result<Vec<tbs::batch::Item>, String> {
    use tauri::Emitter;
    let sets = sets.inner().clone();
    BATCH_STOP.store(false, std::sync::atomic::Ordering::SeqCst);
    tauri::async_runtime::spawn_blocking(move || {
        let s = Settings::load();
        let (input, out) = (std::path::PathBuf::from(&folder), std::path::PathBuf::from(&output));
        let ocr = tbs_ocr::engine(&tbs_ocr::Config::from_settings(&s)).ok().flatten().map(tbs_ocr::reader);
        let mut list = tbs::batch::load_list(&out);
        let mut done = vec![];
        for (k, f) in files.iter().enumerate() {
            if BATCH_STOP.load(std::sync::atomic::Ordering::SeqCst) { break }
            let it = with_set(&sets, &s.rules, |rs| tbs::batch::translate(rs, &s, &input, &out, std::path::Path::new(f), ocr.clone()))?;
            match list.iter_mut().find(|x| x.file == it.file) { Some(old) => { let printed = old.printed.clone(); *old = it.clone(); old.printed = printed; } None => list.push(it.clone()) }
            tbs::batch::save_list(&out, &list)?;
            let _ = app.emit("batch-progress", BatchProgress { index: k, total: files.len(), item: it.clone() });
            done.push(it);
        }
        Ok(done)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn batch_stop() { BATCH_STOP.store(true, std::sync::atomic::Ordering::SeqCst); }

/// The BRFs sent to the embosser one after another (the same pages of each: "" for all); what was printed is
/// noted in the list.
#[tauri::command]
async fn batch_print(output: String, files: Vec<String>, selection: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let s = Settings::load();
        let out = std::path::PathBuf::from(&output);
        let mut list = tbs::batch::load_list(&out);
        let mut sent = 0;
        let when = { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) + 7 * 3600; let (h, m) = ((t / 3600) % 24, (t / 60) % 60); format!("{} {h:02}:{m:02}", today()) };
        for f in &files {
            let Some(item) = list.iter_mut().find(|i| i.file == *f) else { continue };
            if item.brf.is_empty() { continue }
            let bytes = std::fs::read(&item.brf).map_err(|e| format!("{}: {e}", item.brf))?;
            let pages = tbs::back::read_pages(&bytes)?;
            let labels: Vec<String> = (1..=pages.len()).map(|n| n.to_string()).collect();
            let chosen: Vec<Vec<String>> = select_pages(&selection, &labels)?.into_iter().map(|i| pages[i].clone()).collect();
            let title = std::path::Path::new(&item.brf).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            emboss(&s, &chosen, &title)?;
            tbs::batch::mark_printed(item, &selection, &when);
            sent += chosen.len();
        }
        tbs::batch::save_list(&out, &list)?;
        Ok(tbs::tr!("ส่งพิมพ์ {} ไฟล์ {} หน้าไปที่ {} แล้ว", "Sent {} files, {} pages, to {}", files.len(), sent, s.printer))
    }).await.map_err(|e| e.to_string())?
}

/// A folder opened in the file manager.
#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.is_dir() { return Err(tbs::tr!("ไม่พบโฟลเดอร์", "Folder not found").into()) }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(p).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(p).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

#[derive(Serialize, Deserialize)]
struct TactileView { rows: Vec<String>, preview: String, description: String, marker: String }

fn base64(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 { s.push(if k <= c.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' }); }
    }
    s
}

/// A picture as a braille graphic: its rows, a preview, a description and the marker for a document.
/// Labels of the options in braille: (column, line, cells), wrapped at the graphic's width.
fn label_cells(sets: &Sets, rules: &str, o: &tactile::Options, cells: usize) -> Result<Vec<(usize, usize, Vec<String>)>, String> {
    o.labels.iter().filter(|l| l.col <= cells).map(|l| {
        let c = with_set(sets, rules, |rs| rs.translate(&l.text).cells)?;
        let room = (cells + 1 - l.col).max(1);
        let ch: Vec<char> = c.chars().collect();
        Ok((l.col, l.row, ch.chunks(room).map(|x| x.iter().collect()).collect()))
    }).collect()
}

/// Rows of cells as a grid of dots (for the preview).
fn rows_dots(rows: &[String], cells: usize) -> tactile::Dots {
    let mut d = tactile::Dots::new(cells.max(1) * 2, rows.len().max(1) * 3);
    for (r, line) in rows.iter().enumerate() {
        for (c, ch) in line.chars().enumerate() {
            let b = (ch as u32).wrapping_sub(0x2800);
            if b > 0xff { continue }
            for (bit, x, y) in [(1, 0, 0), (2, 0, 1), (4, 0, 2), (8, 1, 0), (16, 1, 1), (32, 1, 2)] {
                if b & bit != 0 { d.set((c * 2 + x) as isize, (r * 3 + y) as isize, true); }
            }
        }
    }
    d
}

#[tauri::command]
fn tactile_preview(sets: tauri::State<Sets>, path: String, options: String, cells: usize, lines: usize, caption: String) -> Result<TactileView, String> {
    let img = tactile::Gray::load(std::path::Path::new(&path))?;
    let (o, _) = tactile::Options::parse(&options)?;
    let cells = cells.max(2);
    let mut rows = tactile::to_cells(&img, &o, cells, lines.max(1), false);
    let rules = Settings::load().rules;
    tactile::place_labels(&mut rows, &label_cells(&sets, &rules, &o, cells)?, cells);
    let dots = rows_dots(&rows, cells);
    let quoted = if path.contains(' ') { format!("\"{path}\"") } else { path.clone() };
    let words = o.words();
    let marker = format!("[[ภาพนูน {quoted}{}{}{}]]", if words.is_empty() { "" } else { " " }, words, if caption.trim().is_empty() { String::new() } else { format!(" {}", caption.trim()) });
    Ok(TactileView { rows, preview: format!("data:image/png;base64,{}", base64(&dots.preview(6).png())), description: dots.describe(0.0), marker })
}

/// A braille graphic embossed (rows of cells, caption first) or saved as BRF.
#[tauri::command]
async fn tactile_output(sets: tauri::State<'_, Sets>, rows: Vec<String>, caption: String, below: Option<bool>, to: String) -> Result<String, String> {
    let sets = sets.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = Settings::load();
        let a = s.area();
        let mut cap: Vec<String> = vec![];
        if !caption.trim().is_empty() {
            let c = with_set(&sets, &s.rules, |rs| rs.translate(caption.trim()).cells)?;
            let ch: Vec<char> = c.chars().collect();
            cap.extend(ch.chunks(a.cells.max(1)).map(|x| x.iter().collect::<String>()));
        }
        let mut lines: Vec<String> = vec![];
        if below.unwrap_or(false) { lines.extend(rows); if !cap.is_empty() { lines.push(String::new()); } lines.extend(cap); }
        else { lines.extend(cap); lines.extend(rows); }
        let pages: Vec<Vec<String>> = lines.chunks(a.lines.max(1)).map(|c| c.to_vec()).collect();
        if to == "print" {
            let (bytes, times, _) = s.job(&pages)?;
            tbs_print::send_raw(&s.printer, "ภาพนูน", &bytes, times)?;
            Ok(tbs::tr!("ส่งภาพนูน {} หน้าไปที่ {} แล้ว", "Sent the tactile graphic, {} pages, to {}", pages.len(), s.printer))
        } else {
            std::fs::write(&to, document::to_brf(&pages)).map_err(|e| e.to_string())?;
            Ok(tbs::trf!("บันทึก {to} แล้ว", "Saved {to}"))
        }
    }).await.map_err(|e| e.to_string())?
}

/// A picture embossed at high resolution through the graphics printer's driver (or its test page).
#[tauri::command]
async fn tactile_hires(sets: tauri::State<'_, Sets>, path: String, options: String, caption: String, test: bool) -> Result<String, String> {
    let sets = sets.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let s = Settings::load();
        let p = s.area().paper;
        let pitch = if s.graphics_pitch > 0.5 { s.graphics_pitch } else { 2.0 };
        let caption_cells = with_set(&sets, &s.rules, |rs| rs.translate(if test { "หน้าทดสอบภาพนูน" } else { caption.trim() }).cells)?;
        let page = if test { tactile::Page::test(&caption_cells, p.width_mm, p.height_mm, pitch) } else {
            let img = tactile::Gray::load(std::path::Path::new(&path))?;
            let (o, _) = tactile::Options::parse(&options)?;
            let g = s.geometry();
            let room = (((p.width_mm - 25.4) / g.cell).floor() as usize).max(2);
            let labels: Vec<(usize, usize, String)> = label_cells(&sets, &s.rules, &o, room)?.into_iter().map(|(c, r, l)| (c, r, l.concat())).collect();
            let mut page = tactile::Page::picture_with(&img, &o, &caption_cells, &labels, g, p.width_mm, p.height_mm, pitch);
            page.shade = s.dot_shade();
            page
        };
        let printer = if s.graphics_printer.is_empty() { s.printer.clone() } else { s.graphics_printer.clone() };
        tbs_print::draw(&printer, "ภาพนูน", &[page])?;
        Ok(tbs::trf!("ส่งภาพความละเอียดสูงไปที่ {printer} แล้ว", "Sent the high-resolution graphic to {printer}"))
    }).await.map_err(|e| e.to_string())?
}

/// A picture to make a tactile graphic of, from Word: --tactile <file> [--picture <key>].
#[derive(Serialize)]
struct TactileStart { path: String, key: Option<String> }

#[tauri::command]
fn initial_tactile() -> Option<TactileStart> {
    let a: Vec<String> = std::env::args().collect();
    let path = a.iter().position(|x| x == "--tactile").and_then(|i| a.get(i + 1)).filter(|p| std::path::Path::new(p).is_file())?.clone();
    let key = a.iter().position(|x| x == "--picture").and_then(|i| a.get(i + 1)).cloned();
    Some(TactileStart { path, key })
}

#[derive(Serialize)]
struct DocPicture { key: String, description: String, path: String, readable: bool, chosen: Option<bool>, options: Option<String> }

/// The pictures of a document (Word, EPUB, DAISY, HTML) with their files and the choice kept for each.
#[tauri::command]
async fn document_pictures(path: String) -> Result<Vec<DocPicture>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path);
        let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if tbs::import::recognise(&name, &bytes).map_or(true, |k| k == "pdf" || k == "image") { return Ok(vec![]) }
        let blocks = tbs::import::read(&name, &bytes, p.parent())?;
        let chosen = tbs::pictures::merged(&tbs::pictures::document(p));
        let folder = tbs::pictures::cache_folder();
        let mut out = vec![];
        let mut seen = std::collections::HashSet::new();
        for b in &blocks {
            let tbs::structured::Block::Para { pictures, images, .. } = b else { continue };
            for (alt, img) in pictures.iter().zip(images.iter()) {
                let Some(img) = img else { continue };
                let key = tbs::pictures::key(img);
                if !seen.insert(key.clone()) { continue }
                let readable = tbs::pictures::readable(img);
                let file = if readable { tbs::pictures::cached(img, &folder)?.to_string_lossy().into_owned() } else { String::new() };
                let c = chosen.get(&key);
                out.push(DocPicture { key, description: alt.trim().to_string(), path: file, readable, chosen: c.map(|c| c.tactile), options: c.map(|c| c.options.clone()) });
            }
        }
        Ok(out)
    }).await.map_err(|e| e.to_string())?
}

/// The choice for a picture of a Word document (by its key): a tactile graphic with these options, or its
/// description only; None forgets it.
#[tauri::command]
fn picture_choose(key: String, tactile: Option<bool>, options: String) -> Result<String, String> {
    if let Some(t) = tactile { tactile::Options::parse(&options)?; tbs::pictures::save_user(&key, Some(tbs::pictures::Choice { tactile: t, options: if t { options } else { String::new() } }))?; }
    else { tbs::pictures::save_user(&key, None)?; }
    Ok(match tactile {
        Some(true) => tbs::tr!("จำแล้ว: ภาพนี้เป็นภาพนูนตามตัวเลือกนี้ แปลเอกสาร Word ใหม่เพื่อดูผล", "Remembered: this picture is a tactile graphic with these options. Translate the Word document again to see it.").into(),
        Some(false) => tbs::tr!("จำแล้ว: ภาพนี้ใช้คำอธิบายแทนภาพนูน", "Remembered: this picture uses its description").into(),
        None => tbs::tr!("ภาพนี้กลับไปใช้ตามการตั้งค่า", "This picture follows the setting again").into(),
    })
}

/// A file given when the program started (double-clicking a .musicxml, .mxl or .abc file).
#[tauri::command]
fn initial_file() -> Option<String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    // a file named after --text, else the first file that is not the value of an option
    if let Some(t) = origin().text.clone() { return Some(t) }
    a.iter().enumerate().find(|(i, x)| !x.starts_with('-') && std::path::Path::new(x).is_file()
        && !(*i > 0 && ["--name", "--goto", "--report", "--correct", "--restore", "--tactile", "--picture"].contains(&a[i - 1].as_str()))).map(|(_, x)| x.clone())
}

// ───────── text from another program (Notepad++, NVDA) and going back to it ─────────

/// --text <file> --name <title> --goto <scintilla|edit>:<window>:<utf8|ansi|utf16>:<offset of the text there>
#[derive(Default)]
struct Origin { text: Option<String>, name: Option<String>, target: Option<Target> }
#[cfg_attr(not(windows), allow(dead_code))]
struct Target { kind: String, window: isize, unit: tbs::goto::Unit, base: usize }

fn origin() -> &'static Origin {
    static O: std::sync::OnceLock<Origin> = std::sync::OnceLock::new();
    O.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        let opt = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
        let target = opt("--goto").and_then(|g| {
            let p: Vec<&str> = g.split(':').collect();
            if p.len() != 4 { return None }
            Some(Target { kind: p[0].into(), window: p[1].parse().ok()?, unit: tbs::goto::Unit::parse(p[2]), base: p[3].parse().ok()? })
        });
        Origin { text: opt("--text").filter(|t| std::path::Path::new(t).is_file()), name: opt("--name").filter(|n| !n.trim().is_empty()), target }
    })
}

/// The name a document is shown and saved under: the program's name for text it sent.
fn shown_name(path: &str) -> Option<String> {
    let o = origin();
    (o.text.as_deref() == Some(path)).then(|| o.name.clone().unwrap_or_else(|| tbs::tr!("ข้อความ", "Text").into()))
}

#[derive(Serialize)]
struct OriginView { name: Option<String>, temp: bool, goto: bool }

#[tauri::command]
fn initial_origin() -> OriginView {
    let o = origin();
    OriginView { name: o.name.clone(), temp: o.text.is_some(), goto: o.target.is_some() }
}

/// Where a word in the braille is in the print: the caret put on it in the program the text came from, or
/// its line and column told.
#[tauri::command]
fn source_place(path: String, line: usize, word: String, nth: usize) -> Result<String, String> {
    let text = document::decode(&std::fs::read(&path).map_err(|e| tbs::trf!("เปิดไฟล์ต้นฉบับไม่ได้: {e}", "Could not open the original file: {e}"))?);
    let o = origin();
    let mine = o.text.as_deref() == Some(path.as_str());
    let unit = o.target.as_ref().filter(|_| mine).map_or(tbs::goto::Unit::Utf16, |t| t.unit);
    let p = tbs::goto::place(&text, line, &word, nth, unit);
    let at = tbs::tr!("บรรทัด {} ตำแหน่ง {}", "line {} position {}", p.line + 1, p.col + 1);
    let what = if p.len > 0 { format!("\"{}\"", word.trim()) } else { tbs::tr!("ต้นย่อหน้า", "the start of the paragraph").into() };
    match o.target.as_ref().filter(|_| mine) {
        Some(t) => {
            // a selection sent from the program counts lines from where it starts
            put_caret(t, t.base + p.offset, p.span)?;
            Ok(tbs::trf!("ไปที่ {what} {at} ของข้อความที่ส่งมา", "Went to {what}, {at} of the text sent"))
        }
        None => Ok(tbs::tr!("{} อยู่ที่ {} ในไฟล์ต้นฉบับ (ใน Notepad กด Ctrl+G แล้วพิมพ์ {} เพื่อไปบรรทัดนั้น)", "{} is at {} in the original file (in Notepad press Ctrl+G and type {} to go to that line)", what, at, p.line + 1)),
    }
}

#[cfg(windows)]
fn put_caret(t: &Target, offset: usize, span: usize) -> Result<(), String> {
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    let w = HWND(t.window as *mut core::ffi::c_void);
    unsafe {
        if !IsWindow(Some(w)).as_bool() { return Err(tbs::tr!("ปิดโปรแกรมหรือเอกสารต้นทางไปแล้ว", "The program or document it came from is closed").into()) }
        let (sel, scroll) = if t.kind == "scintilla" { (2160u32, 2169u32) } else { (0x00B1, 0x00B7) }; // SCI_SETSEL, SCI_SCROLLCARET; EM_SETSEL, EM_SCROLLCARET
        // the caret at the start of the word, the word selected so a screen reader reads it
        SendMessageW(w, sel, Some(WPARAM(offset + span)), Some(LPARAM(offset as isize)));
        SendMessageW(w, scroll, None, None);
        let top = GetAncestor(w, GA_ROOT);
        if IsIconic(top).as_bool() { let _ = ShowWindow(top, SW_RESTORE); }
        let _ = SetForegroundWindow(top);
    }
    Ok(())
}

#[cfg(not(windows))]
fn put_caret(_: &Target, _: usize, _: usize) -> Result<(), String> { Err(tbs::tr!("ย้ายเคอร์เซอร์ในโปรแกรมอื่นได้เฉพาะบน Windows", "Moving the cursor in another program works on Windows only").into()) }

/// What the program was asked to open with (the Word add-in's buttons): "settings", "tactile" or nothing.
// ───────── problem reports ─────────

#[derive(Serialize)]
struct Live { cells: String, dots: String }

/// The braille of a word with a rule set, for the report dialog (as the reporter types).
#[tauri::command]
fn report_translate(sets: tauri::State<Sets>, rules: String, text: String) -> Result<Live, String> {
    if text.trim().is_empty() { return Ok(Live { cells: String::new(), dots: String::new() }) }
    let c = with_set(&sets, &rules, |s| s.translate(&text).cells)?;
    Ok(Live { dots: cells::dots_of(&c), cells: c })
}

/// Braille from dot numbers ("1245-3 0 16") or braille characters.
#[tauri::command]
fn report_dots(dots: String) -> Result<Live, String> {
    let c = tbs::report::dots_to_cells(&dots)?;
    Ok(Live { dots: cells::dots_of(&c), cells: c })
}

#[derive(Serialize)]
struct Made { text: String, subject: String, issue: String, mailto: String, gmail: String, file: String }

fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
    // civil date from days (H. Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02}", yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

/// Completes a report (program, settings, date, the braille the program gives), keeps a copy in the
/// reports folder and gives the text and the links to send it. The contact is remembered.
#[tauri::command]
fn report_make(sets: tauri::State<Sets>, report: tbs::report::Report) -> Result<Made, String> {
    let mut r = report;
    let mut s = Settings::load();
    if r.rules.is_empty() { r.rules = s.rules.clone(); }
    if !r.text.trim().is_empty() {
        let c = with_set(&sets, &r.rules, |set| set.translate(&r.text).cells)?;
        r.got = tbs::report::Braille::from_cells(&c);
    }
    r.want = tbs::report::Braille::from_cells(&r.want.cells);
    r.program = format!("Thai Braille Studio {}", env!("CARGO_PKG_VERSION"));
    r.engine = tbs::VERSION.to_string();
    r.system = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    r.settings = s.report_summary();
    r.date = today();
    if s.report_contact != r.contact { s.report_contact = r.contact.clone(); let _ = s.save(); }
    let text = r.to_text();
    let dir = Settings::default_path().and_then(|p| p.parent().map(|d| d.join("reports"))).unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&dir);
    let n = std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0) + 1;
    let file = dir.join(format!("report-{}-{n}.txt", r.date));
    std::fs::write(&file, &text).map_err(|e| tbs::trf!("บันทึกรายงานไม่ได้: {e}", "Could not save the report: {e}"))?;
    let (mailto, gmail) = r.mail_urls(1500);
    Ok(Made { subject: r.subject(), issue: r.issue_url(6000), mailto, gmail, file: file.display().to_string(), text })
}

/// Opens a link (an issue page, a mail) in the program the system uses for it.
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("mailto:")) { return Err(tbs::tr!("ลิงก์นี้เปิดไม่ได้", "This link cannot be opened").into()) }
    #[cfg(windows)]
    let r = { use std::os::windows::process::CommandExt; std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).creation_flags(0x0800_0000).spawn() };
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(not(any(windows, target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| tbs::trf!("เปิดลิงก์ไม่ได้: {e}", "Could not open the link: {e}"))
}

/// The remembered contact for reports.
#[tauri::command]
fn report_contact() -> String { Settings::load().report_contact }

/// --correct "<word>": the correction dialog with the word (from Word).
#[tauri::command]
fn initial_correct() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--correct").map(|i| a.get(i + 1).cloned().unwrap_or_default())
}

#[tauri::command]
fn initial_report() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--report").map(|i| a.get(i + 1).cloned().unwrap_or_default())
}

#[tauri::command]
fn initial_action() -> Option<String> {
    std::env::args().skip(1).find_map(|a| match a.as_str() { "--settings" => Some("settings".into()), "--tactile" => Some("tactile".into()), "--editor" => Some("editor".into()), "--back" => Some("back".into()), "--words" => Some("words".into()), "--open" => Some("open".into()), "--manual" => Some("manual".into()), _ => None })
}

// ───────────────────────────── backup ─────────────────────────────

#[tauri::command]
fn backup_name() -> String { tbs::backup::default_name(&today()) }

#[tauri::command]
fn backup_save(path: String) -> Result<String, String> {
    let about = format!("Thai Braille Studio {} · {}", env!("CARGO_PKG_VERSION"), today());
    tbs::backup::save(std::path::Path::new(&path), &about).map(|n| tbs::trf!("สำรองการตั้งค่าและคำแก้ {n} คำแล้ว (ไม่มี API key)", "Backed up the settings and {n} corrections (no API key)"))
}

fn restored(r: tbs::backup::Restored) -> String {
    tbs::tr!("ใช้การตั้งค่าจากข้อมูลสำรองแล้ว เพิ่มคำแก้ {} คำ{}", "Settings restored from the backup; {} corrections added{}", r.added, if r.kept > 0 { tbs::tr!(" (มีอยู่แล้ว {} คำ คงของเครื่องนี้ไว้)", " ({} already here, kept as they are)", r.kept) } else { String::new() })
}

#[tauri::command]
fn backup_restore(path: String) -> Result<String, String> { tbs::backup::restore(std::path::Path::new(&path)).map(restored) }

// ───────────────────────────── updates ─────────────────────────────

#[derive(Serialize, Clone)]
struct UpdateView { version: String, current: String, name: String, notes: String, page: String, size: u64, installable: bool }

fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let agent = tbs_ocr::agent(url, std::time::Duration::from_secs(120));
    let r = agent.get(url).set("User-Agent", concat!("ThaiBrailleStudio/", env!("CARGO_PKG_VERSION"))).set("Accept", "application/vnd.github+json")
        .call();
    match r {
        Ok(resp) => { let mut b = vec![]; std::io::Read::read_to_end(&mut resp.into_reader(), &mut b).map_err(|e| e.to_string())?; Ok(b) }
        Err(ureq::Error::Status(404, _)) => Err("404".into()),
        Err(ureq::Error::Status(c, _)) => Err(tbs::trf!("เซิร์ฟเวอร์ตอบ {c}", "The server answered {c}")),
        Err(e) => Err(tbs::trf!("เชื่อมต่ออินเทอร์เน็ตไม่ได้: {e}", "Could not connect to the internet: {e}")),
    }
}

fn latest() -> Result<tbs::update::Release, String> {
    // TBS_UPDATE_URL: another release address, for testing the update without a release
    let url = std::env::var("TBS_UPDATE_URL").unwrap_or_else(|_| tbs::update::LATEST.to_string());
    match http_get(&url) {
        Err(e) if e == "404" => Err(tbs::tr!("ยังไม่มีรุ่นที่เผยแพร่", "No version has been released yet").into()),
        Err(e) => Err(e),
        Ok(b) => tbs::update::parse_release(&String::from_utf8_lossy(&b)),
    }
}

fn this_system() -> (&'static str, &'static str) {
    (if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "macos" } else { "linux" }, std::env::consts::ARCH)
}

/// A new version, if there is one: when asked (`manual`), or once a day when the setting is on (a skipped
/// version not offered again then).
#[tauri::command]
async fn update_check(manual: bool) -> Result<Option<UpdateView>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut s = Settings::load();
        let today = today();
        if !manual && (!s.check_updates || !tbs::update::due(&s.update_checked, &today)) { return Ok(None) }
        let r = latest();
        s.update_checked = today;
        let _ = s.save();
        let r = match r { Ok(r) => r, Err(e) if !manual => { let _ = e; return Ok(None) } Err(e) => return Err(e) };
        let current = env!("CARGO_PKG_VERSION");
        if !tbs::update::newer(&r.version, current) || (!manual && s.skip_version == r.version) { return Ok(None) }
        let (os, arch) = this_system();
        let inst = tbs::update::installer_for(&r, os, arch);
        Ok(Some(UpdateView { version: r.version.clone(), current: current.into(), name: r.name.clone(), notes: r.notes.clone(),
            page: if r.page.is_empty() { tbs::update::PAGE.into() } else { r.page.clone() }, size: inst.map_or(0, |a| a.size),
            installable: inst.is_some_and(|a| tbs::update::checksum_for(&r, a).is_some()) }))
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn update_skip(version: String) -> Result<(), String> { let mut s = Settings::load(); s.skip_version = version; s.save() }

/// The new version downloaded, checked against its SHA-256 and its installer started (Windows); the program
/// then closes so the installer can replace it.
#[derive(Serialize)]
struct Installed { message: String, quit: bool }

#[tauri::command]
async fn update_install(app: tauri::AppHandle) -> Result<Installed, String> {
    use tauri::Emitter;
    let file = tauri::async_runtime::spawn_blocking(move || -> Result<std::path::PathBuf, String> {
        let r = latest()?;
        let (os, arch) = this_system();
        let inst = tbs::update::installer_for(&r, os, arch).ok_or(tbs::tr!("รุ่นนี้ไม่มีตัวติดตั้งสำหรับเครื่องนี้", "This version has no installer for this computer"))?;
        let sums = tbs::update::checksum_for(&r, inst).ok_or(tbs::tr!("รุ่นนี้ไม่มีค่าตรวจสอบ (SHA-256) จึงไม่ติดตั้งอัตโนมัติ", "This version has no SHA-256 checksum, so it is not installed automatically"))?;
        let _ = app.emit("update-progress", tbs::tr!("กำลังดาวน์โหลด {} ({:.1} MB)…", "Downloading {} ({:.1} MB)…", inst.name, inst.size as f64 / 1_048_576.0));
        let bytes = http_get(&inst.url)?;
        let sum = String::from_utf8_lossy(&http_get(&sums.url)?).into_owned();
        let _ = app.emit("update-progress", tbs::tr!("กำลังตรวจสอบไฟล์…", "Checking the file…").to_string());
        tbs::update::verify(&bytes, &sum, &inst.name)?;
        let dir = std::env::temp_dir().join("ThaiBrailleStudio").join("update");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let f = dir.join(&inst.name);
        std::fs::write(&f, &bytes).map_err(|e| tbs::trf!("บันทึกตัวติดตั้งไม่ได้: {e}", "Could not save the installer: {e}"))?;
        Ok(f)
    }).await.map_err(|e| e.to_string())??;
    start_installer(&file)
}

#[cfg(windows)]
fn start_installer(f: &std::path::Path) -> Result<Installed, String> {
    let r = if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("msi")) { std::process::Command::new("msiexec").arg("/i").arg(f).spawn() } else { std::process::Command::new(f).spawn() };
    r.map_err(|e| tbs::trf!("เริ่มตัวติดตั้งไม่ได้: {e}", "Could not start the installer: {e}"))?;
    Ok(Installed { message: tbs::tr!("ตรวจไฟล์ถูกต้องและเริ่มติดตั้งจาก {} แล้ว โปรแกรมจะปิดเพื่อให้ติดตั้งได้", "The file checked out and the installer started from {}. The program closes so it can be installed.", f.display()), quit: true })
}

/// macOS and Linux: the checked installer left for the person to open (a .dmg, .AppImage or .deb).
#[cfg(not(windows))]
fn start_installer(f: &std::path::Path) -> Result<Installed, String> {
    Ok(Installed { message: tbs::tr!("ดาวน์โหลดและตรวจไฟล์ถูกต้องแล้ว อยู่ที่ {} เปิดไฟล์นี้เพื่อติดตั้ง", "Downloaded and checked: {}. Open this file to install.", f.display()), quit: false })
}

#[tauri::command]
fn quit(app: tauri::AppHandle) { app.exit(0) }

/// The release page in the browser (only the project's own pages).
#[tauri::command]
fn open_release_page(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/9Peera/ThaiBrailleStudio/") { return Err(tbs::tr!("ไม่ใช่หน้าของโปรแกรม", "This is not the program's page").into()) }
    #[cfg(windows)]
    let r = std::process::Command::new("explorer").arg(&url).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// "ส่งไปยัง › อักษรเบรลล์ (Thai Braille Studio)" in the user's Send To menu, made once per user the first
/// time the installed program starts (Send To belongs to each user, and the installer may run as another).
/// Removed by the user, it stays removed.
#[cfg(windows)]
fn ensure_send_to() {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let Ok(exe) = std::env::current_exe() else { return };
    // only an installed program (not a build being tried out)
    let installed = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(|v| std::env::var_os(v)).any(|d| exe.starts_with(d));
    let (Some(appdata), Some(marker)) = (std::env::var_os("APPDATA"), Settings::default_path().map(|p| p.with_file_name("sendto-made"))) else { return };
    if !installed || marker.exists() { return }
    let dir = std::path::PathBuf::from(appdata).join("Microsoft").join("Windows").join("SendTo");
    if !dir.is_dir() { return }
    let lnk = dir.join("อักษรเบรลล์ (Thai Braille Studio).lnk");
    let made = unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(exe.to_string_lossy().as_ref()))?;
            link.SetDescription(&HSTRING::from("แปลไฟล์เป็นอักษรเบรลล์ด้วย Thai Braille Studio"))?;
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(lnk.to_string_lossy().as_ref()), true.into())
        })()
    };
    if made.is_ok() {
        if let Some(d) = marker.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = std::fs::write(&marker, "");
    }
}

fn main() {
    #[cfg(windows)]
    std::thread::spawn(ensure_send_to);
    // thai-braille-studio --restore <file.tbsbackup>: for a log-on script setting up the computers of a
    // classroom; no window, the result in the exit code
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--restore") {
        match args.get(i + 1).ok_or_else(|| "--restore <ไฟล์ .tbsbackup>".to_string()).and_then(|p| tbs::backup::restore(std::path::Path::new(p))) {
            Ok(r) => { println!("{}", restored(r)); std::process::exit(0) }
            Err(e) => { eprintln!("{e}"); std::process::exit(2) }
        }
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Sets::default())
        .invoke_handler(tauri::generate_handler![settings_get, settings_set, ui_language_set, manual, convert, save, printers, print_plan, print, tactile_preview, tactile_output, tactile_hires, initial_file, initial_action, initial_report, initial_correct, initial_origin, source_place, initial_tactile, picture_choose, document_pictures, update_check, update_skip, update_install, quit, open_release_page, formats, format_set, correction_save, corrections_view, corrections_team, correction_remove, corrections_propose_all, corrections_decide, corrections_export, corrections_import, word_braille, backup_name, backup_save, backup_restore, batch_scan, batch_run, batch_stop, batch_print, open_folder, ocr_key_save, ocr_status, ocr_test, back_lines, back_pages, simbraille, save_text, report_translate, report_dots, report_make, report_contact, open_url])
        .run(tauri::generate_context!())
        .expect("Thai Braille Studio could not start");
}

#[cfg(test)]
mod tests {
    #[test]
    fn today_is_a_date() {
        let d = super::today();
        assert_eq!(d.len(), 10);
        assert!(d.as_str() >= "2026-01-01" && &d[4..5] == "-");
    }
    #[test]
    fn base64_encodes() {
        assert_eq!(super::base64(b"Man"), "TWFu");
        assert_eq!(super::base64(b"Ma"), "TWE=");
        assert_eq!(super::base64(b"M"), "TQ==");
    }
}
