//! Pausa: por um tempo ou até o usuário encerrar. Vale só para esta execução.
//!
//! Precedência: oculto e tela cheia escondem o pato, pausado ou não. A pausa
//! cala os sons mesmo com "Som" ligado e para o que ele faz sozinho; o que o
//! usuário pede (falar, arrastar, Modo Debug) continua funcionando.

use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Pause {
    /// `Some(None)` dura até o usuário encerrar.
    until: Option<Option<Instant>>,
    label: String,
}

impl Pause {
    /// `clock` é a hora local (hora, minuto), para dizer quando termina.
    pub fn start(&mut self, length: Option<Duration>, now: Instant, clock: (u32, u32)) {
        self.until = Some(length.map(|length| now + length));
        self.label = match length {
            Some(length) => {
                let end = clock.0 * 60 + clock.1 + (length.as_secs() / 60) as u32;
                format!("pausado até {:02}:{:02}", end / 60 % 24, end % 60)
            }
            None => "pausado".into(),
        };
    }

    pub fn end(&mut self) {
        self.until = None;
    }

    pub fn is_active(&self) -> bool {
        self.until.is_some()
    }

    /// O tempo acabou? Verdadeiro uma vez. O relógio do `Instant` segue contando
    /// com o computador suspenso.
    pub fn expire(&mut self, now: Instant) -> bool {
        let over = matches!(self.until, Some(Some(end)) if now >= end);
        if over {
            self.end();
        }
        over
    }

    /// "pausado até 15:30", ou nada.
    pub fn label(&self) -> Option<&str> {
        self.is_active().then_some(self.label.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF_HOUR: Duration = Duration::from_secs(30 * 60);

    #[test]
    fn a_timed_pause_ends_by_itself_once() {
        let mut p = Pause::default();
        let now = Instant::now();
        assert!(!p.is_active() && p.label().is_none() && !p.expire(now));
        p.start(Some(HALF_HOUR), now, (23, 45));
        assert_eq!(p.label(), Some("pausado até 00:15"));
        assert!(!p.expire(now + HALF_HOUR - Duration::from_secs(1)));
        // Muito depois, como ao voltar de uma suspensão.
        assert!(p.expire(now + 20 * HALF_HOUR));
        assert!(!p.is_active() && !p.expire(now + 21 * HALF_HOUR));
    }

    #[test]
    fn an_open_pause_waits_for_the_user() {
        let mut p = Pause::default();
        let now = Instant::now();
        p.start(None, now, (10, 0));
        assert_eq!(p.label(), Some("pausado"));
        assert!(!p.expire(now + 1000 * HALF_HOUR) && p.is_active());
        p.end();
        assert!(!p.is_active());
    }
}
