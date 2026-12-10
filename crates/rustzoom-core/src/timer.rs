//! Temporizador de apresentação ("break timer").
//!
//! O temporizador não usa threads nem laços de espera: ele guarda instantes
//! (`Instant`) e calcula o tempo restante quando alguém pergunta. O backend só
//! precisa de um timer de sistema de baixa frequência para redesenhar a janela
//! (enquanto visível) e de um timer único para o aviso de término (quando
//! oculto).

use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct BreakTimer {
    duration: Duration,
    /// Tempo já decorrido em períodos anteriores (antes de pausas).
    elapsed_before: Duration,
    /// Início do período atual em execução (None = pausado).
    running_since: Option<Instant>,
}

/// Ação pedida pela janela do temporizador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerCommand {
    None,
    Redraw,
    /// Fechar a janela e cancelar o temporizador.
    Close,
    /// Ocultar a janela mantendo a contagem.
    Hide,
}

pub const MAX_DURATION: Duration = Duration::from_secs(99 * 60 + 59);

impl BreakTimer {
    /// Cria e inicia um temporizador.
    pub fn start(duration: Duration, now: Instant) -> Self {
        Self {
            duration: clamp(duration),
            elapsed_before: Duration::ZERO,
            running_since: Some(now),
        }
    }

    pub fn duration(&self) -> Duration {
        self.duration
    }

    pub fn elapsed(&self, now: Instant) -> Duration {
        self.elapsed_before
            + self
                .running_since
                .map_or(Duration::ZERO, |s| now.saturating_duration_since(s))
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        self.duration.saturating_sub(self.elapsed(now))
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        self.remaining(now).is_zero()
    }

    pub fn is_paused(&self) -> bool {
        self.running_since.is_none()
    }

    /// Fração restante (1.0 = cheio, 0.0 = acabou).
    pub fn fraction_remaining(&self, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return 0.0;
        }
        self.remaining(now).as_secs_f32() / self.duration.as_secs_f32()
    }

    pub fn pause(&mut self, now: Instant) {
        if let Some(s) = self.running_since.take() {
            self.elapsed_before += now.saturating_duration_since(s);
        }
    }

    pub fn resume(&mut self, now: Instant) {
        if self.running_since.is_none() {
            self.running_since = Some(now);
        }
    }

    pub fn toggle_pause(&mut self, now: Instant) {
        if self.is_paused() {
            self.resume(now)
        } else {
            self.pause(now)
        }
    }

    pub fn restart(&mut self, now: Instant) {
        self.elapsed_before = Duration::ZERO;
        self.running_since = Some(now);
    }

    /// Soma (ou subtrai) segundos ao tempo **restante**.
    pub fn adjust(&mut self, delta_secs: i64, now: Instant) {
        let remaining = self.remaining(now).as_secs() as i64;
        let new_remaining = (remaining + delta_secs).max(0) as u64;
        let elapsed = self.elapsed(now);
        self.duration = clamp(elapsed + Duration::from_secs(new_remaining));
    }

    /// Momento em que o temporizador termina (None se pausado).
    pub fn deadline(&self) -> Option<Instant> {
        self.running_since
            .map(|s| s + self.duration.saturating_sub(self.elapsed_before))
    }

    /// Tratamento de teclado comum às plataformas.
    ///
    /// | Tecla          | Ação                          |
    /// |----------------|-------------------------------|
    /// | Espaço         | pausar / continuar            |
    /// | ↑ / ↓          | +1 / −1 minuto                |
    /// | → / ←          | +10 / −10 segundos            |
    /// | R              | reiniciar                     |
    /// | H              | ocultar (continua contando)   |
    /// | Esc            | cancelar                      |
    pub fn handle_key(&mut self, key: crate::session::Key, now: Instant) -> TimerCommand {
        use crate::session::Key;
        match key {
            Key::Escape => TimerCommand::Close,
            Key::Char('h') => TimerCommand::Hide,
            Key::Space => {
                self.toggle_pause(now);
                TimerCommand::Redraw
            }
            Key::Char('r') => {
                self.restart(now);
                TimerCommand::Redraw
            }
            Key::Up => {
                self.adjust(60, now);
                TimerCommand::Redraw
            }
            Key::Down => {
                self.adjust(-60, now);
                TimerCommand::Redraw
            }
            Key::Right => {
                self.adjust(10, now);
                TimerCommand::Redraw
            }
            Key::Left => {
                self.adjust(-10, now);
                TimerCommand::Redraw
            }
            _ => TimerCommand::None,
        }
    }
}

fn clamp(d: Duration) -> Duration {
    d.min(MAX_DURATION)
}

/// Formata como `MM:SS`, arredondando para cima (para não mostrar 00:00 antes da hora).
pub fn format_mmss(d: Duration) -> String {
    let total = d.as_secs() + u64::from(d.subsec_nanos() > 0);
    format!("{:02}:{:02}", total / 60, total % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Key;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn counts_down_and_expires() {
        let t0 = Instant::now();
        let t = BreakTimer::start(s(60), t0);
        assert_eq!(t.remaining(t0 + s(15)), s(45));
        assert!(!t.is_expired(t0 + s(59)));
        assert!(t.is_expired(t0 + s(60)));
        assert_eq!(t.remaining(t0 + s(600)), Duration::ZERO);
        assert_eq!(t.deadline(), Some(t0 + s(60)));
    }

    #[test]
    fn pause_resume_and_restart() {
        let t0 = Instant::now();
        let mut t = BreakTimer::start(s(100), t0);
        t.pause(t0 + s(10));
        assert!(t.is_paused());
        assert_eq!(t.deadline(), None);
        assert_eq!(t.remaining(t0 + s(50)), s(90));
        t.resume(t0 + s(50));
        assert_eq!(t.remaining(t0 + s(60)), s(80));
        assert_eq!(t.deadline(), Some(t0 + s(140)));
        t.restart(t0 + s(70));
        assert_eq!(t.remaining(t0 + s(70)), s(100));
    }

    #[test]
    fn adjust_changes_remaining() {
        let t0 = Instant::now();
        let mut t = BreakTimer::start(s(120), t0);
        t.adjust(60, t0 + s(20));
        assert_eq!(t.remaining(t0 + s(20)), s(160));
        t.adjust(-1000, t0 + s(20));
        assert!(t.is_expired(t0 + s(20)));
        let mut big = BreakTimer::start(s(1_000_000), t0);
        assert_eq!(big.duration(), MAX_DURATION);
        big.adjust(10_000, t0);
        assert_eq!(big.duration(), MAX_DURATION);
    }

    #[test]
    fn keys() {
        let t0 = Instant::now();
        let mut t = BreakTimer::start(s(60), t0);
        assert_eq!(t.handle_key(Key::Space, t0), TimerCommand::Redraw);
        assert!(t.is_paused());
        assert_eq!(t.handle_key(Key::Up, t0), TimerCommand::Redraw);
        assert_eq!(t.remaining(t0), s(120));
        assert_eq!(t.handle_key(Key::Char('h'), t0), TimerCommand::Hide);
        assert_eq!(t.handle_key(Key::Escape, t0), TimerCommand::Close);
        assert_eq!(t.handle_key(Key::Char('q'), t0), TimerCommand::None);
    }

    #[test]
    fn formatting() {
        assert_eq!(format_mmss(s(0)), "00:00");
        assert_eq!(format_mmss(s(61)), "01:01");
        assert_eq!(format_mmss(Duration::from_millis(59_001)), "01:00");
        assert_eq!(format_mmss(MAX_DURATION), "99:59");
    }
}
