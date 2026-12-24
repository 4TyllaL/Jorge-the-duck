//! Campo de anotação do Modo Debug: uma janelinha com um EDIT nativo por cima
//! do balão. O balão é uma janela em camadas, onde um controle filho não
//! aparece; o EDIT nativo traz acentos, seleção e leitor de tela de graça.
//!
//! Aparece sem tirar o foco de ninguém: só recebe o teclado quando a pessoa
//! clica nele (ou pede pelo menu) e o devolve com Esc ou ao sumir.

use std::cell::Cell;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, InvalidateRect, SetBkColor, SetTextColor, FW_BOLD,
    FW_NORMAL, HBRUSH, HDC, HFONT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VK_CONTROL, VK_ESCAPE, VK_RETURN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect,
    GetForegroundWindow, GetParent, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW,
    IsWindow, LoadCursorW, MoveWindow, PostMessageW, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
    ES_AUTOVSCROLL, ES_MULTILINE, ES_WANTRETURN, GWLP_USERDATA, GWLP_WNDPROC, IDC_ARROW,
    MA_ACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, WM_CHAR, WM_CLOSE,
    WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DPICHANGED, WM_ERASEBKGND, WM_KEYDOWN, WM_MOUSEACTIVATE,
    WM_SETFOCUS, WM_SETFONT, WNDCLASSEXW, WNDPROC, WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

use crate::bubble::{DEBUG_ACTION_NEXT, WM_DEBUG_ACTION};
use crate::win::{ui_font, w};

const EM_SETSEL: u32 = 0x00B1;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const MAX_CHARS: usize = 2000;

// COLORREF (0x00BBGGRR) das cores do balão.
const PAPER: COLORREF = 0x00F0_FAFF;
const FIELD: COLORREF = 0x00FF_FFFF;
const INK: COLORREF = 0x0014_233B;
const MUTED: COLORREF = 0x0046_6078;

/// Altura do rótulo e do campo juntos, a 96 DPI.
pub const HEIGHT: i32 = 74;
const LABEL_H: i32 = 18;

struct Shared {
    /// Janela do pato, que recebe as ações.
    duck: HWND,
    edit: Cell<HWND>,
    /// Quem estava em primeiro plano antes de o campo receber o teclado.
    previous: Cell<HWND>,
    label_height: Cell<i32>,
    paper: HBRUSH,
    field: HBRUSH,
    ink: HBRUSH,
}

pub struct NoteField {
    hwnd: HWND,
    edit: HWND,
    label: HWND,
    shared: Box<Shared>,
    fonts: [HFONT; 2],
    dpi: i32,
    /// Pergunta a que o texto do campo pertence.
    question: Option<usize>,
}

impl NoteField {
    pub unsafe fn new(bubble: HWND, duck: HWND, hinstance: HINSTANCE, topmost: bool) -> NoteField {
        let class = w("JorgeTheDuckNote");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(field_proc),
            hInstance: hinstance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        // Repetir o registro só falha em silêncio.
        RegisterClassExW(&wc);
        let ex = WS_EX_TOOLWINDOW | if topmost { WS_EX_TOPMOST } else { 0 };
        let hwnd = CreateWindowExW(
            ex,
            class.as_ptr(),
            w("Anotação do Modo Debug").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            1,
            1,
            bubble,
            null_mut(),
            hinstance,
            null(),
        );
        let child = |class: &str, text: &str, style: u32| {
            CreateWindowExW(
                0,
                w(class).as_ptr(),
                w(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                1,
                1,
                hwnd,
                null_mut(),
                hinstance,
                null(),
            )
        };
        let (mut label, mut edit) = (null_mut(), null_mut());
        if !hwnd.is_null() {
            // O rótulo vem antes: é dele que o leitor de tela tira o nome.
            label = child("STATIC", "Sua resposta (opcional, não é salva)", 0);
            edit = child(
                "EDIT",
                "",
                (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
            );
        }
        let shared = Box::new(Shared {
            duck,
            edit: Cell::new(edit),
            previous: Cell::new(null_mut()),
            label_height: Cell::new(LABEL_H),
            paper: CreateSolidBrush(PAPER),
            field: CreateSolidBrush(FIELD),
            ink: CreateSolidBrush(INK),
        });
        if !edit.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, &*shared as *const Shared as isize);
            SendMessageW(edit, EM_SETLIMITTEXT, MAX_CHARS, 0);
            let original = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as *const () as isize);
            SetWindowLongPtrW(edit, GWLP_USERDATA, original);
        }
        NoteField {
            hwnd,
            edit,
            label,
            shared,
            fonts: [null_mut(); 2],
            dpi: 0,
            question: None,
        }
    }

    /// Mostra o campo da pergunta em `rect` (pixels da tela). Na mesma pergunta
    /// só muda de lugar: o que está sendo digitado, a seleção e o foco ficam.
    pub unsafe fn show(
        &mut self,
        question: usize,
        text: &str,
        rect: (i32, i32, i32, i32),
        dpi: i32,
    ) {
        if self.edit.is_null() {
            return;
        }
        if self.question != Some(question) {
            self.question = Some(question);
            SetWindowTextW(self.edit, w(text).as_ptr());
            SendMessageW(self.edit, EM_SETSEL, MAX_CHARS, MAX_CHARS as LPARAM);
        }
        let s = |v: i32| v * dpi / 96;
        if self.dpi != dpi {
            let old = std::mem::replace(
                &mut self.fonts,
                [ui_font(s(11), FW_BOLD), ui_font(s(13), FW_NORMAL)],
            );
            SendMessageW(self.label, WM_SETFONT, self.fonts[0] as usize, 1);
            SendMessageW(self.edit, WM_SETFONT, self.fonts[1] as usize, 1);
            for font in old {
                DeleteObject(font);
            }
            self.dpi = dpi;
        }
        let (x, y, width, height) = rect;
        let label_h = s(LABEL_H);
        self.shared.label_height.set(label_h);
        MoveWindow(self.label, 0, 0, width, label_h, 1);
        let inset = s(4);
        MoveWindow(
            self.edit,
            inset,
            label_h + inset,
            width - 2 * inset,
            height - label_h - 2 * inset,
            1,
        );
        SetWindowPos(
            self.hwnd,
            null_mut(),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
        );
        InvalidateRect(self.hwnd, null(), 1);
    }

    /// Some da tela sem perder o texto (o pato pode estar sendo arrastado).
    pub unsafe fn hide(&self) {
        if !self.hwnd.is_null() {
            release_focus(self.hwnd, &self.shared);
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// Some e apaga o texto.
    pub unsafe fn forget(&mut self) {
        self.hide();
        if self.question.take().is_some() {
            SetWindowTextW(self.edit, w("").as_ptr());
        }
    }

    /// A pergunta e o que está escrito agora.
    pub unsafe fn current(&self) -> Option<(usize, String)> {
        let question = self.question?;
        let mut text = vec![0u16; GetWindowTextLengthW(self.edit).max(0) as usize + 1];
        let len = GetWindowTextW(self.edit, text.as_mut_ptr(), text.len() as i32).max(0) as usize;
        Some((question, String::from_utf16_lossy(&text[..len])))
    }

    /// Leva o teclado ao campo, a pedido da pessoa.
    pub unsafe fn focus(&self) {
        if self.question.is_some() {
            remember_foreground(self.hwnd, &self.shared);
            SetForegroundWindow(self.hwnd);
            SetFocus(self.edit);
        }
    }

    pub fn window(&self) -> HWND {
        self.hwnd
    }
}

impl Drop for NoteField {
    fn drop(&mut self) {
        unsafe {
            // Costuma já ter ido embora com o balão, que é o dono.
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
            for font in self.fonts {
                DeleteObject(font);
            }
            for brush in [self.shared.paper, self.shared.field, self.shared.ink] {
                DeleteObject(brush);
            }
        }
    }
}

unsafe fn remember_foreground(hwnd: HWND, shared: &Shared) {
    let current = GetForegroundWindow();
    if current != hwnd {
        shared.previous.set(current);
    }
}

unsafe fn release_focus(hwnd: HWND, shared: &Shared) {
    let previous = shared.previous.replace(null_mut());
    if !previous.is_null() && GetForegroundWindow() == hwnd {
        SetForegroundWindow(previous);
    }
}

/// O estado vive na `NoteField`, que só o solta depois de destruir a janela.
unsafe fn shared<'a>(hwnd: HWND) -> Option<&'a Shared> {
    (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Shared).as_ref()
}

unsafe extern "system" fn field_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(st) = shared(hwnd) else {
        return DefWindowProcW(hwnd, msg, wp, lp);
    };
    match msg {
        WM_MOUSEACTIVATE => {
            remember_foreground(hwnd, st);
            MA_ACTIVATE as LRESULT
        }
        WM_SETFOCUS => {
            SetFocus(st.edit.get());
            0
        }
        // Alt+F4 larga o campo; não pode destruir a janela.
        WM_CLOSE => {
            release_focus(hwnd, st);
            0
        }
        // Quem muda o tamanho é o balão.
        WM_DPICHANGED => 0,
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            let (ink, background, brush) = if msg == WM_CTLCOLOREDIT {
                (INK, FIELD, st.field)
            } else {
                (MUTED, PAPER, st.paper)
            };
            SetTextColor(wp as HDC, ink);
            SetBkColor(wp as HDC, background);
            brush as LRESULT
        }
        WM_ERASEBKGND => {
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            FillRect(wp as HDC, &rect, st.paper);
            rect.top = st.label_height.get();
            let border = (rect.top / 9).max(1);
            FillRect(wp as HDC, &rect, st.ink);
            rect.left += border;
            rect.top += border;
            rect.right -= border;
            rect.bottom -= border;
            FillRect(wp as HDC, &rect, st.field);
            1
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let original: WNDPROC = std::mem::transmute(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    let control = GetKeyState(VK_CONTROL as i32) < 0;
    let field = GetParent(hwnd);
    match msg {
        WM_KEYDOWN if wp as u16 == VK_ESCAPE => {
            if let Some(st) = shared(field) {
                release_focus(field, st);
            }
            return 0;
        }
        WM_KEYDOWN if control && wp as u16 == VK_RETURN => {
            if let Some(st) = shared(field) {
                PostMessageW(st.duck, WM_DEBUG_ACTION, DEBUG_ACTION_NEXT, 0);
            }
            return 0;
        }
        WM_KEYDOWN if control && wp == usize::from(b'A') => {
            SendMessageW(hwnd, EM_SETSEL, 0, -1);
            return 0;
        }
        // Os caracteres de controle dessas teclas só fariam o Windows apitar.
        WM_CHAR if matches!(wp, 0x01 | 0x0A | 0x1B) => return 0,
        _ => {}
    }
    CallWindowProcW(original, hwnd, msg, wp, lp)
}
