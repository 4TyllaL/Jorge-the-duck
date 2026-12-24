//! Opt-in, bounded metadata trace. Never includes dialogue, keys or user files.
use std::fs::File;
use std::io::{Seek, Write};
use std::sync::{mpsc, OnceLock};
use std::time::Instant;

struct Trace {
    start: Instant,
    sender: mpsc::SyncSender<String>,
}

const MAX_LOG_BYTES: usize = 256 * 1024;

/// O arquivo de diagnóstico, limitado a `limit` bytes. Cheio, descarta a metade
/// mais antiga: o que interessa é o que veio logo antes de uma falha.
struct Log {
    file: File,
    /// Cópia do que está no arquivo.
    kept: Vec<u8>,
    limit: usize,
}

impl Log {
    fn new(file: File, limit: usize) -> Self {
        Self {
            file,
            kept: Vec::new(),
            limit,
        }
    }

    fn push(&mut self, line: &[u8]) -> std::io::Result<()> {
        if self.kept.len() + line.len() <= self.limit {
            self.kept.extend_from_slice(line);
            return self.file.write_all(line);
        }
        let half = self.kept.len() / 2;
        let cut = self.kept[half..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(self.kept.len(), |at| half + at + 1);
        self.kept.drain(..cut);
        self.kept.extend_from_slice(line);
        // Só encolhe depois de regravar: uma queda no meio não esvazia o arquivo.
        self.file.rewind()?;
        self.file.write_all(&self.kept)?;
        self.file.set_len(self.kept.len() as u64)
    }
}

static TRACE: OnceLock<Trace> = OnceLock::new();

pub fn init() -> Result<(), String> {
    if std::env::var_os("JORGE_DIAGNOSTICS").as_deref() != Some(std::ffi::OsStr::new("1")) {
        return Ok(());
    }
    let path = crate::config::Config::path()?;
    let directory = path.parent().ok_or("Pasta de diagnóstico inválida")?;
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join(format!("diagnostics-{}.log", std::process::id()));
    let file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Não foi possível criar o diagnóstico: {e}"))?;
    let (sender, receiver) = mpsc::sync_channel::<String>(256);
    std::thread::Builder::new()
        .name("jorge-diagnostics".into())
        .spawn(move || {
            let mut log = Log::new(file, MAX_LOG_BYTES);
            while let Ok(line) = receiver.recv() {
                if log.push(line.as_bytes()).is_err() {
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    let _ = TRACE.set(Trace {
        start: Instant::now(),
        sender,
    });
    Ok(())
}

pub fn event(name: &'static str, a: i64, b: i64) {
    if let Some(trace) = TRACE.get() {
        // A full trace buffer must never stall the UI or persistence worker.
        let _ = trace.sender.try_send(format!(
            "{}\t{name}\t{a}\t{b}\n",
            trace.start.elapsed().as_micros()
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_log_keeps_the_newest_whole_lines_within_the_limit() {
        const LIMIT: usize = 200;
        let path = std::env::temp_dir().join(format!("jorge-log-{}.log", std::process::id()));
        let mut log = Log::new(File::create(&path).unwrap(), LIMIT);
        for n in 0..100 {
            log.push(format!("evento {n:03}\n").as_bytes()).unwrap();
            let size = std::fs::metadata(&path).unwrap().len();
            assert!(size <= LIMIT as u64, "{size}");
        }
        drop(log);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert!(lines.len() >= 8, "guarda um trecho útil: {lines:?}");
        // Sequência inteira, sem buracos nem linhas cortadas, até a última.
        let expected: Vec<_> = (100 - lines.len()..100)
            .map(|n| format!("evento {n:03}"))
            .collect();
        assert_eq!(lines, expected);
    }
}
