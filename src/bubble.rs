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
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgCtrlID, GetWindowLongPtrW,
    GetWindowTextW, IsWindow, LoadCursorW, MoveWindow, PostMessageW, RegisterClassExW,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, GWLP_USERDATA, HWND_NOTOPMOST,
    HWND_TOPMOST, IDC_HAND, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_APP, WM_COMMAND, WM_LBUTTONUP, WM_MOUSEACTIVATE, WNDCLASSEXW,
    WS_CLIPCHILDREN, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::a11y::{self, Role};
use crate::debug_mode::Script;
use crate::gfx::Canvas;
use crate::note::{self, NoteField};
use crate::system::Bounds;
use crate::win::{ui_font, w};

/// Posted to the duck owner window when a simple speech bubble is clicked.
pub const WM_BUBBLE_CLICK: u32 = WM_APP + 2;
/// Posted when a Debugging Mode button inside the bubble is clicked.
pub const WM_DEBUG_ACTION: u32 = WM_APP + 3;

pub const DEBUG_ACTION_BACK: usize = 1;
pub const DEBUG_ACTION_NEXT: usize = 2;
pub const DEBUG_ACTION_CANCEL: usize = 3;
pub const DEBUG_ACTION_COPY: usize = 4;
/// Esta e as duas seguintes escolhem o roteiro, na ordem de `Script::ALL`.
pub const DEBUG_ACTION_SCRIPT: usize = 5;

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

/// Deixa em `parent` os botões de `spec`. Se ações e nomes não mudaram, os
/// mesmos continuam vivos (só mudam de lugar): o balão é redesenhado quando o
/// pato pousa, e recriar tiraria o botão que o leitor de tela está lendo.
unsafe fn sync_buttons(parent: HWND, live: &mut Vec<HWND>, spec: &[(usize, &str, HitRect)]) {
    // Preserve each action across changes elsewhere in the row.
    let mut previous = std::mem::take(live);
    for &(action, name, r) in spec {
        let rect = (r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0);
        let existing = previous
            .iter()
            .position(|&button| IsWindow(button) != 0 && GetDlgCtrlID(button) == action as i32);
        let button = if let Some(index) = existing {
            let button = previous.remove(index);
            let mut current = [0u16; 128];
            let len =
                GetWindowTextW(button, current.as_mut_ptr(), current.len() as i32).max(0) as usize;
            if String::from_utf16_lossy(&current[..len]) != name {
                SetWindowTextW(button, w(name).as_ptr());
            }
            MoveWindow(button, r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0, 0);
            button
        } else {
            a11y::button(parent, action, name, Role::Button, rect)
        };
        if !button.is_null() {
            live.push(button);
        }
    }
    for old in previous {
        DestroyWindow(old);
    }
    crate::diagnostics::event("bubble_buttons", spec.len() as i64, live.len() as i64);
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
    copy_rect: Option<HitRect>,
    script_rects: [Option<HitRect>; 3],
}

pub struct Bubble {
    hwnd: HWND,
    visible: bool,
    hit: Box<BubbleHitState>,
    buttons: Vec<HWND>,
    content: Option<Content>,
    note: NoteField,
}

#[derive(Clone)]
enum Content {
    Talk(String),
    Debug(DebugView),
}

/// Um passo do Modo Debug, como o balão o mostra.
#[derive(Clone)]
pub struct DebugView {
    pub body: &'static str,
    pub accessible: String,
    pub progress: Option<&'static str>,
    /// Etiqueta quando não há progresso a mostrar.
    pub badge: &'static str,
    pub can_back: bool,
    pub next: &'static str,
    pub extra: Extra,
}

/// O que vem entre a pergunta e os botões.
#[derive(Clone)]
pub enum Extra {
    None,
    /// Qual roteiro seguir, antes da primeira pergunta.
    Choose(Script),
    /// Campo para responder a pergunta.
    Note {
        question: usize,
        text: String,
    },
    /// Botão que copia as anotações; `done` depois de copiar.
    Copy {
        done: bool,
    },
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
            WS_POPUP | WS_CLIPCHILDREN,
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
            buttons: Vec::new(),
            content: None,
            note: NoteField::new(hwnd, owner, hinstance, topmost),
        }
    }

    /// A pergunta do campo de anotação e o que está escrito nele agora.
    pub unsafe fn note(&self) -> Option<(usize, String)> {
        self.note.current()
    }

    /// Apaga o que sobrou no campo ao encerrar o Modo Debug.
    pub unsafe fn forget_note(&mut self) {
        self.note.forget();
    }

    pub unsafe fn focus_note(&self) {
        if self.visible {
            self.note.focus();
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub unsafe fn reposition(&mut self, anchor: (i32, i32), bounds: Bounds, dpi: u32) {
        if !self.visible {
            return;
        }
        match self.content.clone() {
            Some(Content::Talk(text)) => {
                self.show(&text, anchor, bounds, dpi);
            }
            Some(Content::Debug(view)) => self.show_debug(view, anchor, bounds, dpi),
            None => {}
        }
    }

    /// Troca os botões que o leitor de tela enxerga sobre os desenhados.
    unsafe fn set_buttons(&mut self, buttons: &[(usize, &str, HitRect)]) {
        sync_buttons(self.hwnd, &mut self.buttons, buttons);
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
        // O campo por último: ele fica por cima do balão.
        for hwnd in [self.hwnd, self.note.window()] {
            SetWindowPos(
                hwnd,
                after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    /// Show a simple talk/reaction speech bubble. Returns suggested duration (seconds).
    pub unsafe fn show(&mut self, text: &str, anchor: (i32, i32), bounds: Bounds, dpi: u32) -> f32 {
        if self.hwnd.is_null() {
            return 0.0;
        }
        self.clear_debug();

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
        if !canvas.present(self.hwnd, Some((left, top))) {
            crate::diagnostics::event("bubble_present_failed", 0, 0);
            self.hide();
            return 0.0;
        }
        SetWindowTextW(self.hwnd, wide.as_ptr());
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        self.visible = true;

        self.content = Some(Content::Talk(text.to_string()));
        (3.0 + 0.065 * text.chars().count() as f32).clamp(2.8, 7.5)
    }

    /// Show a compact interactive Debugging Mode bubble with navigation buttons.
    pub unsafe fn show_debug(
        &mut self,
        view: DebugView,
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
        // Com o campo ou o botão de copiar, o balão ganha largura e uma faixa.
        let (min_w, extra_h) = match view.extra {
            Extra::None => (s(228), 0),
            Extra::Note { .. } => (s(260), s(note::HEIGHT) + gap),
            Extra::Copy { .. } | Extra::Choose(_) => (s(260), btn_h + gap),
        };
        let next_label = view.next;

        let font_body = ui_font(s(13), FW_SEMIBOLD);
        let font_small = ui_font(s(11), FW_BOLD);

        let mut wide_body = w(view.body);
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
        let body = u + s(6) + top_h + gap + th + pad + extra_h + btn_h + pad + u;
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

        self.hit.copy_rect = matches!(view.extra, Extra::Copy { .. }).then(|| {
            let (x0, y0) = (u + pad, by - extra_h);
            draw_pixel_button(&mut canvas, x0, y0, content_w, btn_h, 1, BTN_BG);
            HitRect {
                x0,
                y0,
                x1: x0 + content_w,
                y1: y0 + btn_h,
            }
        });

        self.hit.script_rects = [None; 3];
        if let Extra::Choose(chosen) = view.extra {
            let each = (content_w - 2 * gap) / 3;
            for (i, script) in Script::ALL.into_iter().enumerate() {
                let (x0, y0) = (u + pad + i as i32 * (each + gap), by - extra_h);
                let (border, fill) = if script == chosen {
                    (u, PAPER)
                } else {
                    (1, BTN_BG)
                };
                draw_pixel_button(&mut canvas, x0, y0, each, btn_h, border, fill);
                self.hit.script_rects[i] = Some(HitRect {
                    x0,
                    y0,
                    x1: x0 + each,
                    y1: y0 + btn_h,
                });
            }
        }

        let back_rect = if view.can_back {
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
        let badge = view.progress.unwrap_or(view.badge);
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

        if let (Some(r), Extra::Copy { done }) = (self.hit.copy_rect, &view.extra) {
            let mut rc = RECT {
                left: r.x0,
                top: r.y0,
                right: r.x1,
                bottom: r.y1,
            };
            let mut label = w(if *done {
                "Copiado! Copiar de novo"
            } else {
                "Copiar como Markdown"
            });
            DrawTextW(
                canvas.dc,
                label.as_mut_ptr(),
                -1,
                &mut rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }

        for (script, rect) in Script::ALL.into_iter().zip(self.hit.script_rects) {
            let Some(r) = rect else { continue };
            let mut rc = RECT {
                left: r.x0,
                top: r.y0,
                right: r.x1,
                bottom: r.y1,
            };
            let mut label = w(script.label());
            DrawTextW(
                canvas.dc,
                label.as_mut_ptr(),
                -1,
                &mut rc,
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
        if !canvas.present(self.hwnd, Some((left, top))) {
            crate::diagnostics::event("bubble_present_failed", 1, 0);
            self.hide();
            return;
        }
        // Botões antes do texto: quem ouvir a mudança já os encontra.
        let next_name = next_label.trim_matches(|c: char| !c.is_alphanumeric());
        let scripts = Script::ALL.map(|script| {
            let chosen = matches!(view.extra, Extra::Choose(c) if c == script);
            let mark = if chosen { ", escolhido" } else { "" };
            format!("Roteiro: {}{mark}", script.name())
        });
        let mut buttons = Vec::new();
        for (i, rect) in self.hit.script_rects.into_iter().enumerate() {
            if let Some(r) = rect {
                buttons.push((DEBUG_ACTION_SCRIPT + i, scripts[i].as_str(), r));
            }
        }
        if let Some(r) = self.hit.back_rect {
            buttons.push((DEBUG_ACTION_BACK, "Pergunta anterior", r));
        }
        if let Some(r) = self.hit.next_rect {
            buttons.push((DEBUG_ACTION_NEXT, next_name, r));
        }
        if let (Some(r), Extra::Copy { done }) = (self.hit.copy_rect, &view.extra) {
            let name = if *done {
                "Copiado. Copiar anotações de novo"
            } else {
                "Copiar anotações como Markdown"
            };
            buttons.push((DEBUG_ACTION_COPY, name, r));
        }
        if let Some(r) = self.hit.cancel_rect {
            buttons.push((DEBUG_ACTION_CANCEL, "Fechar Modo Debug", r));
        }
        self.set_buttons(&buttons);
        SetWindowTextW(self.hwnd, w(&view.accessible).as_ptr());
        ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        self.visible = true;
        if let Extra::Note { question, text } = &view.extra {
            let rect = (
                left + u + pad,
                top + by - extra_h,
                content_w,
                s(note::HEIGHT),
            );
            self.note.show(*question, text, rect, dpi.max(96) as i32);
        } else {
            self.note.forget();
        }
        self.content = Some(Content::Debug(view));
    }

    /// Tira os controles do Modo Debug. O texto do campo de anotação continua
    /// guardado nele até `forget_note`.
    unsafe fn clear_debug(&mut self) {
        self.hit.debug_mode = false;
        self.hit.back_rect = None;
        self.hit.next_rect = None;
        self.hit.cancel_rect = None;
        self.hit.copy_rect = None;
        self.hit.script_rects = [None; 3];
        self.note.hide();
        self.set_buttons(&[]);
    }

    pub unsafe fn hide(&mut self) {
        self.content = None;
        self.clear_debug();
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
        windows_sys::Win32::UI::WindowsAndMessaging::WM_DPICHANGED => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const BubbleHitState;
            if !ptr.is_null() {
                PostMessageW((*ptr).owner, crate::window::WM_REFRESH_BUBBLE, 0, 0);
            }
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        // `BN_CLICKED` dos botões nativos: o id é a própria ação.
        WM_COMMAND if lp != 0 && (wp >> 16) == 0 => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const BubbleHitState;
            if !ptr.is_null() && !(*ptr).owner.is_null() {
                PostMessageW((*ptr).owner, WM_DEBUG_ACTION, wp & 0xFFFF, 0);
            }
            0
        }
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
                        } else if st.copy_rect.is_some_and(|r| r.contains(x, y)) {
                            PostMessageW(st.owner, WM_DEBUG_ACTION, DEBUG_ACTION_COPY, 0);
                        } else if let Some(i) = st
                            .script_rects
                            .iter()
                            .position(|r| r.is_some_and(|r| r.contains(x, y)))
                        {
                            PostMessageW(st.owner, WM_DEBUG_ACTION, DEBUG_ACTION_SCRIPT + i, 0);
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

#[cfg(test)]
mod button_tests {
    use super::*;

    #[test]
    fn dpi_relayout_preserves_debug_controls_and_never_resurrects_a_hidden_bubble() {
        unsafe {
            let instance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null());
            let owner = CreateWindowExW(
                0,
                w("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!owner.is_null());
            {
                let mut bubble = Bubble::new(owner, instance, false);
                let bounds = Bounds {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1040,
                };
                let view = DebugView {
                    body: "Pergunta de teste",
                    accessible: "1/5: Pergunta de teste".into(),
                    progress: Some("1/5"),
                    badge: "DEBUG",
                    can_back: true,
                    next: "Próxima →",
                    extra: Extra::Note {
                        question: 0,
                        text: "ação\r\nlinha 2".into(),
                    },
                };
                bubble.show_debug(view.clone(), (900, 900), bounds, 96);
                assert!(bubble.is_visible());
                let controls = bubble.buttons.clone();
                let mut previous_width = 0;
                for dpi in [96, 120, 144, 192] {
                    bubble.reposition((900, 900), bounds, dpi);
                    assert_eq!(
                        bubble.buttons, controls,
                        "DPI deve preservar os elementos acessíveis"
                    );
                    let mut rect: RECT = std::mem::zeroed();
                    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(
                        bubble.hwnd,
                        &mut rect,
                    );
                    assert!(rect.right - rect.left >= previous_width);
                    assert!(
                        rect.left >= bounds.left
                            && rect.right <= bounds.right
                            && rect.top >= bounds.top
                            && rect.bottom <= bounds.bottom
                    );
                    previous_width = rect.right - rect.left;
                    let mut text = [0u16; 128];
                    let len = GetWindowTextW(bubble.hwnd, text.as_mut_ptr(), 128) as usize;
                    assert_eq!(
                        String::from_utf16_lossy(&text[..len]),
                        "1/5: Pergunta de teste"
                    );
                }
                bubble.hide();
                bubble.reposition((900, 900), bounds, 96);
                assert!(!bubble.is_visible());
                assert!(bubble.buttons.is_empty());

                // Escondido (arrasto), o texto fica; a mesma pergunta não o troca.
                let typed = Some((0, "ação\r\nlinha 2".to_string()));
                assert_eq!(bubble.note(), typed);
                let mut again = view.clone();
                again.extra = Extra::Note {
                    question: 0,
                    text: "velho".into(),
                };
                bubble.show_debug(again, (900, 900), bounds, 96);
                assert_eq!(bubble.note(), typed, "não sobrescreve o que foi digitado");
                let mut other = view.clone();
                other.extra = Extra::Note {
                    question: 1,
                    text: String::new(),
                };
                bubble.show_debug(other, (900, 900), bounds, 96);
                assert_eq!(bubble.note(), Some((1, String::new())));
                let mut end = view.clone();
                end.extra = Extra::Copy { done: false };
                bubble.show_debug(end, (900, 900), bounds, 96);
                assert_eq!(bubble.note(), None, "na conclusão não há campo");
                assert!(bubble
                    .buttons
                    .iter()
                    .any(|&b| GetDlgCtrlID(b) == DEBUG_ACTION_COPY as i32));
                let mut intro = view.clone();
                intro.extra = Extra::Choose(Script::Review);
                bubble.show_debug(intro, (900, 900), bounds, 96);
                let has = |id: usize| bubble.buttons.iter().any(|&b| GetDlgCtrlID(b) == id as i32);
                assert!((0..3).all(|i| has(DEBUG_ACTION_SCRIPT + i)));
                assert!(!has(DEBUG_ACTION_COPY));
            }
            DestroyWindow(owner);
        }
    }

    #[test]
    fn redrawing_keeps_the_same_buttons() {
        // Redesenhar o balão não pode trocar o botão que o leitor de tela lê.
        let at = |y| HitRect {
            x0: 0,
            y0: y,
            x1: 40,
            y1: y + 20,
        };
        unsafe {
            let parent = CreateWindowExW(
                0,
                w("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                100,
                100,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!parent.is_null());
            let mut live = Vec::new();
            sync_buttons(parent, &mut live, &[(1, "Próxima", at(0))]);
            let first = live.clone();
            sync_buttons(parent, &mut live, &[(1, "Próxima", at(30))]);
            assert_eq!(live, first, "o mesmo botão deveria continuar vivo");
            let mut rect = std::mem::zeroed();
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(live[0], &mut rect);
            assert_eq!(rect.top, 30, "e acompanhar a nova posição");
            sync_buttons(parent, &mut live, &[(1, "Concluir", at(30))]);
            assert_eq!(live, first, "mudar o nome preserva o elemento acessível");
            sync_buttons(
                parent,
                &mut live,
                &[(1, "Próxima", at(0)), (3, "Fechar Modo Debug", at(60))],
            );
            let cancel = live[1];
            sync_buttons(
                parent,
                &mut live,
                &[
                    (2, "Pergunta anterior", at(30)),
                    (1, "Concluir", at(0)),
                    (3, "Fechar Modo Debug", at(60)),
                ],
            );
            assert_eq!(live[2], cancel, "adicionar Voltar não recria Fechar");
            assert_eq!(live[1], first[0], "avanço preserva sua identidade");
            DestroyWindow(parent);
        }
    }
}
