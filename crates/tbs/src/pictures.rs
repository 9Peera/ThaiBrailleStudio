//! Pictures of Word documents as tactile graphics. By default a picture is its description ("ภาพ: …"); the
//! settings can make every picture a tactile graphic with its description as the caption, and each picture can
//! be chosen and tuned on its own in the tactile dialog. A choice is kept by the picture's checksum, so it
//! follows the picture through edits of the text: in the person's own list (graphics.json in the settings
//! folder) and in the document itself (Word: a document variable; a .docx file: <file>.tbs-graphics.json).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Choice {
    /// A tactile graphic (true) or the description only (false).
    pub tactile: bool,
    /// The [[ภาพนูน …]] options: "แบบ=เส้น เข้ม=120 กว้าง=30".
    #[serde(default)]
    pub options: String,
}

pub type Choices = HashMap<String, Choice>;

/// How the pictures of a document are given.
#[derive(Clone, Debug, Default)]
pub struct Policy {
    /// Every picture a tactile graphic (unless chosen otherwise).
    pub all: bool,
    /// The choices for single pictures, by key; the document's over the person's.
    pub chosen: Choices,
    /// Where the pictures are written for the layout ([[ภาพนูน "file" …]]); the system's temporary folder if None.
    pub cache: Option<PathBuf>,
}

/// A picture's key: its checksum and length.
pub fn key(bytes: &[u8]) -> String { format!("{:08x}-{}", crate::report::crc32(bytes), bytes.len()) }

/// Whether the bytes are a picture the tactile maker reads (PNG, JPEG, GIF, BMP, TIFF, WebP; not EMF/WMF).
pub fn readable(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG") || bytes.starts_with(&[0xFF, 0xD8]) || bytes.starts_with(b"GIF8") || bytes.starts_with(b"BM")
        || bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") || (bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
}

pub fn extension(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") { "png" } else if bytes.starts_with(&[0xFF, 0xD8]) { "jpg" } else if bytes.starts_with(b"GIF8") { "gif" }
    else if bytes.starts_with(b"BM") { "bmp" } else if bytes.starts_with(b"RIFF") { "webp" } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") { "tif" } else { "bin" }
}

pub fn cache_folder() -> PathBuf { std::env::temp_dir().join("ThaiBrailleStudio").join("pictures") }

/// The picture written where the layout reads it (once: the name is its key).
pub fn cached(bytes: &[u8], folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| crate::trf!("สร้างโฟลเดอร์ภาพไม่ได้: {e}", "Could not create the picture folder: {e}"))?;
    let p = folder.join(format!("{}.{}", key(bytes), extension(bytes)));
    if !p.is_file() { std::fs::write(&p, bytes).map_err(|e| crate::trf!("เขียนภาพไม่ได้: {e}", "Could not write the picture: {e}"))?; }
    Ok(p)
}

impl Policy {
    /// The choice for a picture: its own, else the setting for every picture.
    pub fn choice(&self, bytes: &[u8]) -> Option<Choice> {
        match self.chosen.get(&key(bytes)) {
            Some(c) => Some(c.clone()),
            None if self.all => Some(Choice { tactile: true, options: String::new() }),
            None => None,
        }
    }

    /// The [[ภาพนูน …]] line for a picture made a tactile graphic (its description the caption), None for the
    /// description only.
    pub fn marker(&self, bytes: &[u8], description: &str) -> Option<String> {
        let c = self.choice(bytes).filter(|c| c.tactile)?;
        if !readable(bytes) { return None }
        let folder = self.cache.clone().unwrap_or_else(cache_folder);
        let path = cached(bytes, &folder).ok()?;
        let options = crate::tactile::Options::parse(&c.options).map(|_| c.options.trim().to_string()).unwrap_or_default();
        let caption = description.replace("]]", "] ]");
        let caption = if caption.trim().is_empty() { "ภาพ".to_string() } else { format!("ภาพ: {}", caption.trim()) };
        Some(format!("[[ภาพนูน \"{}\" {}{}{}]]", path.display(), options, if options.is_empty() { "" } else { " " }, caption))
    }
}

/// The picture file in Word's XML of a range (Range.WordOpenXML: the first part in /word/media/).
pub fn from_word_xml(xml: &str) -> Option<Vec<u8>> {
    let mut rest = xml;
    while let Some(i) = rest.find("pkg:name=\"/word/media/") {
        rest = &rest[i..];
        let end = rest.find("</pkg:part>").map_or(rest.len(), |e| e + "</pkg:part>".len());
        let part = &rest[..end];
        if let (Some(a), Some(b)) = (part.find("<pkg:binaryData>"), part.find("</pkg:binaryData>")) {
            let data: String = part[a + "<pkg:binaryData>".len()..b].chars().filter(|c| !c.is_whitespace()).collect();
            if let Ok(bytes) = crate::report::unbase64(&data) { if !bytes.is_empty() { return Some(bytes) } }
        }
        rest = &rest[end..];
    }
    None
}

// ───────── where the choices are kept ─────────

fn user_path() -> Option<PathBuf> { crate::settings::Settings::default_path().map(|p| p.with_file_name("graphics.json")) }

fn read(p: &Path) -> Choices { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }

fn write(p: &Path, c: &Choices) -> Result<(), String> {
    if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(c).unwrap()).map_err(|e| crate::trf!("บันทึกการเลือกภาพไม่ได้: {e}", "Could not save the picture choices: {e}"))?;
    std::fs::rename(&tmp, p).map_err(|e| crate::trf!("บันทึกการเลือกภาพไม่ได้: {e}", "Could not save the picture choices: {e}"))
}

/// The person's choices.
pub fn user() -> Choices { user_path().map(|p| read(&p)).unwrap_or_default() }

/// A choice kept in the person's list (None forgets it).
pub fn save_user(key: &str, choice: Option<Choice>) -> Result<(), String> {
    let p = user_path().ok_or(crate::tr!("ไม่พบโฟลเดอร์การตั้งค่า", "The settings folder was not found"))?;
    let mut c = read(&p);
    match choice { Some(x) => { c.insert(key.to_string(), x); } None => { c.remove(key); } }
    write(&p, &c)
}

pub fn document_path(doc: &Path) -> PathBuf {
    let mut s = doc.as_os_str().to_owned();
    s.push(".tbs-graphics.json");
    PathBuf::from(s)
}

/// The choices kept beside a document file.
pub fn document(doc: &Path) -> Choices { read(&document_path(doc)) }

/// The person's choices with the document's over them.
pub fn merged(doc: &Choices) -> Choices {
    let mut c = user();
    c.extend(doc.iter().map(|(k, v)| (k.clone(), v.clone())));
    c
}

/// Choices for the pictures of a document (by key), as kept with it: the ones it has, from `chosen`.
pub fn for_pictures<'a>(chosen: &Choices, pictures: impl IntoIterator<Item = &'a [u8]>) -> Choices {
    pictures.into_iter().filter_map(|b| { let k = key(b); chosen.get(&k).map(|c| (k, c.clone())) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn png() -> Vec<u8> {
        let mut g = crate::tactile::Gray::new(40, 40);
        for i in 5..35 { for j in 18..22 { g.pixels[j * 40 + i] = 0; g.pixels[i * 40 + j] = 0; } }
        g.png()
    }
    #[test]
    fn markers() {
        let dir = std::env::temp_dir().join(format!("tbs-pictures-{}", std::process::id()));
        let b = png();
        let mut p = Policy { all: false, chosen: Choices::new(), cache: Some(dir.clone()) };
        assert_eq!(p.marker(&b, "แผนที่"), None);
        p.all = true;
        let m = p.marker(&b, "แผนที่ ]] ไทย").unwrap();
        assert!(m.starts_with("[[ภาพนูน \"") && m.ends_with(" ภาพ: แผนที่ ] ] ไทย]]"), "{m}");
        assert!(dir.join(format!("{}.png", key(&b))).is_file());
        p.chosen.insert(key(&b), Choice { tactile: false, options: String::new() });
        assert_eq!(p.marker(&b, "x"), None);
        p.all = false;
        p.chosen.insert(key(&b), Choice { tactile: true, options: "แบบ=เส้น กว้าง=20".into() });
        assert!(p.marker(&b, "").unwrap().ends_with(" แบบ=เส้น กว้าง=20 ภาพ]]"));
        // a picture the tactile maker cannot read stays its description
        p.all = true;
        assert_eq!(p.marker(b"\x01\x00\x00\x00EMF", "x"), None);
        // the marker draws a graphic in the layout
        let (args, _) = m.trim_start_matches("[[ภาพนูน ").split_at(m.len() - "[[ภาพนูน ".len() - 2);
        let (path, _, caption) = crate::tactile::parse_marker(args, None).unwrap();
        assert!(path.is_file() && caption.starts_with("ภาพ:"));
        assert_eq!(for_pictures(&p.chosen, [b.as_slice(), b"zz".as_slice()]).len(), 1);
        // the picture inside Word's XML of a range
        let b64 = crate::report::base64(&b);
        let (half1, half2) = b64.split_at(b64.len() / 2);
        let xml = format!("<pkg:package><pkg:part pkg:name=\"/word/document.xml\"><pkg:xmlData/></pkg:part><pkg:part pkg:name=\"/word/media/image1.png\" pkg:contentType=\"image/png\" pkg:compression=\"store\"><pkg:binaryData>{half1}\r\n{half2}</pkg:binaryData></pkg:part></pkg:package>");
        assert_eq!(from_word_xml(&xml), Some(b.clone()));
        assert_eq!(from_word_xml("<pkg:package/>"), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
