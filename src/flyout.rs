//! Painel do pato (clique direito / bandeja), desenhado à mão no estilo do balão.
//! Fecha ao perder o foco ou com Esc; setas e Enter também funcionam.
//! A escolha volta para a janela do pato como `WM_COMMAND`.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::rc::Rc;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    DeleteObject, DrawTextW, GdiFlush, SelectObject, SetBkMode, SetTextColor, DT_CENTER,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_BOLD, FW_SEMIBOLD, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
    VK_SPACE, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, LoadCursorW, PostMessageW, RegisterClassExW,
    SetForegroundWindow, ShowWindow, IDC_ARROW, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE,
    WM_COMMAND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCDESTROY, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::gfx::Canvas;
use crate::sprite::{self, Face, Pose};
use crate::system::Bounds;
use crate::win::{self, ui_font, w};

const WM_MOUSELEAVE: u32 = 0x02A3;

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
const SOFT_INK: u32 = 0xFF8A_6A4F;

/// Um botão ou interruptor, em pixels a 96 DPI.
#[derive(Debug, Clone, Copy)]
pub struct Item {
    pub id: usize,
    pub label: &'static str,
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
    /// (id, rótulo, escolhido) de Pequeno, Médio e Grande.
    pub sizes: [(usize, &'static str, bool); 3],
    /// (id, rótulo, escolhido) do comportamento.
    pub modes: [(usize, &'static str, bool); 3],
    /// (id, rótulo, ligado).
    pub switches: Vec<(usize, &'static str, bool)>,
    pub reset: usize,
    pub quit: usize,
    pub trash: bool,
}

/// Posição de cada item e a altura total do painel.
pub fn layout(m: &Model) -> (Vec<Item>, i32) {
    let mut items = Vec::new();
    let (left, inner) = (12, WIDTH - 24);
    let mut y = HEADER_H + 10;
    items.push(Item {
        id: m.talk,
        label: "Falar comigo",
        kind: Kind::Primary,
        rect: (left, y, inner, 32),
    });
    y += 38;
    items.push(Item {
        id: m.debug.0,
        label: m.debug.1,
        kind: Kind::Segment { on: false },
        rect: (left, y, inner, 26),
    });
    y += 34;
    let seg = inner / 3;
    for row in [m.sizes, m.modes] {
        for (i, (id, label, on)) in row.into_iter().enumerate() {
            items.push(Item {
                id,
                label,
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
            kind: Kind::Switch { on },
            rect: (left, y, inner, ROW_H),
        });
        y += ROW_H;
    }
    y += 8;
    for (i, (id, label)) in [(m.reset, "Voltar ao canto"), (m.quit, "Sair")]
        .into_iter()
        .enumerate()
    {
        items.push(Item {
            id,
            label,
            kind: Kind::Plain,
            rect: (left + i as i32 * (inner / 2), y, inner / 2, ROW_H),
        });
    }
    (items, y + ROW_H + 10)
}

struct Panel {
    owner: HWND,
    canvas: Canvas,
    items: Vec<Item>,
    trash: bool,
    hover: Option<usize>,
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
        sprite::draw_grid_bgra(&sprite::compose(Pose::Stand, face), &mut dst, 0.0);

        let title = self.scaled((88, 18, WIDTH - 96, 22));
        self.text("Jorge the Duck", title, 16, true, INK, false);
        let mood = if self.trash {
            "modo trash. se vira."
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
                    self.pill((x + u / 2, y, iw - u, ih), fill);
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
                    self.pill((sx, sy, sw, sh), if on { ORANGE } else { TRACK });
                    let knob = sh - 2 * u;
                    let kx = if on { sx + sw - knob - u } else { sx + u };
                    self.pill((kx, sy + u, knob, knob), PAPER);
                }
                Kind::Plain => {
                    if hover {
                        self.pill(r, CREAM);
                    }
                    self.text(item.label, r, 12, false, SOFT_INK, true);
                }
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
        self.canvas.present(hwnd, pos);
    }
}

/// Fecha o painel e entrega a escolha à janela do pato.
unsafe fn choose(hwnd: HWND, owner: HWND, id: usize) {
    DestroyWindow(hwnd);
    PostMessageW(owner, WM_COMMAND, id, 0);
}

/// Abre o painel acima e à direita de `at`, sempre dentro da área útil.
pub unsafe fn open(owner: HWND, model: Model, at: POINT, bounds: Bounds, dpi: u32) {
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

    let dpi = dpi.max(96) as i32;
    let (items, height) = layout(&model);
    let (width, height) = (WIDTH * dpi / 96, height * dpi / 96);
    let Some(canvas) = Canvas::new(width, height) else {
        return;
    };
    let hwnd = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        class.as_ptr(),
        w("Configurações do Jorge").as_ptr(),
        WS_POPUP,
        0,
        0,
        width,
        height,
        owner,
        null_mut(),
        hinstance,
        null(),
    );
    if hwnd.is_null() {
        return;
    }
    let state = Rc::new(RefCell::new(Panel {
        owner,
        canvas,
        items,
        trash: model.trash,
        hover: None,
        dpi,
    }));
    win::set_window_state(hwnd, Rc::clone(&state));
    let pos = bounds.clamp_rect(at.x, at.y - height, width, height);
    state.borrow_mut().draw(hwnd, Some(pos));
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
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
            let picked = state
                .try_borrow()
                .ok()
                .and_then(|p| p.at(x, y).map(|i| (p.owner, p.items[i].id)));
            if let Some((owner, id)) = picked {
                choose(hwnd, owner, id);
            }
            0
        }
        WM_KEYDOWN => {
            let key = wp as u16;
            if key == VK_ESCAPE {
                DestroyWindow(hwnd);
                return 0;
            }
            let mut picked = None;
            if let Ok(mut p) = state.try_borrow_mut() {
                let count = p.items.len();
                match key {
                    VK_DOWN | VK_RIGHT => {
                        p.hover = Some(p.hover.map_or(0, |i| (i + 1) % count));
                        p.draw(hwnd, None);
                    }
                    VK_UP | VK_LEFT => {
                        p.hover = Some(p.hover.map_or(count - 1, |i| (i + count - 1) % count));
                        p.draw(hwnd, None);
                    }
                    VK_RETURN | VK_SPACE => {
                        picked = p.hover.map(|i| (p.owner, p.items[i].id));
                    }
                    _ => {}
                }
            }
            if let Some((owner, id)) = picked {
                choose(hwnd, owner, id);
            }
            0
        }
        WM_ACTIVATE => {
            if (wp & 0xFFFF) as u32 == WA_INACTIVE {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_NCDESTROY => {
            let _ = win::take_window_state::<Panel>(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_fit_inside_the_panel_without_overlapping() {
        let model = Model {
            talk: 1,
            debug: (15, "Modo Debug"),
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
        };
        let (items, height) = layout(&model);
        assert_eq!(items.len(), 15);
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
