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
use std::time::{Duration, Instant};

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
    SW_SHOWNOACTIVATE, WM_CAPTURECHANGED, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WM_NCDESTROY, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_VISIBLE,
};

use crate::audio;
use crate::bubble::{
    Bubble, DebugView, Extra, DEBUG_ACTION_BACK, DEBUG_ACTION_CANCEL, DEBUG_ACTION_COPY,
    DEBUG_ACTION_NEXT, DEBUG_ACTION_SCRIPT, WM_BUBBLE_CLICK, WM_DEBUG_ACTION,
};
use crate::config::{self, Behavior, Config, Size};
use crate::debug_mode::{DebugExpression, DebugSession, DebugStep, Script};
use crate::dialogue::DialogueState;
use crate::duck::{DuckMood, DuckState};
use crate::flyout;
use crate::gfx::Canvas;
use crate::hotkey::{self, Hotkey};
use crate::input::{InputState, MoveAction, PointerMode, ReleaseAction, BASE_DRAG_THRESHOLD_PX};
use crate::instance::{self, Instance};
use crate::menu;
use crate::pause::Pause;
use crate::persistence::{Change, Persistence, Request};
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
const TRAY_TIP: &str = "Jorge the Duck";
/// Olha de tempos em tempos se há algo em tela cheia e se falta o ícone da bandeja.
const TIMER_FULLSCREEN_ID: usize = 3;
/// Passinhos e manias do pato.
const TIMER_ROAM_ID: usize = 4;
/// Runs only while a filesystem acknowledgement is pending.
const TIMER_SAVE_ID: usize = 5;
const WM_REFRESH_LAYOUT: u32 = 0x8000 + 9;
pub(super) const WM_REFRESH_BUBBLE: u32 = 0x8000 + 11;

#[path = "commands.rs"]
mod commands;
use commands::*;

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

/// Timers de (respirar e piscar, passear). `still`: pausado ou movimento reduzido.
fn background_timers(config: &Config, hidden_for_fullscreen: bool, still: bool) -> (bool, bool) {
    let moving = config.visible && !hidden_for_fullscreen && !still;
    (moving, moving && config.behavior != Behavior::Statue)
}

struct AppState {
    config: Config,
    persistence: Persistence,
    closing_since: Option<Instant>,
    duck: DuckState,
    physics: DuckPhysics,
    input: InputState,
    dialogue: DialogueState,
    debug_session: DebugSession,
    bubble: Bubble,
    tray: Tray,
    canvas: Option<Canvas>,
    pixel_scale: usize,
    last_render: Option<(Pose, Face, i32, i32, bool)>,
    active_timer_running: bool,
    idle_timer_running: bool,
    roam_timer_running: bool,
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
    hotkey: Hotkey,
    pause: Pause,
    /// O Windows está com os efeitos de animação desligados.
    reduced_motion: bool,
    /// A pergunta sobre descartar as anotações está na tela.
    asking_discard: bool,
}

impl AppState {
    /// Traz para a sessão o que está escrito no campo de anotação.
    unsafe fn keep_note(&mut self) {
        if let Some((question, text)) = self.bubble.note() {
            self.debug_session.set_note(question, &text);
        }
    }

    /// Encerra o Modo Debug e apaga as anotações da memória.
    unsafe fn end_debug(&mut self) {
        self.debug_session.cancel();
        self.bubble.hide();
        self.bubble.forget_note();
        self.duck.mood = DuckMood::Idle;
    }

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

    /// Deixa o atalho como está gravado. Ao abrir, se a combinação já tiver dono,
    /// o painel mostra desligado e a preferência fica para a próxima vez.
    unsafe fn sync_hotkey(&mut self, hwnd: HWND) {
        let wanted = self.config.hotkey;
        if !self.hotkey.set(hwnd, wanted) {
            crate::diagnostics::event("hotkey_refused", wanted as i64, 0);
        }
    }

    /// Leva o temperamento escolhido às falas.
    fn apply_temper(&mut self) {
        self.dialogue.swearing = self.config.swearing;
        self.dialogue.godfather = self.config.godfather;
        self.debug_session.swearing = self.config.swearing;
    }

    unsafe fn render_duck(&mut self, hwnd: HWND, force: bool) {
        let started = Instant::now();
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
        let godfather = self.config.godfather;
        let key = (pose, face, (lean * 4.0).round() as i32, rows, godfather);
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
            let grid = sprite::squash(&sprite::compose_dressed(pose, face, godfather), rows);
            sprite::draw_grid_bgra(&grid, &mut dst, lean);
            if canvas.present(hwnd, None) {
                self.last_render = Some(key);
            } else {
                crate::diagnostics::event("render_failed", 0, 0);
            }
            crate::diagnostics::event("render_us", started.elapsed().as_micros() as i64, 0);
        }
    }

    unsafe fn show_bubble(&mut self, hwnd: HWND, text: &str) {
        if !self.config.visible || self.hidden_for_fullscreen {
            return;
        }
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
        // Antes de trocar de pergunta: o campo ainda tem a resposta da anterior.
        self.keep_note();
        if !self.config.visible || self.hidden_for_fullscreen {
            return;
        }
        let step = match self.debug_session.step() {
            DebugStep::Inactive => 0,
            DebugStep::Intro => 1,
            DebugStep::Question(index) => index as i64 + 2,
            DebugStep::Conclusion => 7,
        };
        crate::diagnostics::event("debug_step", step, self.bubble.is_visible() as i64);
        let trash = self.config.trash_mode;
        let (Some(body), Some(accessible)) = (
            self.debug_session.text(trash),
            self.debug_session.accessible_text(trash),
        ) else {
            self.bubble.hide();
            return;
        };
        let session = &self.debug_session;
        let extra = match session.step() {
            DebugStep::Question(_) => {
                let question = session.note_slot().unwrap_or_default();
                Extra::Note {
                    question,
                    text: session.note(question).to_string(),
                }
            }
            DebugStep::Intro => Extra::Choose(session.script()),
            DebugStep::Conclusion if session.markdown().is_some() => Extra::Copy {
                done: session.copied(),
            },
            _ => Extra::None,
        };
        let view = DebugView {
            body,
            accessible,
            progress: session.progress_label(),
            badge: session.script().badge(),
            can_back: session.can_go_back(),
            next: session.next_button_label(),
            extra,
        };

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
        self.bubble
            .show_debug(view, (anchor_x, anchor_y), bounds, dpi);
    }

    unsafe fn set_active_timer(&mut self, hwnd: HWND, running: bool) {
        let running = running && self.config.visible && !self.hidden_for_fullscreen;
        if running && !self.active_timer_running {
            self.last_active_tick = Instant::now();
            self.active_timer_running = SetTimer(hwnd, TIMER_ACTIVE_ID, TIMER_ACTIVE_MS, None) != 0;
        } else if !running && self.active_timer_running {
            KillTimer(hwnd, TIMER_ACTIVE_ID);
            self.active_timer_running = false;
        }
    }

    /// Hidden ducks do not animate; Statue needs no autonomous behavior timer.
    /// Não faz nada sozinho: pausado, ou o Windows está com as animações desligadas.
    fn keeps_still(&self) -> bool {
        self.pause.is_active() || self.reduced_motion
    }

    fn sound_on(&self) -> bool {
        self.config.sound_enabled && !self.pause.is_active()
    }

    fn tray_tip(&self) -> String {
        match self.pause.label() {
            Some(label) => format!("{TRAY_TIP} — {label}"),
            None => TRAY_TIP.into(),
        }
    }

    /// A pausa ou o movimento reduzido mudou: vale já, sem esperar um timer.
    unsafe fn stillness_changed(&mut self, hwnd: HWND) {
        self.roam.interrupt();
        self.duck.idle_act = None;
        self.sync_background_timers(hwnd);
        self.stay_still(hwnd, 0.0);
        self.render_duck(hwnd, false);
        self.tray.set_tip(&self.tray_tip());
    }

    /// Chamado de segundo em segundo no lugar dos timers de repouso e passeio.
    unsafe fn stay_still(&mut self, hwnd: HWND, elapsed_secs: f32) {
        if self.keeps_still() && self.config.visible && !self.hidden_for_fullscreen {
            self.duck.tick_still(elapsed_secs, self.pause.is_active());
            if !self.active_timer_running {
                self.render_duck(hwnd, false);
            }
        }
    }

    /// Pulinho de resposta; com movimento reduzido, só volta ao chão.
    fn hop(&mut self) {
        if self.reduced_motion {
            self.physics.release(0.0, 0.0);
        } else {
            self.physics.hop(self.pixel_scale as f32);
        }
        self.duck.start_fall();
    }

    unsafe fn sync_background_timers(&mut self, hwnd: HWND) {
        let (idle, roam) =
            background_timers(&self.config, self.hidden_for_fullscreen, self.keeps_still());
        if idle != self.idle_timer_running {
            if idle {
                self.last_idle_tick = Instant::now();
                self.idle_timer_running = SetTimer(hwnd, TIMER_IDLE_ID, 1200, None) != 0;
            } else {
                KillTimer(hwnd, TIMER_IDLE_ID);
                self.idle_timer_running = false;
            }
        }
        if roam != self.roam_timer_running {
            if roam {
                self.last_roam_tick = Instant::now();
                self.roam_timer_running = SetTimer(hwnd, TIMER_ROAM_ID, 250, None) != 0;
            } else {
                KillTimer(hwnd, TIMER_ROAM_ID);
                self.roam_timer_running = false;
            }
        }
        if !self.config.visible || self.hidden_for_fullscreen {
            self.set_active_timer(hwnd, false);
        }
    }

    unsafe fn queue_save(&mut self, hwnd: HWND, request: Request) -> Result<(), String> {
        if self.closing_since.is_some() {
            return Err("O Jorge está terminando de salvar antes de sair. Aguarde.".into());
        }
        if SetTimer(hwnd, TIMER_SAVE_ID, 16, None) == 0 {
            return Err("Não foi possível acompanhar a gravação. Tente novamente.".into());
        }
        let result = self.persistence.submit(request);
        if !self.persistence.pending() {
            KillTimer(hwnd, TIMER_SAVE_ID);
        }
        result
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
        crate::diagnostics::event("fullscreen_hidden", hide as i64, 0);
        self.sync_background_timers(hwnd);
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
            if self.debug_session.is_active() {
                self.show_debug_bubble(hwnd);
            }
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
        self.cancel_interaction();
        self.clamp_into_work_area(hwnd, true);
        self.save_on_settle = false;
        if self.config.visible && !self.hidden_for_fullscreen {
            self.drop_to_floor(hwnd);
        }
        self.reposition_bubble(hwnd);
    }

    unsafe fn clamp_into_work_area(&mut self, hwnd: HWND, restore_preferred: bool) {
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        GetWindowRect(hwnd, &mut rc);
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        let monitors = system::monitors();
        let side = (EDGE_LOG_X * self.pixel_scale) as i32;
        let top = (EDGE_LOG_Y * self.pixel_scale) as i32;
        let sole = ((PAD_LOG_Y + SOLE_LOG_Y) * self.pixel_scale) as i32;
        let body = system::Bounds {
            left: rc.left + side,
            top: rc.top + top,
            right: rc.left + side + (w - 2 * side).max(1),
            bottom: rc.top + top + (sole - top).min(h).max(1),
        };
        let saved_body = self
            .config
            .x
            .zip(self.config.y)
            .map(|(x, y)| (x + side, y + top));
        let (bx, by) = system::recover_residence(
            body,
            if restore_preferred {
                self.config.monitor.as_deref()
            } else {
                None
            },
            saved_body,
            &monitors,
        );
        let (cx, cy) = (bx - side, by - top);
        self.physics.set_position(cx as f32, cy as f32);
        self.roam.set_home(cx as f32);
        if cx != rc.left || cy != rc.top {
            SetWindowPos(hwnd, null_mut(), cx, cy, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    unsafe fn reposition_bubble(&mut self, hwnd: HWND) {
        if !self.config.visible || self.hidden_for_fullscreen {
            return;
        }
        let mut rect: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rect);
        let anchor = (
            (rect.left + rect.right) / 2,
            rect.top + (PAD_LOG_Y * self.pixel_scale) as i32,
        );
        self.bubble.reposition(
            anchor,
            system::bounds_at(POINT {
                x: anchor.0,
                y: anchor.1,
            }),
            GetDpiForWindow(hwnd).max(96),
        );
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
        if let Err(error) = crate::diagnostics::init() {
            win::warn_user(null_mut(), &error);
        }
        let persistence = match Persistence::new(cfg.clone(), Config::path()) {
            Ok(writer) => writer,
            Err(error) => {
                win::warn_user(null_mut(), &error);
                return;
            }
        };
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
        if RegisterClassExW(&wc) == 0 {
            win::warn_user(null_mut(), "Não foi possível registrar a janela do Jorge.");
            return;
        }

        let dpi = GetDpiForSystem().max(96);
        let pixel_scale = pixel_scale_for_dpi(dpi, cfg.size);
        let (win_w, win_h) = window_size_for_scale(pixel_scale);
        let monitors = system::monitors();
        let preferred = cfg
            .monitor
            .as_deref()
            .and_then(|device| monitors.iter().find(|m| m.device == device));
        let work = preferred
            .or_else(|| monitors.first())
            .map(|m| m.work)
            .unwrap_or_else(|| system::bounds_at(POINT { x: 0, y: 0 }));

        let (x, y) = match (cfg.x, cfg.y) {
            (Some(sx), Some(sy)) => {
                let areas: Vec<_> = preferred
                    .map(|m| vec![m.work])
                    .unwrap_or_else(|| monitors.iter().map(|m| m.work).collect());
                system::recover_rect(sx, sy, win_w, win_h, &areas)
            }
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
            win::warn_user(null_mut(), "Não foi possível criar a janela do Jorge.");
            return;
        }

        let bubble = Bubble::new(hwnd, hinstance, initial_topmost);
        // No login a bandeja pode não estar pronta: o Jorge abre assim mesmo e o
        // timer de tela cheia tenta de novo a cada segundo.
        let mut tray = Tray::new(hwnd);
        tray.ensure(TRAY_TIP);
        let msg_taskbar_created = RegisterWindowMessageW(w("TaskbarCreated").as_ptr());

        let now = Instant::now();
        let save_initial_position = cfg.monitor.is_none();
        let state = Rc::new(RefCell::new(AppState {
            config: cfg,
            persistence,
            closing_since: None,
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
            idle_timer_running: false,
            roam_timer_running: false,
            last_active_tick: now,
            last_idle_tick: now,
            last_drag_tick: now,
            press_started: None,
            last_cursor: POINT { x: 0, y: 0 },
            msg_taskbar_created,
            hidden_for_fullscreen: false,
            roam: Roam::new(x as f32, std::process::id()),
            last_roam_tick: now,
            save_on_settle: save_initial_position,
            return_after_fall: false,
            tray_right_click: false,
            hotkey: Hotkey::default(),
            pause: Pause::default(),
            reduced_motion: !system::animations_enabled(),
            asking_discard: false,
        }));

        {
            let mut st = state.borrow_mut();
            st.apply_temper();
            st.sync_hotkey(hwnd);
        }
        win::set_window_state(hwnd, Rc::clone(&state));
        if SetTimer(hwnd, TIMER_FULLSCREEN_ID, 1000, None) == 0 {
            win::warn_user(
                hwnd,
                "Não foi possível iniciar o acompanhamento de tela cheia.",
            );
            DestroyWindow(hwnd);
            return;
        }
        state.borrow_mut().sync_background_timers(hwnd);
        state.borrow_mut().render_duck(hwnd, true);
        state.borrow_mut().clamp_into_work_area(hwnd, true);
        if initial_visible {
            state.borrow_mut().drop_to_floor(hwnd);
        }

        if let Some(warning) = config_warning {
            win::warn_user(hwnd, &warning);
        }

        let mut msg: MSG = std::mem::zeroed();
        loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => {
                    win::warn_user(
                        hwnd,
                        "O Windows interrompeu o recebimento de eventos do Jorge.",
                    );
                    DestroyWindow(hwnd);
                    break;
                }
                0 => break,
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
}

unsafe fn poll_save(hwnd: HWND, state_rc: &Rc<RefCell<AppState>>) {
    let completion = state_rc.borrow_mut().persistence.poll();
    let mut warning = None;
    // Outra gravação na fila pode ainda ser a do atalho.
    let finished = !matches!(completion, Ok(None)) && !state_rc.borrow().persistence.pending();
    match completion {
        Ok(Some(done)) => match done.result {
            Ok(config) => {
                let previous = {
                    let mut st = state_rc.borrow_mut();
                    std::mem::replace(&mut st.config, config)
                };
                if done.command != 0 {
                    apply_command(hwnd, state_rc, done.command, &previous);
                }
                state_rc.borrow_mut().sync_background_timers(hwnd);
                refresh_panel(state_rc);
            }
            Err(error) => {
                let mut st = state_rc.borrow_mut();
                st.closing_since = None;
                if done.command != 0 || !st.config.locked {
                    warning = Some(error);
                }
            }
        },
        Err(error) => {
            state_rc.borrow_mut().closing_since = None;
            warning = Some(error);
        }
        Ok(None) => {}
    }
    if finished {
        // Também desfaz o registro quando a gravação falha.
        state_rc.borrow_mut().sync_hotkey(hwnd);
        refresh_panel(state_rc);
    }
    let close = {
        let mut st = state_rc.borrow_mut();
        let pending = st.persistence.pending();
        if !pending {
            KillTimer(hwnd, TIMER_SAVE_ID);
        }
        if st
            .closing_since
            .is_some_and(|since| since.elapsed() >= Duration::from_secs(2))
            && pending
        {
            st.closing_since = None;
            warning = Some("A gravação ainda não terminou. O Jorge continua aberto para preservar suas alterações. Tente sair novamente após a conclusão.".into());
        }
        st.closing_since.is_some() && !pending
    };
    if let Some(error) = warning {
        win::warn_user(hwnd, &error);
    }
    if close {
        DestroyWindow(hwnd);
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The DPI payload belongs to Windows and expires on return. Re-query the
    // live window later, including when SetWindowPos re-enters a borrowed state.
    if msg == WM_DPICHANGED {
        windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(hwnd, WM_REFRESH_LAYOUT, 0, 0);
        return 0;
    }
    if let Some(state_rc) = win::window_state::<AppState>(hwnd) {
        // `SetWindowPos`/`ShowWindow` chamados com o estado em uso mandam mensagens
        // para cá na hora; pedir o estado de novo derrubaria o app.
        let Ok(taskbar_msg) = state_rc.try_borrow().map(|s| s.msg_taskbar_created) else {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        if taskbar_msg != 0 && msg == taskbar_msg {
            let mut st = state_rc.borrow_mut();
            let tip = st.tray_tip();
            st.tray.restore(&tip);
            return 0;
        }

        match msg {
            WM_CLOSE => {
                handle_command(hwnd, &state_rc, IDM_QUIT);
                return 0;
            }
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
                                st.hop();
                                st.render_duck(hwnd, false);
                                st.set_active_timer(hwnd, true);
                            } else {
                                let trash = st.config.trash_mode;
                                st.duck.release_press(false, trash);
                                st.hop();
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
                            if hold_secs >= 1.2 && st.roam_timer_running {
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
                            play_sound = st.sound_on();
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
                            // Sem passeio ele não teria como voltar: fica onde caiu.
                            let thrown = st.config.behavior == Behavior::Walker
                                && st.roam_timer_running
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
                    DEBUG_ACTION_COPY => handle_command(hwnd, &state_rc, IDM_DEBUG_COPY),
                    DEBUG_ACTION_CANCEL => handle_command(hwnd, &state_rc, IDM_DEBUG_CANCEL),
                    action => {
                        let index = action.wrapping_sub(DEBUG_ACTION_SCRIPT);
                        if index < Script::ALL.len() {
                            handle_command(hwnd, &state_rc, IDM_SCRIPT_BUG + index);
                        }
                    }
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
            WM_HOTKEY => {
                if wparam == hotkey::ID as usize && state_rc.borrow().hotkey.is_active() {
                    handle_command(hwnd, &state_rc, IDM_DEBUG_START);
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
                crate::diagnostics::event("timer", wparam as i64, 0);
                if wparam == TIMER_SAVE_ID {
                    poll_save(hwnd, &state_rc);
                } else if wparam == TIMER_ROAM_ID {
                    if !state_rc.borrow().roam_timer_running {
                        return 0;
                    }
                    let next = state_rc.borrow_mut().roam_step(hwnd);
                    SetTimer(hwnd, TIMER_ROAM_ID, next, None);
                } else if wparam == TIMER_FULLSCREEN_ID {
                    let mut st = state_rc.borrow_mut();
                    let tip = st.tray_tip();
                    st.tray.ensure(&tip);
                    st.follow_fullscreen(hwnd);
                    let ended = st.pause.expire(Instant::now());
                    if ended {
                        st.stillness_changed(hwnd);
                    } else {
                        st.stay_still(hwnd, 1.0);
                    }
                    drop(st);
                    if ended {
                        refresh_panel(&state_rc);
                    }
                } else if wparam == TIMER_ACTIVE_ID {
                    if !state_rc.borrow().active_timer_running {
                        return 0;
                    }
                    let mut move_to: Option<(i32, i32)> = None;
                    let mut play_bounce_sound = false;
                    let mut persist_err: Option<String> = None;

                    {
                        let mut st = state_rc.borrow_mut();
                        let now = Instant::now();
                        crate::diagnostics::event(
                            "active_dt_us",
                            now.duration_since(st.last_active_tick).as_micros() as i64,
                            0,
                        );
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
                            if impact > 0.35 && st.sound_on() {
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
                                if st.closing_since.is_none() {
                                    if let Err(err) = st.queue_save(
                                        hwnd,
                                        Request {
                                            command: 0,
                                            change: Change::Position(
                                                fx,
                                                fy,
                                                system::device_at(POINT {
                                                    x: fx + (rc.right - rc.left) / 2,
                                                    y: fy
                                                        + ((PAD_LOG_Y + SOLE_LOG_Y) * scale / 2)
                                                            as i32,
                                                }),
                                            ),
                                        },
                                    ) {
                                        // Arquivo travado já foi avisado ao abrir.
                                        persist_err = (!st.config.locked).then_some(err);
                                    }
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
                    if !state_rc.borrow().idle_timer_running {
                        return 0;
                    }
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
            WM_REFRESH_LAYOUT => {
                let mut st = state_rc.borrow_mut();
                let new_scale = pixel_scale_for_dpi(GetDpiForWindow(hwnd).max(96), st.config.size);
                if new_scale != st.pixel_scale {
                    let mut rect: RECT = std::mem::zeroed();
                    GetWindowRect(hwnd, &mut rect);
                    let (width, height) = window_size_for_scale(new_scale);
                    // Keep the monitor-selection center stable when resizing
                    // across a boundary. Keeping only the top-left can bounce
                    // a window repeatedly between two different DPI values.
                    let mut x = (rect.left + rect.right - width) / 2;
                    let mut y = (rect.top + rect.bottom - height) / 2;
                    if st.input.mode() == PointerMode::Idle {
                        let area = system::bounds_at(POINT {
                            x: (rect.left + rect.right) / 2,
                            y: (rect.top + rect.bottom) / 2,
                        });
                        let side = (EDGE_LOG_X * new_scale) as i32;
                        let top = (EDGE_LOG_Y * new_scale) as i32;
                        let sole = ((PAD_LOG_Y + SOLE_LOG_Y) * new_scale) as i32;
                        let (bx, by) = area.clamp_rect(
                            x + side,
                            y + top,
                            (width - 2 * side).max(1),
                            (sole - top).max(1),
                        );
                        x = bx - side;
                        y = by - top;
                    } else {
                        st.input.translate_window(x - rect.left, y - rect.top);
                    }
                    st.physics.set_position(x as f32, y as f32);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        x,
                        y,
                        width,
                        height,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
                st.render_duck(hwnd, true);
                if st.input.mode() == PointerMode::Idle {
                    st.clamp_into_work_area(hwnd, false);
                    if st.config.visible && !st.hidden_for_fullscreen {
                        st.drop_to_floor(hwnd);
                    }
                }
                st.reposition_bubble(hwnd);
                return 0;
            }
            WM_REFRESH_BUBBLE => {
                state_rc.borrow_mut().reposition_bubble(hwnd);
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
                let reduced = !system::animations_enabled();
                let mut st = state_rc.borrow_mut();
                if reduced != st.reduced_motion {
                    st.reduced_motion = reduced;
                    st.stillness_changed(hwnd);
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
                KillTimer(hwnd, TIMER_SAVE_ID);
                st.bubble.hide();
                st.hotkey.set(hwnd, false);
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
    fn hidden_ducks_suspend_background_work_and_statue_only_keeps_idle_animation() {
        for behavior in [Behavior::Statue, Behavior::Walker, Behavior::Explorer] {
            let mut config = Config {
                behavior,
                ..Config::default()
            };
            assert_eq!(background_timers(&config, true, false), (false, false));
            assert_eq!(
                background_timers(&config, false, false),
                (true, behavior != Behavior::Statue)
            );
            assert_eq!(background_timers(&config, false, true), (false, false));
            config.visible = false;
            assert_eq!(background_timers(&config, false, false), (false, false));
        }
    }

    #[test]
    fn only_the_menu_ids_sent_plainly_are_commands() {
        assert_eq!(command_id(IDM_TALK, 0), Some(IDM_TALK));
        assert_eq!(command_id(IDM_SWEAR, 0), Some(IDM_SWEAR));
        assert_eq!(command_id(0, 0), None);
        assert_eq!(command_id(IDM_TALK - 1, 0), None);
        assert_eq!(command_id(IDM_MONITOR, 0), Some(IDM_MONITOR));
        assert_eq!(command_id(IDM_DEBUG_COPY, 0), Some(IDM_DEBUG_COPY));
        assert_eq!(command_id(IDM_GODFATHER, 0), Some(IDM_GODFATHER));
        assert_eq!(command_id(IDM_HOTKEY, 0), Some(IDM_HOTKEY));
        assert_eq!(command_id(IDM_PAUSE_END, 0), Some(IDM_PAUSE_END));
        assert_eq!(
            command_id(IDM_SCRIPT_DECISION, 0),
            Some(IDM_SCRIPT_DECISION)
        );
        assert_eq!(command_id(IDM_SCRIPT_DECISION + 1, 0), None);
        // Bits extras não podem ser descartados e virar "Sair".
        assert_eq!(command_id(0x1_0000 | IDM_QUIT, 0), None);
        assert_eq!(command_id(IDM_QUIT, 0x1234), None);
    }
}
