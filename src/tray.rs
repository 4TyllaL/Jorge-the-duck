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
    NIM_SETVERSION, NOTIFYICONDATAW, NOTIFYICON_VERSION_4, NOTIFY_ICON_DATA_FLAGS,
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

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
}

impl Tray {
    pub unsafe fn new(hwnd: HWND) -> Tray {
        Tray {
            hwnd,
            icon: load_icon(),
        }
    }

    /// Add (or re-add after Explorer restarts) the tray icon.
    pub unsafe fn show(&self, tip: &str) {
        let mut nid = self.data(NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP, tip);
        nid.uCallbackMessage = WM_TRAY;
        Shell_NotifyIconW(NIM_ADD, &nid);
        // Versão 4: o ícone passa a avisar quando é acionado pelo teclado.
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &nid);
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
