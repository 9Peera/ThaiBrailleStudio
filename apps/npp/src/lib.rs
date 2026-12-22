#![allow(non_snake_case)]
//! Thai Braille Studio for Notepad++. The plugin menu sends the selection (or the whole document) to the main
//! program, which translates it with the same rules, settings and corrections as Word and shows the braille;
//! Enter on a braille word there puts the caret on that word back in Notepad++ (the program is given this
//! editor's window and how it counts: bytes in UTF-8 or in the ANSI code page).
//!
//! The pieces that do not need Windows (decoding, the command line) are plain functions, tested anywhere.

/// Text of a Notepad++ document: UTF-8 (code page 65001) or the ANSI code page, read as Thai (TIS-620 /
/// Windows-874) — the documents of Thai users; other bytes above 127 become '?'.
pub fn decode(bytes: &[u8], utf8: bool) -> String {
    if utf8 { return String::from_utf8_lossy(bytes).into_owned() }
    bytes.iter().map(|&b| match b {
        0..=0x7F => b as char,
        0xA1..=0xDA | 0xDF..=0xFB => char::from_u32(0x0E00 + (b as u32 - 0xA0)).unwrap(),
        _ => '?',
    }).collect()
}

/// The main program's arguments for text in a file: shown under `name`, the caret put back in the Scintilla
/// window `window` where the text starts at `base` (in the document's units).
pub fn studio_args(file: &str, name: &str, window: isize, utf8: bool, base: usize) -> Vec<String> {
    vec!["--text".into(), file.into(), "--name".into(), name.into(),
        "--goto".into(), format!("scintilla:{window}:{}:{base}", if utf8 { "utf8" } else { "ansi" })]
}

/// Whether the menus are in English: the "ui_language" of the settings file ("th", "en", or "auto" — the
/// system language, Thai or not).
pub fn english(settings_json: &str, system_is_thai: bool) -> bool {
    let value = settings_json.find("\"ui_language\"").and_then(|i| {
        let rest = settings_json[i + 13..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
        rest.find('"').map(|e| &rest[..e])
    });
    match value { Some("en") => true, Some("th") => false, _ => !system_is_thai }
}

/// Thai or English.
pub fn tr<'a>(english: bool, th: &'a str, en: &'a str) -> &'a str { if english { en } else { th } }

/// A word or a phrase picked for a correction or a report: one line, not too long, nothing for a bare caret.
pub fn picked(s: &str, most: usize) -> String {
    let s: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(most).collect();
    if s.chars().count() <= 1 { String::new() } else { s }
}

#[cfg(windows)]
mod plugin {
    use std::cell::Cell;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Registry::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct NppData { npp: HWND, main: HWND, second: HWND }

    #[repr(C)]
    pub struct ShortcutKey { ctrl: bool, alt: bool, shift: bool, key: u8 }

    #[repr(C)]
    pub struct FuncItem { name: [u16; 64], func: Option<extern "C" fn()>, cmd: i32, checked: bool, key: *mut ShortcutKey }

    const NPPMSG: u32 = WM_USER + 1000;
    const NPPM_GETCURRENTSCINTILLA: u32 = NPPMSG + 4;
    const RUNCOMMAND_USER: u32 = WM_USER + 3000;
    const NPPM_GETFILENAME: u32 = RUNCOMMAND_USER + 3; // FILE_NAME: the name without its folder
    const SCI_GETLENGTH: u32 = 2006;
    const SCI_GETCODEPAGE: u32 = 2137;
    const SCI_GETSELECTIONSTART: u32 = 2143;
    const SCI_GETSELECTIONEND: u32 = 2145;
    const SCI_GETCHARACTERPOINTER: u32 = 2520;

    thread_local! { static DATA: Cell<Option<NppData>> = const { Cell::new(None) }; }

    fn name(s: &str) -> [u16; 64] {
        let mut a = [0u16; 64];
        for (i, u) in s.encode_utf16().take(63).enumerate() { a[i] = u; }
        a
    }

    fn send(w: HWND, m: u32, a: usize, b: isize) -> isize { unsafe { SendMessageW(w, m, Some(WPARAM(a)), Some(LPARAM(b))).0 } }

    fn scintilla() -> Option<(HWND, HWND)> {
        let d = DATA.with(|x| x.get())?;
        let mut which: i32 = 0;
        send(d.npp, NPPM_GETCURRENTSCINTILLA, 0, &mut which as *mut i32 as isize);
        Some((d.npp, if which == 1 { d.second } else { d.main }))
    }

    /// The selection, or the whole document: its text, where it starts (in the document's units), and whether
    /// the document is UTF-8.
    fn text(all_if_empty: bool) -> Option<(String, usize, bool, HWND, HWND)> {
        let (npp, sci) = scintilla()?;
        let utf8 = send(sci, SCI_GETCODEPAGE, 0, 0) == 65001;
        let len = send(sci, SCI_GETLENGTH, 0, 0) as usize;
        let ptr = send(sci, SCI_GETCHARACTERPOINTER, 0, 0) as *const u8;
        if ptr.is_null() { return None }
        let doc = unsafe { std::slice::from_raw_parts(ptr, len) };
        let (a, b) = (send(sci, SCI_GETSELECTIONSTART, 0, 0) as usize, send(sci, SCI_GETSELECTIONEND, 0, 0) as usize);
        let (a, b) = if a == b && all_if_empty { (0, len) } else { (a.min(len), b.min(len)) };
        Some((super::decode(&doc[a..b], utf8), a, utf8, npp, sci))
    }

    fn file_name(npp: HWND) -> String {
        let mut buf = [0u16; 260];
        send(npp, NPPM_GETFILENAME, buf.len(), buf.as_mut_ptr() as isize);
        let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
        String::from_utf16_lossy(&buf[..n])
    }

    fn message(text: &str, error: bool) {
        let t: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let owner = DATA.with(|x| x.get()).map(|d| d.npp);
        unsafe { MessageBoxW(owner, PCWSTR(t.as_ptr()), w!("Thai Braille Studio"), if error { MB_ICONERROR } else { MB_ICONINFORMATION }); }
    }

    /// The main program: where the installer recorded it (HKCU, then HKLM), else the usual folder.
    fn studio() -> std::path::PathBuf {
        for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            let mut buf = [0u16; 1024];
            let mut size = (buf.len() * 2) as u32;
            let ok = unsafe { RegGetValueW(root, w!("Software\\ThaiBrailleStudio"), w!("InstallDir"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) };
            if ok.is_ok() {
                let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
                let p = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n])).join("thai-braille-studio.exe");
                if p.is_file() { return p }
            }
        }
        let pf = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Program Files".into());
        pf.join("Thai Braille Studio").join("thai-braille-studio.exe")
    }

    fn run(args: &[String]) {
        let exe = studio();
        if let Err(e) = std::process::Command::new(&exe).args(args).spawn() {
            message(&if en() { format!("Could not open Thai Braille Studio ({}): {e}\nInstall the main program first", exe.display()) } else { format!("เปิดโปรแกรม Thai Braille Studio ไม่ได้ ({}): {e}\nติดตั้งโปรแกรมหลักก่อน", exe.display()) }, true);
        }
    }

    extern "C" fn translate() {
        let Some((text, base, utf8, npp, sci)) = text(true) else { return };
        if text.trim().is_empty() { message(super::tr(en(), "เอกสารว่าง", "The document is empty"), false); return }
        let dir = std::env::temp_dir().join("ThaiBrailleStudio");
        let _ = std::fs::create_dir_all(&dir);
        // texts sent before, more than a day old, cleared away
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).map_or(false, |a| a.as_secs() > 86_400) { let _ = std::fs::remove_file(e.path()); }
            }
        }
        let file = dir.join(format!("npp-{}-{}.txt", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())));
        if let Err(e) = std::fs::write(&file, text.as_bytes()) { message(&if en() { format!("Could not write a temporary file: {e}") } else { format!("เขียนไฟล์ชั่วคราวไม่ได้: {e}") }, true); return }
        let mut name = file_name(npp);
        if name.is_empty() { name = "Notepad++".into(); }
        run(&super::studio_args(&file.to_string_lossy(), &name, sci.0 as isize, utf8, base));
    }

    extern "C" fn correct() { let s = text(false).map(|t| super::picked(&t.0, 60)).unwrap_or_default(); run(&["--correct".into(), s]); }
    extern "C" fn report() { let s = text(false).map(|t| super::picked(&t.0, 300)).unwrap_or_default(); run(&["--report".into(), s]); }
    extern "C" fn settings() { run(&["--settings".into()]); }
    extern "C" fn corrections() { run(&["--words".into()]); }
    extern "C" fn manual() { run(&["--manual".into()]); }

    /// The menus and messages in English (the setting of the main program, read once).
    fn en() -> bool {
        static EN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *EN.get_or_init(|| {
            let json = std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("ThaiBrailleStudio").join("settings.json"))
                .and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
            let thai = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() } & 0x3ff == 0x1e;
            super::english(&json, thai)
        })
    }
    extern "C" fn about() {
        message(&if en() { format!("Thai Braille Studio {} for Notepad++\nBraille translation for Thai, English, mathematics and music\n© Thammikachon Foundation for the Blind in Thailand, under Royal Patronage — GPL-3.0", env!("CARGO_PKG_VERSION")) } else { format!("Thai Braille Studio {} สำหรับ Notepad++\nแปลอักษรเบรลล์ไทย อังกฤษ คณิตศาสตร์ และโน้ตดนตรี\n© มูลนิธิธรรมิกชนเพื่อคนตาบอดในประเทศไทย ในพระบรมราชูปถัมภ์ — GPL-3.0", env!("CARGO_PKG_VERSION")) }, false);
    }

    struct Items(Vec<FuncItem>);
    unsafe impl Sync for Items {}
    unsafe impl Send for Items {}

    fn items() -> *mut FuncItem {
        static ITEMS: std::sync::OnceLock<std::sync::Mutex<Items>> = std::sync::OnceLock::new();
        let m = ITEMS.get_or_init(|| {
            let key = Box::into_raw(Box::new(ShortcutKey { ctrl: true, alt: true, shift: true, key: b'B' }));
            let e = en();
            let it = |th: &str, en: &str, f: Option<extern "C" fn()>, k: *mut ShortcutKey| FuncItem { name: name(super::tr(e, th, en)), func: f, cmd: 0, checked: false, key: k };
            std::sync::Mutex::new(Items(vec![
                it("แปลและแสดงอักษรเบรลล์", "Translate and show braille", Some(translate), key),
                it("แก้คำแปล...", "Correct translation...", Some(correct), std::ptr::null_mut()),
                it("คำแก้...", "Corrections...", Some(corrections), std::ptr::null_mut()),
                it("ตั้งค่า...", "Settings...", Some(settings), std::ptr::null_mut()),
                it("", "", None, std::ptr::null_mut()),
                it("แจ้งปัญหา...", "Report a problem...", Some(report), std::ptr::null_mut()),
                it("คู่มือการใช้งาน", "User manual", Some(manual), std::ptr::null_mut()),
                it("เกี่ยวกับ Thai Braille Studio", "About Thai Braille Studio", Some(about), std::ptr::null_mut()),
            ]))
        });
        m.lock().unwrap().0.as_mut_ptr()
    }

    pub const COUNT: i32 = 8;

    #[no_mangle]
    pub extern "C" fn setInfo(d: NppData) { DATA.with(|x| x.set(Some(d))); }

    #[no_mangle]
    pub extern "C" fn getName() -> *const u16 { w!("Thai Braille Studio").as_ptr() }

    #[no_mangle]
    pub extern "C" fn getFuncsArray(n: *mut i32) -> *mut FuncItem {
        unsafe { if !n.is_null() { *n = COUNT; } }
        items()
    }

    #[no_mangle]
    pub extern "C" fn beNotified(_n: *mut core::ffi::c_void) {}

    #[no_mangle]
    pub extern "C" fn messageProc(_m: u32, _w: WPARAM, _l: LPARAM) -> LRESULT { LRESULT(1) }

    #[no_mangle]
    pub extern "C" fn isUnicode() -> windows::core::BOOL { true.into() }

    #[cfg(test)]
    mod tests {
        #[test]
        fn menu() {
            let mut n = 0;
            let p = super::getFuncsArray(&mut n);
            assert_eq!(n, super::COUNT);
            let first = unsafe { &*p };
            let name = String::from_utf16_lossy(&first.name[..first.name.iter().position(|&c| c == 0).unwrap()]);
            assert!(name == "แปลและแสดงอักษรเบรลล์" || name == "Translate and show braille", "{name}");
            let k = unsafe { &*first.key };
            assert!(k.ctrl && k.alt && k.shift && k.key == b'B');
            assert!(std::mem::size_of::<super::FuncItem>() >= 64 * 2 + 8 + 4 + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language() {
        assert!(english(r#"{"rules":"x","ui_language": "en"}"#, true));
        assert!(!english(r#"{"ui_language":"th"}"#, false));
        assert!(!english(r#"{"ui_language":"auto"}"#, true) && english(r#"{"ui_language":"auto"}"#, false));
        assert!(english("", false) && !english("", true));
    }
    #[test]
    fn decodes() {
        assert_eq!(decode("นาย".as_bytes(), true), "นาย");
        assert_eq!(decode(&[0xB9, 0xD2, 0xC2, b' ', b'A'], false), "นาย A");
        assert_eq!(decode(&[0xDB, 0xFC], false), "??");
        assert_eq!(decode(&[0xE0, 0xE8], false), "เ่");
    }
    #[test]
    fn arguments() {
        assert_eq!(studio_args("a.txt", "new 1", 66, false, 12)[5], "scintilla:66:ansi:12");
        assert_eq!(picked("  ตา\r\n", 60), "ตา");
        assert_eq!(picked("x", 60), "");
    }
}
