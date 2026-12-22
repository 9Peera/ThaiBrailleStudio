//! The add-in as Office sees it, without Word: the class factory, the ribbon, the ribbon's callbacks
//! through IDispatch, the Word connection with no application.
#![cfg(windows)]

use std::ffi::c_void;
use std::mem::ManuallyDrop;

use thai_braille_studio_word::addin::{IDTExtensibility2, IRibbonExtensibility};
use thai_braille_studio_word::{DllCanUnloadNow, DllGetClassObject, CLSID_ADDIN};
use windows::core::{Interface, IUnknown, BSTR, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::S_FALSE;
use windows::Win32::System::Com::{CoInitializeEx, IClassFactory, IDispatch, COINIT_APARTMENTTHREADED, DISPATCH_METHOD, DISPPARAMS};
use windows::Win32::System::Variant::{VARIANT, VT_I4};

fn create() -> IUnknown {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut f: *mut c_void = std::ptr::null_mut();
        DllGetClassObject(&CLSID_ADDIN, &IClassFactory::IID, &mut f).ok().expect("class factory");
        let factory = IClassFactory::from_raw(f);
        factory.CreateInstance(None).expect("add-in object")
    }
}

fn dispid(d: &IDispatch, name: &str) -> i32 {
    let w = HSTRING::from(name);
    let names = [PCWSTR(w.as_ptr())];
    let mut id = 0;
    unsafe { d.GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, 0, &mut id).expect(name) };
    id
}

/// Calls a ribbon callback with its arguments (first to last) and returns the result.
fn call(d: &IDispatch, name: &str, args: Vec<VARIANT>) -> VARIANT {
    let mut rev = args;
    rev.reverse();
    let params = DISPPARAMS { rgvarg: rev.as_mut_ptr(), rgdispidNamedArgs: std::ptr::null_mut(), cArgs: rev.len() as u32, cNamedArgs: 0 };
    let mut result = VARIANT::default();
    unsafe { d.Invoke(dispid(d, name), &GUID::zeroed(), 0, DISPATCH_METHOD, &params, Some(&mut result), None, None).expect(name) };
    result
}

fn int(n: i32) -> VARIANT {
    let mut v = VARIANT::default();
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_I4;
        inner.Anonymous.lVal = n;
    }
    v
}

#[test]
fn ribbon_and_callbacks() {
    let unk = create();
    // the ribbon
    let ribbon: IRibbonExtensibility = unk.cast().expect("IRibbonExtensibility");
    let mut xml = BSTR::new();
    // through the vtable, as Office calls it
    unsafe { (Interface::vtable(&ribbon).GetCustomUI)(ribbon.as_raw(), std::ptr::null(), &mut xml).ok().expect("GetCustomUI") };
    let xml = xml.to_string();
    // Thai or English, as the interface language is when Word asks (another test may connect meanwhile)
    assert!((xml.contains("อักษรเบรลล์ 1.0") || xml.contains("Braille 1.0")) && xml.contains("OnOpenMusic") && xml.contains("OnTranslate"));
    // the callbacks the ribbon names are all known
    let d: IDispatch = unk.cast().expect("IDispatch");
    for name in ["OnTranslate", "OnOpenMusic", "OnSaveBrf", "GetSetCount", "GetSetLabel", "GetSetIndex", "OnSetChanged", "GetWidth", "OnWidth", "GetLines", "OnLines", "OnAbout", "OnEmboss", "OnSettings", "OnTactile", "OnReport", "OnInsertPrintPage", "OnInsertHead", "OnReviewNext", "OnReviewPrevious", "OnFormat0", "OnFormat10", "OnEditor", "OnBackFile", "OnManual"] {
        assert!(xml.contains(&format!("\"{name}\"")), "{name} is not in the ribbon");
        dispid(&d, name);
    }
    let control = VARIANT::default();
    let count = call(&d, "GetSetCount", vec![control.clone()]);
    assert_eq!(unsafe { count.Anonymous.Anonymous.Anonymous.lVal }, tbs::builtin::CHOICES.len() as i32);
    let label = call(&d, "GetSetLabel", vec![control.clone(), int(0)]);
    let label: &ManuallyDrop<BSTR> = unsafe { &label.Anonymous.Anonymous.Anonymous.bstrVal };
    let first = tbs::builtin::CHOICES[0];
    assert!([tbs::builtin::describe(first), tbs::i18n::rule_set_name_en(first).unwrap().to_string()].contains(&label.to_string()), "{}", label.to_string());
    let width = call(&d, "GetWidth", vec![control]);
    assert!(!unsafe { &width.Anonymous.Anonymous.Anonymous.bstrVal }.to_string().is_empty());
}

#[test]
fn connects_and_disconnects() {
    let unk = create();
    let ext: IDTExtensibility2 = unk.cast().expect("IDTExtensibility2");
    let vt = Interface::vtable(&ext);
    let this = ext.as_raw();
    unsafe {
        assert!((vt.OnConnection)(this, std::ptr::null_mut(), 1, std::ptr::null_mut(), std::ptr::null_mut()).is_ok());
        assert!((vt.OnStartupComplete)(this, std::ptr::null_mut()).is_ok());
        assert!((vt.OnBeginShutdown)(this, std::ptr::null_mut()).is_ok());
        assert!((vt.OnDisconnection)(this, 0, std::ptr::null_mut()).is_ok());
    }
    // the object is alive: the DLL must stay loaded
    assert_eq!(DllCanUnloadNow(), S_FALSE);
}
