//! Keyboard shortcuts in Word: a keyboard hook on Word's own thread (a COM add-in cannot add Word key
//! bindings). Ctrl+Alt+Shift+P inserts a print page marker, +H a running head, +N / +B go to the next /
//! previous point to proofread. Other keys pass on untouched.

use std::cell::Cell;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, WH_KEYBOARD};

use crate::addin::AddIn_Impl;

thread_local! {
    static HOOK: Cell<Option<HHOOK>> = const { Cell::new(None) };
    static ADDIN: Cell<*const AddIn_Impl> = const { Cell::new(std::ptr::null()) };
    /// A shortcut is being handled (a message box in it must not start another).
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

fn down(vk: u16) -> bool { unsafe { GetKeyState(vk as i32) < 0 } }

unsafe extern "system" fn proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    // bit 31: the key is going up; bit 30: it was down already (auto-repeat)
    let pressed = (l.0 as u32) & 0xC000_0000 == 0;
    if code == 0 && pressed && down(VK_CONTROL.0) && down(VK_MENU.0) && down(VK_SHIFT.0) && !BUSY.with(|b| b.get()) {
        let addin = ADDIN.with(|a| a.get());
        if !addin.is_null() && matches!(w.0 as u16, 0x50 | 0x48 | 0x4E | 0x42) {
            BUSY.with(|b| b.set(true));
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { (*addin).shortcut(w.0 as u16) })).unwrap_or(true);
            BUSY.with(|b| b.set(false));
            if done { return LRESULT(1); }
        }
    }
    unsafe { CallNextHookEx(HOOK.with(|h| h.get()), code, w, l) }
}

pub fn install(addin: *const AddIn_Impl) {
    remove();
    ADDIN.with(|a| a.set(addin));
    if let Ok(h) = unsafe { SetWindowsHookExW(WH_KEYBOARD, Some(proc), None, GetCurrentThreadId()) } {
        HOOK.with(|x| x.set(Some(h)));
    }
}

pub fn remove() {
    if let Some(h) = HOOK.with(|x| x.take()) { let _ = unsafe { UnhookWindowsHookEx(h) }; }
    ADDIN.with(|a| a.set(std::ptr::null()));
}
