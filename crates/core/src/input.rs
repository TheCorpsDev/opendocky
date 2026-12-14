//! Decodifica degli ingressi dell'AKP03E rev. 2, secondo la mappa rilevata sul dispositivo
//! (`docs/mappa-akp03e.json`). Nei pacchetti il codice è al byte 9 e lo stato al byte 10.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Tasto con display, 0-5 in ordine di lettura.
    Key { index: usize, pressed: bool },
    /// Tasto tondo, 0-2 da sinistra.
    Button { index: usize, pressed: bool },
    /// Manopola: 0 grande, 1 piccola sinistra, 2 piccola destra.
    KnobPress { index: usize, pressed: bool },
    /// +1 orario, -1 antiorario; un evento per scatto.
    KnobTurn { index: usize, direction: i8 },
}

pub fn decode(code: u8, state: u8) -> Option<Input> {
    let pressed = state == 1;
    Some(match code {
        0x01..=0x06 => Input::Key { index: usize::from(code - 1), pressed },
        0x25 => Input::Button { index: 0, pressed },
        0x30 => Input::Button { index: 1, pressed },
        0x31 => Input::Button { index: 2, pressed },
        0x35 => Input::KnobPress { index: 0, pressed },
        0x33 => Input::KnobPress { index: 1, pressed },
        0x34 => Input::KnobPress { index: 2, pressed },
        0x51 => Input::KnobTurn { index: 0, direction: 1 },
        0x50 => Input::KnobTurn { index: 0, direction: -1 },
        0x91 => Input::KnobTurn { index: 1, direction: 1 },
        0x90 => Input::KnobTurn { index: 1, direction: -1 },
        0x61 => Input::KnobTurn { index: 2, direction: 1 },
        0x60 => Input::KnobTurn { index: 2, direction: -1 },
        _ => return None,
    })
}

/// Un pacchetto di ingresso inizia con "ACK".
pub fn parse_report(data: &[u8]) -> Option<Input> {
    if data.len() < 11 || !data.starts_with(b"ACK") {
        return None;
    }
    decode(data[9], data[10])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La decodifica deve combaciare con la mappa rilevata sul dispositivo vero.
    #[test]
    fn combacia_con_la_mappa_rilevata() {
        let map: serde_json::Value =
            serde_json::from_str(include_str!("../../../docs/mappa-akp03e.json")).unwrap();
        let get = |group: &str, name: &str| {
            let v = &map[group][name];
            decode(v["codice"].as_u64().unwrap() as u8, v["stato"].as_u64().unwrap() as u8).unwrap()
        };
        let keys = ["alto_sinistra", "alto_centro", "alto_destra", "basso_sinistra", "basso_centro", "basso_destra"];
        for (index, name) in keys.iter().enumerate() {
            assert_eq!(get("tasti_lcd", name), Input::Key { index, pressed: true });
        }
        for (index, name) in ["sinistra", "centro", "destra"].iter().enumerate() {
            assert_eq!(get("tasti_tondi", name), Input::Button { index, pressed: true });
        }
        for (index, name) in ["grande", "piccola_sinistra", "piccola_destra"].iter().enumerate() {
            let knob = &map["manopole"][name];
            let code = |k: &str| {
                decode(knob[k]["codice"].as_u64().unwrap() as u8, knob[k]["stato"].as_u64().unwrap() as u8)
            };
            assert_eq!(code("orario"), Some(Input::KnobTurn { index, direction: 1 }));
            assert_eq!(code("antiorario"), Some(Input::KnobTurn { index, direction: -1 }));
            assert_eq!(code("pressione"), Some(Input::KnobPress { index, pressed: true }));
        }
    }

    #[test]
    fn scarta_i_pacchetti_estranei() {
        assert_eq!(parse_report(&[0u8; 16]), None);
        let mut ok = b"ACK\0\0OK\0\0".to_vec();
        ok.extend([0x01, 0x00]);
        assert_eq!(parse_report(&ok), Some(Input::Key { index: 0, pressed: false }));
    }
}
