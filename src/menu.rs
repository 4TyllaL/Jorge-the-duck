//! Menu nativo do Windows com as mesmas opções do painel: o caminho por teclado
//! e leitor de tela. Abre pelo teclado na bandeja, ou no lugar do painel quando
//! há um leitor de tela ativo.

use std::ptr::null;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetForegroundWindow, PostMessageW,
    SetForegroundWindow, SystemParametersInfoW, TrackPopupMenu, HMENU, MF_CHECKED, MF_GRAYED,
    MF_POPUP, MF_SEPARATOR, MF_STRING, SPI_GETSCREENREADER, TPM_BOTTOMALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL,
};

use crate::flyout::Model;
use crate::win::w;

/// Passos do Modo Debug em andamento.
pub struct Debug {
    pub question: String,
    pub next: usize,
    pub back: Option<usize>,
    pub note: Option<usize>,
    pub copy: Option<usize>,
    /// (id, nome, escolhido); vazio fora da introdução.
    pub scripts: Vec<(usize, &'static str, bool)>,
}

#[derive(Debug, PartialEq)]
enum Entry {
    Item {
        id: usize,
        label: String,
        checked: bool,
    },
    /// Texto só para ler (a pergunta atual).
    Note(String),
    Sub(&'static str, Vec<Entry>),
    Separator,
}

/// Rótulo com a letra de atalho; cada letra é única no seu nível.
fn mnemonic(label: &str) -> String {
    let marked = match label {
        "Falar comigo" => "&Falar comigo",
        "Modo Debug" => "Modo &Debug",
        "Cancelar Debug" => "Cancelar &Debug",
        "Modo Trash" => "Modo Tras&h",
        "Palavrões" => "Pala&vrões",
        crate::hotkey::LABEL => "Atalho Ctrl+Alt+&J",
        "Modo Padrinho" => "Modo Padr&inho",
        "Sempre no topo" => "Sempre &no topo",
        "Som" => "&Som",
        "Mostrar Jorge" => "&Mostrar Jorge",
        "Iniciar com o Windows" => "Iniciar com o &Windows",
        "Bug" => "&Bug",
        "Revisão de código" => "&Revisão de código",
        "Decisão técnica" => "&Decisão técnica",
        "Pequeno" => "&Pequeno",
        "Médio" => "&Médio",
        "Grande" => "&Grande",
        "Estátua" => "&Estátua",
        "Passeador" => "&Passeador",
        "Explorador" => "E&xplorador",
        other => other,
    };
    marked.to_string()
}

fn item(id: usize, label: &str, checked: bool) -> Entry {
    Entry::Item {
        id,
        label: mnemonic(label),
        checked,
    }
}

fn entries(m: &Model, debug: Option<&Debug>) -> Vec<Entry> {
    let mut out = Vec::new();
    if m.saving {
        out.push(Entry::Note("Salvando preferências...".into()));
    }
    if let Some(paused) = &m.paused {
        out.push(Entry::Note(format!("Jorge está {paused}")));
    }
    if let Some(d) = debug {
        out.push(Entry::Note(d.question.clone()));
        out.push(item(d.next, "&Próximo passo", false));
        if !d.scripts.is_empty() {
            let scripts = d.scripts.iter();
            out.push(Entry::Sub(
                "&Qual roteiro",
                scripts.map(|&(id, name, on)| item(id, name, on)).collect(),
            ));
        }
        if let Some(back) = d.back {
            out.push(item(back, "Pergunta &anterior", false));
        }
        if let Some(note) = d.note {
            out.push(item(note, "Inc&luir resposta", false));
        }
        if let Some(copy) = d.copy {
            out.push(item(copy, "Copiar como Mar&kdown", false));
        }
        out.push(item(m.debug.0, m.debug.1, false));
        out.push(Entry::Separator);
    }
    out.push(item(m.talk, "Falar comigo", false));
    out.push(item(m.monitor, "&Escolher monitor", false));
    if debug.is_none() {
        out.push(item(m.debug.0, m.debug.1, false));
    }
    let group = |row: &[(usize, &'static str, bool); 3]| {
        row.iter()
            .map(|&(id, label, on)| item(id, label, on))
            .collect()
    };
    if m.paused.is_some() {
        out.push(item(m.pause.0, "Encerrar pa&usa", false));
    } else {
        out.push(Entry::Sub("Pa&usar", pause_entries(&m.pauses)));
    }
    out.push(Entry::Sub("&Tamanho", group(&m.sizes)));
    out.push(Entry::Sub("&Comportamento", group(&m.modes)));
    out.push(Entry::Separator);
    out.extend(
        m.switches
            .iter()
            .map(|&(id, label, on)| item(id, label, on)),
    );
    out.push(Entry::Separator);
    out.push(item(m.reset, "Voltar ao cant&o", false));
    out.push(item(m.quit, "Sai&r", false));
    out
}

unsafe fn build(entries: &[Entry]) -> HMENU {
    let menu = CreatePopupMenu();
    for entry in entries {
        match entry {
            Entry::Item { id, label, checked } => {
                let flags = MF_STRING | if *checked { MF_CHECKED } else { 0 };
                AppendMenuW(menu, flags, *id, w(label).as_ptr());
            }
            Entry::Note(text) => {
                AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, w(text).as_ptr());
            }
            Entry::Sub(label, children) => {
                // O submenu passa a ser do pai e morre junto com ele.
                let child = build(children);
                AppendMenuW(menu, MF_POPUP, child as usize, w(label).as_ptr());
            }
            Entry::Separator => {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
        }
    }
    menu
}

/// Há um leitor de tela ativo?
pub unsafe fn screen_reader_running() -> bool {
    let mut on: i32 = 0;
    SystemParametersInfoW(SPI_GETSCREENREADER, 0, (&mut on as *mut i32).cast(), 0) != 0 && on != 0
}

/// Mostra o menu e devolve o comando escolhido. Roda um laço modal: chame sem
/// nenhum estado emprestado.
pub unsafe fn show(owner: HWND, model: &Model, debug: Option<&Debug>, at: POINT) -> Option<usize> {
    track(owner, &entries(model, debug), at, TPM_BOTTOMALIGN)
}

/// Mostra um menu e devolve o id escolhido.
unsafe fn track(owner: HWND, entries: &[Entry], at: POINT, align: u32) -> Option<usize> {
    let menu = build(entries);
    if menu.is_null() {
        return None;
    }
    // Sem isto o menu não recebe o teclado nem fecha ao clicar fora.
    let previous = GetForegroundWindow();
    SetForegroundWindow(owner);
    let id = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | align,
        at.x,
        at.y,
        0,
        owner,
        null(),
    );
    PostMessageW(owner, WM_NULL, 0, 0);
    DestroyMenu(menu);
    // Fechado sem clicar em outro app: o foco volta para onde estava.
    if !previous.is_null() && GetForegroundWindow() == owner {
        SetForegroundWindow(previous);
    }
    (id > 0).then_some(id as usize)
}

fn pause_entries(pauses: &[(usize, &'static str)]) -> Vec<Entry> {
    pauses
        .iter()
        .map(|&(id, label)| item(id, label, false))
        .collect()
}

/// Por quanto tempo pausar; aberto pelo painel.
pub unsafe fn choose_pause(
    owner: HWND,
    pauses: &[(usize, &'static str)],
    at: POINT,
) -> Option<usize> {
    track(owner, &pause_entries(pauses), at, TPM_BOTTOMALIGN)
}

/// Select against one immutable snapshot, so a display change cannot retarget
/// an index while the native menu is pumping messages.
pub unsafe fn choose_monitor(
    owner: HWND,
    monitors: &[crate::system::Monitor],
    selected: Option<&str>,
    at: POINT,
) -> Option<usize> {
    if monitors.is_empty() {
        return None;
    }
    let entries: Vec<_> = monitors
        .iter()
        .enumerate()
        .map(|(index, monitor)| Entry::Item {
            id: index + 1,
            label: format!(
                "Monitor {}{} — {}",
                index + 1,
                if monitor.primary { " (principal)" } else { "" },
                monitor.device.trim_start_matches(r"\\.\")
            ),
            checked: selected == Some(monitor.device.as_str()),
        })
        .collect();
    track(owner, &entries, at, 0)?
        .checked_sub(1)
        .filter(|&index| index < monitors.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        Model {
            talk: 1,
            debug: (2, "Cancelar Debug"),
            monitor: 40,
            pause: (50, "Pausar"),
            pauses: [
                (51, "Por &30 minutos"),
                (52, "Por &1 hora"),
                (53, "&Até eu encerrar"),
            ],
            paused: None,
            sizes: [
                (3, "Pequeno", false),
                (4, "Médio", true),
                (5, "Grande", false),
            ],
            modes: [
                (6, "Estátua", false),
                (7, "Passeador", true),
                (8, "Explorador", false),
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
            .map(|(i, label)| (9 + i, label, false))
            .collect(),
            reset: 20,
            quit: 21,
            trash: false,
            godfather: false,
            saving: false,
        }
    }

    fn check_level(level: &[Entry]) {
        let mut used = Vec::new();
        for entry in level {
            let label = match entry {
                Entry::Item { label, .. } => label.as_str(),
                Entry::Sub(label, children) => {
                    check_level(children);
                    label
                }
                Entry::Note(_) | Entry::Separator => continue,
            };
            let key = label
                .split_once('&')
                .and_then(|(_, rest)| rest.chars().next())
                .unwrap_or_else(|| panic!("sem atalho: {label}"))
                .to_lowercase()
                .to_string();
            assert!(!used.contains(&key), "atalho repetido: {label}");
            used.push(key);
        }
    }

    #[test]
    fn every_option_has_a_unique_mnemonic() {
        check_level(&entries(&model(), None));
        let debug = Debug {
            question: "1/5: E aí?".into(),
            next: 30,
            back: Some(31),
            note: Some(32),
            copy: Some(33),
            scripts: vec![
                (34, "Bug", true),
                (35, "Revisão de código", false),
                (36, "Decisão técnica", false),
            ],
        };
        let with_debug = entries(&model(), Some(&debug));
        check_level(&with_debug);
        assert_eq!(with_debug[0], Entry::Note("1/5: E aí?".into()));
        let paused = Model {
            paused: Some("pausado até 15:30".into()),
            ..model()
        };
        let paused = entries(&paused, Some(&debug));
        check_level(&paused);
        assert_eq!(
            paused[0],
            Entry::Note("Jorge está pausado até 15:30".into())
        );
    }
}
