//! Word through late binding (IDispatch): reading the document, making a braille document, the file
//! dialogs and messages.

use std::ffi::c_void;

use windows::core::{Interface, Result, BSTR, GUID, HSTRING, PCWSTR, PWSTR, VARIANT};
use windows::Win32::System::Com::{IDispatch, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK};

const LOCALE_USER_DEFAULT: u32 = 0x0400;

fn dispid(obj: &IDispatch, name: &str) -> Result<i32> {
    let wide = HSTRING::from(name);
    let names = [PCWSTR(wide.as_ptr())];
    let mut id = 0i32;
    unsafe { obj.GetIDsOfNames(&GUID::zeroed(), names.as_ptr(), 1, LOCALE_USER_DEFAULT, &mut id)? };
    Ok(id)
}

fn invoke(obj: &IDispatch, name: &str, flags: DISPATCH_FLAGS, args: &[VARIANT]) -> Result<VARIANT> {
    let id = dispid(obj, name)?;
    // arguments go in reverse order
    let mut rev: Vec<VARIANT> = args.iter().rev().cloned().collect();
    let mut named = DISPID_PROPERTYPUT;
    let put = flags == DISPATCH_PROPERTYPUT;
    let params = DISPPARAMS {
        rgvarg: rev.as_mut_ptr(),
        rgdispidNamedArgs: if put { &mut named } else { std::ptr::null_mut() },
        cArgs: rev.len() as u32,
        cNamedArgs: if put { 1 } else { 0 },
    };
    let mut result = VARIANT::default();
    unsafe { obj.Invoke(id, &GUID::zeroed(), LOCALE_USER_DEFAULT, flags, &params, Some(&mut result), None, None)? };
    Ok(result)
}

/// A property or a method's result.
pub fn get(obj: &IDispatch, name: &str, args: &[VARIANT]) -> Result<VARIANT> {
    invoke(obj, name, DISPATCH_PROPERTYGET | DISPATCH_METHOD, args)
}

/// An object-valued property or method.
pub fn object(obj: &IDispatch, name: &str, args: &[VARIANT]) -> Result<IDispatch> {
    IDispatch::try_from(&get(obj, name, args)?)
}

pub fn put(obj: &IDispatch, name: &str, value: VARIANT) -> Result<()> {
    invoke(obj, name, DISPATCH_PROPERTYPUT, &[value]).map(|_| ())
}

pub fn call(obj: &IDispatch, name: &str, args: &[VARIANT]) -> Result<VARIANT> {
    invoke(obj, name, DISPATCH_METHOD, args)
}

pub fn text_var(s: &str) -> VARIANT { VARIANT::from(BSTR::from(s)) }

/// The text of the active document, with Word's own characters turned into plain text: paragraph marks,
/// line breaks, page breaks and cell ends become line breaks; field codes and object anchors go.
pub fn document_text(app: &IDispatch) -> Result<String> {
    let doc = object(app, "ActiveDocument", &[])?;
    let content = object(&doc, "Content", &[])?;
    let text = BSTR::try_from(&get(&content, "Text", &[])?)?.to_string();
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
    let docs = object(app, "Documents", &[])?;
    let doc = IDispatch::try_from(&call(&docs, "Add", &[])?)?;
    let text = pages.iter().map(|p| p.iter().map(|l| l.trim_end_matches('\u{2800}')).collect::<Vec<_>>().join("\r")).collect::<Vec<_>>().join("\u{0c}");
    let content = object(&doc, "Content", &[])?;
    put(&content, "Text", text_var(&text))?;
    let font = object(&content, "Font", &[])?;
    put(&font, "Name", text_var("Segoe UI Symbol"))?;
    put(&font, "Size", VARIANT::from(20i32))?;
    let pf = object(&content, "ParagraphFormat", &[])?;
    put(&pf, "SpaceBefore", VARIANT::from(0i32))?;
    put(&pf, "SpaceAfter", VARIANT::from(0i32))?;
    put(&pf, "LineSpacingRule", VARIANT::from(0i32))?;
    // the title in the document properties, so it can be found again
    if let Ok(props) = object(&doc, "BuiltInDocumentProperties", &[text_var("Title")]) {
        let _ = put(&props, "Value", text_var(title));
    }
    Ok(())
}

/// Word's file picker: the chosen file, or None.
pub fn pick_file(app: &IDispatch, title: &str, filters: &[(&str, &str)]) -> Result<Option<String>> {
    const MSO_FILE_DIALOG_FILE_PICKER: i32 = 3;
    let fd = object(app, "FileDialog", &[VARIANT::from(MSO_FILE_DIALOG_FILE_PICKER)])?;
    put(&fd, "Title", text_var(title))?;
    put(&fd, "AllowMultiSelect", VARIANT::from(false))?;
    let fl = object(&fd, "Filters", &[])?;
    call(&fl, "Clear", &[])?;
    for (name, pattern) in filters { call(&fl, "Add", &[text_var(name), text_var(pattern)])?; }
    let shown = i32::try_from(&call(&fd, "Show", &[])?)?;
    if shown != -1 { return Ok(None); }
    let items = object(&fd, "SelectedItems", &[])?;
    let first = get(&items, "Item", &[VARIANT::from(1i32)])?;
    Ok(Some(BSTR::try_from(&first)?.to_string()))
}

/// The Windows save dialog for a BRF file: the chosen path, or None.
pub fn save_brf_path(suggested: &str) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    for (i, c) in suggested.encode_utf16().take(1000).enumerate() { buf[i] = c; }
    let filter: Vec<u16> = "อักษรเบรลล์สำหรับเครื่องพิมพ์ (*.brf)\0*.brf\0ทุกไฟล์ (*.*)\0*.*\0\0".encode_utf16().collect();
    let title = HSTRING::from("บันทึก BRF");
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

/// The IDispatch an Office pointer argument holds (borrowed; a new reference is taken).
pub unsafe fn dispatch_from_raw(p: *mut c_void) -> Option<IDispatch> {
    if p.is_null() { None } else { IDispatch::from_raw_borrowed(&p).cloned() }
}
