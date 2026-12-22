//! A backup (.tbsbackup, a zip): the settings and one's own corrections, to move to a new computer, to keep, or
//! to set up the computers of a classroom the same. An API key is never put in it (the Typhoon key is kept
//! apart, encrypted for one user), and what belongs to one computer (printer names, program paths) is not
//! restored on another.

use crate::corrections::{self, Rule};
use crate::settings::Settings;
use std::io::Write;
use std::path::Path;

pub const EXTENSION: &str = "tbsbackup";
const SETTINGS: &str = "settings.json";
const RULES: &str = "corrections.json";
const ABOUT: &str = "about.txt";

/// Settings of one computer, not of the person: kept as they are when a backup is restored.
pub const MACHINE_ONLY: &[&str] = &["printer", "graphics_printer", "tesseract_path", "update_checked", "skip_version"];

/// Whether a settings name could hold a secret (never written, never restored).
fn secret(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    (n.contains("key") || n.contains("token") || n.contains("password") || n.contains("secret")) && !n.contains("shortcut")
}

fn scrub(v: &mut serde_json::Value) {
    if let Some(m) = v.as_object_mut() {
        m.retain(|k, _| !secret(k));
        for x in m.values_mut() { scrub(x); }
    }
}

pub fn default_name(date: &str) -> String { format!("ThaiBrailleStudio-{date}.{EXTENSION}") }

/// The backup's bytes.
pub fn make(settings: &Settings, rules: &[Rule], about: &str) -> Vec<u8> {
    let mut v = serde_json::to_value(settings).unwrap();
    scrub(&mut v);
    let mut rules_v = serde_json::to_value(rules).unwrap();
    scrub(&mut rules_v);
    zip(&[
        (SETTINGS, serde_json::to_vec_pretty(&v).unwrap()),
        (RULES, serde_json::to_vec_pretty(&rules_v).unwrap()),
        (ABOUT, about.as_bytes().to_vec()),
    ])
}

/// A backup of this person's settings and corrections, written to a temporary name and moved into place.
pub fn save(path: &Path, about: &str) -> Result<usize, String> {
    let rules = corrections::user();
    let bytes = make(&Settings::load(), &rules, about);
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| crate::trf!("บันทึกข้อมูลสำรองไม่ได้: {e}", "Could not save the backup: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| crate::trf!("บันทึกข้อมูลสำรองไม่ได้: {e}", "Could not save the backup: {e}"))?;
    Ok(rules.len())
}

pub struct Contents { pub settings: serde_json::Value, pub rules: Vec<Rule>, pub about: String }

pub fn read(bytes: &[u8]) -> Result<Contents, String> {
    let files = crate::xml::unzip(bytes).map_err(|_| crate::tr!("ไฟล์นี้ไม่ใช่ข้อมูลสำรองของ Thai Braille Studio", "This file is not a Thai Braille Studio backup").to_string())?;
    let get = |n: &str| files.iter().find(|(f, _)| f == n).map(|(_, b)| b.clone());
    let s = get(SETTINGS).ok_or(crate::tr!("ไฟล์นี้ไม่ใช่ข้อมูลสำรองของ Thai Braille Studio", "This file is not a Thai Braille Studio backup"))?;
    let mut settings: serde_json::Value = serde_json::from_slice(&s).map_err(|e| crate::trf!("การตั้งค่าในข้อมูลสำรองเสีย: {e}", "The settings in the backup are damaged: {e}"))?;
    scrub(&mut settings);
    let rules = get(RULES).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let about = get(ABOUT).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    Ok(Contents { settings, rules, about })
}

/// The backup's settings over the current ones; what belongs to this computer stays as it is. Names this
/// version does not know are dropped; settings the backup lacks (from an older version) keep their value.
pub fn merge(current: &Settings, backup: &serde_json::Value) -> Settings {
    let mut v = serde_json::to_value(current).unwrap();
    fn over(a: &mut serde_json::Value, b: &serde_json::Value, top: bool) {
        let (Some(a), Some(b)) = (a.as_object_mut(), b.as_object()) else { return };
        for (k, x) in b {
            if (top && MACHINE_ONLY.contains(&k.as_str())) || secret(k) { continue }
            match a.get_mut(k) {
                Some(y) if y.is_object() && x.is_object() => over(y, x, false),
                Some(y) if std::mem::discriminant(y) == std::mem::discriminant(x) || (y.is_number() && x.is_number()) => *y = x.clone(),
                _ => {}
            }
        }
    }
    over(&mut v, backup, true);
    serde_json::from_value(v).unwrap_or_else(|_| current.clone())
}

pub struct Restored { pub added: usize, pub kept: usize, pub about: String }

/// A backup restored: its settings used (not this computer's printers and paths), and its corrections added
/// where this person has none for the word.
pub fn restore(path: &Path) -> Result<Restored, String> {
    let bytes = std::fs::read(path).map_err(|e| crate::tr!("เปิด {} ไม่ได้: {}", "Could not open {}: {}", path.display(), e))?;
    let c = read(&bytes)?;
    merge(&Settings::load(), &c.settings).save()?;
    let total = c.rules.len();
    let added = corrections::merge_user(c.rules)?;
    Ok(Restored { added, kept: total - added, about: c.about })
}

/// A zip of deflated files.
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![];
    let mut central = vec![];
    for (name, data) in files {
        let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        e.write_all(data).unwrap();
        let packed = e.finish().unwrap();
        let crc = crate::report::crc32(data);
        let offset = out.len() as u32;
        let n = name.as_bytes();
        let head = |sig: u32, central: bool| {
            let mut h = vec![];
            h.extend(sig.to_le_bytes());
            if central { h.extend(20u16.to_le_bytes()); }
            h.extend(20u16.to_le_bytes());         // version needed
            h.extend(0x0800u16.to_le_bytes());     // names in UTF-8
            h.extend(8u16.to_le_bytes());          // deflate
            h.extend(0u32.to_le_bytes());          // time, date
            h.extend(crc.to_le_bytes());
            h.extend((packed.len() as u32).to_le_bytes());
            h.extend((data.len() as u32).to_le_bytes());
            h.extend((n.len() as u16).to_le_bytes());
            h.extend(0u16.to_le_bytes());
            if central { h.extend([0u8; 6]); h.extend(0u32.to_le_bytes()); h.extend(offset.to_le_bytes()); } // comment, disk, attributes
            h.extend(n);
            h
        };
        out.extend(head(0x04034b50, false));
        out.extend(&packed);
        central.extend(head(0x02014b50, true));
    }
    let at = out.len() as u32;
    out.extend(&central);
    out.extend(0x06054b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let mut s = Settings::default();
        s.cells = 32;
        s.printer = "Index Everest D V5".into();
        s.user_name = "ครูเอ".into();
        let rules = vec![Rule { kind: corrections::Kind::Braille, source: "มานะ".into(), result: "⠍⠁⠝⠁".into(), ..Default::default() }];
        let b = make(&s, &rules, "เครื่องห้อง 2");
        let c = read(&b).unwrap();
        assert_eq!(c.rules, rules);
        assert_eq!(c.about, "เครื่องห้อง 2");
        let mut here = Settings::default();
        here.printer = "เครื่องของห้องนี้".into();
        let m = merge(&here, &c.settings);
        assert_eq!(m.cells, 32);
        assert_eq!(m.user_name, "ครูเอ");
        assert_eq!(m.printer, "เครื่องของห้องนี้");
        // a key never goes in, even one a future version might add
        let mut v = serde_json::to_value(&s).unwrap();
        v["typhoon_key"] = "sk-secret".into();
        v["book"]["api_token"] = "x".into();
        scrub(&mut v);
        assert!(!v.to_string().contains("secret") && v["book"].get("api_token").is_none());
        assert!(!String::from_utf8_lossy(&b).contains("sk-"));
        // an older backup without a setting keeps the current value; a wrong type is ignored
        let m = merge(&here, &serde_json::json!({"cells": "มาก", "lines": 25}));
        assert_eq!((m.cells, m.lines), (here.cells, 25));
        assert!(read(b"not a zip").is_err());
    }
}
