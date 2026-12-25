//! Atomic, commit-first configuration persistence (`key=value`).
//! Modeled after !StayAlone's `src/config/commit.rs`:
//! - Writes to a temporary file in the same directory and renames atomically.
//! - Only mutates in-memory config AFTER disk persistence succeeds.
//! - Never silently swallows write errors.

use std::fs;
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::Duration;

use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::Storage::FileSystem::SearchPathW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RRF_RT_REG_SZ,
};

const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "JorgeTheDuck";
const DATA_DIR: &str = "JorgeTheDuck";

/// O arquivo do Jorge tem uns 150 bytes.
const MAX_FILE_BYTES: u64 = 64 * 1024;
/// Faixa das coordenadas de janela no Windows.
const COORDINATES: std::ops::RangeInclusive<i32> = -32_768..=32_767;
/// Quantas cópias inválidas ou temporários convivem na pasta.
const MAX_COPIES: u32 = 10;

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
    /// GDI device name of the chosen residence monitor. Missing means automatic.
    pub monitor: Option<String>,
    pub always_on_top: bool,
    pub sound_enabled: bool,
    pub visible: bool,
    pub trash_mode: bool,
    /// Palavrões no Modo Trash; só com pedido explícito.
    pub swearing: bool,
    /// Terno, chapéu e charuto. Um temperamento por vez: exclui o Modo Trash.
    pub godfather: bool,
    /// Atalho global para o Modo Debug; só com pedido explícito.
    pub hotkey: bool,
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
            monitor: None,
            always_on_top: true,
            sound_enabled: false, // Disabled by default per product brief.
            visible: true,
            trash_mode: false, // Must be explicitly enabled by the user.
            swearing: false,
            godfather: false,
            hotkey: false,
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
        if let Some(monitor) = &self.monitor {
            out.push_str(&format!("monitor={monitor}\n"));
        }
        out.push_str(&format!("always_on_top={}\n", self.always_on_top));
        out.push_str(&format!("sound_enabled={}\n", self.sound_enabled));
        out.push_str(&format!("visible={}\n", self.visible));
        out.push_str(&format!("trash_mode={}\n", self.trash_mode));
        out.push_str(&format!("swearing={}\n", self.swearing));
        out.push_str(&format!("godfather={}\n", self.godfather));
        out.push_str(&format!("hotkey={}\n", self.hotkey));
        out.push_str(&format!("size={}\n", self.size.key()));
        out.push_str(&format!("behavior={}\n", self.behavior.key()));
        out
    }

    /// Lê o texto inteiro ou nada: aproveitar só parte dele faria a próxima
    /// gravação apagar o resto. Chaves ausentes ficam no padrão.
    pub fn parse(content: &str) -> Result<Self, String> {
        let mut cfg = Self::default();
        let mut seen: Vec<&str> = Vec::new();
        for (number, line) in content.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = |what| format!("linha {}: {what}", number + 1);
            let Some((key, val)) = line.split_once('=') else {
                return Err(bad("não é chave=valor"));
            };
            let (key, val) = (key.trim(), val.trim());
            if seen.contains(&key) {
                return Err(bad("chave repetida"));
            }
            seen.push(key);
            let flag = || {
                val.parse::<bool>()
                    .map_err(|_| bad("esperava true ou false"))
            };
            let coordinate = || {
                val.parse::<i32>()
                    .ok()
                    .filter(|n| COORDINATES.contains(n))
                    .ok_or_else(|| bad("posição fora do limite"))
            };
            match key {
                "x" => cfg.x = Some(coordinate()?),
                "y" => cfg.y = Some(coordinate()?),
                "monitor" => {
                    let prefix = r"\\.\DISPLAY";
                    if !val.strip_prefix(prefix).is_some_and(|suffix| {
                        !suffix.is_empty()
                            && suffix.len() <= 10
                            && suffix.bytes().all(|b| b.is_ascii_digit())
                    }) {
                        return Err(bad("monitor inválido"));
                    }
                    cfg.monitor = Some(val.to_string());
                }
                "always_on_top" => cfg.always_on_top = flag()?,
                "sound_enabled" => cfg.sound_enabled = flag()?,
                "visible" => cfg.visible = flag()?,
                "trash_mode" => cfg.trash_mode = flag()?,
                "swearing" => cfg.swearing = flag()?,
                "godfather" => cfg.godfather = flag()?,
                "hotkey" => cfg.hotkey = flag()?,
                "size" => {
                    cfg.size = [Size::Small, Size::Medium, Size::Large]
                        .into_iter()
                        .find(|s| s.key() == val)
                        .ok_or_else(|| bad("tamanho desconhecido"))?;
                }
                "behavior" => {
                    cfg.behavior = [Behavior::Statue, Behavior::Walker, Behavior::Explorer]
                        .into_iter()
                        .find(|b| b.key() == val)
                        .ok_or_else(|| bad("comportamento desconhecido"))?;
                }
                _ => return Err(bad("chave desconhecida")),
            }
        }
        cfg.trash_mode &= !cfg.godfather;
        // Sem o Modo Trash os palavrões não têm efeito: não aparecem ligados.
        cfg.swearing &= cfg.trash_mode;
        Ok(cfg)
    }

    /// Lê a configuração. O segundo valor é um aviso para mostrar ao usuário
    /// quando o arquivo existe mas não pôde ser usado.
    pub fn load() -> (Self, Option<String>) {
        match (config_path_in(DATA_DIR), config_path_in(LEGACY_DATA_DIR)) {
            (Some(current), Some(legacy)) => {
                remove_stale_temps(&current, Duration::from_secs(24 * 60 * 60));
                Self::load_preferring(&current, &legacy)
            }
            _ => (Self::default(), None),
        }
    }

    /// Lê o arquivo atual; enquanto ele não existir, o da versão antiga, que
    /// nunca é alterado nem apagado.
    fn load_preferring(current: &Path, legacy: &Path) -> (Self, Option<String>) {
        // Na dúvida (erro ao consultar) fica com o atual: `load_from` trata o
        // erro sem gravar por cima.
        let missing = matches!(current.try_exists(), Ok(false));
        Self::load_from(if missing { legacy } else { current })
    }

    pub fn load_from(path: &Path) -> (Self, Option<String>) {
        let locked = |warning: String| {
            let cfg = Self {
                locked: true,
                ..Self::default()
            };
            (cfg, Some(warning))
        };
        let mut bytes = Vec::new();
        let read = fs::File::open(path)
            .and_then(|file| file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes));
        match read {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Self::default(), None),
            Err(e) => {
                return locked(format!(
                    "Não foi possível ler a configuração ({e}). O Jorge abriu com o padrão \
                     e não vai gravar por cima do seu arquivo."
                ));
            }
        }
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return locked(format!(
                "A configuração em {} é grande demais para ser do Jorge. Ele abriu com o \
                 padrão e não vai gravar por cima dela.",
                path.display()
            ));
        }
        // O Bloco de Notas pode gravar com BOM.
        let parsed = std::str::from_utf8(&bytes)
            .map_err(|_| "não é um arquivo de texto".to_string())
            .and_then(|text| Self::parse(text.trim_start_matches('\u{feff}')));
        let reason = match parsed {
            Ok(cfg) => return (cfg, None),
            Err(reason) => reason,
        };
        match keep_copy(path, &bytes) {
            Ok(backup) => (
                Self::default(),
                Some(format!(
                    "A configuração é inválida ({reason}) e o Jorge voltou ao padrão. \
                     O arquivo original foi guardado em {}.",
                    backup.display()
                )),
            ),
            Err(e) => locked(format!(
                "A configuração é inválida ({reason}) e não foi possível guardar uma cópia \
                 ({e}). O arquivo não será alterado."
            )),
        }
    }

    /// Resolve o destino uma vez, antes de iniciar o worker de persistência.
    pub fn path() -> Result<PathBuf, String> {
        config_path_in(DATA_DIR).ok_or_else(|| {
            "Não foi possível localizar a pasta APPDATA para salvar a configuração.".to_string()
        })
    }

    /// Grava de forma atômica e só muda `self` se o disco aceitou.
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

/// Guarda `bytes` ao lado de `path` sem sobrescrever cópia anterior. Se uma
/// igual já existe, devolve essa.
fn keep_copy(path: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    for n in 0..MAX_COPIES {
        let backup = match n {
            0 => path.with_extension("cfg.invalido"),
            n => path.with_extension(format!("cfg.invalido.{n}")),
        };
        match create_and_write(&backup, bytes) {
            Ok(()) => return Ok(backup),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if fs::read(&backup).is_ok_and(|old| old == bytes) {
                    return Ok(backup);
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("já há cópias demais guardadas"))
}

/// Cria um arquivo novo: nunca abre um que já existe, nem segue um link.
fn create_and_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if written.is_err() {
        drop(file);
        let _ = fs::remove_file(path);
    }
    written
}

/// Grava o conteúdo num temporário novo ao lado de `path`.
fn write_temp(path: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let pid = std::process::id();
    for n in 0..MAX_COPIES {
        let tmp = path.with_extension(format!("tmp-{pid}-{n}"));
        match create_and_write(&tmp, bytes) {
            Ok(()) => return Ok(tmp),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("há temporários demais na pasta"))
}

/// Apaga temporários que uma queda deixou para trás. Só arquivos com o nome
/// exato que o Jorge usa e parados há mais de `min_age`.
fn remove_stale_temps(path: &Path, min_age: Duration) {
    let (Some(dir), Some(stem)) = (path.parent(), path.file_stem().and_then(|s| s.to_str())) else {
        return;
    };
    let prefix = format!("{stem}.tmp");
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let ours = |name: &str| match name.strip_prefix(&prefix) {
        // Atual: `tmp-<pid>-<n>`. Versões anteriores: `tmp.<pid>`.
        Some(rest) => match rest.split_at_checked(1) {
            Some(("-", ids)) => ids
                .split_once('-')
                .is_some_and(|(pid, n)| digits(pid) && digits(n)),
            Some((".", pid)) => digits(pid),
            _ => false,
        },
        None => false,
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_str().is_some_and(ours) {
            continue;
        }
        // `metadata` da entrada não segue link: só arquivo comum sai.
        let old = entry.metadata().is_ok_and(|m| {
            m.is_file()
                && m.modified()
                    .is_ok_and(|t| t.elapsed().is_ok_and(|age| age >= min_age))
        });
        if old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Não foi possível criar a pasta de configuração: {e}"))?;
    }
    // No Windows, `rename` substitui o destino de uma vez. Se falhar, o arquivo
    // antigo continua onde estava: ele nunca é apagado antes.
    let result = write_temp(path, bytes).and_then(|tmp| {
        rename_retrying(&tmp, path).inspect_err(|_| {
            let _ = fs::remove_file(&tmp);
        })
    });
    result.map_err(|e| format!("Não foi possível salvar a configuração: {e}"))
}

/// `rename` falha enquanto outro programa (antivírus, backup, sincronização)
/// segura o destino sem permitir a troca. Costuma ser questão de milissegundos,
/// então tenta de novo antes de incomodar o usuário (no máximo ~300 ms).
fn rename_retrying(from: &Path, to: &Path) -> std::io::Result<()> {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    for attempt in 1..=6 {
        match fs::rename(from, to) {
            Err(e) if matches!(e.raw_os_error(), Some(ACCESS_DENIED | SHARING_VIOLATION)) => {
                std::thread::sleep(std::time::Duration::from_millis(attempt * 15));
            }
            result => return result,
        }
    }
    fs::rename(from, to)
}

fn config_path_in(dir: &str) -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(dir).join("config.cfg"))
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Só para os testes: troca a chave `Run` por uma isolada, para que abrir o app
/// num script não leia nem altere a inicialização de quem está testando.
pub const TEST_RUN_KEY_VAR: &str = "JORGE_TEST_RUN_KEY";
/// A variável não aponta para nenhum outro lugar do Registro.
const TEST_RUN_KEY_PREFIX: &str = "Software\\JorgeTheDuckTeste-";

fn run_key_from(test_key: Option<std::ffi::OsString>) -> Result<String, String> {
    let Some(test_key) = test_key else {
        return Ok(RUN_KEY_PATH.to_string());
    };
    match test_key.to_str() {
        Some(key)
            if key
                .strip_prefix(TEST_RUN_KEY_PREFIX)
                .is_some_and(|tail| !tail.is_empty() && !tail.contains(['\\', '\0'])) =>
        {
            Ok(key.to_string())
        }
        // Valor errado não pode cair na chave real sem ninguém perceber.
        _ => Err(format!(
            "{TEST_RUN_KEY_VAR} inválida: a inicialização automática não foi lida nem alterada."
        )),
    }
}

fn run_key() -> Result<String, String> {
    run_key_from(std::env::var_os(TEST_RUN_KEY_VAR))
}

/// Check whether "Iniciar com o Windows" is enabled for the current user.
pub fn is_startup_enabled() -> bool {
    run_key().is_ok_and(|key| enabled_in(&key))
}

/// Enable or disable per-user Windows startup (no admin rights required).
pub fn set_startup_enabled(enabled: bool) -> Result<(), String> {
    let key = run_key()?;
    if enabled {
        write_run_value(&key, RUN_VALUE_NAME, Some(&this_exe()?))
    } else {
        write_run_value(&key, RUN_VALUE_NAME, None)
    }
}

/// Se a versão antiga iniciava com o Windows, registra esta no lugar. A entrada
/// antiga só sai depois que a nova foi gravada.
pub fn migrate_startup() -> Result<(), String> {
    migrate_in(&run_key()?, &this_exe()?)
}

/// Se a linha registrada não abre nada (pasta movida, texto quebrado), registra
/// este executável.
pub fn repair_startup() -> Result<(), String> {
    repair_in(&run_key()?, &this_exe()?)
}

fn this_exe() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| format!("Não foi possível localizar o executável: {e}"))
}

/// Ligado só se há um comando que o Windows consegue abrir.
fn enabled_in(key: &str) -> bool {
    read_run_value(key, RUN_VALUE_NAME)
        .is_some_and(|command| command_target(&command, probe_file) != Target::Missing)
}

fn migrate_in(key: &str, exe: &Path) -> Result<(), String> {
    if !run_value_exists(key, LEGACY_RUN_VALUE_NAME) {
        return Ok(());
    }
    write_run_value(key, RUN_VALUE_NAME, Some(exe))?;
    write_run_value(key, LEGACY_RUN_VALUE_NAME, None)
}

fn repair_in(key: &str, exe: &Path) -> Result<(), String> {
    match read_run_value(key, RUN_VALUE_NAME) {
        Some(command) if command_target(&command, probe_file) == Target::Missing => {
            write_run_value(key, RUN_VALUE_NAME, Some(exe))
        }
        _ => Ok(()),
    }
}

/// O programa que uma linha de comando abriria.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Found,
    Missing,
    /// Não deu para saber (rede fora, acesso negado): não se mexe.
    Unknown,
}

/// Procura o programa como o `CreateProcess`: entre aspas, o nome vai até a
/// próxima aspa; sem aspas, cada trecho antes de um espaço é tentado em ordem.
fn command_target(command: &str, probe: impl Fn(&str) -> Target) -> Target {
    let line = command.trim_start_matches([' ', '\t']);
    let names: Vec<&str> = match line.strip_prefix('"') {
        Some(rest) => vec![rest.split('"').next().unwrap_or(rest)],
        None => line
            .match_indices([' ', '\t'])
            .map(|(at, _)| &line[..at])
            .chain([line])
            .collect(),
    };
    let mut result = Target::Missing;
    for name in names.into_iter().filter(|n| !n.is_empty()) {
        let has_extension = Path::new(name).extension().is_some();
        let with_exe = (!has_extension).then(|| format!("{name}.exe"));
        for candidate in std::iter::once(name).chain(with_exe.as_deref()) {
            match probe(candidate) {
                Target::Found => return Target::Found,
                Target::Unknown => result = Target::Unknown,
                Target::Missing => {}
            }
        }
    }
    result
}

fn probe_file(name: &str) -> Target {
    // Só o nome, sem pasta: o Windows procura nas pastas do sistema e no `PATH`.
    if !name.contains(['\\', '/', ':']) {
        let wide = to_wide(name);
        let found = unsafe {
            SearchPathW(
                std::ptr::null(),
                wide.as_ptr(),
                std::ptr::null(),
                0,
                null_mut(),
                null_mut(),
            )
        };
        return if found > 0 {
            Target::Found
        } else {
            Target::Missing
        };
    }
    match fs::metadata(name) {
        Ok(meta) if meta.is_file() => Target::Found,
        Ok(_) => Target::Missing,
        // Arquivo, pasta ou nome que não existem. O resto fica em dúvida.
        Err(e) if matches!(e.raw_os_error(), Some(2 | 3 | 123 | 161)) => Target::Missing,
        Err(_) => Target::Unknown,
    }
}

fn read_run_value(key: &str, name: &str) -> Option<String> {
    let subkey = to_wide(key);
    let value = to_wide(name);
    let mut data = [0u16; 1024];
    let mut size = std::mem::size_of_val(&data) as u32;
    // `RegGetValueW` garante o terminador. Sem `RRF_NOEXPAND`, um `REG_EXPAND_SZ`
    // chega expandido e passa como `REG_SZ`; o valor gravado não muda. Os outros
    // tipos são recusados.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let len = data.iter().position(|&c| c == 0)?;
    (status == 0).then(|| String::from_utf16_lossy(&data[..len]))
}

fn run_value_exists(key: &str, name: &str) -> bool {
    unsafe {
        let subkey = to_wide(key);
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

fn write_run_value(key: &str, name: &str, exe: Option<&Path>) -> Result<(), String> {
    unsafe {
        let subkey = to_wide(key);
        let value = to_wide(name);
        let mut hkey: HKEY = null_mut();
        // Ligar cria a chave que faltar; desligar não cria nada.
        let open_err = if exe.is_some() {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                null_mut(),
            )
        } else {
            match RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey) {
                // Sem a chave não há o que desligar.
                ERROR_FILE_NOT_FOUND => return Ok(()),
                other => other,
            }
        };
        if open_err != 0 {
            return Err(format!(
                "Não foi possível abrir o registro de inicialização do Windows (código {open_err})."
            ));
        }
        let result = if let Some(exe) = exe {
            // Sem passar por texto: o caminho vai exatamente como é.
            let quote = u16::from(b'"');
            let wide: Vec<u16> = std::iter::once(quote)
                .chain(exe.as_os_str().encode_wide())
                .chain([quote, 0])
                .collect();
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

    #[test]
    fn monitor_preference_is_optional_round_trips_and_rejects_malformed_names() {
        assert!(Config::parse("x=12\ny=34\n").unwrap().monitor.is_none());
        let config = Config {
            monitor: Some(r"\\.\DISPLAY2".into()),
            ..Config::default()
        };
        assert_eq!(Config::parse(&config.serialize()).unwrap(), config);
        for invalid in [
            "monitor=",
            "monitor=DISPLAY2",
            "monitor=\\\\.\\DISPLAYabc",
            "monitor=\\\\.\\DISPLAY2=x",
            "monitor=\\\\.\\DISPLAY2\nmonitor=\\\\.\\DISPLAY3",
        ] {
            assert!(Config::parse(invalid).is_err(), "{invalid}");
        }
    }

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
    fn a_reader_holding_the_file_does_not_fail_the_save() {
        // Antivírus, backup e sincronização abrem o arquivo sem permitir que
        // ele seja substituído, mas soltam logo.
        use std::os::windows::fs::OpenOptionsExt;
        let dir = TempDir::new("reader");
        let path = dir.0.join("config.cfg");
        let mut cfg = Config::default();
        cfg.commit_to(&path, |c| c.x = Some(1)).unwrap();
        const SHARE_READ_WRITE: u32 = 3;
        let reader = fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ_WRITE)
            .open(&path)
            .unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(60));
            drop(reader);
        });
        let saved = cfg.commit_to(&path, |c| c.x = Some(2));
        release.join().unwrap();
        saved.unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains("x=2"));
    }

    /// Carrega `raw` e devolve a configuração, o aviso e a pasta usada.
    fn load_raw(name: &str, raw: &[u8]) -> (Config, Option<String>, TempDir) {
        let dir = TempDir::new(name);
        let path = dir.0.join("config.cfg");
        fs::write(&path, raw).unwrap();
        let (cfg, warning) = Config::load_from(&path);
        (cfg, warning, dir)
    }

    #[test]
    fn a_partly_valid_file_is_rejected_whole_and_preserved() {
        for (i, raw) in [
            "x=10\nsound_enabled=sim\n",
            "trash_mode=true\nsize=enorme\n",
            "behavior=voador\n",
            "x=abc\n",
            "x=2000000000\n",
            "y=-40000\n",
            "x=1\nx=2\n",
            "x=1\nvolume=9\n",
            "x=1\nlixo sem igual\n",
        ]
        .iter()
        .enumerate()
        {
            let (mut cfg, warning, dir) = load_raw(&format!("strict{i}"), raw.as_bytes());
            assert!(warning.is_some(), "aceitou {raw:?}");
            assert_eq!(cfg, Config::default(), "aproveitou parte de {raw:?}");
            let path = dir.0.join("config.cfg");
            // A próxima gravação não pode apagar o que o usuário tinha.
            cfg.commit_to(&path, |c| c.x = Some(5)).unwrap();
            let backup = fs::read_to_string(dir.0.join("config.cfg.invalido")).unwrap();
            assert_eq!(&backup, raw);
            assert_eq!(Config::load_from(&path).0.x, Some(5));
        }
    }

    #[test]
    fn a_valid_file_with_comments_and_missing_keys_loads_quietly() {
        for (i, raw) in ["", "  \n", "# oi\n\nx=-1920\r\n y = 32767 \n"]
            .iter()
            .enumerate()
        {
            let (_, warning, _dir) = load_raw(&format!("quiet{i}"), raw.as_bytes());
            assert_eq!(warning, None, "{raw:?}");
        }
    }

    #[test]
    fn an_oversized_file_is_left_alone() {
        let raw = "x=1\n".to_string() + &"#".repeat(70_000);
        let (mut cfg, warning, dir) = load_raw("huge", raw.as_bytes());
        assert!(warning.is_some() && cfg.locked);
        let path = dir.0.join("config.cfg");
        assert!(cfg.commit_to(&path, |_| {}).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
    }

    #[test]
    fn a_second_corruption_does_not_erase_the_first_backup() {
        let (_, _, dir) = load_raw("backups", b"primeiro");
        let path = dir.0.join("config.cfg");
        // Abrir de novo com o mesmo conteúdo não acumula cópias.
        Config::load_from(&path);
        fs::write(&path, b"segundo").unwrap();
        Config::load_from(&path);
        let read = |name| fs::read(dir.0.join(name)).unwrap();
        assert_eq!(read("config.cfg.invalido"), b"primeiro");
        assert_eq!(read("config.cfg.invalido.1"), b"segundo");
        assert!(!dir.0.join("config.cfg.invalido.2").exists());
    }

    #[test]
    fn saving_never_touches_a_temporary_file_it_did_not_create() {
        let dir = TempDir::new("collide");
        let path = dir.0.join("config.cfg");
        let pid = std::process::id();
        let others = [format!("config.tmp.{pid}"), format!("config.tmp-{pid}-0")];
        for name in &others {
            fs::write(dir.0.join(name), "de outro").unwrap();
        }
        let mut cfg = Config::default();
        cfg.commit_to(&path, |c| c.x = Some(3)).unwrap();
        for name in &others {
            assert_eq!(fs::read_to_string(dir.0.join(name)).unwrap(), "de outro");
        }
        assert_eq!(Config::load_from(&path).0.x, Some(3));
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
        assert_eq!(Config::parse("").unwrap().size, Size::Medium);
        assert!(Config::parse("size=enorme").is_err());
        for size in [Size::Small, Size::Medium, Size::Large] {
            let cfg = Config {
                size,
                ..Config::default()
            };
            assert_eq!(Config::parse(&cfg.serialize()).unwrap().size, size);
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
    fn swearing_saved_without_trash_mode_loads_as_off() {
        // Versões anteriores gravavam essa combinação, que não tem efeito.
        for raw in [
            "trash_mode=false\nswearing=true\n",
            "swearing=true\ntrash_mode=false\n",
        ] {
            assert!(!Config::parse(raw).unwrap().swearing, "{raw:?}");
        }
        assert!(
            Config::parse("swearing=true\ntrash_mode=true\n")
                .unwrap()
                .swearing
        );
    }

    #[test]
    fn godfather_is_off_until_asked_round_trips_and_excludes_trash() {
        assert!(!Config::parse("").unwrap().godfather);
        let cfg = Config {
            godfather: true,
            ..Config::default()
        };
        assert!(Config::parse(&cfg.serialize()).unwrap().godfather);
        let both = Config::parse("trash_mode=true\nswearing=true\ngodfather=true\n").unwrap();
        assert!(both.godfather && !both.trash_mode && !both.swearing);
    }

    #[test]
    fn hotkey_is_off_until_asked_and_round_trips() {
        assert!(!Config::parse("").unwrap().hotkey);
        let cfg = Config {
            hotkey: true,
            ..Config::default()
        };
        assert!(Config::parse(&cfg.serialize()).unwrap().hotkey);
    }

    #[test]
    fn swearing_is_off_until_asked_and_round_trips() {
        assert!(!Config::parse("trash_mode=true\n").unwrap().swearing);
        let cfg = Config {
            trash_mode: true,
            swearing: true,
            ..Config::default()
        };
        assert!(Config::parse(&cfg.serialize()).unwrap().swearing);
    }

    #[test]
    fn behavior_round_trips() {
        for behavior in [Behavior::Statue, Behavior::Walker, Behavior::Explorer] {
            let cfg = Config {
                behavior,
                ..Config::default()
            };
            assert_eq!(Config::parse(&cfg.serialize()).unwrap().behavior, behavior);
        }
    }

    #[test]
    fn the_program_is_looked_for_the_way_windows_reads_the_line() {
        let here = |p: &str| match p {
            r"C:\Meu Jorge\jorge.exe" => Target::Found,
            r"\\servidor\jorge.exe" => Target::Unknown,
            _ => Target::Missing,
        };
        let state = |line| command_target(line, here);
        for good in [
            r#""C:\Meu Jorge\jorge.exe""#,
            r#""C:\Meu Jorge\jorge.exe" --x"#,
            r#""C:\Meu Jorge\jorge" --x"#,
            r"C:\Meu Jorge\jorge.exe --x",
            r"  C:\Meu Jorge\jorge",
        ] {
            assert_eq!(state(good), Target::Found, "{good}");
        }
        for bad in [
            "",
            "\"\"",
            "lixo",
            r#""C:\Meu" Jorge\jorge.exe"#,
            r"C:\x.exe",
        ] {
            assert_eq!(state(bad), Target::Missing, "{bad}");
        }
        assert_eq!(state(r"\\servidor\jorge.exe"), Target::Unknown);
    }

    #[test]
    fn a_test_run_key_can_only_be_one_of_ours() {
        let from = |v: &str| run_key_from(Some(v.into()));
        assert_eq!(run_key_from(None).unwrap(), RUN_KEY_PATH);
        assert_eq!(
            from(r"Software\JorgeTheDuckTeste-42").unwrap(),
            r"Software\JorgeTheDuckTeste-42"
        );
        for bad in [
            "",
            RUN_KEY_PATH,
            r"Software\JorgeTheDuckTeste-",
            r"Software\JorgeTheDuckTeste-1\..\Microsoft",
            r"Software\OutroApp",
        ] {
            assert!(from(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_leftovers_with_our_exact_name_are_removed() {
        let dir = TempDir::new("stale");
        let path = dir.0.join("config.cfg");
        let ours = ["config.tmp-123-0", "config.tmp.456"];
        let others = [
            "config.cfg",
            "config.cfg.invalido",
            "config.tmp-abc-0",
            "config.tmp-1-2.bak",
            "config.tmp.",
            "notas.tmp.1",
        ];
        for name in ours.iter().chain(&others) {
            fs::write(dir.0.join(name), "x").unwrap();
        }
        let left = |name: &&str| dir.0.join(name).exists();
        remove_stale_temps(&path, Duration::from_secs(3600));
        assert!(ours.iter().all(left), "recente não é abandonado");
        remove_stale_temps(&path, Duration::ZERO);
        assert!(!ours.iter().any(left), "sobrou temporário nosso");
        assert!(others.iter().all(left), "apagou o que não era dele");
    }
}

/// Integração com o Registro de verdade, sempre numa chave própria de teste:
/// a chave `Run` do usuário nunca é tocada.
#[cfg(test)]
mod registry_tests {
    use super::*;
    use windows_sys::Win32::System::Registry::{
        RegDeleteTreeW, REG_BINARY, REG_DWORD, REG_EXPAND_SZ, REG_MULTI_SZ, RRF_NOEXPAND,
        RRF_RT_ANY,
    };

    struct TestKey(String);

    /// Nome, tipo e bytes de um valor.
    type Saved = (&'static str, Option<(u32, Vec<u8>)>);

    impl TestKey {
        /// Só o nome: a chave ainda não existe.
        fn absent(tag: &str) -> Self {
            let path = format!("Software\\JorgeTheDuckTeste-{}-{tag}", std::process::id());
            let key = Self(path);
            key.delete();
            key
        }

        fn new(tag: &str) -> Self {
            let key = Self::absent(tag);
            key.create(std::ptr::null());
            key
        }

        fn create(&self, security: *const windows_sys::Win32::Security::SECURITY_ATTRIBUTES) {
            let path = to_wide(&self.0);
            let mut hkey: HKEY = null_mut();
            let rc = unsafe {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    path.as_ptr(),
                    0,
                    std::ptr::null(),
                    0,
                    KEY_WRITE,
                    security,
                    &mut hkey,
                    null_mut(),
                )
            };
            assert_eq!(rc, 0, "criar {}", self.0);
            unsafe { RegCloseKey(hkey) };
        }

        fn delete(&self) {
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, to_wide(&self.0).as_ptr()) };
        }

        fn set(&self, name: &str, kind: u32, data: &[u8]) {
            let mut hkey: HKEY = null_mut();
            unsafe {
                let path = to_wide(&self.0);
                assert_eq!(
                    RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_WRITE, &mut hkey),
                    0
                );
                let value = to_wide(name);
                let len = data.len() as u32;
                assert_eq!(
                    RegSetValueExW(hkey, value.as_ptr(), 0, kind, data.as_ptr(), len),
                    0
                );
                RegCloseKey(hkey);
            }
        }

        fn set_text(&self, name: &str, kind: u32, text: &str) {
            let data: Vec<u8> = to_wide(text).iter().flat_map(|c| c.to_le_bytes()).collect();
            self.set(name, kind, &data);
        }

        /// Tipo e bytes crus do valor, sem expandir variáveis.
        fn get(&self, name: &str) -> Option<(u32, Vec<u8>)> {
            let (path, value) = (to_wide(&self.0), to_wide(name));
            let mut data = vec![0u8; 4096];
            let (mut kind, mut size) = (0, data.len() as u32);
            let rc = unsafe {
                RegGetValueW(
                    HKEY_CURRENT_USER,
                    path.as_ptr(),
                    value.as_ptr(),
                    RRF_RT_ANY | RRF_NOEXPAND,
                    &mut kind,
                    data.as_mut_ptr().cast(),
                    &mut size,
                )
            };
            data.truncate(size as usize);
            (rc == 0).then_some((kind, data))
        }

        fn text(&self, name: &str) -> Option<String> {
            read_run_value(&self.0, name)
        }

        /// Entradas de outros programas, que têm de sair ilesas.
        fn add_neighbours(&self) -> Vec<Saved> {
            self.set_text("OutroApp", REG_SZ, r"C:\Sumiu\outro.exe --silent");
            self.set_text("ComVariavel", REG_EXPAND_SZ, r"%ProgramFiles%\x\y.exe");
            self.set("Numero", REG_DWORD, &7u32.to_le_bytes());
            ["OutroApp", "ComVariavel", "Numero"]
                .map(|n| (n, self.get(n)))
                .to_vec()
        }

        fn assert_untouched(&self, before: &[Saved]) {
            for (name, value) in before {
                assert!(
                    value.is_some() && &self.get(name) == value,
                    "mexeu em {name}"
                );
            }
        }
    }

    impl Drop for TestKey {
        fn drop(&mut self) {
            self.delete();
        }
    }

    const EXE: &str = r"C:\Pasta com espaço\Jorge the Duck\jorge-the-duck.exe";

    fn quoted(exe: &str) -> String {
        format!("\"{exe}\"")
    }

    #[test]
    fn enabling_writes_one_quoted_string_value() {
        let key = TestKey::new("on");
        assert!(!enabled_in(&key.0));
        write_run_value(&key.0, RUN_VALUE_NAME, Some(Path::new(EXE))).unwrap();
        let (kind, data) = key.get(RUN_VALUE_NAME).unwrap();
        assert_eq!(kind, REG_SZ);
        let expected: Vec<u8> = to_wide(&quoted(EXE))
            .iter()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        assert_eq!(data, expected);
        // Gravado certo, mas o programa não existe: não conta como ligado.
        assert!(!enabled_in(&key.0));
        let real = std::env::current_exe().unwrap();
        write_run_value(&key.0, RUN_VALUE_NAME, Some(&real)).unwrap();
        assert!(enabled_in(&key.0));
    }

    #[test]
    fn disabling_removes_only_our_value() {
        let key = TestKey::new("off");
        let neighbours = key.add_neighbours();
        write_run_value(&key.0, RUN_VALUE_NAME, Some(Path::new(EXE))).unwrap();
        for _ in 0..2 {
            write_run_value(&key.0, RUN_VALUE_NAME, None).unwrap();
            assert_eq!(key.get(RUN_VALUE_NAME), None);
        }
        key.assert_untouched(&neighbours);
    }

    #[test]
    fn the_old_entry_becomes_ours_and_neighbours_stay() {
        let key = TestKey::new("migrate");
        let neighbours = key.add_neighbours();
        migrate_in(&key.0, Path::new(EXE)).unwrap();
        assert_eq!(
            key.get(RUN_VALUE_NAME),
            None,
            "sem entrada antiga, nada muda"
        );
        key.set_text(LEGACY_RUN_VALUE_NAME, REG_SZ, r#""C:\velho\duck.exe""#);
        migrate_in(&key.0, Path::new(EXE)).unwrap();
        assert_eq!(key.text(RUN_VALUE_NAME), Some(quoted(EXE)));
        assert_eq!(key.get(LEGACY_RUN_VALUE_NAME), None);
        key.assert_untouched(&neighbours);
    }

    #[test]
    fn repair_rewrites_only_our_entry_with_a_missing_target() {
        let key = TestKey::new("repair");
        let neighbours = key.add_neighbours();
        let new = Path::new(EXE);
        repair_in(&key.0, new).unwrap();
        assert_eq!(
            key.get(RUN_VALUE_NAME),
            None,
            "desligado continua desligado"
        );

        let existing = quoted(&std::env::current_exe().unwrap().display().to_string());
        key.set_text(RUN_VALUE_NAME, REG_SZ, &existing);
        repair_in(&key.0, new).unwrap();
        assert_eq!(
            key.text(RUN_VALUE_NAME),
            Some(existing),
            "outra cópia válida fica"
        );

        key.set_text(RUN_VALUE_NAME, REG_SZ, r#""C:\apagado\jorge.exe""#);
        repair_in(&key.0, new).unwrap();
        assert_eq!(key.text(RUN_VALUE_NAME), Some(quoted(EXE)));
        key.assert_untouched(&neighbours);
    }

    #[test]
    fn a_value_windows_would_not_run_does_not_count_as_enabled() {
        let key = TestKey::new("kind");
        key.set(RUN_VALUE_NAME, REG_DWORD, &1u32.to_le_bytes());
        assert!(!enabled_in(&key.0));
    }

    #[test]
    fn a_text_windows_cannot_run_is_not_enabled_and_is_repaired() {
        let key = TestKey::new("broken");
        let neighbours = key.add_neighbours();
        for broken in [
            "",
            "   ",
            "isto nao e um comando",
            "<<>>|",
            r"C:\apagado\jorge.exe",
            r"C:\apagado com espaco\jorge.exe --x",
            r#""C:\apagado\jorge.exe" --x"#,
            r#""C:\Windows""#,
        ] {
            key.set_text(RUN_VALUE_NAME, REG_SZ, broken);
            assert!(!enabled_in(&key.0), "ligado com {broken:?}");
            repair_in(&key.0, Path::new(EXE)).unwrap();
            assert_eq!(key.text(RUN_VALUE_NAME), Some(quoted(EXE)), "{broken:?}");
        }
        key.assert_untouched(&neighbours);
    }

    #[test]
    fn a_working_command_is_enabled_and_left_as_it_is() {
        let key = TestKey::new("working");
        let exe = std::env::current_exe().unwrap().display().to_string();
        let system = std::env::var("SystemRoot").unwrap();
        for good in [
            quoted(&exe),
            format!("\"{exe}\" --minimizado"),
            format!("{system}\\System32\\whoami.exe /all"),
            "whoami".to_string(),
        ] {
            key.set_text(RUN_VALUE_NAME, REG_SZ, &good);
            assert!(enabled_in(&key.0), "desligado com {good:?}");
            repair_in(&key.0, Path::new(EXE)).unwrap();
            assert_eq!(key.text(RUN_VALUE_NAME), Some(good));
        }
    }

    #[test]
    fn expandable_text_counts_like_windows_runs_it_and_other_types_do_not() {
        let key = TestKey::new("types");
        key.set_text(
            RUN_VALUE_NAME,
            REG_EXPAND_SZ,
            r"%SystemRoot%\System32\whoami.exe",
        );
        assert!(enabled_in(&key.0), "REG_EXPAND_SZ válido");
        let text: Vec<u8> = to_wide(&quoted(EXE))
            .iter()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        for kind in [REG_DWORD, REG_BINARY, REG_MULTI_SZ] {
            key.set(RUN_VALUE_NAME, kind, &text);
            let before = key.get(RUN_VALUE_NAME);
            assert!(!enabled_in(&key.0), "tipo {kind}");
            repair_in(&key.0, Path::new(EXE)).unwrap();
            assert_eq!(
                key.get(RUN_VALUE_NAME),
                before,
                "tipo {kind} não é reescrito"
            );
        }
    }

    #[test]
    fn expandable_text_is_read_expanded_and_stored_as_it_was() {
        let key = TestKey::new("expand");
        let neighbours = key.add_neighbours();
        let folder = format!("Jorge expand {}", std::process::id());
        let dir = std::env::temp_dir().join(&folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("jorge.exe"), b"").unwrap();
        for raw in [
            format!("\"%TEMP%\\{folder}\\jorge.exe\" --minimizado"),
            format!("%TEMP%\\{folder}\\jorge.exe /a /b"),
        ] {
            key.set_text(RUN_VALUE_NAME, REG_EXPAND_SZ, &raw);
            let before = key.get(RUN_VALUE_NAME);
            let read = key.text(RUN_VALUE_NAME).unwrap();
            assert!(!read.contains("%TEMP%") && read.contains(&folder), "{read}");
            assert!(enabled_in(&key.0), "desligado com {raw:?}");
            repair_in(&key.0, Path::new(EXE)).unwrap();
            assert_eq!(key.get(RUN_VALUE_NAME), before, "mexeu em {raw:?}");
        }
        let _ = fs::remove_dir_all(&dir);
        key.assert_untouched(&neighbours);
    }

    #[test]
    fn expandable_text_that_opens_nothing_is_not_enabled_and_is_repaired() {
        let key = TestKey::new("expand-broken");
        let neighbours = key.add_neighbours();
        for broken in [
            "",
            r"%JORGE_VARIAVEL_QUE_NAO_EXISTE%\jorge.exe",
            r#""%JORGE_VARIAVEL_QUE_NAO_EXISTE%\jorge.exe" --x"#,
            r"%SystemRoot%\nao-existe\jorge.exe",
        ] {
            key.set_text(RUN_VALUE_NAME, REG_EXPAND_SZ, broken);
            assert!(!enabled_in(&key.0), "ligado com {broken:?}");
            repair_in(&key.0, Path::new(EXE)).unwrap();
            let (kind, _) = key.get(RUN_VALUE_NAME).unwrap();
            assert_eq!(kind, REG_SZ, "{broken:?}");
            assert_eq!(key.text(RUN_VALUE_NAME), Some(quoted(EXE)), "{broken:?}");
        }
        key.assert_untouched(&neighbours);
    }

    #[test]
    fn enabling_works_on_a_profile_without_the_run_key() {
        let key = TestKey::absent("nokey");
        write_run_value(&key.0, RUN_VALUE_NAME, None).unwrap();
        write_run_value(&key.0, RUN_VALUE_NAME, Some(Path::new(EXE))).unwrap();
        assert_eq!(key.text(RUN_VALUE_NAME), Some(quoted(EXE)));
    }

    #[test]
    fn a_denied_write_is_reported_and_changes_nothing() {
        use windows_sys::Win32::Foundation::LocalFree;
        use windows_sys::Win32::Security::Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        };
        use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
        let key = TestKey::absent("denied");
        // Todos só leem (e apagam, para a limpeza): gravar valor é negado.
        let sddl = to_wide("D:P(A;;KRSD;;;WD)");
        let mut descriptor = null_mut();
        unsafe {
            assert_ne!(
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    sddl.as_ptr(),
                    SDDL_REVISION_1,
                    &mut descriptor,
                    null_mut(),
                ),
                0
            );
            key.create(&SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor,
                bInheritHandle: 0,
            });
            LocalFree(descriptor);
        }
        for exe in [Some(Path::new(EXE)), None] {
            let err = write_run_value(&key.0, RUN_VALUE_NAME, exe).unwrap_err();
            assert!(err.contains("código 5"), "{err}");
        }
        assert_eq!(key.get(RUN_VALUE_NAME), None);
        assert!(!enabled_in(&key.0));
    }

    /// A mesma linha, entregue ao `CreateProcessW`: o Windows abre exatamente
    /// o que o Jorge considera válido.
    #[test]
    fn our_reading_of_a_command_matches_windows() {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            CreateProcessW, TerminateProcess, PROCESS_INFORMATION, STARTUPINFOW,
        };
        let windows_opens = |line: &str| {
            let mut command = to_wide(line);
            unsafe {
                let mut startup: STARTUPINFOW = std::mem::zeroed();
                startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
                let mut process: PROCESS_INFORMATION = std::mem::zeroed();
                const CREATE_SUSPENDED: u32 = 4;
                let ok = CreateProcessW(
                    std::ptr::null(),
                    command.as_mut_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                    CREATE_SUSPENDED,
                    std::ptr::null(),
                    std::ptr::null(),
                    &startup,
                    &mut process,
                );
                if ok != 0 {
                    // Só interessa se abriu: o programa não chega a rodar.
                    TerminateProcess(process.hProcess, 0);
                    CloseHandle(process.hThread);
                    CloseHandle(process.hProcess);
                }
                ok != 0
            }
        };
        let dir = std::env::temp_dir().join(format!("Jorge paridade {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("meu jorge.exe");
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        fs::copy(system.join("whoami.exe"), &exe).unwrap();
        let full = exe.display().to_string();
        let bare = full.trim_end_matches(".exe");
        let results: Vec<_> = [
            format!("\"{full}\""),
            format!("\"{full}\" /all"),
            full.clone(),
            format!("{full} /all"),
            format!("{bare} /all"),
            format!("\"{bare}\""),
            format!("\"{full}.sumiu\""),
            format!("\"{}\"", dir.display()),
            "whoami /all".to_string(),
            "isto nao e um comando".to_string(),
            "<<>>|".to_string(),
            "   ".to_string(),
        ]
        .into_iter()
        .map(|line| {
            let ours = command_target(&line, probe_file) == Target::Found;
            (ours, windows_opens(&line), line)
        })
        .collect();
        let _ = fs::remove_dir_all(&dir);
        for (ours, windows, line) in results {
            assert_eq!(ours, windows, "{line:?}");
        }
    }

    /// O texto gravado, entregue ao Windows como linha de comando (como no
    /// login, a partir de System32), abre o executável certo.
    #[test]
    fn the_stored_command_launches_from_a_path_with_spaces() {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            CreateProcessW, GetExitCodeProcess, WaitForSingleObject, PROCESS_INFORMATION,
            STARTUPINFOW,
        };
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        let dir = std::env::temp_dir().join(format!("Jorge com espaço {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("jorge teste.exe");
        // Um programa do sistema que sai sozinho com código 0.
        fs::copy(system.join("whoami.exe"), &exe).unwrap();
        let key = TestKey::new("launch");
        write_run_value(&key.0, RUN_VALUE_NAME, Some(&exe)).unwrap();
        let mut command = to_wide(&key.text(RUN_VALUE_NAME).unwrap());
        let cwd = to_wide(&system.display().to_string());
        let code = unsafe {
            let mut startup: STARTUPINFOW = std::mem::zeroed();
            startup.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
            let mut process: PROCESS_INFORMATION = std::mem::zeroed();
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let ok = CreateProcessW(
                std::ptr::null(),
                command.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                CREATE_NO_WINDOW,
                std::ptr::null(),
                cwd.as_ptr(),
                &startup,
                &mut process,
            );
            assert_ne!(ok, 0, "o Windows não abriu o comando");
            WaitForSingleObject(process.hProcess, 10_000);
            let mut code = u32::MAX;
            GetExitCodeProcess(process.hProcess, &mut code);
            CloseHandle(process.hThread);
            CloseHandle(process.hProcess);
            code
        };
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(code, 0);
    }
}
