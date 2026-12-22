//! Translating a whole folder: every document in it (and its subfolders, if asked) laid out with the settings
//! and saved as BRF (with a BRF per volume for books, and the .brf.tbs that lets it read back exactly). The list
//! is kept in the output folder (batch.tsv), with what was printed and when, so the work can go on another day.

use std::path::{Path, PathBuf};

use crate::document;
use crate::settings::Settings;

/// The files that can be translated.
pub const EXTENSIONS: &[&str] = &["txt", "md", "docx", "pdf", "html", "htm", "xhtml", "epub", "png", "jpg", "jpeg", "tif", "tiff", "musicxml", "mxl", "abc"];

/// The output folder by default: "อักษรเบรลล์" in the folder.
pub fn default_output(folder: &Path) -> PathBuf { folder.join("อักษรเบรลล์") }

/// The documents of a folder, in name order; the output folder is left out.
pub fn files(folder: &Path, subfolders: bool, output: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    fn walk(d: &Path, sub: bool, skip: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
        entries.sort();
        for p in entries {
            if p.is_dir() { if sub && p != skip { walk(&p, sub, skip, out); } continue }
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if name.starts_with('~') || name.starts_with('.') { continue }
            if p.extension().map_or(false, |e| EXTENSIONS.contains(&e.to_string_lossy().to_lowercase().as_str())) { out.push(p); }
        }
    }
    walk(folder, subfolders, output, &mut out);
    out
}

/// One line of the list.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Item {
    pub file: String,
    /// "รอ", "แปลแล้ว" or the problem.
    pub status: String,
    pub pages: usize,
    pub volumes: usize,
    pub checks: Vec<String>,
    pub brf: String,
    /// What was printed: "1-24 2026-12-19 10:30; 5, 9 …".
    pub printed: String,
}

/// The BRF path of a document in the output folder: its path under the input folder, with .brf.
pub fn brf_path(input: &Path, output: &Path, file: &Path) -> PathBuf {
    let rel = file.strip_prefix(input).unwrap_or(file);
    output.join(rel).with_extension("brf")
}

/// One document laid out and saved.
pub fn translate(set: &mut crate::RuleSet, settings: &Settings, input: &Path, output: &Path, file: &Path, ocr: Option<document::OcrFn>) -> Item {
    let mut item = Item { file: file.display().to_string(), ..Default::default() };
    let r = (|| -> Result<(), String> {
        let bytes = std::fs::read(file).map_err(|e| crate::trf!("เปิดไม่ได้: {e}", "Could not open: {e}"))?;
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut opts = settings.options(file.parent().map(|p| p.to_path_buf()), false);
        opts.overrides = document::load_overrides(file);
        opts.corrections = crate::corrections::active(Some(file), &settings.rules, &settings.team_folder);
        opts.pictures = settings.picture_policy(&crate::pictures::document(file));
        opts.ocr = ocr;
        let laid = document::layout(set, &name, &bytes, &opts)?;
        let brf = document::to_brf(&laid.pages);
        let out = brf_path(input, output, file);
        if let Some(d) = out.parent() { std::fs::create_dir_all(d).map_err(|e| crate::trf!("สร้างโฟลเดอร์ไม่ได้: {e}", "Could not create the folder: {e}"))?; }
        std::fs::write(&out, &brf).map_err(|e| crate::trf!("บันทึกไม่ได้: {e}", "Could not save: {e}"))?;
        if !laid.source.is_empty() {
            let mut n = out.as_os_str().to_os_string();
            n.push(".tbs");
            let _ = std::fs::write(PathBuf::from(n), document::sidecar(&brf, &laid.source, &settings.rules));
        }
        let stem = out.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        for (v, b) in document::volume_brfs(&laid.pages, &laid.page_volumes) {
            let _ = std::fs::write(out.with_file_name(format!("{stem} เล่ม {v}.brf")), b);
        }
        item.pages = laid.pages.len();
        item.volumes = laid.volumes.max(1);
        item.checks = laid.checks;
        item.brf = out.display().to_string();
        Ok(())
    })();
    item.status = match r { Ok(()) => "แปลแล้ว".into(), Err(e) => e };
    item
}

const HEADER: &str = "ไฟล์\tสถานะ\tหน้า\tเล่ม\tควรตรวจ\tBRF\tพิมพ์แล้ว";

fn clean(s: &str) -> String { s.replace(['\t', '\n', '\r'], " ") }

/// The list saved as batch.tsv in the output folder.
pub fn save_list(output: &Path, items: &[Item]) -> Result<(), String> {
    std::fs::create_dir_all(output).map_err(|e| e.to_string())?;
    let mut t = format!("{HEADER}\n");
    for i in items {
        t.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\n", clean(&i.file), clean(&i.status), i.pages, i.volumes, clean(&i.checks.join(" | ")), clean(&i.brf), clean(&i.printed)));
    }
    std::fs::write(output.join("batch.tsv"), t).map_err(|e| crate::trf!("บันทึกรายการไม่ได้: {e}", "Could not save the list: {e}"))
}

pub fn load_list(output: &Path) -> Vec<Item> {
    let Ok(t) = std::fs::read_to_string(output.join("batch.tsv")) else { return vec![] };
    t.lines().skip(1).filter(|l| !l.trim().is_empty()).map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let g = |k: usize| f.get(k).copied().unwrap_or("").to_string();
        Item { file: g(0), status: g(1), pages: g(2).parse().unwrap_or(0), volumes: g(3).parse().unwrap_or(0),
            checks: g(4).split(" | ").filter(|s| !s.is_empty()).map(|s| s.to_string()).collect(), brf: g(5), printed: g(6) }
    }).collect()
}

/// A note of what was printed, added to the item.
pub fn mark_printed(item: &mut Item, pages: &str, when: &str) {
    let what = if pages.trim().is_empty() { "ทั้งหมด".to_string() } else { pages.trim().to_string() };
    let note = format!("{what} {when}");
    item.printed = if item.printed.is_empty() { note } else { format!("{}; {note}", item.printed) };
}

#[cfg(all(test, feature = "builtin-rules"))]
mod tests {
    use super::*;
    #[test]
    fn folder() {
        let dir = std::env::temp_dir().join(format!("tbs-batch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("บท")).unwrap();
        std::fs::write(dir.join("ก.txt"), "บทที่ 1\n\nแมวกินปลา").unwrap();
        std::fs::write(dir.join("บท/ข.md"), "# หัวข้อ\n\nสุนัข").unwrap();
        std::fs::write(dir.join("ภาพ.svg"), "x").unwrap();
        let out = default_output(&dir);
        assert_eq!(files(&dir, false, &out).len(), 1);
        let list = files(&dir, true, &out);
        assert_eq!(list.len(), 2);
        let s = Settings::default();
        let mut set = crate::builtin::load(&s.rules).unwrap();
        let items: Vec<Item> = list.iter().map(|f| translate(&mut set, &s, &dir, &out, f, None)).collect();
        assert!(items.iter().all(|i| i.status == "แปลแล้ว" && i.pages == 1), "{items:?}");
        let brf = out.join("บท/ข.brf");
        assert!(brf.exists());
        let b = std::fs::read_to_string(&brf).unwrap();
        assert_eq!(document::sidecar_text(&brf, &b).as_deref(), Some("# หัวข้อ\n\nสุนัข"));
        assert_eq!(document::sidecar_text(&brf, &(b.clone() + "x")), None);
        let mut items = items;
        mark_printed(&mut items[0], "1-", "2026-12-19 10:00");
        save_list(&out, &items).unwrap();
        assert_eq!(load_list(&out), items);
        std::fs::remove_dir_all(&dir).ok();
    }
}
