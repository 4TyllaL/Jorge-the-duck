//! Separate owned, non-activating speech bubble window.
//! Supports both:
//! - Simple auto-hiding talk/squeeze bubbles (click anywhere to dismiss).
//! - Compact interactive Debugging Mode bubbles (`← Voltar`, `1/5`, `Próxima →`, `×`).
//!
//! Styled with a crisp stepped pixel-art border matching the duck sprite,
//! clamped to the monitor work area (`rcWork`), `WS_EX_NOACTIVATE` + `MA_NOACTIVATE`,
//! and `SetWindowTextW` exposing readable text to UI Automation / screen readers.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, DrawTextW, GdiFlush, SelectObject, SetBkMode,
    SetTextColor, DT_CALCRECT, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK, FW_BOLD, FW_SEMIBOLD, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, LoadCursorW, PostMessageW,
    RegisterClassExW, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, GWLP_USERDATA,
    HWND_NOTOPMOST, HWND_TOPMOST, IDC_HAND, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SW_HIDE, SW_SHOWNOACTIVATE, WM_APP, WM_LBUTTONUP, WM_MOUSEACTIVATE, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::gfx::Canvas;
use crate::system::Bounds;
use crate::win::{ui_font, w};

/// Posted to the duck owner window when a simple speech bubble is clicked.
pub const WM_BUBBLE_CLICK: u32 = WM_APP + 2;
/// Posted when a Debugging Mode button inside the bubble is clicked.
pub const WM_DEBUG_ACTION: u32 = WM_APP + 3;

pub const DEBUG_ACTION_BACK: usize = 1;
pub const DEBUG_ACTION_NEXT: usize = 2;
pub const DEBUG_ACTION_CANCEL: usize = 3;

const OUTLINE: u32 = 0xFF3B_2314; // Matches sprite outline (#3B2314)
const PAPER: u32 = 0xFFFF_FAF0; // Soft warm paper
const BTN_BG: u32 = 0xFFF3_EBDA; // Subtle neutral pixel button
const BTN_PRIMARY: u32 = 0xFFFF_D43B; // Rubber-duck yellow primary action
const INK: COLORREF = 0x0014_233B; // Espresso text (0x00BBGGRR)
const MUTED: COLORREF = 0x0046_6078; // Muted warm brown progress label

#[derive(Clone, Copy, Default)]
struct HitRect {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl HitRect {
    fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x0 && x < self.x1 && y >= self.y0 && y < self.y1
    }
}

#[derive(Default)]
struct BubbleHitState {
    owner: HWND,
    debug_mode: bool,
    back_rect: Option<HitRect>,
    next_rect: Option<HitRect>,
    cancel_rect: Option<HitRect>,
}

pub struct Bubble {
    hwnd: HWND,
    visible: bool,
    hit: Box<BubbleHitState>,
}

impl Bubble {
    pub unsafe fn new(owner: HWND, hinstance: HINSTANCE, topmost: bool) -> Bubble {
        let class = w("JorgeTheDuckBubble");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(bubble_proc),
            hInstance: hinstance,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassExW(&wc);

        let mut ex = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if topmost {
            ex |= WS_EX_TOPMOST;
        }
        let hwnd = CreateWindowExW(
            ex,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            owner,
            null_mut(),
            hinstance,
            null(),
        );
        let mut hit = Box::new(BubbleHitState {
            owner,
            ..Default::default()
        });
        if !hwnd.is_null() {
            let ptr: *mut BubbleHitState = &mut *hit;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        }
        Bubble {
            hwnd,
            visible: false,
            hit,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub unsafe fn set_topmost(&self, topmost: bool) {
        if self.hwnd.is_null() {
            return;
        }
        let after = if topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        SetWindowPos(
            self.hwnd,
            after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    /// Show a simple talk/reaction speech bubble. Returns suggested duration (seconds).
    pub unsafe fn show(&mut self, text: &str, anchor: (i32, i32), bounds: Bounds, dpi: u32) -> f32 {
        if self.hwnd.is_null() {
            return 0.0;
        }
        self.hit.debug_mode = false;
        self.hit.back_rect = None;
        self.hit.next_rect = None;
        self.hit.cancel_rect = None;

        let s = |v: i32| v * dpi.max(96) as i32 / 96;
        let u = (dpi.max(96) as i32 / 48).max(2);
        let pad = s(8);
        let mut wide = w(text);

        let font = ui_font(s(14), FW_SEMIBOLD);
        let flags = DT_WORDBREAK | DT_NOPREFIX | DT_CENTER;

        let measure = CreateCompatibleDC(null_mut());
        let old = SelectObject(measure, font);
        let mut text_rect = RECT {
            left: 0,
            top: 0,
            right: s(220),
            bottom: 0,
        };
        DrawTextW(
            measure,
            wide.as_mut_ptr(),
            -1,
            &mut text_rect,
            flags | DT_CALCRECT,
        );
        SelectObject(measure, old);
        DeleteDC(measure);

        let tw = text_rect.right.max(s(24));
        let th = text_rect.bottom.max(s(16));
        let width = tw + 2 * (pad + u);
        let body = th + 2 * (pad + u);
        let height = body + 3 * u;

        let (left, top) = bounds.clamp_rect(anchor.0 - width / 2, anchor.1 - height, width, height);
        let tail = (anchor.0 - left).clamp(4 * u, width - 4 * u);

        let Some(mut canvas) = Canvas::new(width, height) else {
            DeleteObject(font);
            return 0.0;
        };
        canvas.clear();
        draw_pixel_frame(&mut canvas, width, body, u, tail);

        let old = SelectObject(canvas.dc, font);
        SetBkMode(canvas.dc, TRANSPARENT as i32);
        SetTextColor(canvas.dc, INK);
        let mut rect = RECT {
            left: u + pad,
            top: u + pad,
            right: u + pad + tw,
            bottom: u + pad + th,
        };
        DrawTextW(canvas.dc, wide.as_mut_ptr(), -1, &mut rect, flags);
        SelectObject(canvas.dc, old);
        DeleteObject(font);
        GdiFlush();

        restore_opaque_interior(&mut canvas, u, body);
        canvas.present(self.hwnd, Some((left, top)));
        SetWindowTextW(self.hwnd, wide.as_ptr());
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        self.visible = true;

        (3.0 + 0.065 * text.chars().count() as f32).clamp(2.8, 7.5)
    }

    /// Show a compact interactive Debugging Mode bubble with navigation buttons.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn show_debug(
        &mut self,
        body_text: &str,
        accessible_text: &str,
        progress: Option<&str>,
        can_go_back: bool,
        next_label: &str,
        anchor: (i32, i32),
        bounds: Bounds,
        dpi: u32,
    ) {
        if self.hwnd.is_null() {
            return;
        }
        let s = |v: i32| v * dpi.max(96) as i32 / 96;
        let u = (dpi.max(96) as i32 / 48).max(2);
        let pad = s(10);
        let btn_h = s(24);
        let top_h = s(18);
        let gap = s(6);
        let min_w = s(228);

        let font_body = ui_font(s(13), FW_SEMIBOLD);
        let font_small = ui_font(s(11), FW_BOLD);

        let mut wide_body = w(body_text);
        let measure = CreateCompatibleDC(null_mut());
        let old = SelectObject(measure, font_body);
        let mut text_rect = RECT {
            left: 0,
            top: 0,
            right: s(236),
            bottom: 0,
        };
        DrawTextW(
            measure,
            wide_body.as_mut_ptr(),
            -1,
            &mut text_rect,
            DT_WORDBREAK | DT_NOPREFIX | DT_LEFT | DT_CALCRECT,
        );
        SelectObject(measure, old);
        DeleteDC(measure);

        let content_w = text_rect.right.max(min_w - 2 * (pad + u));
        let width = content_w + 2 * (pad + u);
        let th = text_rect.bottom.max(s(18));
        let body = u + s(6) + top_h + gap + th + pad + btn_h + pad + u;
        let height = body + 3 * u;

        let (left, top) = bounds.clamp_rect(anchor.0 - width / 2, anchor.1 - height, width, height);
        let tail = (anchor.0 - left).clamp(4 * u, width - 4 * u);

        let Some(mut canvas) = Canvas::new(width, height) else {
            DeleteObject(font_body);
            DeleteObject(font_small);
            return;
        };
        canvas.clear();
        draw_pixel_frame(&mut canvas, width, body, u, tail);

        // Top-right cancel button (×).
        let cancel_size = s(18);
        let cx = width - u - pad - cancel_size;
        let cy = u + s(6);
        draw_pixel_button(
            &mut canvas,
            cx,
            cy,
            cancel_size,
            cancel_size,
            u.max(1) / 2 + 1,
            BTN_BG,
        );
        self.hit.cancel_rect = Some(HitRect {
            x0: cx - s(2),
            y0: cy - s(2),
            x1: cx + cancel_size + s(2),
            y1: cy + cancel_size + s(2),
        });

        // Bottom button row: [← Voltar] ... [Próxima →]
        let by = body - u - pad - btn_h;
        let next_w = s(90).max(s(18) + (next_label.chars().count() as i32 * s(7)));
        let nx = width - u - pad - next_w;
        draw_pixel_button(&mut canvas, nx, by, next_w, btn_h, 1, BTN_PRIMARY);
        self.hit.next_rect = Some(HitRect {
            x0: nx,
            y0: by,
            x1: nx + next_w,
            y1: by + btn_h,
        });

        let back_rect = if can_go_back {
            let bw = s(76);
            let bx = u + pad;
            draw_pixel_button(&mut canvas, bx, by, bw, btn_h, 1, BTN_BG);
            let hr = HitRect {
                x0: bx,
                y0: by,
                x1: bx + bw,
                y1: by + btn_h,
            };
            self.hit.back_rect = Some(hr);
            Some(hr)
        } else {
            self.hit.back_rect = None;
            None
        };
        self.hit.debug_mode = true;

        // Draw texts with GDI.
        SetBkMode(canvas.dc, TRANSPARENT as i32);

        // Progress badge ("2/5") or mode label.
        let old_f = SelectObject(canvas.dc, font_small);
        SetTextColor(canvas.dc, MUTED);
        let badge = progress.unwrap_or("DEBUG");
        let mut badge_rc = RECT {
            left: u + pad,
            top: cy,
            right: cx - s(4),
            bottom: cy + top_h,
        };
        let mut wide_badge = w(badge);
        DrawTextW(
            canvas.dc,
            wide_badge.as_mut_ptr(),
            -1,
            &mut badge_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Cancel label.
        SetTextColor(canvas.dc, INK);
        let mut cancel_rc = RECT {
            left: cx,
            top: cy,
            right: cx + cancel_size,
            bottom: cy + cancel_size,
        };
        let mut wide_x = w("×");
        DrawTextW(
            canvas.dc,
            wide_x.as_mut_ptr(),
            -1,
            &mut cancel_rc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Back button label.
        if let Some(br) = back_rect {
            let mut brc = RECT {
                left: br.x0,
                top: br.y0,
                right: br.x1,
                bottom: br.y1,
            };
            let mut wb = w("← Voltar");
            DrawTextW(
                canvas.dc,
                wb.as_mut_ptr(),
                -1,
                &mut brc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }

        // Primary button label.
        let mut nrc = RECT {
            left: nx,
            top: by,
            right: nx + next_w,
            bottom: by + btn_h,
        };
        let mut wn = w(next_label);
        DrawTextW(
            canvas.dc,
            wn.as_mut_ptr(),
            -1,
            &mut nrc,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        // Main question text.
        SelectObject(canvas.dc, font_body);
        SetTextColor(canvas.dc, INK);
        let mut body_rc = RECT {
            left: u + pad,
            top: cy + top_h + gap,
            right: u + pad + content_w,
            bottom: cy + top_h + gap + th,
        };
        DrawTextW(
            canvas.dc,
            wide_body.as_mut_ptr(),
            -1,
            &mut body_rc,
            DT_WORDBREAK | DT_NOPREFIX | DT_LEFT,
        );

        SelectObject(canvas.dc, old_f);
        DeleteObject(font_body);
        DeleteObject(font_small);
        GdiFlush();

        restore_opaque_interior(&mut canvas, u, body);
        canvas.present(self.hwnd, Some((left, top)));
        SetWindowTextW(self.hwnd, w(accessible_text).as_ptr());
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        self.visible = true;
    }

    pub unsafe fn hide(&mut self) {
        self.hit.debug_mode = false;
        self.hit.back_rect = None;
        self.hit.next_rect = None;
        self.hit.cancel_rect = None;
        if !self.hwnd.is_null() && self.visible {
            ShowWindow(self.hwnd, SW_HIDE);
            SetWindowTextW(self.hwnd, w("").as_ptr());
            self.visible = false;
        }
    }
}

impl Drop for Bubble {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd);
                self.hwnd = null_mut();
            }
        }
    }
}

fn draw_pixel_frame(canvas: &mut Canvas, width: i32, body: i32, u: i32, tail: i32) {
    canvas.fill(u, u, width - 2 * u, body - 2 * u, PAPER);
    canvas.fill(u, 0, width - 2 * u, u, OUTLINE);
    canvas.fill(u, body - u, width - 2 * u, u, OUTLINE);
    canvas.fill(0, u, u, body - 2 * u, OUTLINE);
    canvas.fill(width - u, u, u, body - 2 * u, OUTLINE);
    for (cx, cy) in [
        (u, u),
        (width - 2 * u, u),
        (u, body - 2 * u),
        (width - 2 * u, body - 2 * u),
    ] {
        canvas.fill(cx, cy, u, u, OUTLINE);
    }
    for k in 0..3 {
        let half = (2 - k) * u;
        let y = body - u + k * u;
        canvas.fill(tail - half, y, 2 * half, u, PAPER);
        canvas.fill(tail - half - u, y, u, u, OUTLINE);
        canvas.fill(tail + half, y, u, u, OUTLINE);
    }
}

fn draw_pixel_button(canvas: &mut Canvas, x: i32, y: i32, w: i32, h: i32, b: i32, fill: u32) {
    canvas.fill(x, y, w, h, OUTLINE);
    canvas.fill(x + b, y + b, w - 2 * b, h - 2 * b, fill);
}

fn restore_opaque_interior(canvas: &mut Canvas, u: i32, body: i32) {
    let cw = canvas.width;
    let pixels = canvas.pixels();
    for y in u..body - u {
        for p in &mut pixels[(y * cw + u) as usize..(y * cw + cw - u) as usize] {
            *p |= 0xFF00_0000;
        }
    }
}

unsafe extern "system" fn bubble_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONUP => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const BubbleHitState;
            if !ptr.is_null() {
                let st = &*ptr;
                if !st.owner.is_null() {
                    if st.debug_mode {
                        let x = (lp as u32 & 0xFFFF) as i16 as i32;
                        let y = ((lp as u32 >> 16) & 0xFFFF) as i16 as i32;
                        if st.cancel_rect.is_some_and(|r| r.contains(x, y)) {
                            PostMessageW(st.owner, WM_DEBUG_ACTION, DEBUG_ACTION_CANCEL, 0);
                        } else if st.next_rect.is_some_and(|r| r.contains(x, y)) {
                            PostMessageW(st.owner, WM_DEBUG_ACTION, DEBUG_ACTION_NEXT, 0);
                        } else if st.back_rect.is_some_and(|r| r.contains(x, y)) {
                            PostMessageW(st.owner, WM_DEBUG_ACTION, DEBUG_ACTION_BACK, 0);
                        }
                    } else {
                        PostMessageW(st.owner, WM_BUBBLE_CLICK, 0, 0);
                    }
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
