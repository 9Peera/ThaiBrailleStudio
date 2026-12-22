//! Updates of the program: the latest release on GitHub, whether it is newer than this one, the installer for
//! this computer, and its checksum. The download and the installing are the program's (here only what can be
//! tested without the network).
//!
//! A release has the installer and, beside it, `<installer>.sha256` ("<hex>  <name>", as sha256sum writes it).
//! Installers are named `ThaiBrailleStudio-<version>-<arch>.msi` (Windows), `.dmg` (macOS), `.AppImage` or
//! `.deb` (Linux).

use sha2::{Digest, Sha256};

pub const LATEST: &str = "https://api.github.com/repos/9Peera/ThaiBrailleStudio/releases/latest";
pub const PAGE: &str = "https://github.com/9Peera/ThaiBrailleStudio/releases";

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Asset { pub name: String, pub url: String, pub size: u64 }

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Release { pub version: String, pub name: String, pub notes: String, pub page: String, pub prerelease: bool, pub assets: Vec<Asset> }

/// A release from GitHub's API (releases/latest or one of releases).
pub fn parse_release(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| crate::trf!("อ่านข้อมูลรุ่นใหม่ไม่ได้: {e}", "Could not read the new version information: {e}"))?;
    let tag = v["tag_name"].as_str().ok_or(crate::tr!("ข้อมูลรุ่นใหม่ไม่มีเลขรุ่น", "The new version information has no version number"))?;
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let assets = v["assets"].as_array().map(|a| a.iter().filter_map(|x| Some(Asset {
        name: x["name"].as_str()?.to_string(), url: x["browser_download_url"].as_str()?.to_string(), size: x["size"].as_u64().unwrap_or(0),
    })).collect()).unwrap_or_default();
    Ok(Release { version: tag.trim_start_matches(['v', 'V']).to_string(), name: s("name"), notes: s("body"), page: s("html_url"), prerelease: v["prerelease"].as_bool().unwrap_or(false), assets })
}

/// (major, minor, patch, pre-release) of "1.2.3" or "v1.2.3-beta.1".
pub fn parse_version(s: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let s = s.split('+').next()?;
    let (core, pre) = match s.split_once('-') { Some((c, p)) => (c, Some(p.to_string())), None => (s, None) };
    let mut n = core.split('.').map(|x| x.parse::<u64>());
    let major = n.next()?.ok()?;
    let minor = n.next().unwrap_or(Ok(0)).ok()?;
    let patch = n.next().unwrap_or(Ok(0)).ok()?;
    Some((major, minor, patch, pre))
}

/// Whether `candidate` is newer than `current` (a release is newer than its own pre-releases; pre-releases
/// compare by their parts, numbers as numbers).
pub fn newer(candidate: &str, current: &str) -> bool {
    let (Some(a), Some(b)) = (parse_version(candidate), parse_version(current)) else { return false };
    if (a.0, a.1, a.2) != (b.0, b.1, b.2) { return (a.0, a.1, a.2) > (b.0, b.1, b.2) }
    match (&a.3, &b.3) {
        (None, Some(_)) => true,
        (Some(_), None) | (None, None) => false,
        (Some(x), Some(y)) => {
            let key = |s: &str| s.split('.').map(|p| p.parse::<u64>().map_or((1, 0, p.to_string()), |n| (0, n, String::new()))).collect::<Vec<_>>();
            key(x) > key(y)
        }
    }
}

/// The installer for this computer in a release: by system ("windows", "macos", "linux") and processor
/// ("x86_64", "aarch64", "x86").
pub fn installer_for<'a>(r: &'a Release, os: &str, arch: &str) -> Option<&'a Asset> {
    let arch_words: &[&str] = match arch { "x86_64" => &["x64", "x86_64", "amd64"], "aarch64" => &["arm64", "aarch64"], "x86" => &["x86", "i686"], _ => &[] };
    let ext: &[&str] = match os { "windows" => &[".msi", ".exe"], "macos" => &[".dmg"], "linux" => &[".appimage", ".deb"], _ => &[] };
    let fits = |a: &&Asset, e: &str| { let n = a.name.to_ascii_lowercase(); n.ends_with(e) && !n.contains("nvda") && !n.contains("notepad") };
    for e in ext {
        // the one for this processor, else one that names no processor
        if let Some(a) = r.assets.iter().find(|a| fits(a, e) && arch_words.iter().any(|w| a.name.to_ascii_lowercase().contains(w))) { return Some(a) }
        let any_arch = ["x64", "x86_64", "amd64", "arm64", "aarch64", "x86", "i686"];
        if let Some(a) = r.assets.iter().find(|a| fits(a, e) && !any_arch.iter().any(|w| a.name.to_ascii_lowercase().contains(w))) { return Some(a) }
    }
    None
}

/// The checksum file of an asset: `<name>.sha256`, else a SHA256SUMS file of the release.
pub fn checksum_for<'a>(r: &'a Release, asset: &Asset) -> Option<&'a Asset> {
    let own = format!("{}.sha256", asset.name).to_ascii_lowercase();
    r.assets.iter().find(|a| a.name.to_ascii_lowercase() == own)
        .or_else(|| r.assets.iter().find(|a| matches!(a.name.to_ascii_lowercase().as_str(), "sha256sums" | "sha256sums.txt" | "checksums.txt")))
}

pub fn sha256_hex(bytes: &[u8]) -> String { Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect() }

/// The downloaded installer against its checksum file: one "<hex>  <name>" line per file, or a bare hex.
pub fn verify(bytes: &[u8], sums: &str, name: &str) -> Result<(), String> {
    let mine = sha256_hex(bytes);
    let lines: Vec<(&str, &str)> = sums.lines().filter_map(|l| {
        let mut it = l.split_whitespace();
        let h = it.next()?;
        Some((h, it.next().unwrap_or("").trim_start_matches('*')))
    }).collect();
    let expected = lines.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)).or_else(|| (lines.len() == 1).then(|| &lines[0])).map(|x| x.0.to_ascii_lowercase());
    match expected {
        Some(h) if h.len() == 64 && h == mine => Ok(()),
        Some(h) if h.len() == 64 => Err(crate::tr!("ไฟล์ที่ดาวน์โหลดไม่ตรงกับค่าตรวจสอบ (SHA-256) อาจเสียระหว่างดาวน์โหลด จึงไม่ติดตั้ง ({} ≠ {})", "The download does not match its SHA-256 checksum and may be damaged, so it is not installed ({} ≠ {})", &mine[..12], &h[..12.min(h.len())])),
        _ => Err(crate::trf!("ไม่พบค่าตรวจสอบของ {name} จึงไม่ติดตั้ง", "No checksum found for {name}, so it is not installed")),
    }
}

/// Whether a daily check is due: not checked today ("YYYY-MM-DD").
pub fn due(last_checked: &str, today: &str) -> bool { last_checked.trim() != today.trim() }

#[cfg(test)]
mod tests {
    use super::*;
    const JSON: &str = r#"{"tag_name":"v1.0.1","name":"Thai Braille Studio 1.0.1","body":"- แก้คำแปล","html_url":"https://github.com/9Peera/ThaiBrailleStudio/releases/tag/v1.0.1","prerelease":false,
      "assets":[{"name":"ThaiBrailleStudio-1.0.1-x64.msi","browser_download_url":"https://example.org/a.msi","size":1234},
                {"name":"ThaiBrailleStudio-1.0.1-x64.msi.sha256","browser_download_url":"https://example.org/a.msi.sha256","size":90},
                {"name":"ThaiBrailleStudio-1.0.1-arm64.msi","browser_download_url":"https://example.org/b.msi","size":1},
                {"name":"thaiBrailleStudio-1.0.1.nvda-addon","browser_download_url":"https://example.org/c","size":1},
                {"name":"ThaiBrailleStudio-1.0.1.AppImage","browser_download_url":"https://example.org/d","size":1}]}"#;
    #[test]
    fn releases() {
        let r = parse_release(JSON).unwrap();
        assert_eq!((r.version.as_str(), r.assets.len(), r.prerelease), ("1.0.1", 5, false));
        assert_eq!(installer_for(&r, "windows", "x86_64").unwrap().url, "https://example.org/a.msi");
        assert_eq!(installer_for(&r, "windows", "aarch64").unwrap().url, "https://example.org/b.msi");
        assert_eq!(installer_for(&r, "linux", "x86_64").unwrap().url, "https://example.org/d");
        assert!(installer_for(&r, "macos", "aarch64").is_none());
        let msi = installer_for(&r, "windows", "x86_64").unwrap();
        assert_eq!(checksum_for(&r, msi).unwrap().url, "https://example.org/a.msi.sha256");
        assert!(parse_release("{}").is_err() && parse_release("x").is_err());
    }
    #[test]
    fn versions() {
        assert!(newer("1.0.1", "1.0.0") && newer("v1.1", "1.0.9") && newer("2.0.0", "1.99.99"));
        assert!(!newer("1.0.0", "1.0.0") && !newer("1.0.0", "1.0.1") && !newer("x", "1.0.0"));
        assert!(newer("1.0.0", "1.0.0-dev") && !newer("1.0.0-rc.1", "1.0.0"));
        assert!(newer("1.0.0-rc.2", "1.0.0-rc.1") && newer("1.0.0-rc.10", "1.0.0-rc.9") && newer("1.0.0-rc.1", "1.0.0-beta.3"));
        assert_eq!(parse_version("v1.2.3-beta.1+build"), Some((1, 2, 3, Some("beta.1".into()))));
    }
    #[test]
    fn checksums() {
        let data = b"installer";
        let h = sha256_hex(data);
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(verify(data, &format!("{h}  a.msi\n"), "a.msi").is_ok());
        assert!(verify(data, &format!("{h} *a.msi"), "a.msi").is_ok());
        assert!(verify(data, &h, "a.msi").is_ok());
        assert!(verify(data, &format!("{h}  b.msi\n{}  a.msi", "0".repeat(64)), "a.msi").unwrap_err().contains("ไม่ตรง"));
        assert!(verify(data, "", "a.msi").unwrap_err().contains("ไม่พบ"));
        assert!(due("2026-12-18", "2026-12-19") && !due("2026-12-19", "2026-12-19"));
    }
}
