//! Thai Braille Studio for Microsoft Word: a COM add-in (an in-process server) that adds the ribbon tab
//! "อักษรเบรลล์ 1.0": translate the document, open a score (MusicXML, .mxl, ABC) or Thai notation, save
//! BRF, choose the rules and the page size. The rules are built in (tbs feature builtin-rules).
//!
//! Install for the current user without administrator rights: `regsvr32 thai_braille_studio_word.dll`
//! (the DLL must match Word: 64-bit for 64-bit Office). Remove: `regsvr32 /u thai_braille_studio_word.dll`.

#![cfg(windows)]
#![allow(non_snake_case)]

pub mod addin;
mod capture;
mod keys;
mod word;

use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};

use windows::core::{implement, IUnknown, Interface, Ref, Result, BOOL, GUID, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_POINTER, HINSTANCE, HMODULE, S_FALSE, S_OK};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, REG_DWORD, REG_SZ};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

/// The add-in's class and program id (distinct from version 0.3's ThaiBrailleStudio.WordAddin, so both can
/// be installed while 1.0 is being tried).
pub const CLSID_ADDIN: GUID = GUID::from_u128(0x29952406_acbf_4137_b2b7_bcf2df499865);
pub const PROGID: &str = "ThaiBrailleStudio.Word1";
const NAME: &str = "Thai Braille Studio 1.0";
pub(crate) const NAME_FOR_MESSAGES: &str = NAME;
const DESCRIPTION: &str = "แปลเอกสาร Word และโน้ตดนตรี (MusicXML, ABC, โน้ตไทย) เป็นอักษรเบรลล์";

static MODULE: AtomicIsize = AtomicIsize::new(0);
/// Live objects and server locks: the DLL may be unloaded when there are none.
pub(crate) static LIVE: AtomicUsize = AtomicUsize::new(0);

#[no_mangle]
extern "system" fn DllMain(module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH { MODULE.store(module.0 as isize, Ordering::Relaxed); }
    BOOL(1)
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<'_, IUnknown>, iid: *const GUID, object: *mut *mut c_void) -> Result<()> {
        if object.is_null() { return Err(E_POINTER.into()); }
        unsafe { *object = std::ptr::null_mut(); }
        if outer.is_some() { return Err(CLASS_E_NOAGGREGATION.into()); }
        let unknown: IUnknown = addin::AddIn::new().into();
        unsafe { unknown.query(iid, object).ok() }
    }

    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() { LIVE.fetch_add(1, Ordering::SeqCst); } else { LIVE.fetch_sub(1, Ordering::SeqCst); }
        Ok(())
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if out.is_null() || clsid.is_null() { return E_POINTER; }
    *out = std::ptr::null_mut();
    if *clsid != CLSID_ADDIN { return CLASS_E_CLASSNOTAVAILABLE; }
    let factory: IClassFactory = Factory.into();
    factory.query(iid, out)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LIVE.load(Ordering::SeqCst) == 0 { S_OK } else { S_FALSE }
}

/// Whether the Windows display language is Thai (for the interface language "auto").
pub(crate) fn system_is_thai() -> bool {
    tbs::i18n::langid_is_thai(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}

pub(crate) fn module_path() -> String {
    let mut buf = vec![0u16; 32768];
    let n = unsafe { GetModuleFileNameW(Some(HMODULE(MODULE.load(Ordering::Relaxed) as *mut c_void)), &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn set_string(key: &str, name: Option<&str>, value: &str) -> Result<()> {
    let (key, value) = (HSTRING::from(key), HSTRING::from(value));
    let name = name.map(HSTRING::from);
    let name_ptr = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
    let bytes = (value.len() + 1) * 2;
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, name_ptr, REG_SZ.0, Some(value.as_ptr() as *const c_void), bytes as u32).ok() }
}

fn set_dword(key: &str, name: &str, value: u32) -> Result<()> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, REG_DWORD.0, Some(&value as *const u32 as *const c_void), 4).ok() }
}

fn delete_tree(root: HKEY, key: &str) {
    let key = HSTRING::from(key);
    let _ = unsafe { RegDeleteTreeW(root, &key) };
}

fn keys() -> (String, String, String) {
    let clsid = format!("{{{:?}}}", CLSID_ADDIN);
    (format!("Software\\Classes\\CLSID\\{clsid}"), format!("Software\\Classes\\{PROGID}"), format!("Software\\Microsoft\\Office\\Word\\Addins\\{PROGID}"))
}

/// Registers the add-in for the current user (no administrator rights needed): the COM class, its
/// program id, and the Word add-in entry that loads it when Word starts.
#[no_mangle]
extern "system" fn DllRegisterServer() -> HRESULT {
    let (class, progid, addin) = keys();
    let clsid = format!("{{{:?}}}", CLSID_ADDIN);
    let r = (|| -> Result<()> {
        set_string(&class, None, NAME)?;
        set_string(&format!("{class}\\InprocServer32"), None, &module_path())?;
        set_string(&format!("{class}\\InprocServer32"), Some("ThreadingModel"), "Apartment")?;
        set_string(&format!("{class}\\ProgID"), None, PROGID)?;
        set_string(&progid, None, NAME)?;
        set_string(&format!("{progid}\\CLSID"), None, &clsid)?;
        set_string(&addin, Some("FriendlyName"), NAME)?;
        set_string(&addin, Some("Description"), DESCRIPTION)?;
        set_dword(&addin, "LoadBehavior", 3)?;
        Ok(())
    })();
    match r { Ok(()) => S_OK, Err(e) => e.code() }
}

#[no_mangle]
extern "system" fn DllUnregisterServer() -> HRESULT {
    let (class, progid, addin) = keys();
    for k in [addin, progid, class] { delete_tree(HKEY_CURRENT_USER, &k); }
    S_OK
}
