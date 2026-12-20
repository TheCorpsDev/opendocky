//! Il timer di un tasto: un conto alla rovescia o un Pomodoro. Qui c'è solo come avanza lo stato e
//! come si legge; chi lo tiene (un timer per tasto) è il controllore, chi lo disegna è il disegnatore.

use serde::{Deserialize, Serialize};

use crate::lang::tr;
use crate::model::Action;

/// Il più lungo che si può impostare, in minuti.
pub const MAX_MINUTES: u16 = 600;
/// Quanto lampeggia un timer scaduto: dopo resta acceso, così il dispositivo non si ridisegna per sempre.
const FLASH_MS: u64 = 60_000;

/// Cosa fa il tasto al timer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    /// Avvia, mette in pausa o riprende; a timer scaduto passa oltre.
    #[default]
    Toggle,
    /// Torna al punto di partenza.
    Reset,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Un solo conto alla rovescia.
    #[default]
    Countdown,
    /// Lavoro e pausa, uno dopo l'altra.
    Pomodoro,
}

/// Come è impostato il timer di un tasto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub mode: Mode,
    /// Minuti del conto alla rovescia, o del lavoro.
    pub minutes: u16,
    /// Minuti della pausa, solo per il Pomodoro.
    pub pause: u16,
}

impl Spec {
    fn length(self, work: bool) -> u64 {
        u64::from(if work { self.minutes } else { self.pause }) * 60_000
    }
}

/// L'impostazione di un tasto e cosa chiede, se è un timer.
pub fn of(action: &Action) -> Option<(Spec, Op)> {
    match action {
        Action::Timer { op, mode, minutes, pause, .. } => Some((Spec { mode: *mode, minutes: *minutes, pause: *pause }, *op)),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// `end`: l'istante in cui arriva a zero (stesso orologio del controllore, in millisecondi).
    Running { end: u64, total: u64 },
    Paused { left: u64, total: u64 },
    /// Scaduto, in attesa di un tocco.
    Ringing { since: u64 },
}

/// Il timer di un tasto mentre lo si usa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// La fase di adesso: il lavoro (o l'unico conto alla rovescia) o la pausa. Da scaduto è la prossima.
    work: bool,
    state: State,
}

impl Default for Run {
    fn default() -> Self {
        Self { work: true, state: State::Idle }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Idle,
    Running,
    Paused,
    /// Scaduto; `lit` alterna mentre lampeggia.
    Ringing { lit: bool },
}

/// Quello che il tasto mostra.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub look: Look,
    /// Il tempo che manca, o «Fine».
    pub time: String,
    /// Piccolo sopra: la fase del Pomodoro.
    pub top: String,
    /// Piccolo sotto da scaduto: cosa parte col prossimo tocco.
    pub next: String,
    /// Quanto ne è passato, da 0 a 1.
    pub progress: f32,
}

/// `mm:ss`, o `h:mm:ss` da un'ora in su. I millisecondi si arrotondano per eccesso: finché non è
/// scaduto del tutto non scrive 00:00.
fn clock(ms: u64) -> String {
    let seconds = ms.div_ceil(1000);
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("{hours}:{minutes:02}:{seconds:02}") } else { format!("{minutes:02}:{seconds:02}") }
}

impl Run {
    /// Fermo al punto di partenza.
    pub fn is_idle(&self) -> bool {
        self.work && self.state == State::Idle
    }

    /// Un tocco sul tasto.
    pub fn press(&mut self, spec: Spec, now: u64) {
        let start = |work: bool| {
            let total = spec.length(work);
            State::Running { end: now + total, total }
        };
        self.state = match self.state {
            State::Idle => start(self.work),
            State::Running { end, total } => State::Paused { left: end.saturating_sub(now), total },
            State::Paused { left, total } => State::Running { end: now + left, total },
            // il Pomodoro passa alla fase dopo; il conto alla rovescia, finito, si ferma
            State::Ringing { .. } if spec.mode == Mode::Pomodoro => start(self.work),
            State::Ringing { .. } => State::Idle,
        };
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Da chiamare spesso. `true` nell'istante in cui scade.
    pub fn tick(&mut self, spec: Spec, now: u64) -> bool {
        let State::Running { end, .. } = self.state else { return false };
        if now < end {
            return false;
        }
        self.state = State::Ringing { since: now };
        self.work = spec.mode == Mode::Countdown || !self.work;
        true
    }

    /// Fermo o in attesa di un tocco: non cambia da solo.
    pub fn is_still(&self) -> bool {
        matches!(self.state, State::Idle | State::Paused { .. })
    }

    pub fn face(&self, spec: Spec, now: u64) -> Face {
        let phase = |work: bool| match (spec.mode, work) {
            (Mode::Countdown, _) => "",
            (Mode::Pomodoro, true) => tr("Lavoro", "Work"),
            (Mode::Pomodoro, false) => tr("Pausa", "Break"),
        };
        let face = |look, time: String, top: &str, next: String, progress: f32| Face { look, time, top: top.into(), next, progress };
        let share = |left: u64, total: u64| if total == 0 { 0.0 } else { (1.0 - left as f32 / total as f32).clamp(0.0, 1.0) };
        match self.state {
            State::Idle => face(Look::Idle, clock(spec.length(self.work)), phase(self.work), String::new(), 0.0),
            State::Running { end, total } => {
                let left = end.saturating_sub(now);
                face(Look::Running, clock(left), phase(self.work), String::new(), share(left, total))
            }
            State::Paused { left, total } => face(Look::Paused, clock(left), phase(self.work), String::new(), share(left, total)),
            State::Ringing { since } => {
                let next = match spec.mode {
                    Mode::Countdown => String::new(),
                    Mode::Pomodoro => format!("{} {}", phase(self.work), clock(spec.length(self.work))),
                };
                let waited = now.saturating_sub(since);
                let lit = waited >= FLASH_MS || (waited / 1000) % 2 == 0;
                face(Look::Ringing { lit }, tr("Fine", "Done").into(), "", next, 1.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COUNTDOWN: Spec = Spec { mode: Mode::Countdown, minutes: 2, pause: 5 };
    const POMODORO: Spec = Spec { mode: Mode::Pomodoro, minutes: 25, pause: 5 };

    fn time(run: &Run, spec: Spec, now: u64) -> String {
        run.face(spec, now).time
    }

    #[test]
    fn a_key_shows_its_length_until_it_starts() {
        let run = Run::default();
        assert_eq!(time(&run, COUNTDOWN, 0), "02:00");
        assert_eq!(time(&run, POMODORO, 9_999), "25:00");
        assert!(run.is_idle());
    }

    #[test]
    fn it_counts_down_and_rounds_up_so_it_never_shows_zero_early() {
        let mut run = Run::default();
        run.press(COUNTDOWN, 1_000);
        assert_eq!(time(&run, COUNTDOWN, 1_000), "02:00");
        assert_eq!(time(&run, COUNTDOWN, 1_001), "02:00");
        assert_eq!(time(&run, COUNTDOWN, 2_000), "01:59");
        assert_eq!(time(&run, COUNTDOWN, 120_999), "00:01");
        assert_eq!(run.face(COUNTDOWN, 61_000).look, Look::Running);
        assert!((run.face(COUNTDOWN, 61_000).progress - 0.5).abs() < 0.001);
    }

    #[test]
    fn pausing_keeps_the_time_and_resuming_goes_on_from_there() {
        let mut run = Run::default();
        run.press(COUNTDOWN, 0);
        run.press(COUNTDOWN, 30_000);
        assert_eq!(run.face(COUNTDOWN, 99_000).look, Look::Paused);
        assert_eq!(time(&run, COUNTDOWN, 99_000), "01:30");
        run.press(COUNTDOWN, 100_000);
        assert_eq!(time(&run, COUNTDOWN, 130_000), "01:00");
        assert!(!run.tick(COUNTDOWN, 189_999));
        assert!(run.tick(COUNTDOWN, 190_000));
    }

    #[test]
    fn it_rings_once_and_a_tap_stops_a_countdown() {
        let mut run = Run::default();
        run.press(COUNTDOWN, 0);
        assert!(run.tick(COUNTDOWN, 120_000));
        assert!(!run.tick(COUNTDOWN, 121_000), "scade una volta sola");
        assert_eq!(time(&run, COUNTDOWN, 121_000), "Fine");
        run.press(COUNTDOWN, 122_000);
        assert!(run.is_idle());
        assert_eq!(time(&run, COUNTDOWN, 123_000), "02:00");
    }

    #[test]
    fn a_pomodoro_alternates_work_and_break_with_a_tap_between() {
        let mut run = Run::default();
        run.press(POMODORO, 0);
        assert_eq!(run.face(POMODORO, 1).top, "Lavoro");
        assert!(run.tick(POMODORO, 25 * 60_000));
        let rung = run.face(POMODORO, 25 * 60_000 + 1);
        assert_eq!((rung.time.as_str(), rung.next.as_str()), ("Fine", "Pausa 05:00"));
        // da solo non riparte
        assert!(!run.tick(POMODORO, 40 * 60_000));
        run.press(POMODORO, 30 * 60_000);
        assert_eq!(run.face(POMODORO, 30 * 60_000 + 1).top, "Pausa");
        assert!(run.tick(POMODORO, 35 * 60_000));
        assert_eq!(run.face(POMODORO, 35 * 60_000 + 1).next, "Lavoro 25:00");
        run.press(POMODORO, 36 * 60_000);
        assert_eq!(run.face(POMODORO, 36 * 60_000).top, "Lavoro");
    }

    #[test]
    fn reset_goes_back_to_the_start_from_any_state() {
        for taps in 0..3 {
            let mut run = Run::default();
            (0..taps).for_each(|i| run.press(POMODORO, i * 1000));
            run.reset();
            assert!(run.is_idle());
            assert_eq!(run.face(POMODORO, 99).top, "Lavoro");
        }
        let mut rung = Run::default();
        rung.press(POMODORO, 0);
        rung.tick(POMODORO, 25 * 60_000);
        rung.reset();
        assert!(rung.is_idle(), "anche da scaduto, e si riparte dal lavoro");
    }

    #[test]
    fn a_ringing_key_flashes_for_a_minute_and_then_stays_lit() {
        let mut run = Run::default();
        run.press(COUNTDOWN, 0);
        run.tick(COUNTDOWN, 120_000);
        let lit = |at: u64| matches!(run.face(COUNTDOWN, at).look, Look::Ringing { lit: true });
        assert_eq!([lit(120_000), lit(121_000), lit(122_000), lit(123_000)], [true, false, true, false]);
        assert!(lit(120_000 + 60_000) && lit(120_000 + 61_000) && lit(120_000 + 999_000));
    }

    #[test]
    fn long_times_show_the_hours() {
        assert_eq!(clock(3_600_000), "1:00:00");
        assert_eq!(clock(5_400_000), "1:30:00");
        assert_eq!(clock(3_599_000), "59:59");
        assert_eq!(clock(0), "00:00");
    }
}
