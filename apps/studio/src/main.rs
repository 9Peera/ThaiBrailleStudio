//! Thai Braille Studio 1.0: open a text, a score (MusicXML, .mxl, ABC) or Thai notation, see its braille
//! pages, save them as BRF. The rules are built into the program (tbs feature builtin-rules).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tbs::{builtin, cells, document, RuleSet};

/// Rule sets loaded so far (loading the lexicon takes a moment, so each set is loaded once).
#[derive(Default, Clone)]
struct Sets(Arc<Mutex<HashMap<String, RuleSet>>>);

#[derive(Serialize)]
struct Choice { name: String, label: String }

/// The rule sets offered, the first being the default.
#[tauri::command]
fn choices() -> Vec<Choice> {
    builtin::CHOICES.iter().map(|n| Choice { name: n.to_string(), label: builtin::describe(n) }).collect()
}

#[derive(Serialize)]
struct Converted {
    /// "text", "music" or "thai-music"
    kind: &'static str,
    /// File name without its folder.
    name: String,
    /// Braille pages (Unicode braille), and the same as dot numbers.
    pages: Vec<Vec<String>>,
    dots: Vec<Vec<String>>,
}

/// Reads a file and lays it out on braille pages with a rule set.
#[tauri::command]
async fn convert(sets: tauri::State<'_, Sets>, path: String, set: String, width: usize, lines: usize, thai_music: bool) -> Result<Converted, String> {
    let sets = sets.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| format!("เปิดไฟล์ไม่ได้: {e}"))?;
        let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut cache = sets.0.lock().map_err(|_| "ชุดกฎใช้งานไม่ได้".to_string())?;
        if !cache.contains_key(&set) {
            let rs = builtin::load(&set).map_err(|e| format!("โหลดชุดกฎ {set} ไม่ได้: {e}"))?;
            cache.insert(set.clone(), rs);
        }
        let rs = cache.get_mut(&set).unwrap();
        let opts = document::Options { width, lines, thai_music, base: std::path::Path::new(&path).parent().map(|p| p.to_path_buf()), ..Default::default() };
        let kind = match document::kind_of(&name, &bytes, thai_music) {
            document::Kind::Text => "text",
            document::Kind::Music => "music",
            document::Kind::ThaiMusic => "thai-music",
        };
        let pages = document::pages(rs, &name, &bytes, &opts)?;
        let dots = pages.iter().map(|p| p.iter().map(|l| cells::dots_of(l.trim_end_matches('\u{2800}'))).collect()).collect();
        Ok(Converted { kind, name, pages, dots })
    }).await.map_err(|e| e.to_string())?
}

/// Saves pages: "brf" (braille ASCII for embossers) or "txt" (Unicode braille).
#[tauri::command]
fn save(path: String, pages: Vec<Vec<String>>, format: String) -> Result<(), String> {
    let text = if format == "txt" { document::to_unicode(&pages) } else { document::to_brf(&pages) };
    std::fs::write(&path, text).map_err(|e| format!("บันทึกไม่ได้: {e}"))
}

/// A file given when the program started (double-clicking a .musicxml, .mxl or .abc file).
#[tauri::command]
fn initial_file() -> Option<String> {
    std::env::args().skip(1).find(|a| !a.starts_with('-') && std::path::Path::new(a).is_file())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Sets::default())
        .invoke_handler(tauri::generate_handler![choices, convert, save, initial_file])
        .run(tauri::generate_context!())
        .expect("Thai Braille Studio could not start");
}
