//! Painel do pato (clique direito / bandeja), desenhado à mão no estilo do balão.
//! Fecha ao perder o foco ou com Esc; Tab, setas, Enter e Espaço navegam. Por
//! baixo do desenho há botões nativos, que o leitor de tela enxerga.
//! A escolha volta para a janela do pato como `WM_COMMAND`.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::rc::Rc;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    DeleteObject, DrawTextW, GdiFlush, SelectObject, SetBkMode, SetTextColor, DT_CENTER,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_SEMIBOLD, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem, GetForegroundWindow, LoadCursorW,
    PostMessageW, RegisterClassExW, SetForegroundWindow, ShowWindow, IDC_ARROW, SW_SHOW,
    WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_COMMAND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCDESTROY, WNDCLASSEXW, WS_CLIPCHILDREN, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

use crate::a11y::{self, Role, WM_A11Y_FOCUS, WM_A11Y_KEY};
use crate::gfx::Canvas;
use crate::sprite::{self, Face, Pose};
use crate::system::Bounds;
use crate::win::{self, ui_font, w};

const WM_MOUSELEAVE: u32 = 0x02A3;
/// Um botão foi acionado (`wparam` = índice do item).
const WM_PICK: u32 = WM_APP + 6;
/// Fecha se o painel ainda estiver inativo.
const WM_CLOSE_IF_INACTIVE: u32 = WM_APP + 7;
const WM_RELAYOUT: u32 = WM_APP + 10;

thread_local! {
    /// O painel aberto, se houver.
    static OPEN: Cell<HWND> = const { Cell::new(null_mut()) };
}

const WIDTH: i32 = 232;
const HEADER_H: i32 = 76;
const ROW_H: i32 = 28;

const OUTLINE: u32 = 0xFF3B_2314;
const PAPER: u32 = 0xFFFF_FAF0;
const YELLOW: u32 = 0xFFFF_D43B;
const CREAM: u32 = 0xFFFF_F0BD;
const ORANGE: u32 = 0xFFFF_8C24;
const TRACK: u32 = 0xFFE4_DACB;
const INK: u32 = 0xFF3B_2314;
const SOFT_INK: u32 = 0xFF6B_4F3A;

/// Um botão ou interruptor, em pixels a 96 DPI.
#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub id: usize,
    pub label: &'static str,
    /// Nome do grupo, para o leitor de tela ("Tamanho"); vazio se não houver.
    pub group: &'static str,
    pub kind: Kind,
    pub rect: (i32, i32, i32, i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Segment { on: bool },
    Switch { on: bool },
    Plain,
}

/// O que o painel mostra; os `id` voltam como `WM_COMMAND`.
pub struct Model {
    pub talk: usize,
    /// (id, rótulo) da ação do Modo Debug.
    pub debug: (usize, &'static str),
    pub monitor: usize,
    /// Pausar ou encerrar a pausa.
    pub pause: (usize, &'static str),
    /// (id, rótulo) das durações, para o menu nativo.
    pub pauses: [(usize, &'static str); 3],
    /// "pausado até 15:30", enquanto durar.
    pub paused: Option<String>,
    /// (id, rótulo, escolhido) de Pequeno, Médio e Grande.
    pub sizes: [(usize, &'static str, bool); 3],
    /// (id, rótulo, escolhido) do comportamento.
    pub modes: [(usize, &'static str, bool); 3],
    /// (id, rótulo, ligado).
    pub switches: Vec<(usize, &'static str, bool)>,
    pub reset: usize,
    pub quit: usize,
    pub trash: bool,
    pub godfather: bool,
    pub saving: bool,
}

/// Posição de cada item e a altura total do painel.
pub fn layout(m: &Model) -> (Vec<Item>, i32) {
    let mut items = Vec::new();
    let (left, inner) = (12, WIDTH - 24);
    let mut y = HEADER_H + 10;
    items.push(Item {
        id: m.talk,
        label: "Falar comigo",
        group: "",
        kind: Kind::Primary,
        rect: (left, y, inner, 32),
    });
    y += 36;
    items.push(Item {
        id: m.debug.0,
        label: m.debug.1,
        group: "",
        kind: Kind::Primary,
        rect: (left, y, inner, 32),
    });
    y += 40;
    let seg = inner / 3;
    for (group, row) in [("Tamanho", m.sizes), ("Comportamento", m.modes)] {
        for (i, (id, label, on)) in row.into_iter().enumerate() {
            items.push(Item {
                id,
                label,
                group,
                kind: Kind::Segment { on },
                rect: (left + i as i32 * seg, y, seg, 26),
            });
        }
        y += 32;
    }
    y += 2;
    for &(id, label, on) in &m.switches {
        items.push(Item {
            id,
            label,
            group: "",
            kind: Kind::Switch { on },
            rect: (left, y, inner, ROW_H),
        });
        y += ROW_H;
    }
    y += 8;
    let half = inner / 2;
    for (id, label, rect) in [
        (m.monitor, "Monitor", (left, y, half, ROW_H)),
        (m.reset, "Voltar ao canto", (left + half, y, half, ROW_H)),
        (m.pause.0, m.pause.1, (left, y + ROW_H, half, ROW_H)),
        (m.quit, "Sair", (left + half, y + ROW_H, half, ROW_H)),
    ] {
        items.push(Item {
            id,
            label,
            group: "",
            kind: Kind::Plain,
            rect,
        });
    }
    (items, y + 2 * ROW_H + 10)
}

impl Item {
    /// Ajustes deixam o painel aberto, para mudar vários de uma vez; ações fecham.
    fn keeps_open(&self) -> bool {
        matches!(self.kind, Kind::Switch { .. } | Kind::Segment { .. })
    }

    /// O que o leitor de tela anuncia.
    fn name(&self) -> String {
        if self.label == "Monitor" {
            return "Escolher monitor".into();
        }
        if self.group.is_empty() {
            self.label.to_string()
        } else {
            format!("{}: {}", self.group, self.label)
        }
    }

    fn role(&self) -> Role {
        match self.kind {
            Kind::Switch { on } => Role::Check(on),
            Kind::Segment { on } => Role::Radio(on),
            Kind::Primary | Kind::Plain => Role::Button,
        }
    }
}

/// Índice do item do botão `id` (1..=count); qualquer outro valor não existe.
fn item_index(id: usize, count: usize) -> Option<usize> {
    id.checked_sub(1).filter(|&index| index < count)
}

/// Próximo item na ordem de foco, dando a volta.
fn step(current: usize, count: usize, back: bool) -> usize {
    (current + if back { count - 1 } else { 1 }) % count
}

struct Panel {
    owner: HWND,
    canvas: Canvas,
    items: Vec<Item>,
    trash: bool,
    godfather: bool,
    paused: Option<String>,
    saving: bool,
    hover: Option<usize>,
    focus: Option<usize>,
    /// Quem estava em primeiro plano antes de o painel abrir.
    previous: HWND,
    dpi: i32,
}

impl Panel {
    fn s(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    fn scaled(&self, (x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
        (self.s(x), self.s(y), self.s(w), self.s(h))
    }

    fn at(&self, x: i32, y: i32) -> Option<usize> {
        self.items.iter().position(|i| {
            let (ix, iy, iw, ih) = self.scaled(i.rect);
            x >= ix && x < ix + iw && y >= iy && y < iy + ih
        })
    }

    /// Retângulo com cantos em degrau, como o balão.
    fn pill(&mut self, (x, y, w, h): (i32, i32, i32, i32), color: u32) {
        let u = self.s(2).max(1);
        self.canvas.fill(x + 2 * u, y, w - 4 * u, h, color);
        self.canvas.fill(x + u, y + u, w - 2 * u, h - 2 * u, color);
        self.canvas.fill(x, y + 2 * u, w, h - 4 * u, color);
    }

    unsafe fn text(
        &mut self,
        text: &str,
        rect: (i32, i32, i32, i32),
        size: i32,
        bold: bool,
        color: u32,
        center: bool,
    ) {
        let weight = if bold { FW_BOLD } else { FW_SEMIBOLD };
        let font = ui_font(self.s(size), weight);
        let old = SelectObject(self.canvas.dc, font);
        SetBkMode(self.canvas.dc, TRANSPARENT as i32);
        // 0xAARRGGBB -> COLORREF 0x00BBGGRR
        SetTextColor(self.canvas.dc, color.swap_bytes() >> 8);
        let mut r = RECT {
            left: rect.0,
            top: rect.1,
            right: rect.0 + rect.2,
            bottom: rect.1 + rect.3,
        };
        let mut wide = w(text);
        let flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | if center { DT_CENTER } else { 0 };
        DrawTextW(self.canvas.dc, wide.as_mut_ptr(), -1, &mut r, flags);
        SelectObject(self.canvas.dc, old);
        DeleteObject(font);
    }

    unsafe fn draw(&mut self, hwnd: HWND, pos: Option<(i32, i32)>) {
        let (width, height) = (self.canvas.width, self.canvas.height);
        let u = self.s(2).max(1);
        self.canvas.clear();
        self.pill((0, 0, width, height), OUTLINE);
        self.pill((u, u, width - 2 * u, height - 2 * u), PAPER);
        let header = self.s(HEADER_H);
        self.canvas
            .fill(u, 2 * u, width - 2 * u, header - 2 * u, YELLOW);
        self.canvas.fill(u, header, width - 2 * u, u, OUTLINE);

        // O pato espiando no cabeçalho.
        let face = if self.trash {
            Face::Angry
        } else {
            Face::Curious
        };
        let scale = (self.dpi * 2 / 96).max(1) as usize;
        let origin_x = self.s(8) as usize;
        let mut dst = sprite::Surface {
            width: width as usize,
            height: height as usize,
            origin_x,
            origin_y: (header - 30 * scale as i32).max(0) as usize,
            pixel_scale: scale,
            pixels: self.canvas.pixels(),
        };
        sprite::draw_grid_bgra(
            &sprite::compose_dressed(Pose::Stand, face, self.godfather),
            &mut dst,
            0.0,
        );

        let title = self.scaled((88, 18, WIDTH - 96, 22));
        self.text("Jorge the Duck", title, 16, true, INK, false);
        let paused = self.paused.clone();
        let mood = if self.saving {
            "salvando ajustes..."
        } else if let Some(paused) = &paused {
            paused
        } else if self.trash {
            "modo trash. se vira."
        } else if self.godfather {
            "peça com respeito"
        } else {
            "ouvindo seus bugs"
        };
        let sub = self.scaled((88, 40, WIDTH - 96, 18));
        self.text(mood, sub, 12, false, INK, false);

        for index in 0..self.items.len() {
            let item = self.items[index];
            let r = self.scaled(item.rect);
            let (x, y, iw, ih) = r;
            let hover = self.hover == Some(index);
            let focused = self.focus == Some(index);
            match item.kind {
                Kind::Primary => {
                    self.pill(r, OUTLINE);
                    let fill = if hover { YELLOW } else { ORANGE };
                    self.pill((x + u, y + u, iw - 2 * u, ih - 2 * u), fill);
                    self.text(item.label, r, 14, true, INK, true);
                }
                Kind::Segment { on } => {
                    let fill = if on {
                        YELLOW
                    } else if hover {
                        CREAM
                    } else {
                        TRACK
                    };
                    if on {
                        self.pill((x + u / 2, y, iw - u, ih), OUTLINE);
                        self.pill((x + u / 2 + u, y + u, iw - 3 * u, ih - 2 * u), fill);
                    } else {
                        self.pill((x + u / 2, y, iw - u, ih), fill);
                    }
                    self.text(item.label, r, 12, on, if on { INK } else { SOFT_INK }, true);
                }
                Kind::Switch { on } => {
                    if hover {
                        self.pill(r, CREAM);
                    }
                    let label = (x + self.s(8), y, iw - self.s(52), ih);
                    self.text(item.label, label, 13, false, INK, false);
                    let (sw, sh) = (self.s(32), self.s(16));
                    let (sx, sy) = (x + iw - sw - self.s(8), y + (ih - sh) / 2);
                    self.pill((sx - u, sy - u, sw + 2 * u, sh + 2 * u), OUTLINE);
                    self.pill((sx, sy, sw, sh), if on { ORANGE } else { TRACK });
                    let knob = sh - 2 * u;
                    let kx = if on { sx + sw - knob - u } else { sx + u };
                    self.pill((kx, sy + u, knob, knob), if on { PAPER } else { INK });
                }
                Kind::Plain => {
                    if hover {
                        self.pill(r, CREAM);
                    }
                    self.text(item.label, r, 12, false, SOFT_INK, true);
                }
            }
            if focused {
                // Anel de foco do teclado, por fora do item.
                let t = u.max(2);
                self.canvas.fill(x - t, y - t, iw + 2 * t, t, INK);
                self.canvas.fill(x - t, y + ih, iw + 2 * t, t, INK);
                self.canvas.fill(x - t, y, t, ih, INK);
                self.canvas.fill(x + iw, y, t, ih, INK);
            }
        }

        GdiFlush();
        // O texto do GDI zera o alfa: o miolo do cartão volta a ser opaco.
        let pixels = self.canvas.pixels();
        for y in 2 * u..height - 2 * u {
            let row = (y * width) as usize;
            for p in &mut pixels[row + u as usize..row + (width - u) as usize] {
                *p |= 0xFF00_0000;
            }
        }
        if !self.canvas.present(hwnd, pos) {
            crate::diagnostics::event("panel_present_failed", 0, 0);
        }
    }
}

/// Fecha a pedido do usuário e devolve o foco a quem o tinha.
unsafe fn close(hwnd: HWND, previous: HWND) {
    if !previous.is_null() && GetForegroundWindow() == hwnd {
        SetForegroundWindow(previous);
    }
    DestroyWindow(hwnd);
}

/// Fecha o painel e entrega a escolha à janela do pato.
unsafe fn choose(hwnd: HWND, owner: HWND, previous: HWND, id: usize) {
    close(hwnd, previous);
    PostMessageW(owner, WM_COMMAND, id, 0);
}

pub fn is_open() -> bool {
    !OPEN.get().is_null()
}

/// Mostra no painel aberto o estado confirmado, no desenho e nos botões nativos.
pub unsafe fn refresh(model: &Model) {
    let hwnd = OPEN.get();
    let Some(state) = win::window_state::<Panel>(hwnd) else {
        return;
    };
    let (items, _) = layout(model);
    let buttons: Vec<_> = items.iter().map(|i| (i.name(), i.role())).collect();
    {
        let Ok(mut p) = state.try_borrow_mut() else {
            return;
        };
        p.items = items;
        p.trash = model.trash;
        p.godfather = model.godfather;
        p.paused = model.paused.clone();
        p.saving = model.saving;
        p.draw(hwnd, None);
    }
    for (index, (name, role)) in buttons.iter().enumerate() {
        a11y::update(GetDlgItem(hwnd, index as i32 + 1), name, *role);
    }
}

/// Abre o painel acima e à direita de `at`, sempre dentro da área útil.
pub unsafe fn open(owner: HWND, model: Model, at: POINT, bounds: Bounds) {
    let hinstance = GetModuleHandleW(null());
    let class = w("JorgeTheDuckPanel");
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(panel_proc),
        hInstance: hinstance,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: class.as_ptr(),
        ..std::mem::zeroed()
    };
    // Repetir o registro só falha em silêncio.
    RegisterClassExW(&wc);

    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        w("Configurações do Jorge").as_ptr(),
        WS_POPUP | WS_CLIPCHILDREN,
        at.x,
        at.y,
        1,
        1,
        owner,
        null_mut(),
        hinstance,
        null(),
    );
    if hwnd.is_null() {
        return;
    }
    // The new window already belongs to the destination monitor. Query it,
    // rather than borrowing the DPI of the duck on a different display.
    let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as i32;
    let (items, logical_height) = layout(&model);
    let (width, height) = (WIDTH * dpi / 96, logical_height * dpi / 96);
    let Some(canvas) = Canvas::new(width, height) else {
        DestroyWindow(hwnd);
        return;
    };
    let state = Rc::new(RefCell::new(Panel {
        owner,
        canvas,
        items,
        trash: model.trash,
        godfather: model.godfather,
        paused: model.paused.clone(),
        saving: model.saving,
        hover: None,
        focus: None,
        previous: GetForegroundWindow(),
        dpi,
    }));
    win::set_window_state(hwnd, Rc::clone(&state));
    OPEN.set(hwnd);
    let pos = bounds.clamp_rect(at.x, at.y - height, width, height);
    state.borrow_mut().draw(hwnd, Some(pos));
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    // Criados sem o estado emprestado: a criação manda mensagens ao painel.
    let buttons: Vec<_> = {
        let p = state.borrow();
        p.items
            .iter()
            .map(|i| (i.name(), i.role(), p.scaled(i.rect)))
            .collect()
    };
    for (index, (name, role, rect)) in buttons.iter().enumerate() {
        // Ids a partir de 1: o 0 não é um controle.
        a11y::button(hwnd, index + 1, name, *role, *rect);
    }
    SetFocus(GetDlgItem(hwnd, 1));
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if matches!(
        msg,
        windows_sys::Win32::UI::WindowsAndMessaging::WM_DPICHANGED
            | windows_sys::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE
            | windows_sys::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE
    ) {
        PostMessageW(hwnd, WM_RELAYOUT, 0, 0);
        return 0;
    }
    let Some(state) = win::window_state::<Panel>(hwnd) else {
        return DefWindowProcW(hwnd, msg, wp, lp);
    };
    let point = || {
        (
            (lp & 0xFFFF) as i16 as i32,
            ((lp >> 16) & 0xFFFF) as i16 as i32,
        )
    };
    match msg {
        WM_RELAYOUT => {
            let Some((width, height, dpi)) = state.try_borrow().ok().map(|p| {
                let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96) as i32;
                let logical_height = p
                    .items
                    .iter()
                    .map(|item| item.rect.1 + item.rect.3)
                    .max()
                    .unwrap_or(HEADER_H)
                    + 10;
                (WIDTH * dpi / 96, logical_height * dpi / 96, dpi)
            }) else {
                return 0;
            };
            let mut rc: RECT = std::mem::zeroed();
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rc);
            let bounds = crate::system::bounds_at(POINT {
                x: (rc.left + rc.right) / 2,
                y: (rc.top + rc.bottom) / 2,
            });
            let position = bounds.clamp_rect(rc.left, rc.top, width, height);
            let rectangles = {
                let Ok(mut p) = state.try_borrow_mut() else {
                    return 0;
                };
                if p.canvas.width != width || p.canvas.height != height {
                    let Some(canvas) = Canvas::new(width, height) else {
                        return 0;
                    };
                    p.canvas = canvas;
                }
                p.dpi = dpi;
                p.draw(hwnd, Some(position));
                p.items
                    .iter()
                    .map(|item| p.scaled(item.rect))
                    .collect::<Vec<_>>()
            };
            for (index, &(x, y, w, h)) in rectangles.iter().enumerate() {
                windows_sys::Win32::UI::WindowsAndMessaging::MoveWindow(
                    GetDlgItem(hwnd, index as i32 + 1),
                    x,
                    y,
                    w,
                    h,
                    0,
                );
            }
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = point();
            if let Ok(mut p) = state.try_borrow_mut() {
                let hover = p.at(x, y);
                if hover != p.hover {
                    p.hover = hover;
                    p.draw(hwnd, None);
                }
            }
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut track);
            0
        }
        WM_MOUSELEAVE => {
            if let Ok(mut p) = state.try_borrow_mut() {
                p.hover = None;
                p.draw(hwnd, None);
            }
            0
        }
        WM_LBUTTONUP => {
            let (x, y) = point();
            let picked = state.try_borrow().ok().and_then(|p| p.at(x, y));
            if let Some(index) = picked {
                PostMessageW(hwnd, WM_PICK, index, 0);
            }
            0
        }
        // `BN_CLICKED` de um botão nativo (teclado assistivo, `Invoke`).
        WM_COMMAND if lp != 0 && (wp >> 16) == 0 => {
            // `WM_PICK` ignora um índice que não existe.
            if let Some(index) = item_index(wp, usize::MAX) {
                PostMessageW(hwnd, WM_PICK, index, 0);
            }
            0
        }
        WM_PICK => {
            let picked = state.try_borrow().ok().and_then(|p| {
                p.items
                    .get(wp)
                    .map(|i| (p.owner, p.previous, i.id, i.keeps_open()))
            });
            match picked {
                Some((owner, _, id, true)) => {
                    PostMessageW(owner, WM_COMMAND, id, 0);
                }
                Some((owner, previous, id, false)) => choose(hwnd, owner, previous, id),
                None => {}
            }
            0
        }
        WM_A11Y_FOCUS => {
            if let Ok(mut p) = state.try_borrow_mut() {
                if let Some(index) = item_index(wp, p.items.len()) {
                    p.focus = Some(index);
                    p.draw(hwnd, None);
                }
            }
            0
        }
        WM_A11Y_KEY | WM_KEYDOWN => {
            let key = wp as u16;
            let Some((count, previous, focus)) = state
                .try_borrow()
                .ok()
                .map(|p| (p.items.len(), p.previous, p.focus.unwrap_or(0)))
            else {
                return 0;
            };
            let back = match key {
                VK_ESCAPE => {
                    close(hwnd, previous);
                    return 0;
                }
                VK_RETURN | VK_SPACE => {
                    PostMessageW(hwnd, WM_PICK, focus, 0);
                    return 0;
                }
                VK_TAB => GetKeyState(VK_SHIFT as i32) < 0,
                VK_DOWN | VK_RIGHT => false,
                VK_UP | VK_LEFT => true,
                _ => return 0,
            };
            SetFocus(GetDlgItem(hwnd, step(focus, count, back) as i32 + 1));
            0
        }
        WM_ACTIVATE => {
            if (wp & 0xFFFF) as u32 == WA_INACTIVE {
                PostMessageW(hwnd, WM_CLOSE_IF_INACTIVE, 0, 0);
            }
            0
        }
        // Tecnologias assistivas desativam e reativam o painel antes de clicar:
        // só fecha se ele continuar inativo quando a mensagem for tratada.
        WM_CLOSE_IF_INACTIVE => {
            if GetForegroundWindow() != hwnd {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_NCDESTROY => {
            // Outro painel pode já ter aberto no lugar deste.
            if OPEN.get() == hwnd {
                OPEN.set(null_mut());
            }
            let _ = win::take_window_state::<Panel>(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Model {
        Model {
            talk: 1,
            debug: (15, "Cancelar Debug"),
            monitor: 40,
            pause: (50, "Encerrar pausa"),
            pauses: [(51, "a"), (52, "b"), (53, "c")],
            paused: None,
            sizes: [
                (2, "Pequeno", false),
                (3, "Médio", true),
                (4, "Grande", false),
            ],
            modes: [
                (12, "Estátua", true),
                (13, "Passeador", false),
                (14, "Explorador", false),
            ],
            switches: [
                "Modo Trash",
                "Palavrões",
                "Modo Padrinho",
                "Sempre no topo",
                "Som",
                "Mostrar Jorge",
                crate::hotkey::LABEL,
                "Iniciar com o Windows",
            ]
            .into_iter()
            .enumerate()
            .map(|(i, label)| (20 + i, label, i % 2 == 0))
            .collect(),
            reset: 10,
            quit: 11,
            trash: false,
            godfather: false,
            saving: false,
        }
    }

    fn contrast(a: u32, b: u32) -> f32 {
        let lum = |c: u32| {
            let channel = |shift: u32| {
                let v = ((c >> shift) & 0xFF) as f32 / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn text_and_controls_have_enough_contrast() {
        // WCAG: 4,5:1 para texto, 3:1 para o que delimita um controle.
        for bg in [PAPER, CREAM, TRACK, YELLOW] {
            assert!(contrast(INK, bg) >= 4.5, "tinta em {bg:08X}");
            assert!(contrast(OUTLINE, bg) >= 3.0, "contorno em {bg:08X}");
        }
        for bg in [PAPER, CREAM, TRACK] {
            assert!(contrast(SOFT_INK, bg) >= 4.5, "tinta suave em {bg:08X}");
        }
        assert!(contrast(INK, ORANGE) >= 4.5);
    }

    /// Desenha o painel em 100%, 125%, 150% e 200%, confere se cada rótulo cabe
    /// e grava `target/panel_dpi.bmp` para conferência visual.
    #[test]
    fn labels_fit_at_every_scale() {
        use windows_sys::Win32::Foundation::SIZE;
        use windows_sys::Win32::Graphics::Gdi::GetTextExtentPoint32W;
        let mut sheets = Vec::new();
        for dpi in [96, 120, 144, 192] {
            let (items, height) = layout(&sample());
            let canvas = unsafe { Canvas::new(WIDTH * dpi / 96, height * dpi / 96) }.unwrap();
            let mut panel = Panel {
                owner: null_mut(),
                canvas,
                items,
                trash: false,
                godfather: false,
                paused: None,
                saving: false,
                hover: None,
                focus: Some(2),
                previous: null_mut(),
                dpi,
            };
            for item in panel.items.clone() {
                let (_, _, width, _) = panel.scaled(item.rect);
                let (size, room) = match item.kind {
                    Kind::Primary => (14, width),
                    Kind::Switch { .. } => (13, width - panel.s(52)),
                    _ => (12, width),
                };
                let text = w(item.label);
                let mut extent = SIZE { cx: 0, cy: 0 };
                unsafe {
                    let font = ui_font(panel.s(size), FW_BOLD);
                    let old = SelectObject(panel.canvas.dc, font);
                    GetTextExtentPoint32W(
                        panel.canvas.dc,
                        text.as_ptr(),
                        text.len() as i32 - 1,
                        &mut extent,
                    );
                    SelectObject(panel.canvas.dc, old);
                    DeleteObject(font);
                }
                assert!(
                    extent.cx <= room,
                    "{} não cabe a {dpi} DPI: {} > {room}",
                    item.label,
                    extent.cx
                );
            }
            unsafe { panel.draw(null_mut(), None) };
            let (cw, ch) = (panel.canvas.width as usize, panel.canvas.height as usize);
            sheets.push((cw, ch, panel.canvas.pixels().to_vec()));
        }
        let gap = 16;
        let total_w: usize = sheets.iter().map(|s| s.0 + gap).sum();
        let total_h = sheets.iter().map(|s| s.1).max().unwrap();
        let mut rgba = vec![90u8; total_w * total_h * 4];
        let mut left = 0;
        for (cw, ch, pixels) in sheets {
            for y in 0..ch {
                for x in 0..cw {
                    let p = pixels[y * cw + x];
                    if p >> 24 == 255 {
                        let at = (y * total_w + left + x) * 4;
                        rgba[at..at + 3].copy_from_slice(&[
                            (p >> 16) as u8,
                            (p >> 8) as u8,
                            p as u8,
                        ]);
                    }
                }
            }
            left += cw + gap;
        }
        std::fs::create_dir_all("target").unwrap();
        let path = std::path::Path::new("target/panel_dpi.bmp");
        crate::sprite::write_bmp_24(path, total_w, total_h, &rgba);
    }

    #[test]
    fn button_ids_outside_the_panel_are_ignored() {
        assert_eq!(item_index(1, 3), Some(0));
        assert_eq!(item_index(3, 3), Some(2));
        for id in [0, 4, usize::MAX] {
            assert_eq!(item_index(id, 3), None, "{id}");
        }
    }

    #[test]
    fn settings_keep_the_panel_open_and_actions_close_it() {
        let (items, _) = layout(&sample());
        let closing: Vec<_> = items
            .iter()
            .filter(|i| !i.keeps_open())
            .map(|i| i.label)
            .collect();
        assert_eq!(
            closing,
            [
                "Falar comigo",
                "Cancelar Debug",
                "Monitor",
                "Voltar ao canto",
                "Encerrar pausa",
                "Sair"
            ]
        );
    }

    #[test]
    fn focus_order_wraps_both_ways() {
        assert_eq!(step(0, 15, false), 1);
        assert_eq!(step(14, 15, false), 0);
        assert_eq!(step(0, 15, true), 14);
    }

    #[test]
    fn every_item_has_a_unique_name_and_a_role_with_state() {
        let model = Model {
            talk: 1,
            debug: (15, "Modo Debug"),
            monitor: 40,
            pause: (50, "Encerrar pausa"),
            pauses: [(51, "a"), (52, "b"), (53, "c")],
            paused: None,
            sizes: [
                (2, "Pequeno", false),
                (3, "Médio", true),
                (4, "Grande", false),
            ],
            modes: [
                (12, "Estátua", true),
                (13, "Passeador", false),
                (14, "Explorador", false),
            ],
            switches: vec![(5, "Som", true)],
            reset: 10,
            quit: 11,
            trash: false,
            godfather: false,
            saving: false,
        };
        let (items, _) = layout(&model);
        let names: std::collections::HashSet<_> = items.iter().map(Item::name).collect();
        assert_eq!(names.len(), items.len());
        let role = |name: &str| items.iter().find(|i| i.name() == name).unwrap().role();
        assert_eq!(role("Tamanho: Médio"), Role::Radio(true));
        assert_eq!(role("Comportamento: Passeador"), Role::Radio(false));
        assert_eq!(role("Som"), Role::Check(true));
        assert_eq!(role("Modo Debug"), Role::Button);
    }

    #[test]
    fn items_fit_inside_the_panel_without_overlapping() {
        let model = Model {
            talk: 1,
            debug: (15, "Modo Debug"),
            monitor: 40,
            pause: (50, "Encerrar pausa"),
            pauses: [(51, "a"), (52, "b"), (53, "c")],
            paused: None,
            sizes: [
                (2, "Pequeno", false),
                (3, "Médio", true),
                (4, "Grande", false),
            ],
            modes: [(12, "a", true), (13, "b", false), (14, "c", false)],
            switches: (5..10).map(|id| (id, "x", false)).collect(),
            reset: 10,
            quit: 11,
            trash: false,
            godfather: false,
            saving: false,
        };
        let (items, height) = layout(&model);
        assert_eq!(items.len(), 17);
        for (i, a) in items.iter().enumerate() {
            let (x, y, w, h) = a.rect;
            assert!(
                x >= 0 && y >= HEADER_H && x + w <= WIDTH && y + h <= height,
                "{}",
                a.label
            );
            for b in &items[i + 1..] {
                let (bx, by, bw, bh) = b.rect;
                let apart = x + w <= bx || bx + bw <= x || y + h <= by || by + bh <= y;
                assert!(apart, "{} x {}", a.label, b.label);
            }
        }
    }
}
