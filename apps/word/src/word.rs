//! Word through late binding (IDispatch): reading the document, making a braille document, the file
//! dialogs and messages.

use std::ffi::c_void;

use std::mem::ManuallyDrop;

use windows::core::{Interface, Result, BSTR, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_POINTER, VARIANT_TRUE, VARIANT_FALSE};
use windows::Win32::System::Com::{IDispatch, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::{VariantChangeType, VariantClear, VAR_CHANGE_FLAGS, VARENUM, VARIANT, VT_BOOL, VT_BSTR, VT_DISPATCH, VT_I4};
use windows::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO};

const LOCALE_USER_DEFAULT: u32 = 0x0400;

fn dispid(obj: &IDispatch, name: &str) -> Result<i32> {
    let wide = HSTRING::from(name);
    let names = [PCWSTR(wide.as_ptr())];
    let mut id = 0i32;
    unsafe { obj.GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, LOCALE_USER_DEFAULT, &mut id)? };
    Ok(id)
}

/// A VARIANT that is cleared when dropped.
pub struct Var(pub VARIANT);

impl Drop for Var {
    fn drop(&mut self) { unsafe { let _ = VariantClear(&mut self.0); } }
}

fn with_type(vt: VARENUM, set: impl FnOnce(&mut windows::Win32::System::Variant::VARIANT_0_0_0)) -> Var {
    let mut v = VARIANT::default();
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = vt;
        set(&mut inner.Anonymous);
    }
    Var(v)
}

pub fn int(n: i32) -> Var { with_type(VT_I4, |a| a.lVal = n) }
pub fn boolean(b: bool) -> Var { with_type(VT_BOOL, |a| a.boolVal = if b { VARIANT_TRUE } else { VARIANT_FALSE }) }
pub fn text_var(s: &str) -> Var { with_type(VT_BSTR, |a| a.bstrVal = ManuallyDrop::new(BSTR::from(s))) }

fn changed(v: &VARIANT, vt: VARENUM) -> Result<Var> {
    let mut out = Var(VARIANT::default());
    unsafe { VariantChangeType(&mut out.0, v, VAR_CHANGE_FLAGS(0), vt)? };
    Ok(out)
}

/// A VARIANT as text, as a number, as an object.
pub fn as_string(v: &VARIANT) -> Result<String> {
    let c = changed(v, VT_BSTR)?;
    Ok(unsafe { c.0.Anonymous.Anonymous.Anonymous.bstrVal.to_string() })
}
pub fn as_i32(v: &VARIANT) -> Result<i32> {
    let c = changed(v, VT_I4)?;
    Ok(unsafe { c.0.Anonymous.Anonymous.Anonymous.lVal })
}
pub fn as_object(v: &VARIANT) -> Result<IDispatch> {
    let c = changed(v, VT_DISPATCH)?;
    unsafe { (*c.0.Anonymous.Anonymous.Anonymous.pdispVal).clone() }.ok_or_else(|| E_POINTER.into())
}

fn invoke(obj: &IDispatch, name: &str, flags: DISPATCH_FLAGS, args: Vec<Var>) -> Result<Var> {
    let id = dispid(obj, name)?;
    // arguments go in reverse order; the Vars keep them alive and clear them afterwards
    let mut args = args;
    args.reverse();
    let mut rev: Vec<VARIANT> = args.iter().map(|a| unsafe { std::ptr::read(&a.0) }).collect();
    let mut named = DISPID_PROPERTYPUT;
    let put = flags == DISPATCH_PROPERTYPUT;
    let params = DISPPARAMS {
        rgvarg: rev.as_mut_ptr(),
        rgdispidNamedArgs: if put { &mut named } else { std::ptr::null_mut() },
        cArgs: rev.len() as u32,
        cNamedArgs: if put { 1 } else { 0 },
    };
    let mut result = Var(VARIANT::default());
    let r = unsafe { obj.Invoke(id, &GUID::zeroed(), LOCALE_USER_DEFAULT, flags, &params, Some(&mut result.0), None, None) };
    // `rev` holds bitwise copies of `args`: forget them, `args` clears the values
    std::mem::forget(rev);
    r.map(|_| result)
}

/// A property or a method's result.
pub fn get(obj: &IDispatch, name: &str, args: Vec<Var>) -> Result<Var> {
    invoke(obj, name, DISPATCH_PROPERTYGET | DISPATCH_METHOD, args)
}

/// An object-valued property or method.
pub fn object(obj: &IDispatch, name: &str, args: Vec<Var>) -> Result<IDispatch> {
    as_object(&get(obj, name, args)?.0)
}

pub fn put(obj: &IDispatch, name: &str, value: Var) -> Result<()> {
    invoke(obj, name, DISPATCH_PROPERTYPUT, vec![value]).map(|_| ())
}

pub fn call(obj: &IDispatch, name: &str, args: Vec<Var>) -> Result<Var> {
    invoke(obj, name, DISPATCH_METHOD, args)
}

/// The text of the active document, with Word's own characters turned into plain text: paragraph marks,
/// line breaks, page breaks and cell ends become line breaks; field codes and object anchors go.
pub fn document_text(app: &IDispatch) -> Result<String> {
    let doc = object(app, "ActiveDocument", vec![])?;
    let content = object(&doc, "Content", vec![])?;
    let text = as_string(&get(&content, "Text", vec![])?.0)?;
    Ok(text.chars().filter_map(|c| match c {
        '\r' | '\u{0b}' | '\u{0c}' | '\u{07}' => Some('\n'),
        '\u{01}' | '\u{13}' | '\u{14}' | '\u{15}' | '\u{1f}' => None,
        '\u{1e}' => Some('-'),
        '\u{a0}' => Some(' '),
        c => Some(c),
    }).collect())
}

/// A new document holding braille pages: a paragraph a line, a page break between pages, a braille font,
/// no space between paragraphs.
pub fn braille_document(app: &IDispatch, pages: &[Vec<String>], title: &str) -> Result<()> {
    let docs = object(app, "Documents", vec![])?;
    let doc = as_object(&call(&docs, "Add", vec![])?.0)?;
    let text = pages.iter().map(|p| p.iter().map(|l| l.trim_end_matches('\u{2800}')).collect::<Vec<_>>().join("\r")).collect::<Vec<_>>().join("\u{0c}");
    let content = object(&doc, "Content", vec![])?;
    put(&content, "Text", text_var(&text))?;
    let font = object(&content, "Font", vec![])?;
    put(&font, "Name", text_var("Segoe UI Symbol"))?;
    put(&font, "Size", int(20))?;
    let pf = object(&content, "ParagraphFormat", vec![])?;
    put(&pf, "SpaceBefore", int(0))?;
    put(&pf, "SpaceAfter", int(0))?;
    put(&pf, "LineSpacingRule", int(0))?;
    // the title in the document properties, so it can be found again
    if let Ok(props) = object(&doc, "BuiltInDocumentProperties", vec![text_var("Title")]) {
        let _ = put(&props, "Value", text_var(title));
    }
    Ok(())
}

/// Word's file picker: the chosen file, or None.
pub fn pick_file(app: &IDispatch, title: &str, filters: &[(&str, &str)]) -> Result<Option<String>> {
    const MSO_FILE_DIALOG_FILE_PICKER: i32 = 3;
    let fd = object(app, "FileDialog", vec![int(MSO_FILE_DIALOG_FILE_PICKER)])?;
    put(&fd, "Title", text_var(title))?;
    put(&fd, "AllowMultiSelect", boolean(false))?;
    let fl = object(&fd, "Filters", vec![])?;
    call(&fl, "Clear", vec![])?;
    for (name, pattern) in filters { call(&fl, "Add", vec![text_var(name), text_var(pattern)])?; }
    let shown = as_i32(&call(&fd, "Show", vec![])?.0)?;
    if shown != -1 { return Ok(None); }
    let items = object(&fd, "SelectedItems", vec![])?;
    let first = get(&items, "Item", vec![int(1)])?;
    Ok(Some(as_string(&first.0)?))
}

/// The Windows save dialog for a BRF file: the chosen path, or None.
pub fn save_brf_path(suggested: &str) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    for (i, c) in suggested.encode_utf16().take(1000).enumerate() { buf[i] = c; }
    let filter: Vec<u16> = tbs::tr!("อักษรเบรลล์สำหรับเครื่องพิมพ์ (*.brf)\0*.brf\0ทุกไฟล์ (*.*)\0*.*\0\0", "Braille for embossers (*.brf)\0*.brf\0All files (*.*)\0*.*\0\0").encode_utf16().collect();
    let title = HSTRING::from(tbs::tr!("บันทึก BRF", "Save BRF"));
    let ext = HSTRING::from("brf");
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        lpstrDefExt: PCWSTR(ext.as_ptr()),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    if !unsafe { GetSaveFileNameW(&mut ofn) }.as_bool() { return None; }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

pub fn message(text: &str, warning: bool) {
    let (t, c) = (HSTRING::from(text), HSTRING::from(super::NAME_FOR_MESSAGES));
    unsafe { MessageBoxW(None, &t, &c, MB_OK | if warning { MB_ICONWARNING } else { MB_ICONINFORMATION }); }
}

/// A yes/no question; true for yes.
pub fn confirm(text: &str) -> bool {
    let (t, c) = (HSTRING::from(text), HSTRING::from(super::NAME_FOR_MESSAGES));
    unsafe { MessageBoxW(None, &t, &c, MB_YESNO | MB_ICONQUESTION) == IDYES }
}

/// The IDispatch an Office pointer argument holds (borrowed; a new reference is taken).
pub unsafe fn dispatch_from_raw(p: *mut c_void) -> Option<IDispatch> {
    if p.is_null() { None } else { IDispatch::from_raw_borrowed(&p).cloned() }
}

/// Text in Word's status bar (screen readers read it on request: NVDA+End).
pub fn status(app: &IDispatch, text: &str) { let _ = put(app, "StatusBar", text_var(text)); }
