//! Menu model, command intentions and effects after persistence succeeds.
use super::*;

pub(super) const IDM_TALK: usize = 1001;
pub(super) const IDM_TRASH: usize = 1002;
pub(super) const IDM_TOPMOST: usize = 1003;
pub(super) const IDM_SOUND: usize = 1004;
pub(super) const IDM_VISIBLE: usize = 1005;
pub(super) const IDM_STARTUP: usize = 1006;
pub(super) const IDM_RESET_POS: usize = 1007;
pub(super) const IDM_QUIT: usize = 1008;
pub(super) const IDM_SIZE_SMALL: usize = 1009;
pub(super) const IDM_SIZE_MEDIUM: usize = 1010;
pub(super) const IDM_SIZE_LARGE: usize = 1011;
pub(super) const IDM_STATUE: usize = 1012;
pub(super) const IDM_WALKER: usize = 1013;
pub(super) const IDM_EXPLORER: usize = 1014;
pub(super) const IDM_DEBUG_START: usize = 1015;
pub(super) const IDM_DEBUG_NEXT: usize = 1016;
pub(super) const IDM_DEBUG_BACK: usize = 1017;
pub(super) const IDM_DEBUG_CANCEL: usize = 1018;
pub(super) const IDM_SWEAR: usize = 1019;
pub(super) const IDM_MONITOR: usize = 1020;
pub(super) const IDM_DEBUG_NOTE: usize = 1021;
pub(super) const IDM_DEBUG_COPY: usize = 1022;
pub(super) const IDM_GODFATHER: usize = 1023;
pub(super) const IDM_HOTKEY: usize = 1024;
/// Abre a escolha da duração.
pub(super) const IDM_PAUSE: usize = 1025;
pub(super) const IDM_PAUSE_30: usize = 1026;
pub(super) const IDM_PAUSE_60: usize = 1027;
pub(super) const IDM_PAUSE_OPEN: usize = 1028;
pub(super) const IDM_PAUSE_END: usize = 1029;
/// Os roteiros, na ordem de `Script::ALL`.
pub(super) const IDM_SCRIPT_BUG: usize = 1030;
pub(super) const IDM_SCRIPT_DECISION: usize = IDM_SCRIPT_BUG + Script::ALL.len() - 1;
const PAUSES: [(usize, &str); 3] = [
    (IDM_PAUSE_30, "Por &30 minutos"),
    (IDM_PAUSE_60, "Por &1 hora"),
    (IDM_PAUSE_OPEN, "&Até eu encerrar"),
];

pub(super) fn panel_model(
    config: &Config,
    debug_active: bool,
    hotkey: bool,
    paused: Option<&str>,
    saving: bool,
) -> flyout::Model {
    let size = |id, size: Size, label| (id, label, config.size == size);
    let debug = if debug_active {
        (IDM_DEBUG_CANCEL, "Cancelar Debug")
    } else {
        (IDM_DEBUG_START, "Modo Debug")
    };
    flyout::Model {
        talk: IDM_TALK,
        debug,
        monitor: IDM_MONITOR,
        pause: if paused.is_some() {
            (IDM_PAUSE_END, "Encerrar pausa")
        } else {
            (IDM_PAUSE, "Pausar")
        },
        pauses: PAUSES,
        paused: paused.map(str::to_string),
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
            (IDM_GODFATHER, "Modo Padrinho", config.godfather),
            (IDM_TOPMOST, "Sempre no topo", config.always_on_top),
            (IDM_SOUND, "Som", config.sound_enabled),
            (IDM_VISIBLE, "Mostrar Jorge", config.visible),
            (IDM_HOTKEY, hotkey::LABEL, hotkey),
            (
                IDM_STARTUP,
                "Iniciar com o Windows",
                config::is_startup_enabled(),
            ),
        ],
        reset: IDM_RESET_POS,
        quit: IDM_QUIT,
        trash: config.trash_mode,
        godfather: config.godfather,
        saving,
    }
}

/// Abre os controles: o painel desenhado, ou o menu nativo quando pedido pelo
/// teclado ou quando há leitor de tela.
pub(super) unsafe fn show_controls(hwnd: HWND, state_rc: &Rc<RefCell<AppState>>, keyboard: bool) {
    let (model, debug) = {
        let Ok(mut st) = state_rc.try_borrow_mut() else {
            return;
        };
        st.keep_note();
        let session = &st.debug_session;
        let debug = session
            .accessible_text(st.config.trash_mode)
            .map(|question| menu::Debug {
                question,
                next: IDM_DEBUG_NEXT,
                back: session.can_go_back().then_some(IDM_DEBUG_BACK),
                note: matches!(session.step(), DebugStep::Question(_)).then_some(IDM_DEBUG_NOTE),
                copy: session.markdown().is_some().then_some(IDM_DEBUG_COPY),
                scripts: if session.step() == DebugStep::Intro {
                    Script::ALL
                        .into_iter()
                        .enumerate()
                        .map(|(i, script)| {
                            (
                                IDM_SCRIPT_BUG + i,
                                script.name(),
                                script == session.script(),
                            )
                        })
                        .collect()
                } else {
                    Vec::new()
                },
            });
        (
            panel_model(
                &st.config,
                session.is_active(),
                st.hotkey.is_active(),
                st.pause.label(),
                st.persistence.pending(),
            ),
            debug,
        )
    };
    let at = system::cursor();
    if keyboard || menu::screen_reader_running() {
        if let Some(id) = menu::show(hwnd, &model, debug.as_ref(), at) {
            handle_command(hwnd, state_rc, id);
        }
    } else {
        flyout::open(hwnd, model, at, system::bounds_at(at));
    }
}

/// O comando de um `WM_COMMAND` recebido pela janela. Qualquer programa do
/// usuário pode mandar mensagens: só passa exatamente o que o painel envia.
pub(super) fn command_id(wparam: usize, lparam: isize) -> Option<usize> {
    (lparam == 0 && (IDM_TALK..=IDM_SCRIPT_DECISION).contains(&wparam)).then_some(wparam)
}

/// Leva ao painel aberto o que acabou de mudar.
pub(super) unsafe fn refresh_panel(state_rc: &Rc<RefCell<AppState>>) {
    if !flyout::is_open() {
        return;
    }
    let model = {
        let st = state_rc.borrow();
        panel_model(
            &st.config,
            st.debug_session.is_active(),
            st.hotkey.is_active(),
            st.pause.label(),
            st.persistence.pending(),
        )
    };
    flyout::refresh(&model);
}

/// Encerrar perderia anotações não copiadas? Então pergunta antes.
unsafe fn may_discard_notes(hwnd: HWND, state_rc: &Rc<RefCell<AppState>>) -> bool {
    {
        let mut st = state_rc.borrow_mut();
        // A caixa de mensagem continua entregando eventos: uma de cada vez.
        if st.asking_discard {
            return false;
        }
        st.keep_note();
        if !st.debug_session.has_unsaved_notes() {
            return true;
        }
        st.asking_discard = true;
    }
    let discard = win::confirm(
        hwnd,
        "Suas anotações ainda não foram copiadas e serão apagadas. Descartar?",
    );
    state_rc.borrow_mut().asking_discard = false;
    discard
}

pub(super) unsafe fn handle_command(hwnd: HWND, state_rc: &Rc<RefCell<AppState>>, id: usize) {
    crate::diagnostics::event("command", id as i64, 0);
    let ends_debug = matches!(id, IDM_QUIT | IDM_DEBUG_CANCEL)
        || (id == IDM_DEBUG_NEXT
            && state_rc.borrow().debug_session.step() == DebugStep::Conclusion);
    if ends_debug && !may_discard_notes(hwnd, state_rc) {
        return;
    }
    if id == IDM_MONITOR {
        if state_rc.borrow().closing_since.is_some() {
            return;
        }
        let monitors = system::monitors();
        let selected = state_rc.borrow().config.monitor.clone();
        if let Some(index) =
            menu::choose_monitor(hwnd, &monitors, selected.as_deref(), system::cursor())
        {
            let monitor = &monitors[index];
            let mut rect: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut rect);
            let (x, y) =
                monitor
                    .work
                    .default_duck_pos(rect.right - rect.left, rect.bottom - rect.top, 12);
            let result = state_rc.borrow_mut().queue_save(
                hwnd,
                Request {
                    command: id,
                    change: Change::Monitor(monitor.device.clone(), x, y),
                },
            );
            if let Err(error) = result {
                win::warn_user(hwnd, &error);
            }
        }
        return;
    }
    if id == IDM_PAUSE {
        // Laço modal: sem nenhum estado emprestado.
        if let Some(choice) = menu::choose_pause(hwnd, &PAUSES, system::cursor()) {
            handle_command(hwnd, state_rc, choice);
        }
        return;
    }
    if id == IDM_QUIT {
        let pending = {
            let mut st = state_rc.borrow_mut();
            let pending = st.persistence.pending();
            if pending {
                st.closing_since.get_or_insert_with(Instant::now);
            }
            pending
        };
        if !pending {
            DestroyWindow(hwnd);
        }
        return;
    }
    let was_hotkey = state_rc.borrow().hotkey.is_active();
    if id == IDM_HOTKEY {
        // Registra antes de gravar: ligado no painel é sempre um atalho que funciona.
        let accepted = {
            let mut st = state_rc.borrow_mut();
            st.hotkey.is_active() || st.hotkey.set(hwnd, true)
        };
        if !accepted {
            win::warn_user(
                hwnd,
                "Outro programa já usa Ctrl+Alt+J. O atalho do Jorge continua desligado.",
            );
            return;
        }
    }
    let request = {
        let st = state_rc.borrow();
        if st.closing_since.is_some() {
            return;
        }
        let change = match id {
            IDM_TALK | IDM_DEBUG_START => Some(Change::Show),
            IDM_TRASH => Some(Change::Trash),
            IDM_SWEAR => Some(Change::Swearing),
            IDM_GODFATHER => Some(Change::Godfather),
            IDM_HOTKEY => Some(Change::Hotkey(!was_hotkey)),
            IDM_TOPMOST => Some(Change::Topmost),
            IDM_SOUND => Some(Change::Sound),
            IDM_VISIBLE => Some(Change::Visible),
            IDM_SIZE_SMALL => Some(Change::Size(Size::Small)),
            IDM_SIZE_MEDIUM => Some(Change::Size(Size::Medium)),
            IDM_SIZE_LARGE => Some(Change::Size(Size::Large)),
            IDM_STATUE => Some(Change::Behavior(Behavior::Statue)),
            IDM_WALKER => Some(Change::Behavior(Behavior::Walker)),
            IDM_EXPLORER => Some(Change::Behavior(Behavior::Explorer)),
            IDM_RESET_POS => {
                let scale = pixel_scale_for_dpi(GetDpiForWindow(hwnd).max(96), st.config.size);
                let (width, height) = window_size_for_scale(scale);
                let monitors = system::monitors();
                let work = st
                    .config
                    .monitor
                    .as_deref()
                    .and_then(|device| monitors.iter().find(|m| m.device == device))
                    .or_else(|| monitors.first())
                    .map(|m| m.work)
                    .unwrap_or_else(|| system::bounds_at(POINT { x: 0, y: 0 }));
                let (x, y) = work.default_duck_pos(width, height, 12);
                Some(Change::Reset(x, y))
            }
            _ => None,
        };
        change.map(|change| Request {
            command: id,
            change,
        })
    };
    if let Some(request) = request {
        let result = state_rc.borrow_mut().queue_save(hwnd, request);
        if let Err(error) = result {
            win::warn_user(hwnd, &error);
        }
    } else {
        let previous = state_rc.borrow().config.clone();
        apply_command(hwnd, state_rc, id, &previous);
        state_rc.borrow_mut().sync_background_timers(hwnd);
        refresh_panel(state_rc);
    }
}

pub(super) unsafe fn apply_command(
    hwnd: HWND,
    state_rc: &Rc<RefCell<AppState>>,
    id: usize,
    previous: &Config,
) {
    match id {
        IDM_TALK => {
            let mut st = state_rc.borrow_mut();
            if !previous.visible && !st.hidden_for_fullscreen {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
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
            st.hop();
            st.render_duck(hwnd, false);
            st.show_bubble(hwnd, line);
            st.set_active_timer(hwnd, true);
        }
        IDM_DEBUG_START => {
            let mut st = state_rc.borrow_mut();
            if !previous.visible && !st.hidden_for_fullscreen {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            st.dialogue.clear();
            st.roam.interrupt();
            // Pedir de novo no meio da sessão não apaga o que já foi respondido.
            if !st.debug_session.is_active() {
                st.debug_session.start();
            }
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
                st.end_debug();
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
        IDM_SCRIPT_BUG..=IDM_SCRIPT_DECISION => {
            let mut st = state_rc.borrow_mut();
            if st.debug_session.choose(Script::ALL[id - IDM_SCRIPT_BUG]) {
                st.render_duck(hwnd, false);
                st.show_debug_bubble(hwnd);
            }
        }
        IDM_DEBUG_CANCEL => {
            let mut st = state_rc.borrow_mut();
            st.end_debug();
            st.render_duck(hwnd, false);
        }
        IDM_DEBUG_NOTE => state_rc.borrow().bubble.focus_note(),
        IDM_DEBUG_COPY => {
            let text = {
                let mut st = state_rc.borrow_mut();
                st.keep_note();
                st.debug_session.markdown()
            };
            let Some(text) = text else {
                return;
            };
            if let Err(error) = crate::clipboard::copy(hwnd, &text) {
                win::warn_user(hwnd, &error);
                return;
            }
            let mut st = state_rc.borrow_mut();
            st.debug_session.mark_copied();
            st.show_debug_bubble(hwnd);
        }
        IDM_TRASH | IDM_SWEAR | IDM_GODFATHER => {
            let mut st = state_rc.borrow_mut();
            if !st.config.trash_mode {
                st.duck.irritation = 0.0;
            }
            st.apply_temper();
            st.render_duck(hwnd, false);
            if st.debug_session.is_active() {
                st.show_debug_bubble(hwnd);
            }
        }
        IDM_TOPMOST => {
            let st = state_rc.borrow_mut();
            let next = st.config.always_on_top;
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
        IDM_SOUND | IDM_HOTKEY => {}
        IDM_PAUSE_30 | IDM_PAUSE_60 | IDM_PAUSE_OPEN => {
            let length = match id {
                IDM_PAUSE_30 => Some(Duration::from_secs(30 * 60)),
                IDM_PAUSE_60 => Some(Duration::from_secs(60 * 60)),
                _ => None,
            };
            let mut st = state_rc.borrow_mut();
            st.pause
                .start(length, Instant::now(), system::local_clock());
            st.stillness_changed(hwnd);
        }
        IDM_PAUSE_END => {
            let mut st = state_rc.borrow_mut();
            st.pause.end();
            st.stillness_changed(hwnd);
        }
        IDM_VISIBLE => {
            let mut st = state_rc.borrow_mut();
            let next = st.config.visible;
            if next && !st.hidden_for_fullscreen {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                st.render_duck(hwnd, true);
                st.drop_to_floor(hwnd);
            } else {
                // O Modo Debug continua de onde parou quando ele voltar.
                st.cancel_interaction();
                st.bubble.hide();
                st.dialogue.clear();
                st.set_active_timer(hwnd, false);
                ShowWindow(hwnd, SW_HIDE);
            }
        }
        IDM_STARTUP => {
            let next = !config::is_startup_enabled();
            if let Err(err) = config::set_startup_enabled(next) {
                win::warn_user(hwnd, &err);
            }
        }
        IDM_RESET_POS | IDM_MONITOR => {
            let mut st = state_rc.borrow_mut();
            let dpi = GetDpiForWindow(hwnd).max(96);
            let scale = pixel_scale_for_dpi(dpi, st.config.size);
            let (win_w, win_h) = window_size_for_scale(scale);
            let (x, y) = (st.config.x.unwrap_or(0), st.config.y.unwrap_or(0));
            SetWindowPos(
                hwnd,
                null_mut(),
                x,
                y,
                win_w,
                win_h,
                SWP_NOACTIVATE
                    | if st.hidden_for_fullscreen || !st.config.visible {
                        0
                    } else {
                        SWP_SHOWWINDOW
                    },
            );
            st.render_duck(hwnd, true);
            st.roam.set_home(x as f32);
            if st.config.visible && !st.hidden_for_fullscreen {
                st.save_on_settle = system::monitors()
                    .iter()
                    .any(|m| Some(m.device.as_str()) == st.config.monitor.as_deref());
                st.drop_to_floor(hwnd);
            }
        }
        IDM_SIZE_SMALL | IDM_SIZE_MEDIUM | IDM_SIZE_LARGE => {
            let mut st = state_rc.borrow_mut();
            let size = st.config.size;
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
            if st.config.visible && !st.hidden_for_fullscreen {
                st.drop_to_floor(hwnd);
                if st.debug_session.is_active() {
                    st.show_debug_bubble(hwnd);
                }
            }
        }
        IDM_STATUE | IDM_WALKER | IDM_EXPLORER => {
            let mut st = state_rc.borrow_mut();
            st.roam.interrupt();
            st.duck.idle_act = None;
            st.render_duck(hwnd, false);
        }
        _ => {}
    }
}
