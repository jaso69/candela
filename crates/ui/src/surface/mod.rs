//! Mandos MIDI. Van en su hilo y hablan con el motor: siguen con la ventana minimizada.

mod midi;
pub mod page;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use candela_nucleo::store::Store;
use candela_nucleo::{Id, Live, Motor, Show, t};
use midi::MidiKey;
use serde::{Deserialize, Serialize};

/// Escenas y grupos por su puesto, no por cuáles son: así vale para cualquier espectáculo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Go,
    Back,
    Blackout,
    Release,
    Tap,
    Master,
    Scene(usize),
    Group(usize),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bind {
    port: String,
    key: MidiKey,
    action: Action,
}

pub enum In {
    Midi(String, MidiKey, f32),
    Ports(Vec<String>),
    Trouble(String),
}

#[derive(Default)]
struct State {
    binds: Vec<Bind>,
    ports: Vec<String>,
    learning: Option<Action>,
    trouble: Option<String>,
}

pub struct Surface {
    state: Arc<Mutex<State>>,
    store: Store,
}

fn locked(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Surface {
    pub fn start(motor: Motor, store: Store) -> Surface {
        let state = Arc::new(Mutex::new(State { binds: store.surface(), ..Default::default() }));
        let (tx, rx) = channel();
        let (lights, orders) = channel();
        midi::start(tx, orders);
        let (mine, files) = (state.clone(), store.clone());
        std::thread::spawn(move || run(&motor, &mine, &files, &rx, &lights));
        Surface { state, store }
    }
}

impl Action {
    fn is_fader(self) -> bool {
        matches!(self, Action::Master | Action::Group(_))
    }

    fn scene(self, show: &Show) -> Option<Id> {
        if let Action::Scene(n) = self { show.desk().nth(n).map(|s| s.id) } else { None }
    }

    /// Dónde está el fader en la mesa.
    fn level(self, l: &Live, show: &Show) -> Option<f32> {
        match self {
            Action::Master => Some(l.master),
            Action::Group(n) => show.groups.get(n).map(|g| l.groups.get(&g.id).copied().unwrap_or(1.0)),
            _ => None,
        }
    }

    fn lit(self, l: &Live, show: &Show) -> bool {
        match self {
            Action::Blackout => l.blackout,
            Action::Scene(_) => self.scene(show).is_some_and(|s| l.is_on(s)),
            _ => false,
        }
    }
}

/// Un fader de verdad que no está donde el de la mesa no manda hasta que pasa por él.
fn picks_up(before: Option<f32>, new: f32, desk: f32) -> bool {
    const NEAR: f32 = 0.03;
    (new - desk).abs() <= NEAR || before.is_some_and(|b| (b - desk).abs() <= NEAR || (b < desk) != (new < desk))
}

fn act(motor: &Motor, action: Action, before: Option<f32>, v: f32) {
    if action.is_fader() {
        motor.live(|l, show| {
            if !action.level(l, show).is_some_and(|desk| picks_up(before, v, desk)) {
                return;
            }
            match action {
                Action::Master => l.master = v,
                Action::Group(n) => drop(l.groups.insert(show.groups[n].id, v)),
                _ => {}
            }
        });
        return;
    }
    // Un botón: al apretar, no al soltar ni mientras tanto.
    if v < 0.5 && !(v > 0.0 && before.unwrap_or(0.0) == 0.0) || before.is_some_and(|b| b > 0.0) {
        return;
    }
    if action == Action::Tap {
        return motor.tap();
    }
    motor.live(|l, show| match action {
        Action::Go => l.go(show),
        Action::Back => l.back(show),
        Action::Blackout => l.blackout = !l.blackout,
        Action::Release => l.release_scenes(2.0),
        _ => {
            if let Some(s) = action.scene(show) {
                l.press(show, s);
            }
        }
    });
}

fn run(motor: &Motor, state: &Mutex<State>, store: &Store, rx: &Receiver<In>, lights: &Sender<midi::Light>) {
    let mut values: HashMap<(String, MidiKey), (f32, Instant)> = HashMap::new();
    let mut shown: HashMap<(String, MidiKey), u16> = HashMap::new();
    loop {
        match rx.recv_timeout(Duration::from_millis(60)) {
            Ok(In::Midi(port, key, v)) => {
                let before = values.insert((port.clone(), key), (v, Instant::now())).map(|b| b.0);
                let action = {
                    let mut s = locked(state);
                    if let Some(action) = s.learning.filter(|_| v > 0.0) {
                        s.learning = None;
                        s.binds.retain(|b| b.action != action && !(b.port == port && b.key == key));
                        s.binds.push(Bind { port, key, action });
                        if let Err(e) = store.save_surface(&s.binds) {
                            s.trouble = Some(t!("no se puede guardar: {e:#}", "cannot save: {e:#}"));
                        }
                        None
                    } else {
                        s.binds.iter().find(|b| b.port == port && b.key == key).map(|b| b.action)
                    }
                };
                if let Some(a) = action {
                    act(motor, a, before, v);
                }
            }
            Ok(In::Ports(p)) => {
                // Uno recién enchufado no sabe nada.
                shown.clear();
                locked(state).ports = p;
            }
            Ok(In::Trouble(t)) => locked(state).trouble = Some(t),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let binds = locked(state).binds.clone();
        for b in binds {
            let v = motor.live(|l, show| b.action.level(l, show).unwrap_or_else(|| b.action.lit(l, show) as u8 as f32));
            let at = (b.port.clone(), b.key);
            // A un fader con motor no se le lleva la contraria mientras se mueve.
            if b.action.is_fader() && values.get(&at).is_some_and(|(_, t)| t.elapsed() < Duration::from_millis(400)) {
                continue;
            }
            let v = (v * 16383.0) as u16;
            if shown.insert(at, v) != Some(v) {
                let _ = lights.send((b.port, b.key, v));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candela_nucleo::show::demo;

    #[test]
    fn faders_do_not_jump() {
        assert!(!picks_up(None, 0.2, 1.0) && !picks_up(Some(0.2), 0.5, 1.0));
        assert!(picks_up(Some(0.5), 0.99, 1.0) && picks_up(Some(0.4), 0.8, 0.6) && picks_up(Some(0.6), 0.1, 0.6));
    }

    #[test]
    fn buttons_and_faders() {
        let (m, _running) = Motor::start(demo(), vec![]);
        let on = |m: &Motor| m.live(|l, s| l.is_on(s.scenes[1].id));
        act(&m, Action::Scene(1), None, 1.0);
        assert!(on(&m));
        // Soltarlo no hace nada, y apretar flojo también vale.
        act(&m, Action::Blackout, None, 0.2);
        act(&m, Action::Blackout, Some(0.2), 0.0);
        assert!(m.live(|l, _| l.blackout));
        act(&m, Action::Master, None, 0.98);
        act(&m, Action::Master, Some(0.98), 0.3);
        assert_eq!(m.live(|l, _| l.master), 0.3);
        act(&m, Action::Scene(99), None, 1.0);
        act(&m, Action::Group(99), None, 1.0);
    }
}
