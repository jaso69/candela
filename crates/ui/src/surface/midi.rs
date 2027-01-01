//! Los controladores MIDI: se escucha a todos los enchufados, y se les dice qué encender.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use candela_nucleo::t;
use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use serde::{Deserialize, Serialize};

use super::In;

const NAME: &str = "Candela";
/// Cada cuánto se mira si se ha enchufado o quitado alguno.
const LOOK: Duration = Duration::from_secs(1);

/// Un botón o un fader: el canal, desde 0, y su número.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MidiKey {
    Note(u8, u8),
    Cc(u8, u8),
    Bend(u8),
}

impl MidiKey {
    pub fn label(self) -> String {
        match self {
            MidiKey::Note(c, n) => t!("nota {n}, canal {}", "note {n}, channel {}", c + 1),
            MidiKey::Cc(c, n) => t!("control {n}, canal {}", "control {n}, channel {}", c + 1),
            MidiKey::Bend(c) => t!("pitch bend, canal {}", "pitch bend, channel {}", c + 1),
        }
    }

    /// Y su valor, de 0 a 1. None: es otra cosa.
    fn read(m: &[u8]) -> Option<(MidiKey, f32)> {
        let (kind, c) = (m.first()? & 0xf0, m[0] & 0x0f);
        let (a, b) = (*m.get(1)?, *m.get(2)?);
        let v = b as f32 / 127.0;
        match kind {
            0x80 => Some((MidiKey::Note(c, a), 0.0)),
            0x90 => Some((MidiKey::Note(c, a), v)),
            0xb0 => Some((MidiKey::Cc(c, a), v)),
            0xe0 => Some((MidiKey::Bend(c), ((b as u16) << 7 | a as u16) as f32 / 16383.0)),
            _ => None,
        }
    }

    /// `v`: hasta 16383.
    fn write(self, v: u16) -> [u8; 3] {
        let (high, low) = ((v >> 7) as u8 & 0x7f, v as u8 & 0x7f);
        match self {
            MidiKey::Note(c, n) => [0x90 | c, n, high],
            MidiKey::Cc(c, n) => [0xb0 | c, n, high],
            MidiKey::Bend(c) => [0xe0 | c, low, high],
        }
    }
}

/// Su nombre, sin los números que cambian cada día: «X:X MIDI 1 28:0».
fn steady(name: &str) -> String {
    let name = name.rsplit_once(' ').filter(|(_, n)| n.split_once(':').is_some_and(|(a, b)| a.parse::<u32>().is_ok() && b.parse::<u32>().is_ok())).map_or(name, |n| n.0);
    // «Cliente:Puerto», que suelen ser lo mismo dos veces.
    match name.split_once(':') {
        Some((client, port)) if port.starts_with(client) => port.into(),
        _ => name.into(),
    }
}

/// Los del propio sistema, y los nuestros.
fn not_a_device(name: &str) -> bool {
    ["Midi Through", "PipeWire", NAME].iter().any(|n| name.starts_with(n))
}

pub type Light = (String, MidiKey, u16);

pub fn start(tx: Sender<In>, lights: Receiver<Light>) {
    std::thread::spawn(move || {
        if let Err(e) = run(&tx, &lights) {
            let _ = tx.send(In::Trouble(t!("sin MIDI: {e}", "no MIDI: {e}")));
        }
    });
}

fn run(tx: &Sender<In>, lights: &Receiver<Light>) -> Result<(), Box<dyn std::error::Error>> {
    let (look_in, look_out) = (MidiInput::new(NAME)?, MidiOutput::new(NAME)?);
    // Por su número de hoy: puede haber dos con el mismo nombre.
    let mut ins: HashMap<String, (String, MidiInputConnection<()>)> = HashMap::new();
    let mut outs: HashMap<String, (String, MidiOutputConnection)> = HashMap::new();
    let mut known: Option<Vec<String>> = None;
    let mut looked: Option<Instant> = None;
    loop {
        if looked.is_none_or(|l| l.elapsed() >= LOOK) {
            looked = Some(Instant::now());
            let found: Vec<_> = look_in.ports().into_iter().filter_map(|p| Some((look_in.port_name(&p).ok()?, p))).filter(|p| !not_a_device(&p.0)).collect();
            ins.retain(|full, _| found.iter().any(|f| &f.0 == full));
            for (full, port) in found {
                if !ins.contains_key(&full) {
                    let mut input = MidiInput::new(NAME)?;
                    input.ignore(Ignore::All);
                    let (name, tx) = (steady(&full), tx.clone());
                    let from = name.clone();
                    if let Ok(c) = input.connect(&port, "entrada", move |_, m, ()| drop(MidiKey::read(m).map(|(k, v)| tx.send(In::Midi(from.clone(), k, v)))), ()) {
                        ins.insert(full, (name, c));
                    }
                }
            }
            let found: Vec<_> = look_out.ports().into_iter().filter_map(|p| Some((look_out.port_name(&p).ok()?, p))).filter(|p| !not_a_device(&p.0)).collect();
            outs.retain(|full, _| found.iter().any(|f| &f.0 == full));
            for (full, port) in found {
                if !outs.contains_key(&full) && let Ok(c) = MidiOutput::new(NAME)?.connect(&port, "luces") {
                    outs.insert(full.clone(), (steady(&full), c));
                }
            }
            let mut names: Vec<String> = ins.values().map(|i| i.0.clone()).collect();
            names.sort();
            names.dedup();
            if known.as_ref() != Some(&names) {
                known = Some(names.clone());
                tx.send(In::Ports(names))?;
            }
        }
        match lights.recv_timeout(LOOK / 4) {
            Ok((port, key, v)) => {
                for (_, c) in outs.values_mut().filter(|o| o.0 == port) {
                    let _ = c.send(&key.write(v));
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages() {
        assert_eq!(MidiKey::read(&[0x91, 36, 127]), Some((MidiKey::Note(1, 36), 1.0)));
        assert_eq!(MidiKey::read(&[0x81, 36, 64]), Some((MidiKey::Note(1, 36), 0.0)));
        assert_eq!(MidiKey::read(&[0xe2, 0x7f, 0x7f]), Some((MidiKey::Bend(2), 1.0)));
        assert_eq!((MidiKey::read(&[0xf8]), MidiKey::read(&[]), MidiKey::read(&[0xc0, 4])), (None, None, None));
        assert_eq!((MidiKey::Cc(0, 7).write(16383), MidiKey::Bend(1).write(8192)), ([0xb0, 7, 127], [0xe1, 0, 64]));
        assert_eq!(steady("nanoKONTROL2:nanoKONTROL2 nanoKONTROL2 _ CTRL 28:0"), "nanoKONTROL2 nanoKONTROL2 _ CTRL");
        assert_eq!(steady("X-Touch MINI:MIDI 1 24:0"), "X-Touch MINI:MIDI 1");
        assert_eq!(steady("Sin número"), "Sin número");
    }
}
