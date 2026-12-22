//! Native Win32 orchestrator combining:
//! - !StayAlone window hygiene (`WS_EX_NOACTIVATE`, `MA_NOACTIVATE`, `GWLP_USERDATA` + `WM_NCDESTROY`)
//! - Persistent `Canvas` DIB (zero per-frame DIB allocations)
//! - Separate owned non-activating `Bubble` window clamped to monitor work area
//! - `TaskbarCreated` tray recovery + safe `WM_SETTINGCHANGE` work-area re-clamp
//! - Atomic commit-first config persistence (position saved only after drag/throw settles)
//! - 3-layer separation: `InputState` (gestures + velocity) -> `DuckPhysics` (motion + springs) -> `DuckState` (expression + frame)

use std::cell::RefCell;
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::time::Instant;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetMessageW,
    GetWindowRect, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SetTimer, SetWindowPos, ShowWindow, TranslateMessage, CS_HREDRAW,
    CS_VREDRAW, HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, MA_NOACTIVATE, MSG, SPI_SETWORKAREA,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNOACTIVATE, WM_CAPTURECHANGED, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE,
    WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCDESTROY,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

use crate::audio;
use crate::bubble::{
    Bubble, DEBUG_ACTION_BACK, DEBUG_ACTION_CANCEL, DEBUG_ACTION_NEXT, WM_BUBBLE_CLICK,
    WM_DEBUG_ACTION,
};
use crate::config::{self, Behavior, Config, Size};
use crate::debug_mode::{DebugExpression, DebugSession};
use crate::dialogue::DialogueState;
use crate::duck::{DuckMood, DuckState};
use crate::flyout;
use crate::gfx::Canvas;
use crate::input::{InputState, MoveAction, PointerMode, ReleaseAction, BASE_DRAG_THRESHOLD_PX};
use crate::instance::{self, Instance};
use crate::menu;
use crate::physics::{DuckPhysics, StepCtx};
use crate::roam::{self, Roam};
use crate::sprite::{self, Face, Pose, SPRITE_H, SPRITE_W};
use crate::system;
use crate::tray::{Tray, WM_TRAY};
use crate::win::{self, setting_change_action, w, SettingChange};

/// Enter ou espaço no ícone da bandeja (não vem no `windows-sys`).
const NIN_KEYSELECT: u32 = 0x0401;
const TIMER_ACTIVE_ID: usize = 1;
const TIMER_ACTIVE_MS: u32 = 16; // ~60 fps ONLY while physics or bubble is active.
const TIMER_IDLE_ID: usize = 2;
/// Olha de tempos em tempos se há algo em tela cheia.
const TIMER_FULLSCREEN_ID: usize = 3;
/// Passinhos e manias do pato.
const TIMER_ROAM_ID: usize = 4;

/// Transparent logical padding around the 36x32 duck so squash/stretch,
/// elastic bounce overshoot, and strong throw leans never clip the window edge.
const PAD_LOG_X: usize = 12;
const PAD_LOG_Y: usize = 10;
const CANVAS_LOG_W: usize = SPRITE_W + PAD_LOG_X * 2;
const CANVAS_LOG_H: usize = SPRITE_H + PAD_LOG_Y * 2;

/// Linha do sprite onde a sombra termina: é o que encosta na barra.
const SOLE_LOG_Y: usize = 31;
/// Do canto da janela até a beirada visível do pato: é isso que pode sair da
/// tela para ele encostar de verdade nas bordas.
const EDGE_LOG_X: usize = PAD_LOG_X + 4;
const EDGE_LOG_Y: usize = PAD_LOG_Y + 4;

const IDM_TALK: usize = 1001;
const IDM_TRASH: usize = 1002;
const IDM_TOPMOST: usize = 1003;
const IDM_SOUND: usize = 1004;
const IDM_VISIBLE: usize = 1005;
const IDM_STARTUP: usize = 1006;
const IDM_RESET_POS: usize = 1007;
const IDM_QUIT: usize = 1008;
const IDM_SIZE_SMALL: usize = 1009;
const IDM_SIZE_MEDIUM: usize = 1010;
const IDM_SIZE_LARGE: usize = 1011;
const IDM_STATUE: usize = 1012;
const IDM_WALKER: usize = 1013;
const IDM_EXPLORER: usize = 1014;
const IDM_DEBUG_START: usize = 1015;
const IDM_DEBUG_NEXT: usize = 1016;
const IDM_DEBUG_BACK: usize = 1017;
const IDM_DEBUG_CANCEL: usize = 1018;
const IDM_SWEAR: usize = 1019;

/// Exact integer nearest-neighbor pixel scale for a DPI value (zero fractional blur).
fn pixel_scale_for_dpi(dpi: u32, size: Size) -> usize {
    let f = dpi.max(96) as f32 / 96.0;
    (size.base_scale() as f32 * f).round().max(2.0) as usize
}

fn window_size_for_scale(pixel_scale: usize) -> (i32, i32) {
    (
        (CANVAS_LOG_W * pixel_scale) as i32,
        (CANVAS_LOG_H * pixel_scale) as i32,
    )
}

struct AppState {
    config: Config,
    duck: DuckState,
    physics: DuckPhysics,
    input: InputState,
    dialogue: DialogueState,
    debug_session: DebugSession,
    bubble: Bubble,
    tray: Tray,
    canvas: Option<Canvas>,
    pixel_scale: usize,
    last_render: Option<(Pose, Face, i32, i32)>,
    active_timer_running: bool,
    last_active_tick: Instant,
    last_idle_tick: Instant,
    last_drag_tick: Instant,
    press_started: Option<Instant>,
    last_cursor: POINT,
    msg_taskbar_created: u32,
    hidden_for_fullscreen: bool,
    roam: Roam,
    last_roam_tick: Instant,
    /// Cursor no último passo, para saber se o usuário está digitando.
    /// O próximo pouso é onde o usuário deixou o pato (salva o lugar).
    save_on_settle: bool,
    /// Foi jogado longe: depois de cair, volta andando.
    return_after_fall: bool,
    /// O botão direito foi apertado no ícone da bandeja (e não uma tecla).
    tray_right_click: bool,
}

impl AppState {
    unsafe fn ensure_canvas(&mut self, dpi: u32) {
        let scale = pixel_scale_for_dpi(dpi, self.config.size);
        let (w, h) = window_size_for_scale(scale);
        let needs_new = match &self.canvas {
            Some(c) => c.width != w || c.height != h,
            None => true,
        };
        if needs_new {
            self.canvas = Canvas::new(w, h);
            self.pixel_scale = scale;
            self.last_render = None;
        }
    }

    unsafe fn render_duck(&mut self, hwnd: HWND, force: bool) {
        let dpi = GetDpiForWindow(hwnd).max(96);
        self.ensure_canvas(dpi);

        let (pose, mut face) = self.duck.current_look(self.config.trash_mode);
        if self.debug_session.is_active()
            && !self.duck.holding
            && self.duck.mood != DuckMood::Dragging
            && self.duck.mood != DuckMood::Squeezed
        {
            face = match self.debug_session.expression_hint() {
                DebugExpression::Curious => Face::Curious,
                DebugExpression::Attentive => {
                    if self.duck.blinking {
                        Face::Blink
                    } else {
                        Face::Curious
                    }
                }
                DebugExpression::Confused => Face::Annoyed,
                DebugExpression::Satisfied => Face::Normal,
                DebugExpression::None => face,
            };
        }
        let lean = self.physics.lean;
        let rows = self.duck.squash_rows();
        let key = (pose, face, (lean * 4.0).round() as i32, rows);
        if !force && self.last_render == Some(key) {
            return;
        }

        let scale = self.pixel_scale;
        if let Some(canvas) = &mut self.canvas {
            canvas.clear();
            let width = canvas.width as usize;
            let height = canvas.height as usize;
            let mut dst = sprite::Surface {
                pixels: canvas.pixels(),
                width,
                height,
                origin_x: PAD_LOG_X * scale,
                origin_y: PAD_LOG_Y * scale,
                pixel_scale: scale,
            };
            let grid = sprite::squash(&sprite::compose(pose, face), rows);
            sprite::draw_grid_bgra(&grid, &mut dst, lean);
            canvas.present(hwnd, None);
            self.last_render = Some(key);
        }
    }

    unsafe fn show_bubble(&mut self, hwnd: HWND, text: &str) {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetWindowRect(hwnd, &mut rc);
        let anchor_x = (rc.left + rc.right) / 2;
        let anchor_y = rc.top + (PAD_LOG_Y * self.pixel_scale) as i32;
        let bounds = system::bounds_at(POINT {
            x: anchor_x,
            y: anchor_y,
        });
        let dpi = GetDpiForWindow(hwnd).max(96);
        let secs = self.bubble.show(text, (anchor_x, anchor_y), bounds, dpi);
        // Frases longas ficam mais tempo na tela.
        self.dialogue.hold_for(secs);
    }

    unsafe fn show_debug_bubble(&mut self, hwnd: HWND) {
        let trash = self.config.trash_mode;
        let (Some(body), Some(accessible)) = (
            self.debug_session.text(trash),
            self.debug_session.accessible_text(trash),
        ) else {
            self.bubble.hide();
            return;
        };
        let progress = self.debug_session.progress_label();
        let can_back = self.debug_session.can_go_back();
        let next_lbl = self.debug_session.next_button_label();

        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetWindowRect(hwnd, &mut rc);
        let anchor_x = (rc.left + rc.right) / 2;
        let anchor_y = rc.top + (PAD_LOG_Y * self.pixel_scale) as i32;
        let bounds = system::bounds_at(POINT {
            x: anchor_x,
            y: anchor_y,
        });
        let dpi = GetDpiForWindow(hwnd).max(96);
        self.bubble.show_debug(
            body,
            &accessible,
            progress,
            can_back,
            next_lbl,
            (anchor_x, anchor_y),
            bounds,
            dpi,
        );
    }

    unsafe fn set_active_timer(&mut self, hwnd: HWND, running: bool) {
        if running && !self.active_timer_running {
            self.last_active_tick = Instant::now();
            SetTimer(hwnd, TIMER_ACTIVE_ID, TIMER_ACTIVE_MS, None);
            self.active_timer_running = true;
        } else if !running && self.active_timer_running {
            KillTimer(hwnd, TIMER_ACTIVE_ID);
            self.active_timer_running = false;
        }
    }

    /// Deixa o pato cair até a barra de tarefas (abrir, mostrar, reposicionar).
    unsafe fn drop_to_floor(&mut self, hwnd: HWND) {
        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rc);
        self.physics.set_position(rc.left as f32, rc.top as f32);
        self.physics.release(0.0, 0.0);
        self.duck.start_fall();
        self.render_duck(hwnd, false);
        self.set_active_timer(hwnd, true);
    }

    /// Sai da frente de tela cheia e volta quando ela fecha.
    unsafe fn follow_fullscreen(&mut self, hwnd: HWND) {
        let hide = system::fullscreen_app_running();
        if hide == self.hidden_for_fullscreen {
            return;
        }
        self.hidden_for_fullscreen = hide;
        if !self.config.visible {
            return;
        }
        if hide {
            self.cancel_interaction();
            self.bubble.hide();
            self.dialogue.clear();
            ShowWindow(hwnd, SW_HIDE);
        } else {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            self.drop_to_floor(hwnd);
        }
    }

    /// Um passo do que o pato faz sozinho. Devolve em quantos ms olhar de novo.
    unsafe fn roam_step(&mut self, hwnd: HWND) -> u32 {
        let now = Instant::now();
        let dt = now.duration_since(self.last_roam_tick).as_secs_f32();
        self.last_roam_tick = now;

        let busy = !self.config.visible
            || self.hidden_for_fullscreen
            || self.input.mode() != PointerMode::Idle
            || self.physics.airborne
            || self.bubble.is_visible()
            || self.duck.mood != DuckMood::Idle
            || !FindWindowW(w("JorgeTheDuckPanel").as_ptr(), null()).is_null();
        if busy {
            return 250;
        }

        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rc);
        // Só o corpo: a janela tem uma margem transparente em volta.
        let cursor = system::cursor();
        let side = (EDGE_LOG_X * self.pixel_scale) as i32;
        let top = (EDGE_LOG_Y * self.pixel_scale) as i32;
        let held = roam::cursor_on_duck(
            (cursor.x, cursor.y),
            (rc.left + side, rc.top + top, rc.right - side, rc.bottom),
        );

        let bounds = system::bounds_at(POINT {
            x: (rc.left + rc.right) / 2,
            y: (rc.top + rc.bottom) / 2,
        });
        let edge = (EDGE_LOG_X * self.pixel_scale) as i32;
        let min_x = (bounds.left - edge) as f32;
        let max_x = (bounds.right - (rc.right - rc.left) + edge) as f32;
        // Guarda a fração de pixel; ressincroniza se a janela foi movida por fora.
        let from = if (self.physics.x - rc.left as f32).abs() < 1.0 {
            self.physics.x
        } else {
            rc.left as f32
        };
        let x = self.roam.tick(
            dt,
            from,
            min_x,
            max_x,
            self.config.behavior,
            self.pixel_scale as f32 / 4.0,
            !held,
        );
        self.physics.set_position(x, rc.top as f32);
        if x.round() as i32 != rc.left {
            SetWindowPos(
                hwnd,
                null_mut(),
                x.round() as i32,
                rc.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        self.duck.idle_act = self.roam.look();
        self.render_duck(hwnd, false);
        if self.roam.walking() {
            33
        } else {
            250
        }
    }

    /// Algo tirou o pato da mão do usuário (esconder, tela cheia, captura
    /// perdida): o gesto termina aqui, sem tap, aperto nem arremesso.
    unsafe fn cancel_interaction(&mut self) {
        if self.input.mode() == PointerMode::Idle {
            return;
        }
        if self.input.mode() == PointerMode::Dragging {
            self.save_on_settle = true;
        }
        self.input.cancel();
        self.press_started = None;
        self.duck.cancel_press();
        ReleaseCapture();
    }

    /// Monitores ou barra de tarefas mudaram: volta para dentro e assenta, sem
    /// trocar o lugar salvo (o monitor pode voltar).
    unsafe fn resettle(&mut self, hwnd: HWND) {
        if self.input.mode() != PointerMode::Idle {
            return;
        }
        self.clamp_into_work_area(hwnd);
        self.save_on_settle = false;
        if self.config.visible {
            self.drop_to_floor(hwnd);
        }
    }

    unsafe fn clamp_into_work_area(&mut self, hwnd: HWND) {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetWindowRect(hwnd, &mut rc);
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        let virt = system::virtual_bounds();
        let (cx, cy) = system::clamp_to_virtual(rc.left, rc.top, w, h, virt);
        self.physics.set_position(cx as f32, cy as f32);
        if cx != rc.left || cy != rc.top {
            SetWindowPos(hwnd, null_mut(), cx, cy, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

pub fn run() {
    unsafe {
        let _instance = match instance::acquire(instance::INSTANCE_NAME) {
            Instance::Only(lock) => lock,
            Instance::AlreadyRunning => return,
            Instance::Failed(code) => {
                let text = format!("Não foi possível iniciar o Jorge (código {code}).");
                win::warn_user(null_mut(), &text);
                return;
            }
        };

        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        if let Err(err) = config::migrate_startup().and_then(|()| config::repair_startup()) {
            win::warn_user(null_mut(), &err);
        }

        let (cfg, config_warning) = Config::load();
        let initial_visible = cfg.visible;
        let initial_topmost = cfg.always_on_top;

        let hinstance = GetModuleHandleW(null());
        let class_name = w("JorgeTheDuckWindow");

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let dpi = GetDpiForSystem().max(96);
        let pixel_scale = pixel_scale_for_dpi(dpi, cfg.size);
        let (win_w, win_h) = window_size_for_scale(pixel_scale);
        let virt = system::virtual_bounds();
        let work = system::bounds_at(POINT { x: 0, y: 0 });

        let (x, y) = match (cfg.x, cfg.y) {
            (Some(sx), Some(sy)) => system::clamp_to_virtual(sx, sy, win_w, win_h, virt),
            _ => work.default_duck_pos(win_w, win_h, 12),
        };

        let mut ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if initial_topmost {
            ex_style |= WS_EX_TOPMOST;
        }
        let mut style = WS_POPUP;
        if initial_visible {
            style |= WS_VISIBLE;
        }

        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            w("Jorge the Duck").as_ptr(),
            style,
            x,
            y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }

        let bubble = Bubble::new(hwnd, hinstance, initial_topmost);
        let tray = Tray::new(hwnd);
        tray.show("Jorge the Duck");
        let msg_taskbar_created = RegisterWindowMessageW(w("TaskbarCreated").as_ptr());

        let now = Instant::now();
        let state = Rc::new(RefCell::new(AppState {
            config: cfg,
            duck: DuckState::default(),
            physics: DuckPhysics::new(x as f32, y as f32),
            input: InputState::default(),
            dialogue: DialogueState::default(),
            debug_session: DebugSession::default(),
            bubble,
            tray,
            canvas: None,
            pixel_scale,
            last_render: None,
            active_timer_running: false,
            last_active_tick: now,
            last_idle_tick: now,
            last_drag_tick: now,
            press_started: None,
            last_cursor: POINT { x: 0, y: 0 },
            msg_taskbar_created,
            hidden_for_fullscreen: false,
            roam: Roam::new(x as f32, std::process::id()),
            last_roam_tick: now,
            save_on_settle: true,
            return_after_fall: false,
            tray_right_click: false,
        }));

        {
            let mut st = state.borrow_mut();
            let swearing = st.config.swearing;
            st.dialogue.swearing = swearing;
            st.debug_session.swearing = swearing;
        }
        win::set_window_state(hwnd, Rc::clone(&state));
        SetTimer(hwnd, TIMER_FULLSCREEN_ID, 1000, None);
        SetTimer(hwnd, TIMER_ROAM_ID, 250, None);
        state.borrow_mut().render_duck(hwnd, true);
        if initial_visible {
            state.borrow_mut().drop_to_floor(hwnd);
            SetTimer(hwnd, TIMER_IDLE_ID, 1600, None);
        }

        if let Some(warning) = config_warning {
            win::warn_user(hwnd, &warning);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn panel_model(config: &Config, debug_active: bool) -> flyout::Model {
    let size = |id, size: Size, label| (id, label, config.size == size);
    let debug = if debug_active {
        (IDM_DEBUG_CANCEL, "Cancelar Debug")
    } else {
        (IDM_DEBUG_START, "Modo Debug")
    };
    flyout::Model {
        talk: IDM_TALK,
        debug,
        sizes: [
            size(IDM_SIZE_SMALL, Size::Small, "Pequeno"),
            size(IDM_SIZE_MEDIUM, Size::Medium, "Médio"),
            size(IDM_SIZE_LARGE, Size::Large, "Grande"),
        ],
        modes: [
            (IDM_STATUE, "Estátua", config.behavior == Behavior::Statue),
            (IDM_WALKER, "Passeador", config.behavior == Behavior::Walker),
            (
                IDM_EXPLORER,
                "Explorador",
                config.behavior == Behavior::Explorer,
            ),
        ],
        switches: vec![
            (IDM_TRASH, "Modo Trash", config.trash_mode),
            (IDM_SWEAR, "Palavrões", config.swearing),
            (IDM_TOPMOST, "Sempre no topo", config.always_on_top),
            (IDM_SOUND, "Som", config.sound_enabled),
            (IDM_VISIBLE, "Mostrar Jorge", config.visible),
            (
                IDM_STARTUP,
                "Iniciar com o Windows",
                config::is_startup_enabled(),
            ),
        ],
        reset: IDM_RESET_POS,
        quit: IDM_QUIT,
        trash: config.trash_mode,
    }
}

/// Abre os controles: o painel desenhado, ou o menu nativo quando pedido pelo
/// teclado ou quando há leitor de tela.
unsafe fn show_controls(hwnd: HWND, state_rc: &Rc<RefCell<AppState>>, keyboard: bool) {
    let (model, debug) = {
        let Ok(st) = state_rc.try_borrow() else {
            return;
        };
        let session = &st.debug_session;
        let debug = session
            .accessible_text(st.config.trash_mode)
            .map(|question| menu::Debug {
                question,
                next: IDM_DEBUG_NEXT,
                back: session.can_go_back().then_some(IDM_DEBUG_BACK),
            });
        (panel_model(&st.config, session.is_active()), debug)
    };
    let at = system::cursor();
    if keyboard || menu::screen_reader_running() {
        if let Some(id) = menu::show(hwnd, &model, debug.as_ref(), at) {
            handle_command(hwnd, state_rc, id);
        }
    } else {
        flyout::open(
            hwnd,
            model,
            at,
            system::bounds_at(at),
            GetDpiForWindow(hwnd),
        );
    }
}

/// O comando de um `WM_COMMAND` recebido pela janela. Qualquer programa do
/// usuário pode mandar mensagens: só passa exatamente o que o painel envia.
fn command_id(wparam: usize, lparam: isize) -> Option<usize> {
    (lparam == 0 && (IDM_TALK..=IDM_SWEAR).contains(&wparam)).then_some(wparam)
}

unsafe fn handle_command(hwnd: HWND, state_rc: &Rc<RefCell<AppState>>, id: usize) {
    match id {
        IDM_TALK => {
            let mut st = state_rc.borrow_mut();
            if !st.config.visible {
                if let Err(err) = st.config.commit(|c| c.visible = true) {
                    drop(st);
                    win::warn_user(hwnd, &err);
                    return;
                }
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                SetTimer(hwnd, TIMER_IDLE_ID, 1200, None);
            }
            if st.debug_session.is_active() {
                st.roam.interrupt();
                st.render_duck(hwnd, false);
                st.show_debug_bubble(hwnd);
                return;
            }
            let trash = st.config.trash_mode;
            st.duck.note_talk(trash);
            st.roam.interrupt();
            let tier = st.duck.irritation_tier();
            let line = st.dialogue.next_talk(trash, tier);
            // Pulinho ao falar.
            let k = st.pixel_scale as f32;
            st.physics.hop(k);
            st.duck.start_fall();
            st.render_duck(hwnd, false);
            st.show_bubble(hwnd, line);
            st.set_active_timer(hwnd, true);
        }
        IDM_DEBUG_START => {
            let mut st = state_rc.borrow_mut();
            if !st.config.visible {
                if let Err(err) = st.config.commit(|c| c.visible = true) {
                    drop(st);
                    win::warn_user(hwnd, &err);
                    return;
                }
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                SetTimer(hwnd, TIMER_IDLE_ID, 1200, None);
            }
            st.dialogue.clear();
            st.roam.interrupt();
            st.debug_session.start();
            st.duck.mood = DuckMood::Listening;
            st.render_duck(hwnd, false);
            st.show_debug_bubble(hwnd);
        }
        IDM_DEBUG_NEXT => {
            let mut st = state_rc.borrow_mut();
            st.debug_session.next();
            if st.debug_session.is_active() {
                st.render_duck(hwnd, false);
                st.show_debug_bubble(hwnd);
            } else {
                st.bubble.hide();
                st.duck.mood = DuckMood::Idle;
                st.render_duck(hwnd, false);
            }
        }
        IDM_DEBUG_BACK => {
            let mut st = state_rc.borrow_mut();
            if st.debug_session.back() {
                st.render_duck(hwnd, false);
                st.show_debug_bubble(hwnd);
            }
        }
        IDM_DEBUG_CANCEL => {
            let mut st = state_rc.borrow_mut();
            st.debug_session.cancel();
            st.bubble.hide();
            st.duck.mood = DuckMood::Idle;
            st.render_duck(hwnd, false);
        }
        IDM_TRASH => {
            let mut st = state_rc.borrow_mut();
            let next = !st.config.trash_mode;
            if let Err(err) = st.config.commit(|c| c.trash_mode = next) {
                drop(st);
                win::warn_user(hwnd, &err);
                return;
            }
            if !next {
                st.duck.irritation = 0.0;
            }
            st.render_duck(hwnd, false);
            if st.debug_session.is_active() {
                st.show_debug_bubble(hwnd);
            }
        }
        IDM_SWEAR => {
            let mut st = state_rc.borrow_mut();
            let next = !st.config.swearing;
            // Ligar palavrões sem o Modo Trash não faria nada: liga os dois.
            if let Err(err) = st.config.commit(|c| {
                c.swearing = next;
                c.trash_mode |= next;
            }) {
                drop(st);
                win::warn_user(hwnd, &err);
                return;
            }
            st.dialogue.swearing = next;
            st.debug_session.swearing = next;
            st.render_duck(hwnd, false);
            if st.debug_session.is_active() {
                st.show_debug_bubble(hwnd);
            }
        }
        IDM_TOPMOST => {
            let mut st = state_rc.borrow_mut();
            let next = !st.config.always_on_top;
            if let Err(err) = st.config.commit(|c| c.always_on_top = next) {
                drop(st);
                win::warn_user(hwnd, &err);
                return;
            }
            let after = if next { HWND_TOPMOST } else { HWND_NOTOPMOST };
            SetWindowPos(
                hwnd,
                after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            st.bubble.set_topmost(next);
        }
        IDM_SOUND => {
            let mut st = state_rc.borrow_mut();
            let next = !st.config.sound_enabled;
            if let Err(err) = st.config.commit(|c| c.sound_enabled = next) {
                drop(st);
                win::warn_user(hwnd, &err);
            }
        }
        IDM_VISIBLE => {
            let mut st = state_rc.borrow_mut();
            let next = !st.config.visible;
            if let Err(err) = st.config.commit(|c| c.visible = next) {
                drop(st);
                win::warn_user(hwnd, &err);
                return;
            }
            if next {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                st.render_duck(hwnd, true);
                st.drop_to_floor(hwnd);
                SetTimer(hwnd, TIMER_IDLE_ID, 1200, None);
            } else {
                st.cancel_interaction();
                st.debug_session.cancel();
                st.bubble.hide();
                st.dialogue.clear();
                st.set_active_timer(hwnd, false);
                KillTimer(hwnd, TIMER_IDLE_ID);
                ShowWindow(hwnd, SW_HIDE);
            }
        }
        IDM_STARTUP => {
            let next = !config::is_startup_enabled();
            if let Err(err) = config::set_startup_enabled(next) {
                win::warn_user(hwnd, &err);
            }
        }
        IDM_RESET_POS => {
            let mut st = state_rc.borrow_mut();
            let dpi = GetDpiForWindow(hwnd).max(96);
            let scale = pixel_scale_for_dpi(dpi, st.config.size);
            let (win_w, win_h) = window_size_for_scale(scale);
            let work = system::bounds_at(POINT { x: 0, y: 0 });
            let (x, y) = work.default_duck_pos(win_w, win_h, 12);
            if let Err(err) = st.config.commit(|c| {
                c.x = Some(x);
                c.y = Some(y);
                c.visible = true;
            }) {
                drop(st);
                win::warn_user(hwnd, &err);
                return;
            }
            SetWindowPos(
                hwnd,
                null_mut(),
                x,
                y,
                win_w,
                win_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            st.render_duck(hwnd, true);
            st.roam.set_home(x as f32);
            st.drop_to_floor(hwnd);
            SetTimer(hwnd, TIMER_IDLE_ID, 1200, None);
        }
        IDM_SIZE_SMALL | IDM_SIZE_MEDIUM | IDM_SIZE_LARGE => {
            let size = match id {
                IDM_SIZE_SMALL => Size::Small,
                IDM_SIZE_LARGE => Size::Large,
                _ => Size::Medium,
            };
            let mut st = state_rc.borrow_mut();
            if let Err(err) = st.config.commit(|c| c.size = size) {
                drop(st);
                win::warn_user(hwnd, &err);
                return;
            }
            // Troca de tamanho mantendo o centro; depois ele assenta no chão.
            let mut rc: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut rc);
            let scale = pixel_scale_for_dpi(GetDpiForWindow(hwnd).max(96), size);
            let (win_w, win_h) = window_size_for_scale(scale);
            let x = (rc.left + rc.right - win_w) / 2;
            SetWindowPos(hwnd, null_mut(), x, rc.top, win_w, win_h, SWP_NOACTIVATE);
            st.bubble.hide();
            st.dialogue.clear();
            st.render_duck(hwnd, true);
            if st.config.visible {
                st.drop_to_floor(hwnd);
            }
        }
        IDM_STATUE | IDM_WALKER | IDM_EXPLORER => {
            let behavior = match id {
                IDM_STATUE => Behavior::Statue,
                IDM_EXPLORER => Behavior::Explorer,
                _ => Behavior::Walker,
            };
            let mut st = state_rc.borrow_mut();
            if let Err(err) = st.config.commit(|c| c.behavior = behavior) {
                drop(st);
                win::warn_user(hwnd, &err);
                return;
            }
            st.roam.interrupt();
            st.duck.idle_act = None;
            st.render_duck(hwnd, false);
        }
        IDM_QUIT => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(state_rc) = win::window_state::<AppState>(hwnd) {
        // `SetWindowPos`/`ShowWindow` chamados com o estado em uso mandam mensagens
        // para cá na hora; pedir o estado de novo derrubaria o app.
        let Ok(taskbar_msg) = state_rc.try_borrow().map(|s| s.msg_taskbar_created) else {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        if taskbar_msg != 0 && msg == taskbar_msg {
            state_rc.borrow().tray.show("Jorge the Duck");
            return 0;
        }

        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_LBUTTONDOWN => {
                let cursor = system::cursor();
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetWindowRect(hwnd, &mut rc);
                {
                    let mut st = state_rc.borrow_mut();
                    let now = Instant::now();
                    st.input
                        .pointer_down_at(cursor.x, cursor.y, rc.left, rc.top, now);
                    st.press_started = Some(now);
                    st.last_cursor = cursor;
                    st.last_drag_tick = now;
                    // Immediate tactile squash pop on mouse-down (zero delay).
                    st.physics.set_position(rc.left as f32, rc.top as f32);
                    st.physics.grab();
                    st.roam.interrupt();
                    st.duck.begin_press();
                    st.render_duck(hwnd, false);
                    st.set_active_timer(hwnd, true);
                }
                SetCapture(hwnd);
                return 0;
            }
            WM_MOUSEMOVE => {
                let cursor = system::cursor();
                let now = Instant::now();
                let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
                let threshold = BASE_DRAG_THRESHOLD_PX * scale;

                let act = {
                    let mut st = state_rc.borrow_mut();
                    let dx = cursor.x - st.last_cursor.x;
                    let dy = cursor.y - st.last_cursor.y;
                    let dt = now
                        .duration_since(st.last_drag_tick)
                        .as_secs_f32()
                        .clamp(0.004, 0.05);
                    st.last_cursor = cursor;
                    st.last_drag_tick = now;

                    let act = st.input.pointer_move_at(cursor.x, cursor.y, threshold, now);
                    match act {
                        MoveAction::StartDrag => {
                            st.press_started = None;
                            st.bubble.hide();
                            st.dialogue.clear();
                            st.duck.begin_drag();
                            let trash = st.config.trash_mode;
                            st.duck.update_drag_motion(dx, dy, trash);
                        }
                        MoveAction::MoveWindow { x, y } => {
                            let trash = st.config.trash_mode;
                            st.duck.update_drag_motion(dx, dy, trash);
                            st.physics.drag_step(x as f32, y as f32, dx as f32, dt);
                        }
                        MoveAction::None => {}
                    }
                    act
                };

                if let MoveAction::MoveWindow { x, y } = act {
                    SetWindowPos(hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                }
                return 0;
            }
            WM_LBUTTONUP => {
                let cursor = system::cursor();
                let now = Instant::now();
                let mut play_sound = false;

                {
                    let mut st = state_rc.borrow_mut();
                    let hold_secs = st
                        .press_started
                        .take()
                        .map(|t| now.saturating_duration_since(t).as_secs_f32())
                        .unwrap_or(0.0);

                    let action = st.input.pointer_up_at(cursor.x, cursor.y, hold_secs, now);
                    match action {
                        ReleaseAction::Tap => {
                            if st.debug_session.is_active() {
                                // Physical tap must never advance or cancel Debugging Mode.
                                st.duck.holding = false;
                                let k = st.pixel_scale as f32;
                                st.physics.hop(k);
                                st.duck.start_fall();
                                st.render_duck(hwnd, false);
                                st.set_active_timer(hwnd, true);
                            } else {
                                let trash = st.config.trash_mode;
                                st.duck.release_press(false, trash);
                                let k = st.pixel_scale as f32;
                                st.physics.hop(k);
                                st.duck.start_fall();
                                let tier = st.duck.irritation_tier();
                                let line = st.dialogue.next_talk(trash, tier);
                                st.render_duck(hwnd, false);
                                st.show_bubble(hwnd, line);
                                st.set_active_timer(hwnd, true);
                            }
                        }
                        ReleaseAction::Squeeze => {
                            let trash = st.config.trash_mode;
                            st.duck.release_press(true, trash);
                            // Se foi apertado no ar, termina de cair.
                            st.physics.release(0.0, 0.0);
                            st.duck.start_fall();
                            if hold_secs >= 1.2 && st.config.behavior != Behavior::Statue {
                                let mut rc: RECT = std::mem::zeroed();
                                GetWindowRect(hwnd, &mut rc);
                                let bounds = system::bounds_at(cursor);
                                let k = st.pixel_scale as f32 / 4.0;
                                st.roam.storm_off(
                                    rc.left as f32,
                                    bounds.left as f32,
                                    (bounds.right - (rc.right - rc.left)) as f32,
                                    k,
                                );
                            }
                            play_sound = st.config.sound_enabled;
                            if st.debug_session.is_active() {
                                st.render_duck(hwnd, false);
                                st.show_debug_bubble(hwnd);
                            } else {
                                let tier = st.duck.irritation_tier();
                                let line = st.dialogue.next_squeeze_reaction(trash, tier);
                                st.render_duck(hwnd, false);
                                st.show_bubble(hwnd, line);
                            }
                            st.set_active_timer(hwnd, true);
                        }
                        ReleaseAction::DragEnd { x, y, vx, vy } => {
                            st.physics.set_position(x as f32, y as f32);
                            st.physics.release(vx, vy);
                            let k = st.pixel_scale as f32 / 4.0;
                            let thrown = st.config.behavior == Behavior::Walker
                                && (vx * vx + vy * vy).sqrt() > 900.0 * k
                                && (x as f32 - st.roam.home()).abs() > 200.0 * k;
                            st.return_after_fall = thrown;
                            st.save_on_settle = !thrown;
                            st.duck.start_fall();
                            st.render_duck(hwnd, false);
                            st.set_active_timer(hwnd, true);
                        }
                        ReleaseAction::None => {}
                    }
                }

                // Só agora: `ReleaseCapture` dispara `WM_CAPTURECHANGED` na hora.
                ReleaseCapture();

                if play_sound {
                    audio::play_squeak();
                }
                return 0;
            }
            WM_CAPTURECHANGED => {
                let mut st = state_rc.borrow_mut();
                if st.input.mode() != PointerMode::Idle {
                    st.cancel_interaction();
                    st.drop_to_floor(hwnd);
                }
                return 0;
            }
            WM_BUBBLE_CLICK => {
                let mut st = state_rc.borrow_mut();
                st.bubble.hide();
                st.dialogue.clear();
                if !st.duck.holding && st.duck.mood != DuckMood::Dragging {
                    st.duck.mood = DuckMood::Idle;
                    st.render_duck(hwnd, false);
                }
                return 0;
            }
            WM_DEBUG_ACTION => {
                match wparam {
                    DEBUG_ACTION_BACK => handle_command(hwnd, &state_rc, IDM_DEBUG_BACK),
                    DEBUG_ACTION_NEXT => handle_command(hwnd, &state_rc, IDM_DEBUG_NEXT),
                    DEBUG_ACTION_CANCEL => handle_command(hwnd, &state_rc, IDM_DEBUG_CANCEL),
                    _ => {}
                }
                return 0;
            }
            WM_RBUTTONUP => {
                show_controls(hwnd, &state_rc, false);
                return 0;
            }
            WM_TRAY => {
                match (lparam & 0xFFFF) as u32 {
                    // Na versão 4 o `WM_CONTEXTMENU` vem tanto do mouse quanto do
                    // teclado; o botão direito apertado antes entrega o mouse.
                    WM_RBUTTONDOWN => state_rc.borrow_mut().tray_right_click = true,
                    WM_CONTEXTMENU => {
                        let mouse = std::mem::take(&mut state_rc.borrow_mut().tray_right_click);
                        show_controls(hwnd, &state_rc, !mouse);
                    }
                    NIN_KEYSELECT => show_controls(hwnd, &state_rc, true),
                    WM_LBUTTONUP => handle_command(hwnd, &state_rc, IDM_VISIBLE),
                    _ => {}
                }
                return 0;
            }
            WM_COMMAND => {
                if let Some(id) = command_id(wparam, lparam) {
                    handle_command(hwnd, &state_rc, id);
                }
                return 0;
            }
            WM_TIMER => {
                if wparam == TIMER_ROAM_ID {
                    let next = state_rc.borrow_mut().roam_step(hwnd);
                    SetTimer(hwnd, TIMER_ROAM_ID, next, None);
                } else if wparam == TIMER_FULLSCREEN_ID {
                    state_rc.borrow_mut().follow_fullscreen(hwnd);
                } else if wparam == TIMER_ACTIVE_ID {
                    let mut move_to: Option<(i32, i32)> = None;
                    let mut play_bounce_sound = false;
                    let mut persist_err: Option<String> = None;

                    {
                        let mut st = state_rc.borrow_mut();
                        let now = Instant::now();
                        let dt = now
                            .duration_since(st.last_active_tick)
                            .as_secs_f32()
                            .clamp(0.0, 0.05);
                        st.last_active_tick = now;

                        let trash = st.config.trash_mode;
                        let dragging = st.duck.mood == DuckMood::Dragging;

                        let mut rc: RECT = std::mem::zeroed();
                        GetWindowRect(hwnd, &mut rc);
                        let center = POINT {
                            x: (rc.left + rc.right) / 2,
                            y: (rc.top + rc.bottom) / 2,
                        };
                        let bounds = system::bounds_at(center);
                        let scale = st.pixel_scale;

                        let phys = st.physics.step(StepCtx {
                            dt,
                            dragging,
                            bounds,
                            win_w: (rc.right - rc.left) as f32,
                            sole_px: ((PAD_LOG_Y + SOLE_LOG_Y) * scale) as f32,
                            pad_x: (EDGE_LOG_X * scale) as f32,
                            pad_y: (EDGE_LOG_Y * scale) as f32,
                            scale: scale as f32,
                        });
                        // Batidas entram na mola antes de ela andar neste quadro.
                        if phys.grounded {
                            st.duck.touch_floor();
                        }
                        if let Some(strength) = phys.wall {
                            st.duck.hit_wall(strength);
                        }
                        if let Some(impact) = phys.impact {
                            st.duck.land(impact, phys.settled);
                            if impact > 0.35 && st.config.sound_enabled {
                                play_bounce_sound = true;
                            }
                        }
                        let (look_changed, duck_active) = st.duck.tick_active(dt, trash);
                        let (bubble_hidden, bubble_active) = st.dialogue.tick(dt);

                        if bubble_hidden {
                            st.bubble.hide();
                            if !st.duck.holding && st.duck.mood != DuckMood::Dragging {
                                st.duck.mood = DuckMood::Idle;
                            }
                        }

                        if phys.moved {
                            move_to =
                                Some((st.physics.x.round() as i32, st.physics.y.round() as i32));
                        }

                        if phys.settled {
                            let fx = st.physics.x.round() as i32;
                            let fy = st.physics.y.round() as i32;
                            if std::mem::take(&mut st.save_on_settle) {
                                st.roam.set_home(fx as f32);
                                if let Err(err) = st.config.commit(|c| {
                                    c.x = Some(fx);
                                    c.y = Some(fy);
                                }) {
                                    // Arquivo travado já foi avisado ao abrir.
                                    persist_err = (!st.config.locked).then_some(err);
                                }
                            } else if std::mem::take(&mut st.return_after_fall) {
                                st.roam.go_home();
                            }
                            if st.debug_session.is_active() {
                                st.show_debug_bubble(hwnd);
                            }
                        }

                        if look_changed || phys.active || phys.impact.is_some() || bubble_hidden {
                            st.render_duck(hwnd, false);
                        }
                        if !phys.active && !duck_active && !bubble_active && !dragging {
                            st.set_active_timer(hwnd, false);
                        }
                    }

                    if let Some((nx, ny)) = move_to {
                        SetWindowPos(hwnd, null_mut(), nx, ny, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                    }
                    if play_bounce_sound {
                        audio::play_squeak();
                    }
                    if let Some(err) = persist_err {
                        win::warn_user(hwnd, &err);
                    }
                } else if wparam == TIMER_IDLE_ID {
                    let mut st = state_rc.borrow_mut();
                    let now = Instant::now();
                    let elapsed = now
                        .duration_since(st.last_idle_tick)
                        .as_secs_f32()
                        .clamp(0.05, 5.0);
                    st.last_idle_tick = now;

                    if !st.config.visible {
                        KillTimer(hwnd, TIMER_IDLE_ID);
                        return 0;
                    }
                    let (redraw, next_ms) = st.duck.tick_idle(elapsed);
                    if redraw && !st.active_timer_running {
                        st.render_duck(hwnd, false);
                    }
                    SetTimer(hwnd, TIMER_IDLE_ID, next_ms.clamp(100, 2500), None);
                }
                return 0;
            }
            WM_DPICHANGED => {
                let suggested = &*(lparam as *const RECT);
                let new_dpi = (wparam & 0xFFFF) as u32;
                let scale = pixel_scale_for_dpi(new_dpi, state_rc.borrow().config.size);
                let (w, h) = window_size_for_scale(scale);
                // Na mão do usuário só muda o tamanho: mover ou soltar aqui
                // arrancaria o pato do cursor.
                let held = state_rc.borrow().input.mode() != PointerMode::Idle;
                let flags = if held {
                    SWP_NOACTIVATE | SWP_NOMOVE
                } else {
                    SWP_NOACTIVATE
                };
                SetWindowPos(hwnd, null_mut(), suggested.left, suggested.top, w, h, flags);
                let mut st = state_rc.borrow_mut();
                st.render_duck(hwnd, true);
                if !held {
                    st.physics
                        .set_position(suggested.left as f32, suggested.top as f32);
                    st.drop_to_floor(hwnd);
                }
                return 0;
            }
            WM_DISPLAYCHANGE => {
                state_rc.borrow_mut().resettle(hwnd);
                return 0;
            }
            WM_SETTINGCHANGE => {
                if setting_change_action(wparam, SPI_SETWORKAREA) == SettingChange::WorkArea {
                    state_rc.borrow_mut().resettle(hwnd);
                }
                return 0;
            }
            WM_DESTROY => {
                let mut st = state_rc.borrow_mut();
                st.debug_session.cancel();
                st.cancel_interaction();
                st.set_active_timer(hwnd, false);
                KillTimer(hwnd, TIMER_IDLE_ID);
                KillTimer(hwnd, TIMER_ROAM_ID);
                KillTimer(hwnd, TIMER_FULLSCREEN_ID);
                st.bubble.hide();
                st.tray.remove();
                PostQuitMessage(0);
                return 0;
            }
            WM_NCDESTROY => {
                let _ = win::take_window_state::<AppState>(hwnd);
                return 0;
            }
            _ => {}
        }
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[cfg(test)]
mod command_tests {
    use super::*;

    #[test]
    fn only_the_menu_ids_sent_plainly_are_commands() {
        assert_eq!(command_id(IDM_TALK, 0), Some(IDM_TALK));
        assert_eq!(command_id(IDM_SWEAR, 0), Some(IDM_SWEAR));
        assert_eq!(command_id(0, 0), None);
        assert_eq!(command_id(IDM_TALK - 1, 0), None);
        assert_eq!(command_id(IDM_SWEAR + 1, 0), None);
        // Bits extras não podem ser descartados e virar "Sair".
        assert_eq!(command_id(0x1_0000 | IDM_QUIT, 0), None);
        assert_eq!(command_id(IDM_QUIT, 0x1234), None);
    }
}
