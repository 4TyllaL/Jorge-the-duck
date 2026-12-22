//! Atomic, commit-first configuration persistence (`key=value`).
//! Modeled after !StayAlone's `src/config/commit.rs`:
//! - Writes to a temporary file in the same directory and renames atomically.
//! - Only mutates in-memory config AFTER disk persistence succeeds.
//! - Never silently swallows write errors.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};

const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "JorgeTheDuck";
const DATA_DIR: &str = "JorgeTheDuck";

// Nomes de antes de o produto se chamar Jorge the Duck, só para migrar.
const LEGACY_RUN_VALUE_NAME: &str = "DuckDebugging";
const LEGACY_DATA_DIR: &str = "DuckDebugging";

/// Tamanho do pato na tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    /// Pixels de tela por pixel do desenho a 96 DPI.
    pub fn base_scale(self) -> u32 {
        match self {
            Size::Small => 2,
            Size::Medium => 4,
            Size::Large => 6,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Medium => "medium",
            Size::Large => "large",
        }
    }
}

/// Quanto o pato faz sozinho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Behavior {
    Statue,
    #[default]
    Walker,
    Explorer,
}

impl Behavior {
    fn key(self) -> &'static str {
        match self {
            Behavior::Statue => "statue",
            Behavior::Walker => "walker",
            Behavior::Explorer => "explorer",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub always_on_top: bool,
    pub sound_enabled: bool,
    pub visible: bool,
    pub trash_mode: bool,
    /// Palavrões no Modo Trash; só com pedido explícito.
    pub swearing: bool,
    pub size: Size,
    pub behavior: Behavior,
    /// O arquivo existe mas não pôde ser lido nem copiado: nada é gravado por
    /// cima dele nesta sessão. Não vai para o arquivo.
    pub locked: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            always_on_top: true,
            sound_enabled: false, // Disabled by default per product brief.
            visible: true,
            trash_mode: false, // Must be explicitly enabled by the user.
            swearing: false,
            size: Size::Medium,
            behavior: Behavior::Walker,
            locked: false,
        }
    }
}

impl Config {
    pub fn serialize(&self) -> String {
        let mut out = String::new();
        if let Some(x) = self.x {
            out.push_str(&format!("x={x}\n"));
        }
        if let Some(y) = self.y {
            out.push_str(&format!("y={y}\n"));
        }
        out.push_str(&format!("always_on_top={}\n", self.always_on_top));
        out.push_str(&format!("sound_enabled={}\n", self.sound_enabled));
        out.push_str(&format!("visible={}\n", self.visible));
        out.push_str(&format!("trash_mode={}\n", self.trash_mode));
        out.push_str(&format!("swearing={}\n", self.swearing));
        out.push_str(&format!("size={}\n", self.size.key()));
        out.push_str(&format!("behavior={}\n", self.behavior.key()));
        out
    }

    pub fn parse(content: &str) -> Self {
        let mut cfg = Self::default();
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            match (key.trim(), val.trim()) {
                ("x", v) => cfg.x = v.parse::<i32>().ok(),
                ("y", v) => cfg.y = v.parse::<i32>().ok(),
                ("always_on_top", v) => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.always_on_top = b;
                    }
                }
                ("sound_enabled", v) => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.sound_enabled = b;
                    }
                }
                ("visible", v) => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.visible = b;
                    }
                }
                ("trash_mode", v) => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.trash_mode = b;
                    }
                }
                ("swearing", v) => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.swearing = b;
                    }
                }
                ("size", v) => {
                    if let Some(size) = [Size::Small, Size::Medium, Size::Large]
                        .into_iter()
                        .find(|s| s.key() == v)
                    {
                        cfg.size = size;
                    }
                }
                ("behavior", v) => {
                    if let Some(behavior) = [Behavior::Statue, Behavior::Walker, Behavior::Explorer]
                        .into_iter()
                        .find(|b| b.key() == v)
                    {
                        cfg.behavior = behavior;
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    /// Lê a configuração. O segundo valor é um aviso para mostrar ao usuário
    /// quando o arquivo existe mas não pôde ser usado.
    pub fn load() -> (Self, Option<String>) {
        match (config_path_in(DATA_DIR), config_path_in(LEGACY_DATA_DIR)) {
            (Some(current), Some(legacy)) => Self::load_preferring(&current, &legacy),
            _ => (Self::default(), None),
        }
    }

    /// Lê o arquivo atual; enquanto ele não existir, o da versão antiga, que
    /// nunca é alterado nem apagado.
    fn load_preferring(current: &Path, legacy: &Path) -> (Self, Option<String>) {
        Self::load_from(if current.exists() { current } else { legacy })
    }

    pub fn load_from(path: &Path) -> (Self, Option<String>) {
        let locked = || Self {
            locked: true,
            ..Self::default()
        };
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => {
                let warning = format!(
                    "Não foi possível ler a configuração ({e}). O Jorge abriu com o padrão \
                     e não vai gravar por cima do seu arquivo."
                );
                return (locked(), Some(warning));
            }
        };
        if let Ok(text) = std::str::from_utf8(&bytes) {
            // O Bloco de Notas pode gravar com BOM.
            let text = text.trim_start_matches('\u{feff}');
            if text.trim().is_empty() || has_known_key(text) {
                return (Self::parse(text), None);
            }
        }
        let backup = path.with_extension("cfg.invalido");
        match fs::write(&backup, &bytes) {
            Ok(()) => {
                let warning = format!(
                    "A configuração estava corrompida e o Jorge voltou ao padrão. \
                     O arquivo original foi guardado em {}.",
                    backup.display()
                );
                (Self::default(), Some(warning))
            }
            Err(e) => {
                let warning = format!(
                    "A configuração está corrompida e não foi possível guardar uma cópia \
                     ({e}). O arquivo não será alterado."
                );
                (locked(), Some(warning))
            }
        }
    }

    /// Grava de forma atômica e só muda `self` se o disco aceitou.
    pub fn commit<F>(&mut self, update: F) -> Result<(), String>
    where
        F: FnOnce(&mut Config),
    {
        let path = config_path_in(DATA_DIR).ok_or_else(|| {
            "Não foi possível localizar a pasta APPDATA para salvar a configuração.".to_string()
        })?;
        self.commit_to(&path, update)
    }

    pub fn commit_to<F>(&mut self, path: &Path, update: F) -> Result<(), String>
    where
        F: FnOnce(&mut Config),
    {
        if self.locked {
            return Err(
                "A configuração não pôde ser lida ao abrir, então nada será \
                        gravado por cima dela. Feche e abra o Jorge de novo."
                    .to_string(),
            );
        }
        let mut candidate = self.clone();
        update(&mut candidate);
        atomic_write(path, candidate.serialize().as_bytes())?;
        *self = candidate;
        Ok(())
    }
}

fn has_known_key(text: &str) -> bool {
    const KEYS: [&str; 9] = [
        "x",
        "y",
        "always_on_top",
        "sound_enabled",
        "visible",
        "trash_mode",
        "swearing",
        "size",
        "behavior",
    ];
    text.lines()
        .filter_map(|line| line.split_once('='))
        .any(|(key, _)| KEYS.contains(&key.trim()))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Não foi possível criar a pasta de configuração: {e}"))?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    let written = fs::File::create(&tmp).and_then(|mut file| {
        file.write_all(bytes)?;
        file.sync_all()
    });
    // No Windows, `rename` substitui o destino de uma vez. Se falhar, o arquivo
    // antigo continua onde estava: ele nunca é apagado antes.
    let result = written.and_then(|()| fs::rename(&tmp, path));
    result.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Não foi possível salvar a configuração: {e}")
    })
}

fn config_path_in(dir: &str) -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(dir).join("config.cfg"))
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Check whether "Iniciar com o Windows" is enabled for the current user.
pub fn is_startup_enabled() -> bool {
    run_value_exists(RUN_VALUE_NAME)
}

/// Se a versão antiga iniciava com o Windows, registra esta no lugar. A entrada
/// antiga só sai depois que a nova foi gravada.
pub fn migrate_startup() -> Result<(), String> {
    if !run_value_exists(LEGACY_RUN_VALUE_NAME) {
        return Ok(());
    }
    write_run_value(RUN_VALUE_NAME, true)?;
    write_run_value(LEGACY_RUN_VALUE_NAME, false)
}

fn run_value_exists(name: &str) -> bool {
    unsafe {
        let subkey = to_wide(RUN_KEY_PATH);
        let value = to_wide(name);
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut size: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            value.as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            &mut size,
        );
        RegCloseKey(hkey);
        status == 0 && size > 0
    }
}

/// Enable or disable per-user Windows startup (no admin rights required).
pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    write_run_value(RUN_VALUE_NAME, enabled)
}

fn write_run_value(name: &str, enabled: bool) -> Result<(), String> {
    unsafe {
        let subkey = to_wide(RUN_KEY_PATH);
        let value = to_wide(name);
        let mut hkey: HKEY = null_mut();
        let open_err = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey);
        if open_err != 0 {
            return Err(format!(
                "Não foi possível abrir o registro de inicialização do Windows (código {open_err})."
            ));
        }
        let result = if enabled {
            match std::env::current_exe() {
                Ok(exe) => {
                    let quoted = format!("\"{}\"", exe.display());
                    let wide = to_wide(&quoted);
                    let byte_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
                    let rc = RegSetValueExW(
                        hkey,
                        value.as_ptr(),
                        0,
                        REG_SZ,
                        wide.as_ptr() as *const u8,
                        byte_len,
                    );
                    if rc == 0 {
                        Ok(())
                    } else {
                        Err(format!(
                            "Não foi possível ativar a inicialização automática (código {rc})."
                        ))
                    }
                }
                Err(e) => Err(format!("Não foi possível localizar o executável: {e}")),
            }
        } else {
            let rc = RegDeleteValueW(hkey, value.as_ptr());
            // ERROR_FILE_NOT_FOUND (2) is fine when already absent.
            if rc == 0 || rc == 2 {
                Ok(())
            } else {
                Err(format!(
                    "Não foi possível desativar a inicialização automática (código {rc})."
                ))
            }
        };
        RegCloseKey(hkey);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let p = std::env::temp_dir().join(format!("duck-dbg-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn defaults_have_sound_and_trash_disabled() {
        let cfg = Config::default();
        assert!(!cfg.sound_enabled);
        assert!(!cfg.trash_mode);
        assert!(cfg.always_on_top);
        assert!(cfg.visible);
    }

    #[test]
    fn round_trip_commit_to_disk() {
        let dir = TempDir::new("commit");
        let path = dir.0.join("config.cfg");
        let mut cfg = Config::default();
        cfg.commit_to(&path, |c| {
            c.x = Some(-420);
            c.y = Some(180);
            c.trash_mode = true;
            c.always_on_top = false;
        })
        .unwrap();
        let reloaded = Config::load_from(&path).0;
        assert_eq!(reloaded, cfg);
    }

    #[test]
    fn failed_commit_does_not_mutate_in_memory_state() {
        let dir = TempDir::new("fail");
        // Point path at an existing directory so write/rename fails deterministically.
        let bad_path = dir.0.join("is_a_dir");
        fs::create_dir_all(&bad_path).unwrap();
        let mut cfg = Config::default();
        let res = cfg.commit_to(&bad_path, |c| c.sound_enabled = true);
        assert!(res.is_err());
        assert!(
            !cfg.sound_enabled,
            "memory must stay unchanged on failed save"
        );
    }

    #[test]
    fn size_round_trips_and_defaults_to_medium() {
        assert_eq!(Config::parse("").size, Size::Medium);
        assert_eq!(Config::parse("size=enorme").size, Size::Medium);
        for size in [Size::Small, Size::Medium, Size::Large] {
            let cfg = Config {
                size,
                ..Config::default()
            };
            assert_eq!(Config::parse(&cfg.serialize()).size, size);
        }
    }

    #[test]
    fn a_failed_replace_keeps_the_old_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = TempDir::new("locked");
        let path = dir.0.join("config.cfg");
        fs::write(&path, "x=10\n").unwrap();
        // Aberto sem permitir exclusão: o `rename` por cima falha.
        let guard = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        let mut cfg = Config::default();
        assert!(cfg.commit_to(&path, |c| c.x = Some(99)).is_err());
        assert_eq!(cfg.x, None);
        drop(guard);
        assert_eq!(fs::read_to_string(&path).unwrap(), "x=10\n");
        assert_eq!(
            fs::read_dir(&dir.0).unwrap().count(),
            1,
            "sobrou temporário"
        );
    }

    #[test]
    fn corrupted_config_is_backed_up_before_being_replaced() {
        for junk in [
            b"\x00\x00\x00\x00".as_slice(),
            b"<html>oi</html>",
            b"\xff\xfe",
        ] {
            let dir = TempDir::new("junk");
            let path = dir.0.join("config.cfg");
            fs::write(&path, junk).unwrap();
            let (cfg, warning) = Config::load_from(&path);
            assert!(warning.is_some() && !cfg.locked);
            assert_eq!(fs::read(path.with_extension("cfg.invalido")).unwrap(), junk);
        }
    }

    #[test]
    fn unreadable_config_is_never_overwritten() {
        let dir = TempDir::new("noread");
        // Uma pasta no lugar do arquivo: existe, mas não se lê.
        let path = dir.0.join("config.cfg");
        fs::create_dir(&path).unwrap();
        let (mut cfg, warning) = Config::load_from(&path);
        assert!(warning.is_some() && cfg.locked);
        assert!(cfg.commit_to(&dir.0.join("outro.cfg"), |_| {}).is_err());
    }

    #[test]
    fn a_bom_does_not_hide_the_first_setting() {
        let dir = TempDir::new("bom");
        let path = dir.0.join("config.cfg");
        fs::write(&path, "\u{feff}x=7\n").unwrap();
        assert_eq!(Config::load_from(&path).0.x, Some(7));
    }

    #[test]
    fn legacy_config_is_read_until_the_new_one_exists() {
        let dir = TempDir::new("legacy");
        let current = dir.0.join("new.cfg");
        let legacy = dir.0.join("old.cfg");
        fs::write(&legacy, "x=10\ny=20\n").unwrap();
        let (cfg, _) = Config::load_preferring(&current, &legacy);
        assert_eq!((cfg.x, cfg.y), (Some(10), Some(20)));
        fs::write(&current, "x=30\n").unwrap();
        assert_eq!(Config::load_preferring(&current, &legacy).0.x, Some(30));
        assert_eq!(fs::read_to_string(&legacy).unwrap(), "x=10\ny=20\n");
    }

    #[test]
    fn swearing_is_off_until_asked_and_round_trips() {
        assert!(!Config::parse("trash_mode=true\n").swearing);
        let cfg = Config {
            swearing: true,
            ..Config::default()
        };
        assert!(Config::parse(&cfg.serialize()).swearing);
    }

    #[test]
    fn behavior_round_trips() {
        for behavior in [Behavior::Statue, Behavior::Walker, Behavior::Explorer] {
            let cfg = Config {
                behavior,
                ..Config::default()
            };
            assert_eq!(Config::parse(&cfg.serialize()).behavior, behavior);
        }
    }

    #[test]
    fn parse_ignores_unknown_and_invalid_lines() {
        let raw = "# comment\nfoo=bar\nx=notanint\nalways_on_top=false\ntrash_mode=true\n";
        let cfg = Config::parse(raw);
        assert_eq!(cfg.x, None);
        assert!(!cfg.always_on_top);
        assert!(cfg.trash_mode);
        assert!(!cfg.sound_enabled);
    }
}
