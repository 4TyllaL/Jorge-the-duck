//! Persistent 32-bpp top-down DIB canvas for Win32 layered windows.
//! Modeled directly after !StayAlone's `src/gfx.rs`: allocates the DIB once per
//! window size and calls `UpdateLayeredWindow` with `pos: None` on frame swaps
//! so Windows does not unnecessarily re-evaluate cursor state.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};

/// Create a 32-bpp top-down DIB section; `bits` points to premultiplied BGRA pixels.
pub unsafe fn create_dib(width: i32, height: i32) -> (HBITMAP, *mut u32) {
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = width;
    bi.bmiHeader.biHeight = -height; // top-down
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    let mut bits = null_mut();
    let bmp = CreateDIBSection(null_mut(), &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (bmp, bits.cast())
}

pub struct Canvas {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub width: i32,
    pub height: i32,
}

impl Canvas {
    /// Allocate a persistent canvas of exact pixel dimensions.
    /// Returns `None` if Win32 fails to allocate the DIB section.
    pub unsafe fn new(width: i32, height: i32) -> Option<Canvas> {
        let w = width.max(1);
        let h = height.max(1);
        w.checked_mul(h)?;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let (bmp, bits) = create_dib(w, h);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp);
        if old.is_null() || old as isize == -1 {
            DeleteObject(bmp);
            DeleteDC(dc);
            return None;
        }
        Some(Canvas {
            dc,
            bmp,
            old,
            bits,
            width: w,
            height: h,
        })
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.width * self.height) as usize) }
    }

    /// Clear all pixels to fully transparent (`0x0000_0000`).
    pub fn clear(&mut self) {
        self.pixels().fill(0);
    }

    /// Fill an axis-aligned rectangle clipped to canvas bounds (`0xAARRGGBB` premultiplied).
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let (cw, ch) = (self.width, self.height);
        let (x0, y0) = (x.max(0), y.max(0));
        let (x1, y1) = ((x + w).min(cw), (y + h).min(ch));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let pixels = self.pixels();
        for row in y0..y1 {
            let start = (row * cw) as usize;
            pixels[start + x0 as usize..start + x1 as usize].fill(color);
        }
    }

    /// Send the canvas contents to a layered window (`WS_EX_LAYERED`).
    /// Pass `pos = None` when only swapping frames to avoid moving the window.
    pub unsafe fn present(&self, hwnd: HWND, pos: Option<(i32, i32)>) -> bool {
        let size = SIZE {
            cx: self.width,
            cy: self.height,
        };
        let dst = pos.map(|(x, y)| POINT { x, y });
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let dst_ptr = dst.as_ref().map_or(std::ptr::null(), |d| d as *const POINT);
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            dst_ptr,
            &size,
            self.dc,
            &src,
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetGuiResources};

    #[test]
    fn dropping_a_canvas_returns_its_gdi_objects() {
        const ROUNDS: u32 = 500;
        let gdi = || unsafe { GetGuiResources(GetCurrentProcess(), 0) };
        let before = gdi();
        for _ in 0..ROUNDS {
            assert!(unsafe { Canvas::new(64, 64) }.is_some());
        }
        // Folga para os outros testes, que desenham ao mesmo tempo. Um vazamento
        // deixaria pelo menos um objeto por volta.
        assert!(gdi() < before + ROUNDS / 2, "{before} -> {}", gdi());
    }
}
