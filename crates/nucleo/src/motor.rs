//! El hilo que mueve la luz, 40 veces por segundo. No espera a la ventana ni a nadie.

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::live::{Frame, Live, Seen};
use crate::out::{Outs, Status};
use crate::show::{Fixture, Id, Show};
use crate::t;
use crate::wire::Node;

pub const RATE: f32 = 40.0;
const UNDO: usize = 100;

struct Core {
    show: Arc<Show>,
    live: Live,
    undo: Vec<Arc<Show>>,
    redo: Vec<Arc<Show>>,
    last: Option<(&'static str, Instant)>,
    frame: Arc<Frame>,
    status: Vec<Status>,
    nodes: Vec<Node>,
    search: bool,
    trouble: Option<String>,
    taps: Vec<Instant>,
    stop: bool,
}

/// Lo que hay en un momento dado.
#[derive(Clone)]
pub struct View {
    pub show: Arc<Show>,
    pub frame: Arc<Frame>,
    pub status: Vec<Status>,
    pub nodes: Vec<Node>,
    pub undo: bool,
    pub redo: bool,
}

impl View {
    pub fn seen(&self, id: Id) -> Seen {
        // El fotograma puede ser de antes del último cambio del patch.
        self.frame.table.slot(id, 0).and_then(|_| self.frame.seen.get(self.show.fixtures.iter().position(|f| f.id == id)?)).copied().unwrap_or_default()
    }

    pub fn value(&self, f: &Fixture, channel: usize) -> f32 {
        self.frame.table.slot(f.id, channel).and_then(|s| self.frame.values.get(s)).copied().unwrap_or_else(|| f.profile.default(channel))
    }
}

#[derive(Clone)]
pub struct Motor {
    core: Arc<Mutex<Core>>,
}

/// Al soltarlo, el motor se para.
pub struct Running {
    motor: Motor,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.motor.core().stop = true;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Motor {
    /// `extra`: otras direcciones donde buscar nodos.
    pub fn start(show: Show, extra: Vec<Ipv4Addr>) -> (Motor, Running) {
        let core = Core {
            show: Arc::new(show),
            live: Live::default(),
            undo: vec![],
            redo: vec![],
            last: None,
            frame: Arc::default(),
            status: vec![],
            nodes: vec![],
            search: false,
            trouble: None,
            taps: vec![],
            stop: false,
        };
        let motor = Motor { core: Arc::new(Mutex::new(core)) };
        let mine = motor.clone();
        let thread = std::thread::Builder::new().name("luz".into()).spawn(move || mine.run(&extra)).ok();
        (motor.clone(), Running { motor, thread })
    }

    fn core(&self) -> MutexGuard<'_, Core> {
        // Si algo ha fallado en la ventana, la luz sigue.
        self.core.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self, extra: &[Ipv4Addr]) {
        let step = Duration::from_secs_f32(1.0 / RATE);
        let mut outs = Outs::default();
        let mut last = Instant::now();
        let mut next = last + step;
        loop {
            let now = Instant::now();
            let dt = (now - last).as_secs_f32().min(1.0);
            last = now;
            let (show, frame, search) = {
                let mut c = self.core();
                if c.stop {
                    return;
                }
                let show = c.show.clone();
                c.frame = Arc::new(c.live.tick(&show, dt));
                (show, c.frame.clone(), std::mem::take(&mut c.search))
            };
            // Sin el cerrojo: si la red se atasca, que la ventana no lo note.
            outs.send(&show, &frame.universes);
            let trouble = if search { outs.search(extra).err() } else { None };
            {
                let mut c = self.core();
                if c.status != outs.status {
                    c.status.clone_from(&outs.status);
                }
                if c.nodes != outs.nodes {
                    c.nodes.clone_from(&outs.nodes);
                }
                if let Some(e) = trouble {
                    c.trouble = Some(t!("No se pueden buscar nodos: {e:#}", "Cannot look for nodes: {e:#}"));
                }
            }
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
                next += step;
            } else {
                next = now + step;
            }
        }
    }

    pub fn view(&self) -> View {
        let c = self.core();
        View { show: c.show.clone(), frame: c.frame.clone(), status: c.status.clone(), nodes: c.nodes.clone(), undo: !c.undo.is_empty(), redo: !c.redo.is_empty() }
    }

    pub fn live<R>(&self, f: impl FnOnce(&mut Live, &Show) -> R) -> R {
        let mut c = self.core();
        let show = c.show.clone();
        f(&mut c.live, &show)
    }

    /// Cambia el espectáculo. Lo seguido con el mismo nombre (arrastrar algo) se deshace de una vez.
    pub fn edit<R>(&self, what: &'static str, f: impl FnOnce(&mut Show) -> R) -> R {
        let mut c = self.core();
        let old = c.show.clone();
        let r = f(Arc::make_mut(&mut c.show));
        if *old == *c.show {
            c.show = old;
            return r;
        }
        let same = c.last.is_some_and(|(w, t)| w == what && t.elapsed() < Duration::from_millis(700));
        c.last = Some((what, Instant::now()));
        if !same {
            c.undo.push(old);
            if c.undo.len() > UNDO {
                c.undo.remove(0);
            }
        }
        c.redo.clear();
        r
    }

    pub fn undo(&self) {
        self.travel(|c| (&mut c.undo, &mut c.redo));
    }

    pub fn redo(&self) {
        self.travel(|c| (&mut c.redo, &mut c.undo));
    }

    fn travel(&self, ways: impl Fn(&mut Core) -> (&mut Vec<Arc<Show>>, &mut Vec<Arc<Show>>)) {
        let mut c = self.core();
        let now = c.show.clone();
        let (from, to) = ways(&mut c);
        let Some(show) = from.pop() else { return };
        to.push(now);
        c.show = show;
        c.last = None;
    }

    /// Otro espectáculo, desde el principio.
    pub fn load(&self, show: Show, live: Live) {
        let mut c = self.core();
        (c.show, c.live) = (Arc::new(show), live);
        c.undo.clear();
        c.redo.clear();
        c.last = None;
    }

    /// Un golpe del tempo. Con dos ya hay uno; con más, la media.
    pub fn tap(&self) {
        let mut c = self.core();
        let now = Instant::now();
        if c.taps.last().is_some_and(|t| now - *t > Duration::from_secs(2)) {
            c.taps.clear();
        }
        c.taps.push(now);
        if c.taps.len() > 8 {
            c.taps.remove(0);
        }
        let bpm = match c.taps.len() {
            1 => c.live.bpm,
            n => 60.0 * (n - 1) as f32 / (now - c.taps[0]).as_secs_f32().max(0.01),
        };
        c.live.tap(bpm);
    }

    pub fn search(&self) {
        self.core().search = true;
    }

    pub fn trouble(&self) -> Option<String> {
        self.core().trouble.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::demo;

    #[test]
    fn undoing() {
        let (m, _running) = Motor::start(demo(), vec![]);
        let name = |m: &Motor| m.view().show.fixtures[0].name.clone();
        let first = name(&m);
        m.edit("nombre", |s| s.fixtures[0].name = "a".into());
        m.edit("nombre", |s| s.fixtures[0].name = "b".into());
        m.edit("otra cosa", |s| s.fixtures[0].name = "c".into());
        m.edit("nada", |_| ());
        m.undo();
        assert_eq!(name(&m), "b");
        m.undo();
        assert_eq!((name(&m), m.view().undo), (first, false));
        m.redo();
        assert_eq!(name(&m), "b");
    }
}
