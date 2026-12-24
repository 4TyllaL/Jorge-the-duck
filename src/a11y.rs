//! Botões nativos por baixo do desenho: dão nome, função, estado, foco e
//! `Invoke` ao UI Automation sem mudar o visual. O mouse os atravessa, então os
//! cliques continuam com a janela desenhada.

use std::ptr::null;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, GetParent, GetWindowLongPtrW, SendMessageW,
    SetWindowLongPtrW, SetWindowTextW, BM_SETCHECK, BS_CHECKBOX, BS_PUSHBUTTON, BS_RADIOBUTTON,
    GWLP_USERDATA, GWLP_WNDPROC, HTTRANSPARENT, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_NCHITTEST,
    WM_SETFOCUS, WNDPROC, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};

use crate::win::w;

/// Tecla apertada num botão (`wparam` = tecla, `lparam` = id).
pub const WM_A11Y_KEY: u32 = WM_APP + 4;
/// Um botão recebeu o foco (`wparam` = id).
pub const WM_A11Y_FOCUS: u32 = WM_APP + 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Button,
    Check(bool),
    Radio(bool),
}

/// Cria o botão `id` dentro de `parent`, em pixels do cliente.
pub unsafe fn button(
    parent: HWND,
    id: usize,
    name: &str,
    role: Role,
    (x, y, width, height): (i32, i32, i32, i32),
) -> HWND {
    let style = match role {
        Role::Button => BS_PUSHBUTTON,
        Role::Check(_) => BS_CHECKBOX,
        Role::Radio(_) => BS_RADIOBUTTON,
    };
    let hwnd = CreateWindowExW(
        0,
        w("BUTTON").as_ptr(),
        w(name).as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | style as u32,
        x,
        y,
        width,
        height,
        parent,
        id as _,
        GetModuleHandleW(null()),
        null(),
    );
    if !hwnd.is_null() {
        set_checked(hwnd, role);
        let original = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc as *const () as isize);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, original);
    }
    hwnd
}

unsafe fn set_checked(hwnd: HWND, role: Role) {
    let checked = matches!(role, Role::Check(true) | Role::Radio(true));
    SendMessageW(hwnd, BM_SETCHECK, checked as usize, 0);
}

/// Atualiza nome e estado sem recriar o botão, que pode estar com o foco.
pub unsafe fn update(hwnd: HWND, name: &str, role: Role) {
    if !hwnd.is_null() {
        SetWindowTextW(hwnd, w(name).as_ptr());
        set_checked(hwnd, role);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let original: WNDPROC = std::mem::transmute(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
    let id = windows_sys::Win32::UI::WindowsAndMessaging::GetDlgCtrlID(hwnd) as usize;
    match msg {
        WM_NCHITTEST => return HTTRANSPARENT as LRESULT,
        WM_KEYDOWN => {
            SendMessageW(GetParent(hwnd), WM_A11Y_KEY, wp, id as LPARAM);
            return 0;
        }
        // O espaço já agiu ao apertar; o botão não clica de novo ao soltar.
        WM_KEYUP => return 0,
        // Não segue para o botão: um rádio se "clica" sozinho ao ganhar o foco,
        // e tabular até ele escolheria a opção.
        WM_SETFOCUS => {
            SendMessageW(GetParent(hwnd), WM_A11Y_FOCUS, id, 0);
            return 0;
        }
        _ => {}
    }
    CallWindowProcW(original, hwnd, msg, wp, lp)
}
