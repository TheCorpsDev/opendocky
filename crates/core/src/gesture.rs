//! Tocco, pressione lunga e doppio tocco a partire da pressione e rilascio.
//! I tempi sono in millisecondi da un'origine qualsiasi, così si provano senza orologio.

pub const HOLD_MS: u64 = 500;
pub const DOUBLE_MS: u64 = 300;
/// Sotto questo intervallo tra due scatti la manopola accelera.
pub const FAST_TURN_MS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    Tap,
    Hold,
    Double,
}

#[derive(Debug, Clone, Copy, Default)]
enum State {
    #[default]
    Idle,
    Down {
        since: u64,
        hold: bool,
        double: bool,
    },
    /// Rilasciato, in attesa di un eventuale secondo tocco.
    Waiting {
        released: u64,
    },
    /// Gesto già emesso: il rilascio non fa nulla.
    Consumed,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Press {
    state: State,
}

impl Press {
    /// `hold` e `double` dicono se il controllo ha quei gesti: senza, il tocco parte subito.
    pub fn down(&mut self, now: u64, hold: bool, double: bool) -> Option<Gesture> {
        let mut pending = None;
        if let State::Waiting { released } = self.state {
            if now.saturating_sub(released) <= DOUBLE_MS {
                self.state = State::Consumed;
                return Some(Gesture::Double);
            }
            // il primo tocco era scaduto e non ancora consegnato
            pending = Some(Gesture::Tap);
        }
        if !hold && !double {
            self.state = State::Consumed;
            return Some(Gesture::Tap);
        }
        self.state = State::Down { since: now, hold, double };
        pending
    }

    pub fn up(&mut self, now: u64) -> Option<Gesture> {
        match self.state {
            State::Down { double: true, .. } => {
                self.state = State::Waiting { released: now };
                None
            }
            State::Down { .. } => {
                self.state = State::Idle;
                Some(Gesture::Tap)
            }
            State::Consumed => {
                self.state = State::Idle;
                None
            }
            _ => None,
        }
    }

    /// Da chiamare spesso: scattano la pressione lunga e il tocco in attesa.
    pub fn poll(&mut self, now: u64) -> Option<Gesture> {
        match self.state {
            State::Down { since, hold: true, .. } if now.saturating_sub(since) >= HOLD_MS => {
                self.state = State::Consumed;
                Some(Gesture::Hold)
            }
            State::Waiting { released } if now.saturating_sub(released) > DOUBLE_MS => {
                self.state = State::Idle;
                Some(Gesture::Tap)
            }
            _ => None,
        }
    }
}

/// Scatti di manopola: uno ravvicinato al precedente vale doppio.
#[derive(Debug, Clone, Copy, Default)]
pub struct Turn {
    last: Option<(u64, i8)>,
}

impl Turn {
    pub fn multiplier(&mut self, now: u64, direction: i8) -> u8 {
        let fast = self
            .last
            .is_some_and(|(t, d)| d == direction && now.saturating_sub(t) < FAST_TURN_MS);
        self.last = Some((now, direction));
        if fast { 2 } else { 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn senza_altri_gesti_il_tocco_parte_subito() {
        let mut p = Press::default();
        assert_eq!(p.down(0, false, false), Some(Gesture::Tap));
        assert_eq!(p.up(100), None);
    }

    #[test]
    fn pressione_lunga_e_tocco_breve() {
        let mut p = Press::default();
        assert_eq!(p.down(0, true, false), None);
        assert_eq!(p.poll(499), None);
        assert_eq!(p.poll(500), Some(Gesture::Hold));
        assert_eq!(p.up(900), None);
        assert_eq!(p.down(1000, true, false), None);
        assert_eq!(p.up(1100), Some(Gesture::Tap));
    }

    #[test]
    fn doppio_tocco_con_i_tempi_misurati() {
        // pressione a 0, rilascio a 99, seconda pressione a 200 (valori del dispositivo)
        let mut p = Press::default();
        assert_eq!(p.down(0, false, true), None);
        assert_eq!(p.up(99), None);
        assert_eq!(p.down(200, false, true), Some(Gesture::Double));
        assert_eq!(p.up(319), None);
        assert_eq!(p.poll(2000), None);
    }

    #[test]
    fn tocco_singolo_dopo_l_attesa() {
        let mut p = Press::default();
        p.down(0, false, true);
        p.up(100);
        assert_eq!(p.poll(400), None);
        assert_eq!(p.poll(401), Some(Gesture::Tap));
    }

    #[test]
    fn accelerazione_solo_nello_stesso_verso() {
        let mut t = Turn::default();
        assert_eq!(t.multiplier(0, 1), 1);
        assert_eq!(t.multiplier(36, 1), 2);
        assert_eq!(t.multiplier(60, -1), 1);
        assert_eq!(t.multiplier(500, -1), 1);
    }
}
