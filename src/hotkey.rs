//! Atalho global opcional. O Windows avisa só desta combinação: nenhuma outra
//! tecla chega ao Jorge.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
};

pub const LABEL: &str = "Atalho Ctrl+Alt+J";
/// `wParam` do `WM_HOTKEY`.
pub const ID: i32 = 1;
const KEY: u32 = b'J' as u32;

#[derive(Default)]
pub struct Hotkey {
    active: bool,
}

impl Hotkey {
    /// O Windows aceitou a combinação e ela está valendo.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Liga ou desliga. Falso quando outro programa já usa a combinação.
    pub unsafe fn set(&mut self, hwnd: HWND, on: bool) -> bool {
        self.set_key(hwnd, on, KEY)
    }

    unsafe fn set_key(&mut self, hwnd: HWND, on: bool, key: u32) -> bool {
        if on != self.active {
            let done = if on {
                RegisterHotKey(hwnd, ID, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key)
            } else {
                UnregisterHotKey(hwnd, ID)
            };
            if done == 0 {
                return false;
            }
            self.active = on;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_F23;

    #[test]
    fn a_combination_in_use_is_refused_until_it_is_released() {
        // F23 não existe em teclados comuns: não atrapalha quem está testando.
        let key = u32::from(VK_F23);
        let take = |on| {
            std::thread::spawn(move || unsafe {
                let mut other = Hotkey::default();
                let accepted = other.set_key(null_mut(), on, key);
                assert_eq!(other.is_active(), accepted && on);
                other.set_key(null_mut(), false, key);
                accepted
            })
            .join()
            .unwrap()
        };
        let mut mine = Hotkey::default();
        unsafe {
            assert!(mine.set_key(null_mut(), true, key));
            assert!(mine.set_key(null_mut(), true, key), "ligar de novo");
            assert!(mine.is_active());
            assert!(!take(true), "a combinação já tinha dono");
            assert!(mine.set_key(null_mut(), false, key));
            assert!(!mine.is_active());
        }
        assert!(take(true), "a combinação não foi devolvida");
    }
}
