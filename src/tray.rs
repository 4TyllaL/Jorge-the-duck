//! System tray icon: a carinha do Jorge embutida no executável.
//! Modeled after !StayAlone's `src/tray.rs`: sized via `SM_CXSMICON` and
//! recoverable after Explorer restarts via `TaskbarCreated`.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4, NOTIFY_ICON_DATA_FLAGS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, GetSystemMetrics, LoadImageW, HICON, ICONINFO, IMAGE_ICON,
    SM_CXSMICON, WM_APP,
};

use crate::gfx;
use crate::sprite;

/// Tray mouse events arrive at the duck window with this message (`lparam` = mouse msg).
pub const WM_TRAY: u32 = WM_APP + 1;
const TRAY_UID: u32 = 1;

/// Se o ícone já está na bandeja. No login ela pode não estar pronta ainda.
#[derive(Debug, Default)]
struct Registration {
    done: bool,
}

impl Registration {
    fn ensure(&mut self, add: impl FnOnce() -> bool) {
        if !self.done {
            self.done = add();
        }
    }

    /// O Explorer reiniciou e levou os ícones junto.
    fn lost(&mut self) {
        self.done = false;
    }
}

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
    registration: Registration,
}

impl Tray {
    pub unsafe fn new(hwnd: HWND) -> Tray {
        Tray {
            hwnd,
            icon: load_icon(),
            registration: Registration::default(),
        }
    }

    /// Põe o ícone na bandeja se ele ainda não estiver lá. Pode ser chamado de
    /// tempos em tempos: depois de aceito, não faz nada.
    pub unsafe fn ensure(&mut self, tip: &str) {
        let mut registration = std::mem::take(&mut self.registration);
        registration.ensure(|| self.show(tip));
        self.registration = registration;
    }

    /// A barra de tarefas foi recriada: o ícone precisa entrar de novo.
    pub unsafe fn restore(&mut self, tip: &str) {
        self.registration.lost();
        self.ensure(tip);
    }

    /// Troca a dica do ícone que já está na bandeja.
    pub unsafe fn set_tip(&self, tip: &str) {
        if self.registration.done {
            Shell_NotifyIconW(NIM_MODIFY, &self.data(NIF_TIP | NIF_SHOWTIP, tip));
        }
    }

    unsafe fn show(&self, tip: &str) -> bool {
        let mut nid = self.data(NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP, tip);
        nid.uCallbackMessage = WM_TRAY;
        if Shell_NotifyIconW(NIM_ADD, &nid) == 0 && Shell_NotifyIconW(NIM_MODIFY, &nid) == 0 {
            return false;
        }
        // Versão 4: o ícone passa a avisar quando é acionado pelo teclado.
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &nid) != 0
    }

    pub unsafe fn remove(&self) {
        Shell_NotifyIconW(NIM_DELETE, &self.data(0, ""));
    }

    unsafe fn data(&self, flags: NOTIFY_ICON_DATA_FLAGS, tip: &str) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = zeroed();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = flags;
        nid.hIcon = self.icon;
        let wide: Vec<u16> = tip.encode_utf16().collect();
        let n = wide.len().min(nid.szTip.len() - 1);
        nid.szTip[..n].copy_from_slice(&wide[..n]);
        nid
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            self.remove();
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
        }
    }
}

/// O ícone de id 1 do executável; sem ele, o pato desenhado na hora.
unsafe fn load_icon() -> HICON {
    let size = GetSystemMetrics(SM_CXSMICON).max(16);
    // O "ponteiro" 1 é o MAKEINTRESOURCE do grupo de ícones.
    let icon = LoadImageW(
        GetModuleHandleW(std::ptr::null()),
        std::ptr::without_provenance(1),
        IMAGE_ICON,
        size,
        size,
        0,
    );
    if icon.is_null() {
        make_duck_icon()
    } else {
        icon
    }
}

unsafe fn make_duck_icon() -> HICON {
    let size = GetSystemMetrics(SM_CXSMICON).max(16);
    let (color, bits) = gfx::create_dib(size, size);
    if color.is_null() || bits.is_null() {
        if !color.is_null() {
            DeleteObject(color);
        }
        return null_mut();
    }
    let pixels = sprite::draw_icon_bgra(size as usize);
    std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits, pixels.len());

    let mask_bits = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
    let mask = CreateBitmap(size, size, 1, 1, mask_bits.as_ptr().cast());
    let info = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask,
        hbmColor: color,
    };
    let icon = CreateIconIndirect(&info);
    DeleteObject(mask);
    DeleteObject(color);
    icon
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tray_that_is_not_ready_is_tried_again_until_it_accepts() {
        let mut registration = Registration::default();
        let mut calls = 0;
        for accepts in [false, false, true, true] {
            registration.ensure(|| {
                calls += 1;
                accepts
            });
        }
        assert_eq!(calls, 3, "insiste até entrar e depois para");
    }

    #[test]
    fn a_restarted_explorer_gets_the_icon_again() {
        let mut registration = Registration::default();
        registration.ensure(|| true);
        registration.lost();
        let mut asked = false;
        registration.ensure(|| {
            asked = true;
            true
        });
        assert!(asked);
    }
}
