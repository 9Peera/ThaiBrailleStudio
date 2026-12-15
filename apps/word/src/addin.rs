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

use crate::settings::Settings;
use crate::word;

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
];

#[derive(Default)]
struct State {
    app: Option<IDispatch>,
    settings: Option<Settings>,
    sets: HashMap<String, tbs::RuleSet>,
    /// The pages last made, and their name (for "save BRF").
    last: Option<(Vec<Vec<String>>, String)>,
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
        st.settings = Some(Settings::load());
        S_OK
    }
    unsafe fn OnDisconnection(&self, _mode: i32, _custom: *mut *mut SAFEARRAY) -> HRESULT {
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
        xml.write(BSTR::from(RIBBON));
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
                    ret(word::text_var(&tbs::builtin::describe(name)));
                    Ok(())
                }
                106 => {
                    let set = self.settings().set;
                    ret(word::int(tbs::builtin::CHOICES.iter().position(|c| *c == set).unwrap_or(0) as i32));
                    Ok(())
                }
                107 => {
                    let i = arg(0).and_then(|v| word::as_i32(v).ok()).unwrap_or(0).max(0) as usize;
                    if let Some(name) = tbs::builtin::CHOICES.get(i) { self.update(|s| s.set = name.to_string()); }
                    Ok(())
                }
                108 => { ret(word::text_var(&self.settings().width.to_string())); Ok(()) }
                110 => { ret(word::text_var(&self.settings().lines.to_string())); Ok(()) }
                109 | 111 => {
                    let text = arg(0).and_then(|v| word::as_string(v).ok()).unwrap_or_default();
                    match text.trim().parse::<usize>() {
                        Ok(n) if id == 109 => self.update(|s| s.width = n.clamp(10, 100)),
                        Ok(n) => self.update(|s| s.lines = n.clamp(3, 60)),
                        Err(_) => word::message("ใส่เป็นตัวเลขครับ", true),
                    }
                    Ok(())
                }
                112 => {
                    word::message(&format!("Thai Braille Studio {}\nแปลอักษรเบรลล์ไทย อังกฤษ คณิตศาสตร์ และโน้ตดนตรี\n© SAINT Technology — GPL-3.0", env!("CARGO_PKG_VERSION")), false);
                    Ok(())
                }
                _ => Err(DISP_E_MEMBERNOTFOUND.into()),
            }
        }));
        match outcome {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) if e.code() == DISP_E_MEMBERNOTFOUND => Err(e),
            Ok(Err(e)) => { word::message(&format!("ทำไม่สำเร็จ: {}", e.message()), true); Ok(()) }
            Err(_) => { word::message("เกิดข้อผิดพลาดภายในโปรแกรม กรุณาแจ้งปัญหา", true); Ok(()) }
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
        s.save();
        // a page made with the old settings is no longer what the user would save
        st.last = None;
    }

    fn app(&self) -> Result<IDispatch> {
        self.state.borrow().app.clone().ok_or_else(|| windows::core::Error::new(E_POINTER, "Word is not connected"))
    }

    /// Runs `f` with the chosen rule set, loading it the first time.
    fn with_set<T>(&self, f: impl FnOnce(&mut tbs::RuleSet, &Settings) -> T) -> Result<T> {
        let s = self.settings();
        let mut st = self.state.borrow_mut();
        if !st.sets.contains_key(&s.set) {
            let rs = tbs::builtin::load(&s.set).map_err(|e| windows::core::Error::new(E_POINTER, e.to_string()))?;
            st.sets.insert(s.set.clone(), rs);
        }
        let rs = st.sets.get_mut(&s.set).unwrap();
        Ok(f(rs, &s))
    }

    /// The active document in braille, in a new document.
    fn translate_document(&self) -> Result<()> {
        let app = self.app()?;
        let text = word::document_text(&app)?;
        let pages = self.with_set(|rs, s| tbs::document::text(rs, &text, &tbs::document::Options { width: s.width, lines: s.lines, ..Default::default() }))?;
        let name = word::get(&word::object(&app, "ActiveDocument", vec![])?, "Name", vec![]).ok()
            .and_then(|v| word::as_string(&v.0).ok()).unwrap_or_else(|| "เอกสาร".into());
        word::braille_document(&app, &pages, &format!("{name} (อักษรเบรลล์)"))?;
        self.state.borrow_mut().last = Some((pages, name));
        Ok(())
    }

    /// A score or Thai notation chosen in Word's file dialog, in braille in a new document.
    fn open_music(&self) -> Result<()> {
        let app = self.app()?;
        let Some(path) = word::pick_file(&app, "เปิดโน้ตดนตรี", &[
            ("โน้ตดนตรี (MusicXML, ABC)", "*.musicxml;*.xml;*.mxl;*.abc"),
            ("โน้ตไทย (ไฟล์ข้อความ)", "*.txt"),
        ])? else { return Ok(()) };
        let bytes = std::fs::read(&path).map_err(|e| windows::core::Error::new(E_POINTER, format!("เปิด {path} ไม่ได้: {e}")))?;
        let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let thai = name.to_ascii_lowercase().ends_with(".txt");
        let pages = self.with_set(|rs, s| tbs::document::pages(rs, &name, &bytes, &tbs::document::Options { width: s.width, lines: s.lines, thai_music: thai, ..Default::default() }))?
            .map_err(|e| windows::core::Error::new(E_POINTER, e))?;
        word::braille_document(&app, &pages, &format!("{name} (อักษรเบรลล์)"))?;
        self.state.borrow_mut().last = Some((pages, name));
        Ok(())
    }

    /// The braille last made (or the active document, translated now) as a BRF file.
    fn save_brf(&self) -> Result<()> {
        if self.state.borrow().last.is_none() { self.translate_document()?; }
        let Some((pages, name)) = self.state.borrow().last.clone() else { return Ok(()) };
        let base = name.rsplit_once('.').map(|(b, _)| b.to_string()).unwrap_or(name);
        let Some(path) = word::save_brf_path(&format!("{base}.brf")) else { return Ok(()) };
        std::fs::write(&path, tbs::document::to_brf(&pages)).map_err(|e| windows::core::Error::new(E_POINTER, format!("บันทึกไม่ได้: {e}")))?;
        word::message(&format!("บันทึก {path} แล้ว ({} หน้า)", pages.len()), false);
        Ok(())
    }
}
