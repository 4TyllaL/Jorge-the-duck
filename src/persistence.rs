//! Single writer. The UI only enqueues intentions and consumes acknowledgements.
//! No HWND, graphics resource, or mutable application state crosses threads.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use crate::config::{Behavior, Config, Size};

const MAX_PENDING: usize = 64;

#[derive(Debug, Clone)]
pub enum Change {
    Show,
    Trash,
    Swearing,
    Godfather,
    Hotkey(bool),
    Topmost,
    Sound,
    Visible,
    Size(Size),
    Behavior(Behavior),
    Reset(i32, i32),
    Position(i32, i32, Option<String>),
    Monitor(String, i32, i32),
}

impl Change {
    fn apply(self, config: &mut Config) {
        match self {
            Self::Show => config.visible = true,
            Self::Trash => {
                config.trash_mode = !config.trash_mode;
                // Palavrões só existem dentro do Modo Trash.
                config.swearing &= config.trash_mode;
                config.godfather &= !config.trash_mode;
            }
            Self::Swearing => {
                config.swearing = !config.swearing;
                config.trash_mode |= config.swearing;
                config.godfather &= !config.trash_mode;
            }
            Self::Godfather => {
                config.godfather = !config.godfather;
                config.trash_mode &= !config.godfather;
                config.swearing &= config.trash_mode;
            }
            Self::Hotkey(on) => config.hotkey = on,
            Self::Topmost => config.always_on_top = !config.always_on_top,
            Self::Sound => config.sound_enabled = !config.sound_enabled,
            Self::Visible => config.visible = !config.visible,
            Self::Size(size) => config.size = size,
            Self::Behavior(behavior) => config.behavior = behavior,
            Self::Reset(x, y) => {
                config.x = Some(x);
                config.y = Some(y);
                config.visible = true;
            }
            Self::Position(x, y, monitor) => {
                if let Some(device) = monitor {
                    config.monitor = Some(device);
                }
                config.x = Some(x);
                config.y = Some(y);
            }
            Self::Monitor(device, x, y) => {
                config.monitor = Some(device);
                config.x = Some(x);
                config.y = Some(y);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Request {
    /// Menu command to apply after success; zero means position only.
    pub command: usize,
    pub change: Change,
}

pub struct Completion {
    pub command: usize,
    pub result: Result<Config, String>,
}

pub struct Persistence {
    sender: Sender<Request>,
    results: Receiver<Completion>,
    queue: VecDeque<Request>,
    in_flight: bool,
}

impl Persistence {
    pub fn new(config: Config, path: Result<PathBuf, String>) -> Result<Self, String> {
        Self::spawn(config, move |config, change| {
            let path = path.as_ref().map_err(Clone::clone)?;
            config.commit_to(path, |candidate| change.apply(candidate))
        })
    }

    fn spawn(
        mut config: Config,
        mut save: impl FnMut(&mut Config, Change) -> Result<(), String> + Send + 'static,
    ) -> Result<Self, String> {
        let (sender, requests) = mpsc::channel::<Request>();
        let (finished, results) = mpsc::channel();
        std::thread::Builder::new()
            .name("jorge-config".into())
            .spawn(move || {
                while let Ok(request) = requests.recv() {
                    crate::diagnostics::event("save_start", request.command as i64, 0);
                    let mut candidate = config.clone();
                    request.change.clone().apply(&mut candidate);
                    let result = if candidate == config {
                        // A talk command on a visible duck must also work when
                        // preferences are locked: it does not change the file.
                        Ok(config.clone())
                    } else {
                        save(&mut config, request.change).map(|()| config.clone())
                    };
                    crate::diagnostics::event(
                        "save_end",
                        request.command as i64,
                        result.is_ok() as i64,
                    );
                    if finished
                        .send(Completion {
                            command: request.command,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .map_err(|e| format!("Não foi possível iniciar a gravação de preferências: {e}"))?;
        Ok(Self {
            sender,
            results,
            queue: VecDeque::new(),
            in_flight: false,
        })
    }

    pub fn pending(&self) -> bool {
        self.in_flight || !self.queue.is_empty()
    }

    pub fn submit(&mut self, request: Request) -> Result<(), String> {
        // Only coalesce adjacent position saves still waiting in the UI queue.
        // A setting or explicit reset is a barrier and cannot be skipped.
        if matches!(request.change, Change::Position(..)) && request.command == 0 {
            if let Some(last) = self.queue.back_mut() {
                if matches!(last.change, Change::Position(..)) && last.command == 0 {
                    *last = request;
                    return Ok(());
                }
            }
        }
        if self.queue.len() >= MAX_PENDING {
            return Err(
                "Há muitas alterações aguardando gravação. Aguarde e tente novamente.".into(),
            );
        }
        self.queue.push_back(request);
        self.dispatch()
    }

    fn dispatch(&mut self) -> Result<(), String> {
        if !self.in_flight {
            if let Some(request) = self.queue.pop_front() {
                self.sender.send(request).map_err(|_| {
                    self.queue.clear();
                    "A gravação de preferências foi interrompida. Feche e abra o Jorge novamente."
                        .to_string()
                })?;
                self.in_flight = true;
            }
        }
        Ok(())
    }

    pub fn poll(&mut self) -> Result<Option<Completion>, String> {
        match self.results.try_recv() {
            Ok(completion) => {
                self.in_flight = false;
                // The UI applies this acknowledgement before dispatching the
                // next request on the next poll, preserving visible ordering.
                Ok(Some(completion))
            }
            Err(TryRecvError::Empty) => {
                self.dispatch()?;
                Ok(None)
            }
            Err(TryRecvError::Disconnected) => {
                self.in_flight = false;
                self.queue.clear();
                Err(
                    "A gravação de preferências foi interrompida. Feche e abra o Jorge novamente."
                        .into(),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn next(writer: &mut Persistence) -> Completion {
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(done) = writer.poll().unwrap() {
                return done;
            }
            assert!(Instant::now() < deadline, "writer did not complete");
            std::thread::yield_now();
        }
    }

    #[test]
    fn leaving_trash_mode_also_turns_swearing_off() {
        let mut config = Config::default();
        Change::Swearing.apply(&mut config);
        assert!(config.trash_mode && config.swearing);
        Change::Trash.apply(&mut config);
        assert!(!config.trash_mode && !config.swearing);
        // Voltar ao Modo Trash não religa os palavrões sem um novo pedido.
        Change::Trash.apply(&mut config);
        assert!(config.trash_mode && !config.swearing);
    }

    #[test]
    fn godfather_and_trash_mode_replace_each_other() {
        let mut config = Config::default();
        Change::Swearing.apply(&mut config);
        Change::Godfather.apply(&mut config);
        assert!(config.godfather && !config.trash_mode && !config.swearing);
        Change::Trash.apply(&mut config);
        assert!(config.trash_mode && !config.godfather);
        Change::Godfather.apply(&mut config);
        Change::Swearing.apply(&mut config);
        assert!(config.trash_mode && config.swearing && !config.godfather);
        Change::Godfather.apply(&mut config);
        Change::Godfather.apply(&mut config);
        assert!(!config.godfather && !config.trash_mode);
    }

    #[test]
    fn blocked_disk_does_not_block_submission_and_toggles_use_confirmed_state() {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let mut first = true;
        let mut writer = Persistence::spawn(Config::default(), move |config, change| {
            if first {
                first = false;
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
            }
            change.apply(config);
            Ok(())
        })
        .unwrap();
        writer
            .submit(Request {
                command: 1,
                change: Change::Sound,
            })
            .unwrap();
        entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        writer
            .submit(Request {
                command: 2,
                change: Change::Sound,
            })
            .unwrap();
        assert!(
            writer.poll().unwrap().is_none(),
            "no acknowledgement before the disk accepts"
        );
        release_tx.send(()).unwrap();
        let first = next(&mut writer);
        assert_eq!(first.command, 1);
        assert!(first.result.unwrap().sound_enabled);
        let second = next(&mut writer);
        assert_eq!(second.command, 2);
        assert!(!second.result.unwrap().sound_enabled);
        assert!(!writer.pending());
    }

    #[test]
    fn failed_write_does_not_leak_into_later_changes() {
        let mut first = true;
        let mut writer = Persistence::spawn(Config::default(), move |config, change| {
            if first {
                first = false;
                return Err("disk unavailable".into());
            }
            change.apply(config);
            Ok(())
        })
        .unwrap();
        writer
            .submit(Request {
                command: 1,
                change: Change::Trash,
            })
            .unwrap();
        writer
            .submit(Request {
                command: 2,
                change: Change::Sound,
            })
            .unwrap();
        assert!(next(&mut writer).result.is_err());
        let config = next(&mut writer).result.unwrap();
        assert!(!config.trash_mode);
        assert!(config.sound_enabled);
    }

    #[test]
    fn pending_positions_are_coalesced_without_crossing_a_setting() {
        let mut writer = Persistence::spawn(Config::default(), |config, change| {
            change.apply(config);
            Ok(())
        })
        .unwrap();
        writer
            .submit(Request {
                command: 1,
                change: Change::Sound,
            })
            .unwrap();
        for x in 1..=3 {
            writer
                .submit(Request {
                    command: 0,
                    change: Change::Position(x, 2, None),
                })
                .unwrap();
        }
        writer
            .submit(Request {
                command: 2,
                change: Change::Visible,
            })
            .unwrap();
        writer
            .submit(Request {
                command: 0,
                change: Change::Position(4, 5, None),
            })
            .unwrap();
        assert_eq!(writer.queue.len(), 3);
        assert_eq!(next(&mut writer).command, 1);
        assert_eq!(next(&mut writer).result.unwrap().x, Some(3));
        let config = next(&mut writer).result.unwrap();
        assert!(!config.visible);
        assert_eq!(config.x, Some(3));
        assert_eq!(next(&mut writer).result.unwrap().x, Some(4));
        assert!(!writer.pending());
    }
}
