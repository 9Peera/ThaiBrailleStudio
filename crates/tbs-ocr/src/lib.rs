//! OCR for scanned PDF pages and pictures.
//!
//! Typhoon OCR (SCB 10X, Thai and English) through any OpenAI-compatible server: the opentyphoon.ai API (an API
//! key; the pictures are sent to that service) or a model the school runs itself with vLLM or Ollama (nothing
//! leaves the building). Tesseract with the Thai and English models, run as a program, works offline. The API
//! key is kept apart from the settings, encrypted for the Windows user (DPAPI); elsewhere in a file only the
//! user can read.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const TYPHOON_URL: &str = "https://api.opentyphoon.ai/v1";
pub const TYPHOON_MODEL: &str = "typhoon-ocr";

/// Which engine and where (from tbs::settings::Settings).
#[derive(Clone, Debug, Default)]
pub struct Config {
    /// "auto" (Typhoon with a key or a server of its own, else Tesseract if installed), "typhoon", "tesseract", "none".
    pub kind: String,
    pub url: String,
    pub model: String,
    pub tesseract: String,
    pub figure_language: String,
}

impl Config {
    pub fn from_settings(s: &tbs::settings::Settings) -> Config {
        Config { kind: s.ocr.clone(), url: s.ocr_url.clone(), model: s.ocr_model.clone(), tesseract: s.tesseract_path.clone(), figure_language: s.ocr_figure_language.clone() }
    }
}

pub trait Engine: Send + Sync {
    fn name(&self) -> String;
    /// A page picture as paragraphs, one a line, # headings.
    fn recognize(&self, image: &[u8], mime: &str) -> Result<String, String>;
}

/// The engine the configuration asks for; None when OCR is off or nothing is available.
pub fn engine(c: &Config) -> Result<Option<Box<dyn Engine>>, String> {
    let kind = if c.kind.trim().is_empty() { "auto" } else { c.kind.trim() };
    let own_server = !c.url.trim().is_empty() && !c.url.trim().starts_with(TYPHOON_URL);
    match kind {
        "none" | "off" => Ok(None),
        "typhoon" => Ok(Some(Box::new(Typhoon::new(c)?))),
        "tesseract" => Ok(Some(Box::new(Tesseract::new(c)?))),
        _ => {
            if key::load().is_some() || own_server { return Ok(Some(Box::new(Typhoon::new(c)?))) }
            Ok(Tesseract::new(c).ok().map(|t| Box::new(t) as Box<dyn Engine>))
        }
    }
}

// ───────────────────────────── Typhoon OCR ─────────────────────────────

pub struct Typhoon { url: String, model: String, key: String, figure: String }

/// The free tier allows 20 requests a minute: one every 3.1 seconds.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

/// An HTTP agent for `url`: through the proxy of the environment (HTTPS_PROXY, ALL_PROXY), with the computer's
/// own certificates (schools behind a proxy), except for this computer, the local network and the hosts of
/// NO_PROXY (a school's own OCR server).
pub fn agent(url: &str, timeout: Duration) -> ureq::Agent {
    let b = ureq::AgentBuilder::new().timeout(timeout);
    if direct(url, &std::env::var("NO_PROXY").or_else(|_| std::env::var("no_proxy")).unwrap_or_default()) { b.build() } else { b.try_proxy_from_env(true).build() }
}

/// Whether `url` is reached without a proxy: localhost, private and link-local addresses, *.local, and the
/// hosts or domains of a NO_PROXY list ("*" for all).
pub fn direct(url: &str, no_proxy: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map_or(authority, |x| x.1);
    let host = if let Some(h) = authority.strip_prefix('[') { h.split(']').next().unwrap_or("") } else { authority.split(':').next().unwrap_or("") }.to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local") || host == "::1" { return true }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        let local = match ip { std::net::IpAddr::V4(v) => v.is_loopback() || v.is_private() || v.is_link_local(), std::net::IpAddr::V6(v) => v.is_loopback() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80 };
        if local { return true }
    }
    no_proxy.split(',').map(|x| x.trim().to_ascii_lowercase()).filter(|x| !x.is_empty()).any(|n| {
        if n == "*" { return true }
        let n = n.split(':').next().unwrap_or("").trim_start_matches('*').trim_start_matches('.').to_string();
        !n.is_empty() && (host == n || host.ends_with(&format!(".{n}")))
    })
}

impl Typhoon {
    pub fn new(c: &Config) -> Result<Typhoon, String> {
        let url = if c.url.trim().is_empty() { TYPHOON_URL.to_string() } else { c.url.trim().trim_end_matches('/').to_string() };
        let key = std::env::var("TYPHOON_OCR_API_KEY").or_else(|_| std::env::var("TYPHOON_API_KEY")).ok().filter(|k| !k.trim().is_empty()).or_else(key::load).unwrap_or_default();
        if url.starts_with(TYPHOON_URL) && key.is_empty() { return Err("Typhoon OCR ต้องใช้ API key จาก opentyphoon.ai (ใส่ในหน้าตั้งค่า)".into()) }
        let model = if c.model.trim().is_empty() { TYPHOON_MODEL.to_string() } else { c.model.trim().to_string() };
        Ok(Typhoon { url, model, key: key.trim().to_string(), figure: c.figure_language.clone() })
    }

    fn agent(&self) -> ureq::Agent { agent(&self.url, Duration::from_secs(300)) }

    /// The models the server offers (to test the connection and the key).
    pub fn models(&self) -> Result<Vec<String>, String> {
        let mut r = self.agent().get(&format!("{}/models", self.url));
        if !self.key.is_empty() { r = r.set("Authorization", &format!("Bearer {}", self.key)); }
        let v: serde_json::Value = r.call().map_err(|e| self.problem(e))?.into_json().map_err(|e| e.to_string())?;
        Ok(v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(|s| s.to_string())).collect()).unwrap_or_default())
    }

    fn problem(&self, e: ureq::Error) -> String {
        match e {
            ureq::Error::Status(401 | 403, _) => "Typhoon OCR ไม่รับ API key นี้ ตรวจว่าคัดลอก key ครบ และยังไม่ถูกลบที่ playground.opentyphoon.ai".into(),
            ureq::Error::Status(404, _) => format!("Typhoon OCR ไม่รู้จักโมเดล \"{}\" หรือที่อยู่เซิร์ฟเวอร์ (404)", self.model),
            ureq::Error::Status(429, _) => "Typhoon OCR: ส่งคำขอถี่เกินโควตา (429) รอสักครู่แล้วลองใหม่".into(),
            ureq::Error::Status(code, r) => { let t = r.into_string().unwrap_or_default(); format!("Typhoon OCR ตอบกลับ {code}: {}", t.chars().take(300).collect::<String>()) }
            ureq::Error::Transport(t) => format!("ติดต่อ {} ไม่ได้: {t}", self.url),
        }
    }
}

impl Engine for Typhoon {
    fn name(&self) -> String { format!("Typhoon OCR ({})", self.model) }

    fn recognize(&self, image: &[u8], mime: &str) -> Result<String, String> {
        let body = serde_json::json!({
            "model": self.model, "max_tokens": 16384, "temperature": 0.1, "top_p": 0.6, "repetition_penalty": 1.1,
            "messages": [{ "role": "user", "content": [
                { "type": "text", "text": tbs::ocr::typhoon_prompt(&self.figure) },
                { "type": "image_url", "image_url": { "url": format!("data:{mime};base64,{}", tbs::report::base64(image)) } }
            ] }]
        });
        let official = self.url.starts_with(TYPHOON_URL);
        for attempt in 0..5 {
            if official {
                let mut last = LAST.lock().unwrap();
                if let Some(t) = *last { let wait = Duration::from_millis(3100).saturating_sub(t.elapsed()); std::thread::sleep(wait); }
                *last = Some(Instant::now());
            }
            let mut r = self.agent().post(&format!("{}/chat/completions", self.url));
            if !self.key.is_empty() { r = r.set("Authorization", &format!("Bearer {}", self.key)); }
            match r.send_json(body.clone()) {
                Ok(resp) => {
                    let v: serde_json::Value = resp.into_json().map_err(|e| e.to_string())?;
                    let md = v["choices"][0]["message"]["content"].as_str().unwrap_or("");
                    return Ok(tbs::ocr::from_markdown(md));
                }
                Err(ureq::Error::Status(code @ (429 | 502 | 503 | 504), resp)) if attempt < 4 => {
                    let wait = resp.header("Retry-After").and_then(|s| s.parse::<u64>().ok()).unwrap_or(5 << attempt);
                    let _ = code;
                    std::thread::sleep(Duration::from_secs(wait));
                }
                Err(e) => return Err(self.problem(e)),
            }
        }
        Err("Typhoon OCR ไม่ว่าง ลองใหม่ภายหลัง".into())
    }
}

// ───────────────────────────── Tesseract ─────────────────────────────

pub struct Tesseract { exe: PathBuf, langs: String }

impl Tesseract {
    pub fn new(c: &Config) -> Result<Tesseract, String> {
        let exe = if !c.tesseract.trim().is_empty() { Some(PathBuf::from(c.tesseract.trim())) } else { Self::find() };
        let exe = exe.filter(|p| p.exists()).ok_or("ไม่พบ Tesseract OCR ติดตั้ง Tesseract พร้อมภาษาไทย (tha) หรือระบุตำแหน่งในหน้าตั้งค่า")?;
        Ok(Tesseract { exe, langs: "tha+eng".into() })
    }

    pub fn find() -> Option<PathBuf> {
        if let Ok(p) = std::env::var("TBS_TESSERACT") { let p = PathBuf::from(p); if p.exists() { return Some(p) } }
        let name = if cfg!(windows) { "tesseract.exe" } else { "tesseract" };
        if let Some(paths) = std::env::var_os("PATH") { for d in std::env::split_paths(&paths) { let p = d.join(name); if p.exists() { return Some(p) } } }
        if cfg!(windows) {
            for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
                if let Ok(root) = std::env::var(var) {
                    for sub in ["Tesseract-OCR", "Programs\\Tesseract-OCR"] { let p = PathBuf::from(&root).join(sub).join(name); if p.exists() { return Some(p) } }
                }
            }
        }
        None
    }
}

impl Engine for Tesseract {
    fn name(&self) -> String { format!("Tesseract ({})", self.langs) }

    fn recognize(&self, image: &[u8], mime: &str) -> Result<String, String> {
        let ext = match mime { "image/jpeg" => "jpg", "image/tiff" => "tif", "image/jp2" => "jp2", "image/bmp" => "bmp", "image/gif" => "gif", "image/webp" => "webp", _ => "png" };
        let tmp = std::env::temp_dir().join(format!("tbs-ocr-{}-{}.{ext}", std::process::id(), Instant::now().elapsed().as_nanos() ^ image.len() as u128));
        std::fs::write(&tmp, image).map_err(|e| e.to_string())?;
        let mut cmd = std::process::Command::new(&self.exe);
        cmd.arg(&tmp).arg("stdout").args(["-l", &self.langs, "--psm", "3", "tsv"]);
        #[cfg(windows)]
        { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
        let out = cmd.output();
        let _ = std::fs::remove_file(&tmp);
        let out = out.map_err(|e| format!("เปิด Tesseract ไม่ได้: {e}"))?;
        if !out.status.success() { return Err(format!("Tesseract: {}", String::from_utf8_lossy(&out.stderr).trim())) }
        Ok(tbs::ocr::from_tesseract_tsv(&String::from_utf8_lossy(&out.stdout)))
    }
}

// ───────────────────────────── the API key ─────────────────────────────

/// The Typhoon API key, kept apart from the settings (never in settings files, backups or problem reports).
pub mod key {
    use std::path::PathBuf;

    fn path() -> Option<PathBuf> { tbs::settings::Settings::default_path().and_then(|p| p.parent().map(|d| d.join("typhoon.key"))) }

    pub fn load() -> Option<String> {
        let b = std::fs::read(path()?).ok()?;
        let plain = unprotect(&b)?;
        let k = String::from_utf8(plain).ok()?.trim().to_string();
        (!k.is_empty()).then_some(k)
    }

    pub fn save(key: &str) -> Result<(), String> {
        let p = path().ok_or("ไม่พบโฟลเดอร์การตั้งค่า")?;
        if key.trim().is_empty() { let _ = std::fs::remove_file(&p); return Ok(()) }
        if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
        let data = protect(key.trim().as_bytes())?;
        std::fs::write(&p, data).map_err(|e| format!("บันทึก API key ไม่ได้: {e}"))?;
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)); }
        Ok(())
    }

    /// "sk-…1234": enough to see which key it is, not to use it.
    pub fn hint() -> Option<String> {
        let k = load()?;
        let tail: String = k.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
        Some(format!("…{tail}"))
    }

    #[cfg(windows)]
    fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};
        unsafe {
            let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
            let mut out = CRYPT_INTEGER_BLOB::default();
            CryptProtectData(&input, None, None, None, None, 0, &mut out).map_err(|e| format!("เข้ารหัส API key ไม่ได้: {e}"))?;
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            Ok([b"DPAPI".as_slice(), &v].concat())
        }
    }

    #[cfg(windows)]
    fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};
        let data = data.strip_prefix(b"DPAPI")?;
        unsafe {
            let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
            let mut out = CRYPT_INTEGER_BLOB::default();
            CryptUnprotectData(&input, None, None, None, None, 0, &mut out).ok()?;
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
            Some(v)
        }
    }

    #[cfg(not(windows))]
    fn protect(data: &[u8]) -> Result<Vec<u8>, String> { Ok(data.to_vec()) }

    #[cfg(not(windows))]
    fn unprotect(data: &[u8]) -> Option<Vec<u8>> { Some(data.to_vec()) }
}

/// The OCR function tbs::document uses.
pub fn reader(e: Box<dyn Engine>) -> tbs::document::OcrFn {
    tbs::document::OcrFn(std::sync::Arc::new(move |img: &[u8], mime: &str| e.recognize(img, mime)))
}

#[cfg(test)]
mod proxy_tests {
    #[test]
    fn direct_hosts() {
        use super::direct;
        for u in ["http://localhost:8000/v1", "http://127.0.0.1:8765/x", "http://192.168.1.20:11434", "http://10.0.0.5", "http://[::1]:8000", "http://ocr.local/v1", "http://172.20.1.1"] { assert!(direct(u, ""), "{u}"); }
        for u in ["https://api.opentyphoon.ai/v1", "https://api.github.com/repos", "http://172.32.0.1", "https://8.8.8.8"] { assert!(!direct(u, ""), "{u}"); }
        assert!(direct("https://ocr.school.ac.th/v1", "example.org, .school.ac.th"));
        assert!(direct("https://school.ac.th/v1", "*.school.ac.th"));
        assert!(!direct("https://notschool.ac.th", "school.ac.th"));
        assert!(direct("https://anything", "*"));
        assert!(direct("http://user:pw@localhost:9/x", ""));
    }
}
