//! Lo que se guarda de un espectáculo: aparatos, grupos, escenas, guion y salidas.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::idioma::tr;
use crate::profile::{self, Attr, Profile};
use crate::t;

pub type Id = u32;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Fixture {
    pub id: Id,
    pub name: String,
    pub profile: Arc<Profile>,
    /// Desde 1, como la dirección.
    pub universe: u16,
    pub address: u16,
    /// En el plano, de 0 a 1.
    pub pos: [f32; 2],
    #[serde(default)]
    pub invert_pan: bool,
    #[serde(default)]
    pub invert_tilt: bool,
}

impl Fixture {
    pub fn last(&self) -> u16 {
        self.address + (self.profile.channels.len() as u16).max(1) - 1
    }

    pub fn overlaps(&self, o: &Fixture) -> bool {
        self.id != o.id && self.universe == o.universe && self.address <= o.last() && o.address <= self.last()
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Group {
    pub id: Id,
    pub name: String,
    pub fixtures: Vec<Id>,
}

/// Los valores de algunos canales, de 0 a 1, y lo que se mueve encima.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Look {
    pub values: BTreeMap<Id, BTreeMap<u16, f32>>,
    #[serde(default)]
    pub effects: Vec<Effect>,
}

impl Look {
    pub fn is_empty(&self) -> bool {
        self.values.values().all(|v| v.is_empty()) && self.effects.is_empty()
    }

    pub fn set(&mut self, f: Id, channel: usize, v: f32) {
        self.values.entry(f).or_default().insert(channel as u16, v.clamp(0.0, 1.0));
    }

    pub fn get(&self, f: Id, channel: usize) -> Option<f32> {
        self.values.get(&f)?.get(&(channel as u16)).copied()
    }

    /// El color, en los canales que tenga el aparato.
    pub fn set_color(&mut self, f: &Fixture, [r, g, b]: [f32; 3]) {
        let white = r.min(g).min(b);
        for (i, c) in f.profile.channels.iter().enumerate().filter(|(_, c)| c.fine_of.is_none()) {
            let v = match c.attr {
                Attr::Red => r,
                Attr::Green => g,
                Attr::Blue => b,
                Attr::Cyan => 1.0 - r,
                Attr::Magenta => 1.0 - g,
                Attr::Yellow => 1.0 - b,
                Attr::White if f.profile.mixes_color() => white,
                _ => continue,
            };
            self.set(f.id, i, v);
        }
    }

    pub fn remove_fixture(&mut self, id: Id) {
        self.values.remove(&id);
        for e in &mut self.effects {
            e.fixtures.retain(|f| *f != id);
        }
        self.effects.retain(|e| !e.fixtures.is_empty());
    }

    /// Pone un efecto en esos aparatos, en lugar del que tuvieran de su clase.
    pub fn put_effect(&mut self, effect: Effect) {
        for e in self.effects.iter_mut().filter(|e| e.kind.family() == effect.kind.family()) {
            e.fixtures.retain(|f| !effect.fixtures.contains(f));
        }
        self.effects.push(effect);
        self.effects.retain(|e| !e.fixtures.is_empty());
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Wave,
    Chase,
    Pulse,
    Sparkle,
    Rainbow,
    TwoColors,
    Circle,
    Eight,
    Sweep,
    Nod,
}

/// Lo que mueve un efecto. En un aparato hay como mucho uno de cada.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Family {
    Level,
    Color,
    Position,
}

impl Kind {
    pub const ALL: [Kind; 10] = [Kind::Wave, Kind::Chase, Kind::Pulse, Kind::Sparkle, Kind::Rainbow, Kind::TwoColors, Kind::Circle, Kind::Eight, Kind::Sweep, Kind::Nod];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Wave => tr("Onda", "Wave"),
            Kind::Chase => "Chase",
            Kind::Pulse => tr("Pulso", "Pulse"),
            Kind::Sparkle => tr("Chispas", "Sparkle"),
            Kind::Rainbow => tr("Arcoíris", "Rainbow"),
            Kind::TwoColors => tr("Dos colores", "Two colors"),
            Kind::Circle => tr("Círculo", "Circle"),
            Kind::Eight => tr("Ocho", "Eight"),
            Kind::Sweep => tr("Barrido", "Sweep"),
            Kind::Nod => tr("Vaivén", "Nod"),
        }
    }

    pub fn family(self) -> Family {
        match self {
            Kind::Wave | Kind::Chase | Kind::Pulse | Kind::Sparkle => Family::Level,
            Kind::Rainbow | Kind::TwoColors => Family::Color,
            _ => Family::Position,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Effect {
    pub kind: Kind,
    /// En orden: de ahí sale quién va antes.
    pub fixtures: Vec<Id>,
    /// De 0 a 1.
    pub size: f32,
    /// Cuántos golpes de tempo dura una vuelta.
    pub beats: f32,
    /// Cuánto se retrasa el último respecto del primero, en vueltas. En negativo, al revés.
    pub spread: f32,
    pub color: [f32; 3],
}

impl Effect {
    pub fn new(kind: Kind, fixtures: Vec<Id>) -> Effect {
        let (size, beats) = match kind.family() {
            Family::Level => (1.0, 4.0),
            Family::Color => (1.0, 16.0),
            Family::Position => (0.4, 8.0),
        };
        let beats = if matches!(kind, Kind::Pulse | Kind::Sparkle) { 1.0 } else { beats };
        let spread = if kind == Kind::Pulse { 0.0 } else { 1.0 };
        Effect { kind, fixtures, size, beats, spread, color: [0.0, 0.2, 1.0] }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Scene {
    pub id: Id,
    pub name: String,
    pub color: [u8; 3],
    /// Segundos.
    pub fade: f32,
    /// Se pone encima de lo que haya, en vez de sustituirlo.
    pub add: bool,
    /// Tiene botón en Directo. Si no, solo está en la biblioteca.
    #[serde(default = "yes")]
    pub desk: bool,
    pub look: Look,
}

/// Los ficheros de antes de la biblioteca: todas estaban en Directo.
fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Cue {
    pub scene: Id,
    /// None: el de la escena.
    pub fade: Option<f32>,
    /// Pasa sola a la siguiente, tantos segundos después de acabar de entrar.
    pub follow: Option<f32>,
    pub note: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// Sin destino: a todos los de la red.
    ArtNet { to: Option<Ipv4Addr>, universe: u16 },
    /// Sin destino: multidifusión, lo normal.
    Sacn { to: Option<Ipv4Addr>, universe: u16, priority: u8 },
    /// Enttec DMX USB Pro y compatibles: llevan su propio procesador.
    UsbPro { port: String },
    /// Enttec Open DMX y otros cables FTDI: el ritmo lo lleva el ordenador.
    OpenDmx { port: String },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Output {
    pub on: bool,
    /// El universo de Candela que sale por aquí.
    pub universe: u16,
    pub way: Way,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Show {
    pub version: u32,
    pub fixtures: Vec<Fixture>,
    pub groups: Vec<Group>,
    pub scenes: Vec<Scene>,
    pub cues: Vec<Cue>,
    /// Después del último paso del guion, el primero.
    pub cycle: bool,
    pub outputs: Vec<Output>,
    /// Por qué tarjeta de red. None: la que sale a la red.
    pub interface: Option<Ipv4Addr>,
}

pub const VERSION: u32 = 1;

impl Default for Show {
    fn default() -> Show {
        Show { version: VERSION, fixtures: vec![], groups: vec![], scenes: vec![], cues: vec![], cycle: false, outputs: vec![], interface: None }
    }
}

impl Show {
    pub fn fixture(&self, id: Id) -> Option<&Fixture> {
        self.fixtures.iter().find(|f| f.id == id)
    }

    pub fn scene(&self, id: Id) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }

    /// Las de Directo, en su orden.
    pub fn desk(&self) -> impl Iterator<Item = &Scene> {
        self.scenes.iter().filter(|s| s.desk)
    }

    /// La pone en Directo, al final, o la quita de ahí. En la biblioteca sigue.
    pub fn set_desk(&mut self, id: Id, on: bool) {
        let Some(i) = self.scenes.iter().position(|s| s.id == id && s.desk != on) else { return };
        self.scenes[i].desk = on;
        if on {
            let s = self.scenes.remove(i);
            self.scenes.push(s);
        }
    }

    pub fn next_id(&self) -> Id {
        let ids = self.fixtures.iter().map(|f| f.id).chain(self.groups.iter().map(|g| g.id)).chain(self.scenes.iter().map(|s| s.id));
        ids.max().unwrap_or(0) + 1
    }

    /// Dónde caben tantos canales seguidos, desde ese universo.
    pub fn free(&self, universe: u16, channels: u16) -> (u16, u16) {
        let mut u = universe.max(1);
        loop {
            let mut at = 1;
            let mut used: Vec<_> = self.fixtures.iter().filter(|f| f.universe == u).map(|f| (f.address, f.last())).collect();
            used.sort();
            for (from, to) in used {
                if from >= at + channels {
                    break;
                }
                at = at.max(to + 1);
            }
            if at + channels.max(1) - 1 <= 512 || u == u16::MAX {
                return (u, at.min(512));
            }
            u += 1;
        }
    }

    /// Lo que está mal puesto: pisa a otro o se sale del universo.
    pub fn clash(&self, f: &Fixture) -> Option<String> {
        if f.last() > 512 {
            return Some(tr("Se sale del universo: acaba después del canal 512", "It does not fit in the universe: it ends after channel 512").into());
        }
        self.fixtures.iter().find(|o| f.overlaps(o)).map(|o| t!("Pisa canales de «{}»", "Overlaps channels of “{}”", o.name))
    }

    /// Añade aparatos seguidos, repartidos por el plano, y dice cuáles son.
    pub fn add(&mut self, profile: Arc<Profile>, name: &str, count: usize, universe: u16, address: u16) -> Vec<Id> {
        let size = profile.channels.len() as u16;
        let (mut u, mut at) = (universe, address);
        let row = self.free_row();
        let mut ids = Vec::new();
        for i in 0..count {
            if at + size - 1 > 512 {
                (u, at) = self.free(u + 1, size);
            }
            let id = self.next_id();
            let name = if count == 1 { name.to_owned() } else { format!("{name} {}", i + 1) };
            let x = (i as f32 + 0.5) / count as f32;
            self.fixtures.push(Fixture { id, name, profile: profile.clone(), universe: u, address: at, pos: [x, row], invert_pan: false, invert_tilt: false });
            ids.push(id);
            at += size;
        }
        ids
    }

    fn free_row(&self) -> f32 {
        let taken = |y: f32| self.fixtures.iter().filter(|f| (f.pos[1] - y).abs() < 0.07).count();
        let rows = (0..6).map(|i| 0.12 + i as f32 * 0.15);
        rows.min_by_key(|y| taken(*y)).unwrap_or(0.5)
    }

    pub fn remove_fixture(&mut self, id: Id) {
        self.fixtures.retain(|f| f.id != id);
        for g in &mut self.groups {
            g.fixtures.retain(|f| *f != id);
        }
        for s in &mut self.scenes {
            s.look.remove_fixture(id);
        }
    }

    /// De la biblioteca, y con ella sus cues.
    pub fn remove_scene(&mut self, id: Id) {
        self.scenes.retain(|s| s.id != id);
        self.cues.retain(|c| c.scene != id);
    }

    /// Lo que un fichero tocado a mano podría traer y haría fallar al motor.
    pub fn check(&self) -> anyhow::Result<()> {
        if self.version != VERSION {
            anyhow::bail!(tr("es de una versión más nueva de Candela", "it comes from a newer version of Candela"));
        }
        for f in &self.fixtures {
            if let Some(p) = f.profile.problem() {
                anyhow::bail!(t!("el equipo «{}» está mal: {p}", "fixture “{}” is wrong: {p}", f.name));
            }
            if !(1..=512).contains(&f.address) || f.universe == 0 {
                anyhow::bail!(t!("el equipo «{}» tiene una dirección que no existe", "fixture “{}” has an address that does not exist", f.name));
            }
        }
        Ok(())
    }
}

/// Un escenario pequeño para probar, sin ninguna salida.
pub fn demo() -> Show {
    let all = profile::generic();
    let get = |m: &str| Arc::new(all.iter().find(|p| p.model == m).cloned().unwrap_or_default());
    let mut s = Show::default();
    let place = |s: &mut Show, model: &str, name: &str, n: usize, y: f32| {
        let (u, a) = s.free(1, get(model).channels.len() as u16);
        let ids = s.add(get(model), name, n, u, a);
        for f in s.fixtures.iter_mut().filter(|f| ids.contains(&f.id)) {
            f.pos[1] = y;
        }
        ids
    };
    let back = place(&mut s, "Dimmer + RGBW", tr("Contra", "Back"), 8, 0.12);
    let heads = place(&mut s, "Cabeza móvil wash", tr("Móvil", "Mover"), 6, 0.32);
    let side = place(&mut s, "RGB", tr("Calle", "Side"), 4, 0.55);
    let front = place(&mut s, "Dimmer + blanco variable", tr("Frontal", "Front"), 6, 0.86);
    for (i, id) in side.iter().enumerate() {
        if let Some(f) = s.fixtures.iter_mut().find(|f| f.id == *id) {
            f.pos = [if i % 2 == 0 { 0.05 } else { 0.95 }, if i < 2 { 0.5 } else { 0.68 }];
        }
    }
    for (name, ids) in [(tr("Contras", "Back"), &back), (tr("Móviles", "Movers"), &heads), (tr("Calles", "Sides"), &side), (tr("Frontales", "Front"), &front)] {
        let id = s.next_id();
        s.groups.push(Group { id, name: name.into(), fixtures: ids.clone() });
    }
    let look = |s: &Show, parts: &[(&[Id], f32, Option<[f32; 3]>)], effects: Vec<Effect>| {
        let mut l = Look { effects, ..Default::default() };
        for (ids, level, color) in parts {
            for f in ids.iter().filter_map(|id| s.fixture(*id)) {
                if let Some(at) = f.profile.level() {
                    l.set(f.id, at, *level);
                }
                if let Some(c) = color {
                    l.set_color(f, *c);
                }
            }
        }
        l
    };
    let fx = |kind, ids: &[Id]| Effect::new(kind, ids.to_vec());
    let (blue, amber, pink, teal) = ([0.05, 0.15, 1.0], [1.0, 0.45, 0.05], [1.0, 0.05, 0.5], [0.0, 0.9, 0.7]);
    let mut aim = look(&s, &[(&heads, 1.0, Some([1.0; 3])), (&back, 0.3, Some(blue)), (&front, 0.4, None)], vec![]);
    for (i, id) in heads.iter().enumerate() {
        aim.set(*id, 0, 0.62 - i as f32 * 0.048);
        aim.set(*id, 2, 0.66);
    }
    let scenes = [
        (tr("Entrada de público", "Doors open"), [76, 171, 223], 3.0, false, look(&s, &[(&back, 0.6, Some(blue)), (&side, 0.5, Some(blue)), (&front, 0.25, None)], vec![])),
        (tr("Ponencia", "Talk"), [255, 214, 150], 2.0, false, look(&s, &[(&front, 0.9, None), (&back, 0.35, Some(blue))], vec![])),
        (tr("Premio", "Award"), [255, 181, 71], 1.0, false, aim),
        (tr("Atardecer", "Sunset"), [240, 110, 40], 4.0, false, look(&s, &[(&back, 0.9, Some(amber)), (&side, 0.8, Some(pink)), (&heads, 0.6, Some(amber))], vec![fx(Kind::Wave, &back)])),
        (tr("Fiesta", "Party"), [225, 40, 140], 0.5, false, look(&s, &[(&back, 1.0, None), (&heads, 1.0, Some(teal)), (&side, 1.0, Some(pink))], vec![fx(Kind::Rainbow, &back), fx(Kind::Circle, &heads), fx(Kind::Chase, &side)])),
        (tr("Solo frontal", "Front only"), [230, 237, 245], 2.0, false, look(&s, &[(&front, 1.0, None)], vec![])),
        (tr("+ Chispas", "+ Sparkle"), [170, 120, 255], 0.3, true, look(&s, &[(&back, 1.0, Some([1.0; 3]))], vec![fx(Kind::Sparkle, &back)])),
    ];
    for (name, color, fade, add, look) in scenes {
        let id = s.next_id();
        s.scenes.push(Scene { id, name: name.into(), color, fade, add, desk: true, look });
    }
    let notes = [tr("Puertas", "Doors"), tr("Al subir el ponente", "When the speaker walks on"), tr("Entrega", "Presentation"), tr("Cierre", "Closing")];
    s.cues = s.scenes.iter().take(4).zip(notes).map(|(s, n)| Cue { scene: s.id, fade: None, follow: None, note: n.into() }).collect();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let s = demo();
        s.check().unwrap();
        assert!(s.fixtures.iter().all(|f| s.clash(f).is_none()));
        let mut s = Show::default();
        let p = Arc::new(profile::generic()[2].clone());
        s.add(p.clone(), "A", 1, 1, 10);
        assert_eq!((s.free(1, 9), s.free(1, 10)), ((1, 1), (1, 14)));
        // 130 de 4 canales no caben en un universo.
        let ids = s.add(p, "B", 130, 1, 14);
        assert!(s.fixtures.iter().all(|f| s.clash(f).is_none()));
        assert_eq!(s.fixture(ids[129]).unwrap().universe, 2);
    }

    #[test]
    fn saved_and_read() {
        let s = demo();
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Show>(&text).unwrap(), s);
    }

    #[test]
    fn library() {
        let mut s = demo();
        let (first, cues) = (s.scenes[0].id, s.cues.clone());
        s.set_desk(first, false);
        assert!(s.scene(first).is_some() && s.desk().all(|s| s.id != first) && s.cues == cues);
        s.set_desk(first, true);
        assert_eq!(s.desk().last().unwrap().id, first);
        // Los ficheros de la 0.1.0 no dicen nada de Directo.
        let mut old = serde_json::to_value(&s).unwrap();
        for scene in old["scenes"].as_array_mut().unwrap() {
            scene.as_object_mut().unwrap().remove("desk").unwrap();
        }
        assert_eq!(serde_json::from_value::<Show>(old).unwrap(), s);
    }

    #[test]
    fn removing() {
        let mut s = demo();
        for id in s.fixtures.iter().map(|f| f.id).collect::<Vec<_>>() {
            s.remove_fixture(id);
        }
        assert!(s.scenes.iter().all(|s| s.look.is_empty()) && s.groups.iter().all(|g| g.fixtures.is_empty()));
        s.remove_scene(s.cues[0].scene);
        assert_eq!(s.cues.len(), 3);
    }
}
