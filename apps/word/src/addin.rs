//! The add-in object: IDTExtensibility2 (Word connects and disconnects it), IRibbonExtensibility (the
//! ribbon tab) and IDispatch (the ribbon's callbacks, by name).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::Ordering;

use windows::core::{implement, interface, Result, BSTR, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{DISP_E_MEMBERNOTFOUND, DISP_E_UNKNOWNNAME, E_NOTIMPL, E_POINTER, S_OK};
use windows::Win32::System::Com::{IDispatch, IDispatch_Impl, IDispatch_Vtbl, ITypeInfo, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO, SAFEARRAY};
use windows::Win32::System::Variant::VARIANT;

use tbs::settings::Settings;
use crate::{capture, word};

/// Office's add-in interface (Extensibility, dual).
#[interface("B65AD801-ABAF-11D0-BB8B-00A0C90F2744")]
pub unsafe trait IDTExtensibility2: IDispatch {
    unsafe fn OnConnection(&self, application: *mut c_void, mode: i32, addin: *mut c_void, custom: *mut *mut SAFEARRAY) -> HRESULT;
    unsafe fn OnDisconnection(&self, mode: i32, custom: *mut *mut SAFEARRAY) -> HRESULT;
    unsafe fn OnAddInsUpdate(&self, custom: *mut *mut SAFEARRAY) -> HRESULT;
    unsafe fn OnStartupComplete(&self, custom: *mut *mut SAFEARRAY) -> HRESULT;
    unsafe fn OnBeginShutdown(&self, custom: *mut *mut SAFEARRAY) -> HRESULT;
}

/// Office's ribbon interface (dual).
#[interface("000C0396-0000-0000-C000-000000000046")]
pub unsafe trait IRibbonExtensibility: IDispatch {
    unsafe fn GetCustomUI(&self, ribbon_id: *const u16, xml: *mut BSTR) -> HRESULT;
}

const RIBBON: &str = include_str!("ribbon.xml");
const RIBBON_EN: &str = include_str!("ribbon-en.xml");

/// The ribbon's callbacks: name → dispatch id.
const CALLBACKS: &[(&str, i32)] = &[
    ("OnTranslate", 101),
    ("OnOpenMusic", 102),
    ("OnSaveBrf", 103),
    ("GetSetCount", 104),
    ("GetSetLabel", 105),
    ("GetSetIndex", 106),
    ("OnSetChanged", 107),
    ("GetWidth", 108),
    ("OnWidth", 109),
    ("GetLines", 110),
    ("OnLines", 111),
    ("OnAbout", 112),
    ("OnEmboss", 113),
    ("OnSettings", 114),
    ("OnTactile", 115),
    ("OnReport", 116),
    ("OnInsertPrintPage", 117),
    ("OnInsertHead", 118),
    ("OnReviewNext", 119),
    ("OnReviewPrevious", 120),
    ("OnEditor", 121),
    ("OnBackFile", 122),
    ("OnCorrect", 123),
    ("OnManual", 124),
    ("OnFormat0", 130), ("OnFormat1", 131), ("OnFormat2", 132), ("OnFormat3", 133), ("OnFormat4", 134), ("OnFormat5", 135),
    ("OnFormat6", 136), ("OnFormat7", 137), ("OnFormat8", 138), ("OnFormat9", 139), ("OnFormat10", 140),
];

/// The document variable that keeps the paragraph formats chosen by hand (in the .docx).
const FORMATS_VARIABLE: &str = "ThaiBrailleStudio.Formats";
/// The choices for the document's pictures (tactile graphic or description, by picture), kept in it.
const GRAPHICS_VARIABLE: &str = "ThaiBrailleStudio.Graphics";

#[derive(Default)]
struct State {
    app: Option<IDispatch>,
    settings: Option<Settings>,
    sets: HashMap<String, tbs::RuleSet>,
    /// The pages last made, and their name (for "save BRF").
    last: Option<(Vec<Vec<String>>, String)>,
    /// The points to proofread of the last layout: (Word paragraph, what), and the document's full name.
    review: Option<(String, Vec<(i32, String)>)>,
}

#[implement(IDTExtensibility2, IRibbonExtensibility)]
pub struct AddIn { state: RefCell<State> }

impl AddIn {
    pub fn new() -> AddIn {
        crate::LIVE.fetch_add(1, Ordering::SeqCst);
        AddIn { state: RefCell::new(State::default()) }
    }
}

impl Drop for AddIn {
    fn drop(&mut self) { crate::LIVE.fetch_sub(1, Ordering::SeqCst); }
}

impl IDTExtensibility2_Impl for AddIn_Impl {
    unsafe fn OnConnection(&self, application: *mut c_void, _mode: i32, _addin: *mut c_void, _custom: *mut *mut SAFEARRAY) -> HRESULT {
        let mut st = self.state.borrow_mut();
        st.app = word::dispatch_from_raw(application);
        let settings = Settings::load();
        tbs::i18n::set(tbs::i18n::resolve(&settings.ui_language, crate::system_is_thai()));
        st.settings = Some(settings);
        drop(st);
        crate::keys::install(self as *const AddIn_Impl);
        S_OK
    }
    unsafe fn OnDisconnection(&self, _mode: i32, _custom: *mut *mut SAFEARRAY) -> HRESULT {
        crate::keys::remove();
        let mut st = self.state.borrow_mut();
        st.app = None;
        st.sets.clear();
        S_OK
    }
    unsafe fn OnAddInsUpdate(&self, _custom: *mut *mut SAFEARRAY) -> HRESULT { S_OK }
    unsafe fn OnStartupComplete(&self, _custom: *mut *mut SAFEARRAY) -> HRESULT { S_OK }
    unsafe fn OnBeginShutdown(&self, _custom: *mut *mut SAFEARRAY) -> HRESULT { S_OK }
}

impl IRibbonExtensibility_Impl for AddIn_Impl {
    unsafe fn GetCustomUI(&self, _ribbon_id: *const u16, xml: *mut BSTR) -> HRESULT {
        if xml.is_null() { return E_POINTER; }
        xml.write(BSTR::from(if tbs::i18n::english() { RIBBON_EN } else { RIBBON }));
        S_OK
    }
}

impl IDispatch_Impl for AddIn_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> { Ok(0) }

    fn GetTypeInfo(&self, _index: u32, _lcid: u32) -> Result<ITypeInfo> { Err(E_NOTIMPL.into()) }

    fn GetIDsOfNames(&self, _riid: *const GUID, names: *const PCWSTR, count: u32, _lcid: u32, ids: *mut i32) -> Result<()> {
        if names.is_null() || ids.is_null() || count == 0 { return Err(E_POINTER.into()); }
        let mut unknown = false;
        for k in 0..count as usize {
            let name = unsafe { (*names.add(k)).to_string() }.unwrap_or_default();
            let id = if k == 0 { CALLBACKS.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)).map(|x| x.1) } else { None };
            unsafe { *ids.add(k) = id.unwrap_or(-1) };
            unknown |= id.is_none();
        }
        if unknown { Err(DISP_E_UNKNOWNNAME.into()) } else { Ok(()) }
    }

    fn Invoke(&self, id: i32, _riid: *const GUID, _lcid: u32, _flags: DISPATCH_FLAGS, params: *const DISPPARAMS, result: *mut VARIANT, _excep: *mut EXCEPINFO, _arg_err: *mut u32) -> Result<()> {
        // arguments arrive last first: args(0) is the last one
        let args: &[VARIANT] = unsafe {
            if params.is_null() || (*params).rgvarg.is_null() { &[] } else { std::slice::from_raw_parts((*params).rgvarg, (*params).cArgs as usize) }
        };
        let arg = |k: usize| args.get(k);
        // the result belongs to the caller: written without dropping what was there, and not cleared here
        let ret = |v: word::Var| { if !result.is_null() { unsafe { result.write(std::ptr::read(&v.0)) }; std::mem::forget(v); } };
        // a panic must not cross into Word
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<()> {
            match id {
                101 => self.translate_document(),
                102 => self.open_music(),
                103 => self.save_brf(),
                104 => { ret(word::int(tbs::builtin::CHOICES.len() as i32)); Ok(()) }
                105 => {
                    let i = arg(0).and_then(|v| word::as_i32(v).ok()).unwrap_or(0).max(0) as usize;
                    let name = tbs::builtin::CHOICES.get(i).copied().unwrap_or("");
                    ret(word::text_var(&tbs::builtin::label(name)));
                    Ok(())
                }
                106 => {
                    let set = self.settings().rules;
                    ret(word::int(tbs::builtin::CHOICES.iter().position(|c| *c == set).unwrap_or(0) as i32));
                    Ok(())
                }
                107 => {
                    let i = arg(0).and_then(|v| word::as_i32(v).ok()).unwrap_or(0).max(0) as usize;
                    if let Some(name) = tbs::builtin::CHOICES.get(i) { self.update(|s| s.rules = name.to_string()); }
                    Ok(())
                }
                108 => { ret(word::text_var(&self.settings().cells.to_string())); Ok(()) }
                110 => { ret(word::text_var(&self.settings().lines.to_string())); Ok(()) }
                109 | 111 => {
                    let text = arg(0).and_then(|v| word::as_string(v).ok()).unwrap_or_default();
                    match text.trim().parse::<usize>() {
                        // 0: what the paper takes
                        Ok(n) if id == 109 => self.update(|s| s.cells = if n == 0 { 0 } else { n.clamp(10, 100) }),
                        Ok(n) => self.update(|s| s.lines = if n == 0 { 0 } else { n.clamp(3, 60) }),
                        Err(_) => word::message(tbs::tr!("ใส่เป็นตัวเลข (0 = ตามกระดาษ)", "Enter a number (0 = as the paper)"), true),
                    }
                    Ok(())
                }
                112 => {
                    word::message(&tbs::tr!("Thai Braille Studio {}\nแปลอักษรเบรลล์ไทย อังกฤษ คณิตศาสตร์ และโน้ตดนตรี\n© มูลนิธิธรรมิกชนเพื่อคนตาบอดในประเทศไทย ในพระบรมราชูปถัมภ์ — GPL-3.0", "Thai Braille Studio {}\nBraille translation for Thai, English, mathematics and music\n© Thammikachon Foundation for the Blind in Thailand, under Royal Patronage — GPL-3.0", env!("CARGO_PKG_VERSION")), false);
                    Ok(())
                }
                113 => self.emboss(),
                114 => self.studio("--settings"),
                115 => self.tactile(),
                116 => self.report(),
                117 => self.insert_print_page(),
                118 => self.insert_head(),
                119 => self.review(1),
                120 => self.review(-1),
                121 => self.studio("--editor"),
                122 => self.studio("--back"),
                123 => self.correct(),
                124 => self.studio("--manual"),
                130..=140 => self.set_format((id - 130) as usize),
                _ => Err(DISP_E_MEMBERNOTFOUND.into()),
            }
        }));
        match outcome {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) if e.code() == DISP_E_MEMBERNOTFOUND => Err(e),
            Ok(Err(e)) => { word::message(&tbs::tr!("ทำไม่สำเร็จ: {}", "Failed: {}", e.message()), true); Ok(()) }
            Err(_) => { word::message(tbs::tr!("เกิดข้อผิดพลาดภายในโปรแกรม กรุณาแจ้งปัญหา", "An internal error occurred. Please report it."), true); Ok(()) }
        }
    }
}

impl AddIn_Impl {
    fn settings(&self) -> Settings {
        self.state.borrow().settings.clone().unwrap_or_default()
    }

    fn update(&self, f: impl FnOnce(&mut Settings)) {
        let mut st = self.state.borrow_mut();
        let s = st.settings.get_or_insert_with(Settings::load);
        f(s);
        let _ = s.save();
        // a page made with the old settings is no longer what the user would save
        st.last = None;
    }

    fn app(&self) -> Result<IDispatch> {
        self.state.borrow().app.clone().ok_or_else(|| windows::core::Error::new(E_POINTER, "Word is not connected"))
    }

    /// Runs `f` with the chosen rule set, loading it the first time.
    fn with_set<T>(&self, f: impl FnOnce(&mut tbs::RuleSet, &Settings) -> T) -> Result<T> {
        // the settings file is shared with the main program: read it again, it may have changed there
        let s = Settings::load();
        let mut st = self.state.borrow_mut();
        st.settings = Some(s.clone());
        if !st.sets.contains_key(&s.rules) {
            let rs = tbs::builtin::load(&s.rules).map_err(|e| windows::core::Error::new(E_POINTER, e.to_string()))?;
            st.sets.insert(s.rules.clone(), rs);
        }
        let rs = st.sets.get_mut(&s.rules).unwrap();
        Ok(f(rs, &s))
    }

    /// The active document in braille, in a new document.
    fn translate_document(&self) -> Result<()> {
        let (laid, name) = self.lay_out_document()?;
        let app = self.app()?;
        word::braille_document(&app, &laid.pages, &tbs::trf!("{name} (อักษรเบรลล์)", "{name} (braille)"))?;
        if !laid.checks.is_empty() {
            word::message(&tbs::tr!("ควรตรวจก่อนพิมพ์:\n{}", "Check before embossing:\n{}", laid.checks.iter().take(12).map(|c| format!("• {c}")).collect::<Vec<_>>().join("\n")), true);
        }
        self.state.borrow_mut().last = Some((laid.pages, name));
        Ok(())
    }

    /// The active document laid out with the settings: its structure (headings, lists, quotes, tables, notes,
    /// pictures' descriptions) from Word, the paragraph formats chosen by hand, pictures of [[ภาพนูน …]] found
    /// from its folder. The points to proofread are kept for "next point to check".
    fn lay_out_document(&self) -> Result<(tbs::document::Laid, String)> {
        let app = self.app()?;
        let doc = word::object(&app, "ActiveDocument", vec![])?;
        let name = word::get(&doc, "Name", vec![]).ok().and_then(|v| word::as_string(&v.0).ok()).unwrap_or_else(|| tbs::tr!("เอกสาร", "Document").into());
        let full = word::get(&doc, "FullName", vec![]).ok().and_then(|v| word::as_string(&v.0).ok()).unwrap_or_else(|| name.clone());
        let folder = word::get(&doc, "Path", vec![]).ok().and_then(|v| word::as_string(&v.0).ok()).filter(|p| !p.is_empty()).map(std::path::PathBuf::from);
        word::status(&app, tbs::tr!("กำลังอ่านโครงสร้างเอกสาร…", "Reading the document structure…"));
        // pictures: the choices kept in the document over the person's, the setting for the rest
        let doc_choices: tbs::pictures::Choices = serde_json::from_str(&capture::variable(&doc, GRAPHICS_VARIABLE)).unwrap_or_default();
        let policy = tbs::settings::Settings::load().picture_policy(&doc_choices);
        let cap = capture::capture_with(&doc, policy.all || !policy.chosen.is_empty())?;
        let d = tbs::structured::build_with(&cap.blocks, &|b, alt| policy.marker(b, alt));
        // the choices for this document's pictures go with it (to another computer, to a colleague)
        let images: Vec<&[u8]> = cap.blocks.iter().flat_map(|b| match b { tbs::structured::Block::Para { images, .. } => images.iter().flatten().map(|v| v.as_slice()).collect::<Vec<_>>(), _ => vec![] }).collect();
        let keep = tbs::pictures::for_pictures(&policy.chosen, images);
        if keep != doc_choices && !(keep.is_empty() && capture::variable(&doc, GRAPHICS_VARIABLE).is_empty()) {
            let _ = capture::set_variable(&doc, GRAPHICS_VARIABLE, &if keep.is_empty() { String::new() } else { serde_json::to_string(&keep).unwrap() });
        }
        let overrides: Vec<tbs::format::Override> = serde_json::from_str(&capture::variable(&doc, FORMATS_VARIABLE)).unwrap_or_default();
        word::status(&app, tbs::tr!("กำลังแปล…", "Translating…"));
        let mut laid = self.with_set(|rs, s| {
            let mut o = s.options(folder, false);
            o.profile.line_paragraphs = true;
            o.overrides = overrides;
            tbs::document::text_layout(rs, &d.text, &o)
        })?;
        laid.checks.extend(d.warnings.iter().cloned());
        let points = laid.review.iter().map(|r| {
            let block = d.sources.get(r.line).copied().unwrap_or(0);
            (cap.paras.get(block).copied().unwrap_or(1), format!("{} — {}", r.what, r.text))
        }).collect();
        self.state.borrow_mut().review = Some((full, points));
        word::status(&app, &tbs::tr!("{} หน้าอักษรเบรลล์ · จุดที่ควรตรวจ {} จุด (Ctrl+Alt+Shift+N)", "{} braille pages · {} points to check (Ctrl+Alt+Shift+N)", laid.pages.len(), laid.review.len()));
        Ok((laid, name))
    }

    /// The next (step 1) or previous (-1) point to proofread: its paragraph is selected, the reason is in the
    /// status bar and in a message.
    fn review(&self, step: i32) -> Result<()> {
        let app = self.app()?;
        let doc = word::object(&app, "ActiveDocument", vec![])?;
        let full = word::get(&doc, "FullName", vec![]).ok().and_then(|v| word::as_string(&v.0).ok()).unwrap_or_default();
        let fresh = matches!(&self.state.borrow().review, Some((f, _)) if *f == full);
        if !fresh { self.lay_out_document()?; }
        let points = self.state.borrow().review.as_ref().map(|r| r.1.clone()).unwrap_or_default();
        if points.is_empty() { word::message(tbs::tr!("ไม่มีจุดที่ควรตรวจ", "No points to check"), false); return Ok(()); }
        let here = capture::selection_paragraph(&app, &doc)?;
        let k = if step > 0 { points.iter().position(|p| p.0 > here) } else { points.iter().rposition(|p| p.0 < here) };
        let (k, wrapped) = match k { Some(k) => (k, ""), None if step > 0 => (0, tbs::tr!("กลับไปจุดแรก · ", "Back to the first point · ")), None => (points.len() - 1, tbs::tr!("ไปจุดสุดท้าย · ", "To the last point · ")) };
        let (para, what) = &points[k];
        capture::select_paragraph(&doc, *para)?;
        word::status(&app, &tbs::tr!("{}จุดที่ {} จาก {}: {}", "{}Point {} of {}: {}", wrapped, k + 1, points.len(), what));
        Ok(())
    }

    /// The paragraph format FORMATS[i] for the paragraph at the cursor, kept in the document.
    fn set_format(&self, i: usize) -> Result<()> {
        let Some((word_, _)) = tbs::format::FORMATS.get(i) else { return Ok(()) };
        let label = tbs::format::format_label(i);
        let app = self.app()?;
        let doc = word::object(&app, "ActiveDocument", vec![])?;
        let here = capture::selection_paragraph(&app, &doc)?;
        let cap = capture::capture(&doc)?;
        let block = cap.paras.iter().rposition(|&p| p <= here).unwrap_or(0);
        let d = tbs::structured::build(&cap.blocks);
        let Some(line) = d.sources.iter().position(|&b| b == block).and_then(|l| d.text.split('\n').nth(l)) else {
            word::message(tbs::tr!("ย่อหน้านี้ไม่มีข้อความ", "This paragraph has no text"), true);
            return Ok(());
        };
        let key = tbs::format::override_key(line);
        let mut list: Vec<tbs::format::Override> = serde_json::from_str(&capture::variable(&doc, FORMATS_VARIABLE)).unwrap_or_default();
        tbs::document::set_override(&mut list, &key, word_);
        capture::set_variable(&doc, FORMATS_VARIABLE, &if list.is_empty() { String::new() } else { serde_json::to_string(&list).unwrap() })?;
        self.state.borrow_mut().review = None;
        word::status(&app, &tbs::trf!("จัดย่อหน้านี้เป็น {label} แล้ว (เก็บไว้ในเอกสาร ไม่แก้ข้อความ)", "Paragraph formatted as {label} (kept in the document; the text is not changed)"));
        Ok(())
    }

    /// [[หน้า n]] at the cursor: n follows the last print page marker before it.
    fn insert_print_page(&self) -> Result<()> {
        let app = self.app()?;
        let doc = word::object(&app, "ActiveDocument", vec![])?;
        let sel = word::object(&app, "Selection", vec![])?;
        let at = word::get(&sel, "Start", vec![]).ok().and_then(|v| word::as_i32(&v.0).ok()).unwrap_or(0);
        let before = word::as_object(&word::call(&doc, "Range", vec![word::int(0), word::int(at)])?.0)
            .and_then(|r| word::get(&r, "Text", vec![]).and_then(|v| word::as_string(&v.0))).unwrap_or_default();
        let marker = format!("[[หน้า {}]]", tbs::format::next_print_page(&before));
        word::call(&sel, "Collapse", vec![word::int(1)])?;
        word::call(&sel, "TypeText", vec![word::text_var(&marker)])?;
        word::status(&app, &tbs::trf!("แทรก {marker} แล้ว แก้เลขได้โดยพิมพ์ทับ", "Inserted {marker}; type over the number to change it"));
        Ok(())
    }

    /// [[หัวกระดาษ …]] at the cursor: with the selected text, or empty with the cursor inside to type the head.
    fn insert_head(&self) -> Result<()> {
        let app = self.app()?;
        let sel = word::object(&app, "Selection", vec![])?;
        let picked = word::get(&sel, "Text", vec![]).ok().and_then(|v| word::as_string(&v.0).ok()).unwrap_or_default();
        let picked: String = picked.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
        let picked = if picked.chars().count() <= 1 { String::new() } else { picked };
        word::call(&sel, "Collapse", vec![word::int(1)])?;
        word::call(&sel, "TypeText", vec![word::text_var(&format!("[[หัวกระดาษ {picked}]]"))])?;
        if picked.is_empty() {
            word::call(&sel, "MoveLeft", vec![word::int(1), word::int(2)])?;
            word::status(&app, tbs::tr!("พิมพ์หัวกระดาษ (ปล่อยว่าง = เลิกแสดงหัวกระดาษ)", "Type the running head (empty = stop showing a running head)"));
        } else {
            word::status(&app, &tbs::trf!("หัวกระดาษเปลี่ยนเป็น {picked} ตั้งแต่หน้าอักษรเบรลล์ถัดไป", "The running head becomes {picked} from the next braille page"));
        }
        Ok(())
    }

    /// A shortcut from the keyboard hook (Ctrl+Alt+Shift+key); false when it is not ours.
    pub(crate) fn shortcut(&self, key: u16) -> bool {
        let r = match key {
            0x50 => self.insert_print_page(), // P
            0x48 => self.insert_head(),       // H
            0x4E => self.review(1),           // N
            0x42 => self.review(-1),          // B
            _ => return false,
        };
        if let Err(e) = r { word::message(&tbs::tr!("ทำไม่สำเร็จ: {}", "Failed: {}", e.message()), true); }
        true
    }

    /// The document embossed with the settings' embosser, after a confirmation that says what will happen.
    fn emboss(&self) -> Result<()> {
        let (laid, name) = self.lay_out_document()?;
        let s = Settings::load();
        let e = s.embosser();
        if e.id == "generic" || s.printer.is_empty() {
            word::message(tbs::tr!("เลือกรุ่นเครื่องพิมพ์อักษรเบรลล์และคิวพิมพ์ก่อน: แท็บ อักษรเบรลล์ 1.0 › ตั้งค่า…", "Choose the embosser model and print queue first: Braille 1.0 tab › Settings…"), true);
            return Ok(());
        }
        let a = s.area();
        let mut text = tbs::tr!("พิมพ์ {} {} หน้า ที่ {} ({})\n{}\n{} ชุด{}", "Emboss {}, {} pages, on {} ({})\n{}\n{} copies{}", name, laid.pages.len(), s.printer, tbs::paper::display(e.name), a.summary(), s.copies.max(1), if s.duplex && e.duplex { tbs::tr!(" สองหน้า", ", double-sided") } else { "" });
        if !e.through_driver() { if let Ok((_, _, panel)) = s.job(&laid.pages) { if !panel.is_empty() { text.push_str(&format!("\n\n{panel}")); } } }
        if !laid.checks.is_empty() { text.push_str(&tbs::tr!("\n\nยังมีเรื่องที่ควรตรวจ {} เรื่อง", "\n\n{} things still to check", laid.checks.len())); }
        if !word::confirm(&text) { return Ok(()); }
        let r = if e.through_driver() {
            let p = &a.paper;
            let g = s.geometry();
            let left = (p.width_mm - p.cells as f64 * g.cell) / 2.0 + a.left as f64 * g.cell;
            let top = (p.height_mm - p.lines as f64 * g.line) / 2.0 + a.top as f64 * g.line;
            let dots = tbs_print::braille_dot_pages_sized(&laid.pages, p.width_mm, p.height_mm, left, top, g);
            (0..s.copies.max(1)).try_for_each(|_| tbs_print::draw(&s.printer, &name, &dots))
        } else {
            s.job(&laid.pages).and_then(|(bytes, times, _)| tbs_print::send_raw(&s.printer, &name, &bytes, times))
        };
        match r {
            Ok(()) => word::message(&tbs::tr!("ส่ง {} หน้าไปที่ {} แล้ว", "Sent {} pages to {}", laid.pages.len(), s.printer), false),
            Err(e) => word::message(&tbs::trf!("พิมพ์ไม่สำเร็จ: {e}", "Could not emboss: {e}"), true),
        }
        self.state.borrow_mut().last = Some((laid.pages, name));
        Ok(())
    }

    /// Opens the main program (installed beside the add-in) on its settings or its tactile graphics tool.
    fn studio(&self, what: &str) -> Result<()> { self.studio_with(&[what]) }

    /// The tactile graphics tool: with the picture selected in Word (its choice remembered for that picture,
    /// used whenever a document with it is translated), else empty to pick a picture file.
    fn tactile(&self) -> Result<()> {
        let app = self.app()?;
        let Some(bytes) = capture::selected_picture(&app) else { return self.studio("--tactile") };
        if !tbs::pictures::readable(&bytes) {
            word::message(tbs::tr!("ภาพนี้เป็นภาพแบบที่ทำภาพนูนไม่ได้ (เช่น EMF/WMF หรือแผนภูมิของ Office)\nบันทึกเป็น PNG หรือ JPEG แล้ววางแทนภาพเดิม", "This picture cannot be made tactile (such as EMF/WMF or an Office chart).\nSave it as PNG or JPEG and put that in its place."), true);
            return Ok(());
        }
        let path = tbs::pictures::cached(&bytes, &tbs::pictures::cache_folder()).map_err(|e| windows::core::Error::new(E_POINTER, e))?;
        self.studio_with(&["--tactile", &path.to_string_lossy(), "--picture", &tbs::pictures::key(&bytes)])
    }

    /// The problem report form of the main program, with the text selected in Word (a word or a sentence
    /// that translates wrongly) already filled in.
    fn report(&self) -> Result<()> { let p = self.picked(300); self.studio_with(&["--report", &p]) }

    /// The correction dialog of the main program with the word selected in Word.
    fn correct(&self) -> Result<()> { let p = self.picked(60); self.studio_with(&["--correct", &p]) }

    fn picked(&self, most: usize) -> String {
        let picked = self.app().and_then(|app| {
            let sel = word::object(&app, "Selection", vec![])?;
            let t = word::get(&sel, "Text", vec![])?;
            word::as_string(&t.0)
        }).unwrap_or_default();
        // a bare caret selects one character; Word ends paragraphs with \r and cells with \x07
        let picked: String = picked.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(most).collect();
        if picked.chars().count() <= 1 { String::new() } else { picked }
    }

    fn studio_with(&self, args: &[&str]) -> Result<()> {
        let exe = studio_exe(std::path::Path::new(&crate::module_path()), &install_dirs());
        if let Err(e) = std::process::Command::new(&exe).args(args).spawn() {
            word::message(&tbs::tr!("เปิดโปรแกรม Thai Braille Studio ไม่ได้ ({}): {}", "Could not open Thai Braille Studio ({}): {}", exe.display(), e), true);
        }
        Ok(())
    }

    /// A score or Thai notation chosen in Word's file dialog, in braille in a new document.
    fn open_music(&self) -> Result<()> {
        let app = self.app()?;
        let Some(path) = word::pick_file(&app, tbs::tr!("เปิดโน้ตดนตรี", "Open music"), &[
            (tbs::tr!("โน้ตดนตรี (MusicXML, ABC)", "Music (MusicXML, ABC)"), "*.musicxml;*.xml;*.mxl;*.abc"),
            (tbs::tr!("โน้ตไทย (ไฟล์ข้อความ)", "Thai notation (text file)"), "*.txt"),
        ])? else { return Ok(()) };
        let bytes = std::fs::read(&path).map_err(|e| windows::core::Error::new(E_POINTER, tbs::trf!("เปิด {path} ไม่ได้: {e}", "Could not open {path}: {e}")))?;
        let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let thai = name.to_ascii_lowercase().ends_with(".txt");
        let folder = std::path::Path::new(&path).parent().map(|p| p.to_path_buf());
        let pages = self.with_set(|rs, s| tbs::document::pages(rs, &name, &bytes, &s.options(folder, thai)))?
            .map_err(|e| windows::core::Error::new(E_POINTER, e))?;
        word::braille_document(&app, &pages, &tbs::trf!("{name} (อักษรเบรลล์)", "{name} (braille)"))?;
        self.state.borrow_mut().last = Some((pages, name));
        Ok(())
    }

    /// The braille last made (or the active document, translated now) as a BRF file.
    fn save_brf(&self) -> Result<()> {
        if self.state.borrow().last.is_none() { self.translate_document()?; }
        let Some((pages, name)) = self.state.borrow().last.clone() else { return Ok(()) };
        let base = name.rsplit_once('.').map(|(b, _)| b.to_string()).unwrap_or(name);
        let Some(path) = word::save_brf_path(&format!("{base}.brf")) else { return Ok(()) };
        std::fs::write(&path, tbs::document::to_brf(&pages)).map_err(|e| windows::core::Error::new(E_POINTER, tbs::trf!("บันทึกไม่ได้: {e}", "Could not save: {e}")))?;
        word::message(&tbs::tr!("บันทึก {} แล้ว ({} หน้า)", "Saved {} ({} pages)", path, pages.len()), false);
        Ok(())
    }
}

const STUDIO_EXE: &str = "thai-braille-studio.exe";

/// The main program. The installer puts this DLL in <install>\\word\\x64 (or x86) and the program in
/// <install>, so the folders above the DLL come first, then where the installer recorded the install
/// (`dirs`), then the usual folder. A missing program gives the first place, for the message.
pub fn studio_exe(dll: &std::path::Path, dirs: &[std::path::PathBuf]) -> std::path::PathBuf {
    let near = dll.ancestors().skip(1).take(3).map(|d| d.join(STUDIO_EXE));
    let recorded = dirs.iter().map(|d| d.join(STUDIO_EXE));
    let pf = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from).unwrap_or_else(|| "C:\\Program Files".into());
    let mut all = near.chain(recorded).chain([pf.join("Thai Braille Studio").join(STUDIO_EXE)]);
    let first = dll.ancestors().nth(3).map(|d| d.join(STUDIO_EXE));
    all.find(|p| p.is_file()).or(first).unwrap_or_else(|| STUDIO_EXE.into())
}

/// InstallDir from Software\\ThaiBrailleStudio, per user then per machine.
fn install_dirs() -> Vec<std::path::PathBuf> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut out = Vec::new();
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let ok = unsafe { RegGetValueW(root, w!("Software\\ThaiBrailleStudio"), w!("InstallDir"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) };
        if ok.is_ok() {
            let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
            if n > 0 { out.push(String::from_utf16_lossy(&buf[..n]).into()); }
        }
    }
    out
}

#[cfg(test)]
mod studio_tests {
    use super::*;

    #[test]
    fn finds_the_program_above_the_dll() {
        let root = std::env::temp_dir().join(format!("tbs-word-{}", std::process::id()));
        let dll_dir = root.join("word").join("x64");
        std::fs::create_dir_all(&dll_dir).unwrap();
        let dll = dll_dir.join("thai_braille_studio_word.dll");
        // nowhere: the install folder is named, for the message
        let pf = std::env::var_os("ProgramFiles").map(std::path::PathBuf::from).unwrap_or_default();
        if !pf.join("Thai Braille Studio").join(STUDIO_EXE).is_file() {
            assert_eq!(studio_exe(&dll, &[]).parent().unwrap(), root.as_path());
        }
        // the installed layout
        std::fs::write(root.join(STUDIO_EXE), b"").unwrap();
        assert_eq!(studio_exe(&dll, &[]), root.join(STUDIO_EXE));
        // the recorded folder when the DLL is elsewhere
        let other = std::env::temp_dir().join(format!("tbs-word-other-{}", std::process::id())).join("x.dll");
        assert_eq!(studio_exe(&other, &[root.clone()]), root.join(STUDIO_EXE));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
