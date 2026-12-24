//! Small Win32 helpers shared across windows.
//! Modeled after !StayAlone's `src/win.rs` (`Rc<RefCell<T>>` ownership in `GWLP_USERDATA`).

use std::cell::RefCell;
use std::rc::Rc;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    FF_DONTCARE, HFONT, OUT_DEFAULT_PRECIS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowLongPtrW, MessageBoxW, SetForegroundWindow, SetWindowLongPtrW,
    GWLP_USERDATA, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO,
};

/// UTF-16 null-terminated string for Win32 `...W` APIs.
pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Show a concise Brazilian Portuguese warning dialog without crashing.
pub fn warn_user(owner: HWND, text: &str) {
    unsafe {
        MessageBoxW(
            owner,
            w(text).as_ptr(),
            w("Jorge the Duck").as_ptr(),
            MB_ICONWARNING,
        );
    }
}

/// Pergunta sim ou não, com "não" como padrão, e devolve o foco a quem o tinha.
pub fn confirm(owner: HWND, text: &str) -> bool {
    unsafe {
        let previous = GetForegroundWindow();
        let answer = MessageBoxW(
            owner,
            w(text).as_ptr(),
            w("Jorge the Duck").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND,
        );
        if !previous.is_null() {
            SetForegroundWindow(previous);
        }
        answer == IDYES
    }
}

/// Create a `Segoe UI` font at exact pixel height (caller deletes with `DeleteObject`).
pub unsafe fn ui_font(height: i32, weight: u32) -> HFONT {
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        w("Segoe UI").as_ptr(),
    )
}

/// Store owned window state in `GWLP_USERDATA` as `Rc<RefCell<T>>`.
///
/// # Safety
/// Must be called on the UI thread owning `hwnd`, at most once while `GWLP_USERDATA`
/// is zero. `WM_NCDESTROY` must call `take_window_state::<T>(hwnd)` to drop it.
pub unsafe fn set_window_state<T>(hwnd: HWND, state: Rc<RefCell<T>>) {
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, Rc::into_raw(state) as isize);
}

/// Borrow a counted reference to window state stored by `set_window_state::<T>`.
///
/// # Safety
/// `hwnd` must have been initialized with `set_window_state::<T>` on this UI thread.
pub unsafe fn window_state<T>(hwnd: HWND) -> Option<Rc<RefCell<T>>> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<T>;
    if ptr.is_null() {
        return None;
    }
    Rc::increment_strong_count(ptr);
    Some(Rc::from_raw(ptr))
}

/// Remove and return the window state stored in `GWLP_USERDATA`, zeroing the slot.
///
/// # Safety
/// `hwnd` must have been initialized with `set_window_state::<T>` on this UI thread.
pub unsafe fn take_window_state<T>(hwnd: HWND) -> Option<Rc<RefCell<T>>> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const RefCell<T>;
    if ptr.is_null() {
        return None;
    }
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
    Some(Rc::from_raw(ptr))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingChange {
    WorkArea,
    Other,
}

/// Classify `WM_SETTINGCHANGE` safely using only `wParam` (never dereferencing `lParam`).
pub fn setting_change_action(wp: usize, spi_setworkarea: u32) -> SettingChange {
    if wp == spi_setworkarea as usize {
        SettingChange::WorkArea
    } else {
        SettingChange::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_change_classifies_without_reading_lparam() {
        const SPI_SETWORKAREA: u32 = 0x002F;
        assert_eq!(
            setting_change_action(SPI_SETWORKAREA as usize, SPI_SETWORKAREA),
            SettingChange::WorkArea
        );
        assert_eq!(
            setting_change_action(0, SPI_SETWORKAREA),
            SettingChange::Other
        );
    }

    #[test]
    fn rc_refcell_ownership_survives_slot_removal() {
        let rc = Rc::new(RefCell::new(7u32));
        let raw = Rc::into_raw(rc);
        let holder = unsafe {
            Rc::increment_strong_count(raw);
            Rc::from_raw(raw)
        };
        let removed = unsafe { Rc::from_raw(raw) };
        drop(removed);
        assert_eq!(*holder.borrow(), 7);
        *holder.borrow_mut() = 99;
        assert_eq!(*holder.borrow(), 99);
    }
}
