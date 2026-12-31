//! Lo que pasa ahora: qué escenas están puestas, por dónde van los fundidos y qué sale por
//! cada canal. No sabe de relojes ni de cables: se le dice cuánto tiempo ha pasado.
//!
//! De abajo arriba: la escena de base, que se funde con la anterior; las que se suman, donde
//! gana la más intensa; y lo puesto a mano, que manda sobre todo. Al final, los generales.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::profile::Attr;
use crate::show::{Effect, Family, Fixture, Id, Kind, Look, Show};

/// Lo que tardan el blackout y soltar lo puesto a mano.
const BLACK: f32 = 0.25;
pub const RELEASE: f32 = 1.0;
/// Por debajo de esto está apagado, y el color o la posición pueden saltar sin que se vea.
const DARK: f32 = 0.002;

/// Dónde está cada canal en las listas de valores: seguidos, y uno más por aparato para la
/// intensidad de mentira. NaN: nadie lo ha tocado.
#[derive(Clone, Default, PartialEq)]
pub struct Table {
    index: HashMap<Id, usize>,
    start: Vec<usize>,
    len: usize,
}

impl Table {
    pub fn new(show: &Show) -> Table {
        let mut t = Table::default();
        for (i, f) in show.fixtures.iter().enumerate() {
            t.index.insert(f.id, i);
            t.start.push(t.len);
            t.len += f.profile.channels.len() + 1;
        }
        t
    }

    pub fn slot(&self, id: Id, channel: usize) -> Option<usize> {
        let i = *self.index.get(&id)?;
        let at = self.start[i] + channel;
        (at < self.start.get(i + 1).copied().unwrap_or(self.len)).then_some(at)
    }
}

/// Cómo se ve un aparato.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Seen {
    pub level: f32,
    pub color: [f32; 3],
    /// De -1 a 1, si se mueve.
    pub aim: Option<[f32; 2]>,
}

#[derive(Clone, Default)]
pub struct Frame {
    pub table: Table,
    /// Lo que vale cada canal, antes de los generales.
    pub values: Vec<f32>,
    pub seen: Vec<Seen>,
    pub universes: BTreeMap<u16, [u8; 512]>,
}

#[derive(Clone, Default)]
enum Source {
    #[default]
    Dark,
    Scene(Id),
    /// A medio fundido: lo que se veía en ese momento, quieto.
    Frozen(Vec<f32>),
}

struct Overlay {
    scene: Id,
    level: f32,
    on: bool,
    /// La puso el guion, y se va con el paso siguiente.
    by_cue: bool,
}

/// Lo que se recupera al volver a abrir.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Saved {
    pub base: Option<Id>,
    pub overlays: Vec<Id>,
    pub groups: BTreeMap<Id, f32>,
    pub master: f32,
    pub bpm: f32,
    pub cue: Option<usize>,
}

pub struct Live {
    from: Source,
    base: Option<Id>,
    t: f32,
    fade: f32,
    /// Lo último que dio la base: de ahí arranca un fundido que corta a otro.
    base_now: Vec<f32>,
    overlays: Vec<Overlay>,
    pub manual: Look,
    leaving: Option<(Look, f32)>,
    /// La escena que se está retocando.
    pub editing: Option<Id>,
    pub groups: BTreeMap<Id, f32>,
    pub master: f32,
    pub blackout: bool,
    black: f32,
    pub bpm: f32,
    beat: f64,
    /// El último paso dado del guion.
    pub cue: Option<usize>,
    waiting: Option<f32>,
    /// Canales fijados a mano en «Canales»: por encima de todo, también del blackout.
    pub raw: BTreeMap<(u16, u16), u8>,
    /// Se enciende para saber cuál es.
    pub identify: Option<Id>,
    table: Table,
}

impl Default for Live {
    fn default() -> Live {
        Live {
            from: Source::Dark,
            base: None,
            t: 1.0,
            fade: 0.0,
            base_now: vec![],
            overlays: vec![],
            manual: Look::default(),
            leaving: None,
            editing: None,
            groups: BTreeMap::new(),
            master: 1.0,
            blackout: false,
            black: 1.0,
            bpm: 120.0,
            beat: 0.0,
            cue: None,
            waiting: None,
            raw: BTreeMap::new(),
            identify: None,
            table: Table::default(),
        }
    }
}

impl Live {
    pub fn base(&self) -> Option<Id> {
        self.base
    }

    /// Por dónde va el fundido de la base, de 0 a 1.
    pub fn progress(&self) -> f32 {
        self.t
    }

    pub fn is_on(&self, scene: Id) -> bool {
        self.base == Some(scene) || self.overlays.iter().any(|o| o.on && o.scene == scene)
    }

    pub fn any_scene(&self) -> bool {
        self.base.is_some() || self.overlays.iter().any(|o| o.on)
    }

    pub fn beat(&self) -> f64 {
        self.beat
    }

    /// Cuánto falta para que el guion pase solo.
    pub fn waiting(&self) -> Option<f32> {
        self.waiting
    }

    /// El tempo, y que el golpe caiga justo ahora.
    pub fn tap(&mut self, bpm: f32) {
        self.bpm = bpm.clamp(20.0, 300.0);
        self.beat = self.beat.round();
    }

    /// Lo que hace el botón de una escena: las que se suman, ponerse y quitarse; las otras,
    /// sustituir a la que hay.
    pub fn press(&mut self, show: &Show, scene: Id) {
        let Some(s) = show.scene(scene) else { return };
        if s.add {
            let on = !self.is_on(scene);
            self.overlay(scene, on, false);
        } else {
            self.waiting = None;
            self.fade_to(Some(scene), s.fade);
        }
    }

    fn overlay(&mut self, scene: Id, on: bool, by_cue: bool) {
        match self.overlays.iter_mut().find(|o| o.scene == scene) {
            Some(o) => (o.on, o.by_cue) = (on, by_cue),
            None if on => self.overlays.push(Overlay { scene, level: 0.0, on, by_cue }),
            None => {}
        }
    }

    fn fade_to(&mut self, scene: Option<Id>, fade: f32) {
        if self.base == scene && self.t >= 1.0 {
            return;
        }
        self.from = match (self.t >= 1.0, self.base) {
            (true, Some(s)) => Source::Scene(s),
            (true, None) => Source::Dark,
            (false, _) => Source::Frozen(self.base_now.clone()),
        };
        (self.base, self.t, self.fade) = (scene, 0.0, fade.max(0.0));
    }

    /// Quita todas las escenas.
    pub fn release_scenes(&mut self, fade: f32) {
        self.fade_to(None, fade);
        self.overlays.iter_mut().for_each(|o| o.on = false);
        self.waiting = None;
    }

    pub fn next_cue(&self, show: &Show) -> Option<usize> {
        let next = self.cue.map_or(0, |c| c + 1);
        if next < show.cues.len() { Some(next) } else { (show.cycle && !show.cues.is_empty()).then_some(0) }
    }

    pub fn go(&mut self, show: &Show) {
        if let Some(n) = self.next_cue(show) {
            self.go_to(show, n);
        }
    }

    pub fn back(&mut self, show: &Show) {
        if let Some(n) = self.cue.and_then(|c| c.checked_sub(1)) {
            self.go_to(show, n);
        }
    }

    pub fn go_to(&mut self, show: &Show, n: usize) {
        let Some(c) = show.cues.get(n) else { return };
        let Some(s) = show.scene(c.scene) else { return };
        self.cue = Some(n);
        if s.add {
            self.overlay(s.id, true, true);
        } else {
            self.overlays.iter_mut().filter(|o| o.by_cue).for_each(|o| o.on = false);
            self.fade_to(Some(s.id), c.fade.unwrap_or(s.fade));
        }
        self.waiting = c.follow;
    }

    pub fn clear_manual(&mut self, fade: f32) {
        let old = std::mem::take(&mut self.manual);
        self.leaving = (fade > 0.0 && !old.is_empty()).then_some((old, 1.0));
        self.editing = None;
    }

    /// Trae la escena a las manos para retocarla.
    pub fn edit(&mut self, show: &Show, scene: Id) {
        let Some(s) = show.scene(scene) else { return };
        self.manual = s.look.clone();
        self.leaving = None;
        self.editing = Some(scene);
        // Quitada de debajo: así también se ve lo que se le quita.
        if self.base == Some(scene) {
            (self.base, self.t) = (None, 1.0);
        }
        self.overlays.retain(|o| o.scene != scene);
    }

    /// La que se acaba de guardar queda puesta en lugar de lo que había a mano, sin que se note.
    pub fn settle(&mut self, show: &Show, scene: Id) {
        let Some(s) = show.scene(scene) else { return };
        if s.add {
            self.overlays.retain(|o| o.scene != scene);
            self.overlays.push(Overlay { scene, level: 1.0, on: true, by_cue: false });
        } else {
            (self.base, self.t) = (Some(scene), 1.0);
            self.overlays.clear();
        }
        self.waiting = None;
        self.clear_manual(0.0);
    }

    /// Todo lo que está puesto, junto, para guardarlo como una sola escena.
    pub fn merged(&self, show: &Show) -> Look {
        let mut all = self.base.and_then(|b| show.scene(b)).map(|s| s.look.clone()).unwrap_or_default();
        for o in self.overlays.iter().filter(|o| o.on) {
            let Some(s) = show.scene(o.scene) else { continue };
            for (id, values) in &s.look.values {
                let level = show.fixture(*id).and_then(|f| f.profile.level());
                for (ch, v) in values {
                    let old = all.get(*id, *ch as usize).unwrap_or(0.0);
                    all.set(*id, *ch as usize, if level == Some(*ch as usize) { v.max(old) } else { *v });
                }
            }
            s.look.effects.iter().for_each(|e| all.put_effect(e.clone()));
        }
        for (id, values) in &self.manual.values {
            values.iter().for_each(|(ch, v)| all.set(*id, *ch as usize, *v));
        }
        self.manual.effects.iter().for_each(|e| all.put_effect(e.clone()));
        all
    }

    pub fn saved(&self) -> Saved {
        Saved {
            base: self.base,
            overlays: self.overlays.iter().filter(|o| o.on).map(|o| o.scene).collect(),
            groups: self.groups.clone(),
            master: self.master,
            bpm: self.bpm,
            cue: self.cue,
        }
    }

    pub fn restore(&mut self, show: &Show, s: Saved) {
        *self = Live { groups: s.groups, master: s.master.clamp(0.0, 1.0), bpm: s.bpm.clamp(20.0, 300.0), cue: s.cue.filter(|c| *c < show.cues.len()), ..Live::default() };
        self.fade_to(s.base.filter(|b| show.scene(*b).is_some()), 1.0);
        s.overlays.into_iter().filter(|o| show.scene(*o).is_some()).for_each(|o| self.overlay(o, true, false));
    }

    pub fn tick(&mut self, show: &Show, dt: f32) -> Frame {
        let table = Table::new(show);
        if table != self.table {
            // Ha cambiado el patch: lo congelado ya no casa con los aparatos.
            if matches!(self.from, Source::Frozen(_)) {
                self.from = Source::Dark;
            }
            self.table = table.clone();
        }
        self.beat += (dt * self.bpm / 60.0) as f64;
        self.black = step(self.black, if self.blackout { 0.0 } else { 1.0 }, dt, BLACK);
        self.t = step(self.t, 1.0, dt, self.fade);
        if self.t >= 1.0 {
            self.from = Source::Dark;
            if let Some(w) = &mut self.waiting {
                *w -= dt;
                if *w <= 0.0 {
                    self.waiting = None;
                    self.go(show);
                }
            }
        }

        let claimed: HashSet<(Id, Family)> = self.manual.effects.iter().flat_map(|e| e.fixtures.iter().map(|f| (*f, e.kind.family()))).collect();
        let paint = Painter { show, table: &table, beat: self.beat, claimed: &claimed };
        let scene = |id: Option<Id>| paint.look(id.and_then(|i| show.scene(i)).map(|s| &s.look));
        let to = scene(self.base);
        let mut acc = if self.t >= 1.0 {
            to
        } else {
            let from = match &self.from {
                Source::Dark => vec![f32::NAN; table.len],
                Source::Scene(s) => scene(Some(*s)),
                Source::Frozen(v) => v.clone(),
            };
            paint.crossfade(&from, &to, self.t)
        };
        self.base_now.clone_from(&acc);

        for o in &mut self.overlays {
            let Some(s) = show.scene(o.scene) else { continue };
            o.level = step(o.level, if o.on { 1.0 } else { 0.0 }, dt, s.fade);
            paint.over(&mut acc, &s.look, o.level, false);
        }
        self.overlays.retain(|o| (o.on || o.level > 0.0) && show.scene(o.scene).is_some());
        if let Some((look, level)) = &mut self.leaving {
            *level = step(*level, 0.0, dt, RELEASE);
            paint.over(&mut acc, look, *level, true);
        }
        self.leaving.take_if(|l| l.1 <= 0.0);
        let nothing = HashSet::new();
        Painter { claimed: &nothing, ..paint }.over(&mut acc, &self.manual, 1.0, true);

        self.finish(show, table, acc)
    }

    /// Los generales, y cada valor a su canal.
    fn finish(&self, show: &Show, table: Table, mut values: Vec<f32>) -> Frame {
        let mut universes: BTreeMap<u16, [u8; 512]> = show.outputs.iter().map(|o| (o.universe, [0; 512])).collect();
        let mut seen = Vec::with_capacity(show.fixtures.len());
        for (i, f) in show.fixtures.iter().enumerate() {
            let p = &f.profile;
            let n = p.channels.len();
            let v = &mut values[table.start[i]..table.start[i] + n + 1];
            let found = self.identify == Some(f.id);
            for (c, v) in v.iter_mut().enumerate() {
                if v.is_nan() || (found && !matches!(p.channels.get(c).map(|c| c.attr), Some(Attr::Pan | Attr::Tilt | Attr::Fog))) {
                    *v = p.default(c);
                }
            }
            let groups: f32 = show.groups.iter().filter(|g| g.fixtures.contains(&f.id)).filter_map(|g| self.groups.get(&g.id)).product();
            let general = if found { 1.0 } else { groups * self.master * self.black };
            let level = p.level();
            if let (true, Some(l)) = (found, level) {
                v[l] = 1.0;
            }
            let shown = level.map(|l| v[l] * general);
            let u = universes.entry(f.universe).or_insert([0; 512]);
            for (c, channel) in p.channels.iter().enumerate() {
                let mut x = v[c];
                match channel.attr {
                    // Con varias y ninguna general, van todas a una.
                    Attr::Dimmer => x = shown.unwrap_or(0.0),
                    _ if level == Some(c) => x = shown.unwrap_or(0.0),
                    a if a.emits() && level == Some(n) => x *= shown.unwrap_or(0.0),
                    // Sin otra cosa que lo apague, se cierra.
                    Attr::Shutter if level == Some(n) && shown.unwrap_or(0.0) <= DARK => x = p.closed().map_or(x, |c| c.1),
                    // El humo no entiende de generales, pero un blackout lo para.
                    Attr::Fog if self.blackout => x = 0.0,
                    Attr::Pan if f.invert_pan => x = 1.0 - x,
                    Attr::Tilt if f.invert_tilt => x = 1.0 - x,
                    _ => {}
                }
                if channel.fine_of.is_some() {
                    continue;
                }
                let mut put = |c: usize, byte: u8| {
                    if let Some(b) = u.get_mut(f.address as usize - 1 + c) {
                        *b = byte;
                    }
                };
                let fine = p.channels.iter().position(|o| o.fine_of == Some(c as u16));
                match (channel.range, fine) {
                    (Some((a, b)), _) => put(c, if x <= 0.0 { a } else { (a as f32 + (b as f32 - a as f32) * x).round() as u8 }),
                    (None, Some(fine)) => {
                        let wide = (x * 65535.0).round() as u16;
                        put(c, (wide >> 8) as u8);
                        put(fine, wide as u8);
                    }
                    (None, None) => put(c, (x * 255.0).round() as u8),
                }
            }
            seen.push(look_like(f, v, shown.unwrap_or(0.0)));
        }
        for ((u, c), v) in &self.raw {
            if let Some(b) = universes.entry(*u).or_insert([0; 512]).get_mut((*c as usize).wrapping_sub(1)) {
                *b = *v;
            }
        }
        Frame { table, values, seen, universes }
    }
}

/// Cómo se vería una escena ella sola, sin moverse.
pub fn preview(show: &Show, look: &Look) -> Vec<Seen> {
    let table = Table::new(show);
    let still = Look { values: look.values.clone(), effects: vec![] };
    let nothing = HashSet::new();
    let v = Painter { show, table: &table, beat: 0.0, claimed: &nothing }.look(Some(&still));
    let of = |(i, f): (usize, &Fixture)| {
        let n = f.profile.channels.len();
        let v: Vec<f32> = v[table.start[i]..=table.start[i] + n].iter().enumerate().map(|(c, v)| if v.is_nan() { f.profile.default(c) } else { *v }).collect();
        look_like(f, &v, f.profile.level().map_or(0.0, |l| v[l]))
    };
    show.fixtures.iter().enumerate().map(of).collect()
}

fn look_like(f: &Fixture, v: &[f32], level: f32) -> Seen {
    let p = &f.profile;
    let mut color = [0.0f32; 3];
    let mut own = false;
    let mut filter = [1.0f32; 3];
    for (c, v) in p.channels.iter().zip(v).filter(|(c, _)| c.fine_of.is_none()) {
        let light = match c.attr {
            Attr::Red => [1.0, 0.0, 0.0],
            Attr::Green => [0.0, 1.0, 0.0],
            Attr::Blue => [0.0, 0.0, 1.0],
            Attr::White => [1.0, 1.0, 1.0],
            Attr::Warm => [1.0, 0.72, 0.4],
            Attr::Cool => [0.8, 0.9, 1.0],
            Attr::Amber => [1.0, 0.55, 0.0],
            Attr::Lime => [0.7, 1.0, 0.1],
            Attr::Uv => [0.35, 0.0, 0.9],
            Attr::Cyan => {
                filter[0] *= 1.0 - v;
                continue;
            }
            Attr::Magenta => {
                filter[1] *= 1.0 - v;
                continue;
            }
            Attr::Yellow => {
                filter[2] *= 1.0 - v;
                continue;
            }
            Attr::Color => {
                let dmx = (v * 255.0).round() as u8;
                if let Some([r, g, b]) = c.caps.iter().find(|c| (c.from..=c.to).contains(&dmx)).and_then(|c| c.color) {
                    filter = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
                }
                continue;
            }
            _ => continue,
        };
        own = true;
        (0..3).for_each(|i| color[i] += light[i] * v);
    }
    if !own {
        color = if filter == [1.0; 3] { [1.0, 0.88, 0.7] } else { [1.0; 3] };
    }
    (0..3).for_each(|i| color[i] *= filter[i]);
    let top = color.iter().copied().fold(0.0, f32::max);
    if top > 0.0 {
        color = color.map(|c| c / top);
    }
    let aim = p.find(Attr::Pan).zip(p.find(Attr::Tilt)).map(|(x, y)| [v[x] * 2.0 - 1.0, v[y] * 2.0 - 1.0]);
    Seen { level: level * top.min(1.0), color, aim }
}

fn step(v: f32, to: f32, dt: f32, time: f32) -> f32 {
    let d = if time <= 0.0 { 1.0 } else { dt / time };
    if v < to { (v + d).min(to) } else { (v - d).max(to) }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

struct Painter<'a> {
    show: &'a Show,
    table: &'a Table,
    beat: f64,
    /// Los que ya tienen a mano un efecto de esa clase: los de debajo no cuentan.
    claimed: &'a HashSet<(Id, Family)>,
}

impl Painter<'_> {
    fn look(&self, look: Option<&Look>) -> Vec<f32> {
        let mut acc = vec![f32::NAN; self.table.len];
        if let Some(l) = look {
            self.over(&mut acc, l, 1.0, true);
        }
        acc
    }

    fn over(&self, acc: &mut [f32], look: &Look, level: f32, force: bool) {
        for (id, values) in &look.values {
            let Some(f) = self.show.fixture(*id) else { continue };
            for (ch, v) in values {
                let c = *ch as usize;
                let Some(at) = self.table.slot(*id, c) else { continue };
                let old = acc[at];
                let is_level = f.profile.level() == Some(c);
                let was = if old.is_nan() { f.profile.default(c) } else { old };
                acc[at] = if is_level && !force {
                    was.max(v * level)
                } else if level >= 1.0 || (level > 0.0 && f.profile.channels.get(c).is_some_and(|c| c.attr.snaps())) {
                    *v
                } else if level <= 0.0 {
                    old
                } else {
                    mix(was, *v, level)
                };
            }
        }
        for e in &look.effects {
            self.effect(acc, e, level);
        }
    }

    fn crossfade(&self, from: &[f32], to: &[f32], t: f32) -> Vec<f32> {
        let mut out = vec![f32::NAN; self.table.len];
        for (i, f) in self.show.fixtures.iter().enumerate() {
            let p = &f.profile;
            let at = self.table.start[i];
            let all = at..=at + p.channels.len();
            let lit = |v: &[f32]| p.level().is_none_or(|l| v[at + l] > DARK);
            let touched = to[all.clone()].iter().any(|v| !v.is_nan());
            for s in all {
                let c = s - at;
                let (a, b, base) = (from[s], to[s], p.default(c));
                let or = |v: f32| if v.is_nan() { base } else { v };
                out[s] = if a.is_nan() && b.is_nan() {
                    f32::NAN
                } else if p.level() == Some(c) {
                    mix(or(a), or(b), t)
                } else if p.level().is_some() && (!touched || !lit(to)) {
                    // Se va a apagar: que se apague como está, sin cambiar de color por el camino.
                    if a.is_nan() { b } else { a }
                } else if (p.level().is_some() && !lit(from)) || p.channels.get(c).is_some_and(|c| c.attr.snaps()) {
                    or(b)
                } else {
                    mix(or(a), or(b), t)
                };
            }
        }
        out
    }

    fn effect(&self, acc: &mut [f32], e: &Effect, level: f32) {
        if level <= 0.0 {
            return;
        }
        let n = e.fixtures.len().max(1);
        for (i, id) in e.fixtures.iter().enumerate() {
            if self.claimed.contains(&(*id, e.kind.family())) {
                continue;
            }
            let Some(f) = self.show.fixture(*id) else { continue };
            let p = &f.profile;
            let turn = self.beat / e.beats.max(0.05) as f64;
            let lag = e.spread * i as f32 / n as f32;
            let phase = (turn - lag as f64).rem_euclid(1.0) as f32;
            let slot = |c: Option<usize>| c.and_then(|c| Some((self.table.slot(*id, c)?, p.default(c))));
            let size = e.size.clamp(0.0, 1.0);
            let mut nudge = |attr: Attr, by: f32| {
                if let Some((at, base)) = slot(p.find(attr)) {
                    let v = if acc[at].is_nan() { base } else { acc[at] };
                    acc[at] = (v + by * level).clamp(0.0, 1.0);
                }
            };
            // El giro da casi el doble de vueltas que la inclinación.
            let (wide, high) = (size * 0.12, size * 0.25);
            match e.kind {
                Kind::Circle => {
                    nudge(Attr::Pan, wide * (phase * TAU).cos());
                    nudge(Attr::Tilt, high * (phase * TAU).sin());
                }
                Kind::Eight => {
                    nudge(Attr::Pan, wide * (phase * TAU).sin());
                    nudge(Attr::Tilt, high * 0.6 * (phase * 2.0 * TAU).sin());
                }
                Kind::Sweep => nudge(Attr::Pan, wide * 1.5 * (phase * TAU).sin()),
                Kind::Nod => nudge(Attr::Tilt, high * (phase * TAU).sin()),
                Kind::Rainbow | Kind::TwoColors => {
                    let mut look = Look::default();
                    let half = 0.5 - 0.5 * (phase * TAU).cos();
                    look.set_color(f, if e.kind == Kind::Rainbow { hue(phase, size) } else { e.color });
                    let amount = level * if e.kind == Kind::Rainbow { 1.0 } else { half * size };
                    for (c, v) in look.values.values().flatten() {
                        if let Some((at, base)) = slot(Some(*c as usize)) {
                            acc[at] = mix(if acc[at].is_nan() { base } else { acc[at] }, *v, amount);
                        }
                    }
                }
                Kind::Wave | Kind::Chase | Kind::Pulse | Kind::Sparkle => {
                    let dip = match e.kind {
                        Kind::Wave => 0.5 - 0.5 * (phase * TAU).cos(),
                        Kind::Chase => (phase >= 1.0 / n.max(2) as f32) as u8 as f32,
                        Kind::Pulse => phase,
                        _ => {
                            let mut h = (turn * 4.0) as u64 ^ (*id as u64) << 32;
                            for _ in 0..2 {
                                h = (h ^ h >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                                h ^= h >> 32;
                            }
                            (h % 4 != 0) as u8 as f32
                        }
                    };
                    if let Some((at, _)) = slot(p.level())
                        && !acc[at].is_nan()
                    {
                        acc[at] *= 1.0 - dip * size * level;
                    }
                }
            }
        }
    }
}

/// Un color del arcoíris, más o menos lavado.
fn hue(h: f32, saturation: f32) -> [f32; 3] {
    [0.0, 2.0 / 3.0, 1.0 / 3.0].map(|o| {
        let x = ((h + o).rem_euclid(1.0) * 6.0 - 3.0).abs() - 1.0;
        1.0 - saturation * (1.0 - x.clamp(0.0, 1.0))
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::profile::{Channel, Profile, generic};
    use crate::show::{Cue, Group, Scene, demo};

    fn profile(model: &str) -> Arc<Profile> {
        Arc::new(generic().into_iter().find(|p| p.model == model).unwrap())
    }

    /// Dos dimmers (1 y 2) y un RGB (3 a 5).
    fn stage() -> (Show, Vec<Id>) {
        let mut s = Show::default();
        let mut ids = s.add(profile("Dimmer"), "D", 2, 1, 1);
        ids.extend(s.add(profile("RGB"), "C", 1, 1, 3));
        (s, ids)
    }

    fn scene(s: &mut Show, fade: f32, add: bool, values: &[(Id, usize, f32)]) -> Id {
        let id = s.next_id();
        let mut look = Look::default();
        values.iter().for_each(|(f, c, v)| look.set(*f, *c, *v));
        s.scenes.push(Scene { id, name: String::new(), color: [0; 3], fade, add, desk: true, look });
        id
    }

    fn dmx(l: &mut Live, s: &Show, dt: f32) -> Vec<u8> {
        l.tick(s, dt).universes[&1][..5].to_vec()
    }

    #[test]
    fn crossfade_has_no_dip() {
        let (mut s, f) = stage();
        let a = scene(&mut s, 0.0, false, &[(f[0], 0, 1.0), (f[1], 0, 1.0)]);
        let b = scene(&mut s, 2.0, false, &[(f[0], 0, 1.0)]);
        let mut l = Live::default();
        l.press(&s, a);
        assert_eq!(dmx(&mut l, &s, 0.01)[..2], [255, 255]);
        l.press(&s, b);
        assert_eq!(dmx(&mut l, &s, 1.0)[..2], [255, 128]);
        // Cortado a la mitad, sigue desde donde estaba.
        l.press(&s, a);
        assert_eq!(dmx(&mut l, &s, 0.01)[..2], [255, 255]);
        l.press(&s, b);
        dmx(&mut l, &s, 1.0);
        l.press(&s, b);
        assert_eq!(dmx(&mut l, &s, 0.0)[..2], [255, 128]);
        assert_eq!(dmx(&mut l, &s, 5.0)[..2], [255, 0]);
    }

    #[test]
    fn color_does_not_change_in_the_way_out() {
        let (mut s, f) = stage();
        let red = scene(&mut s, 0.0, false, &[(f[2], 3, 1.0), (f[2], 0, 1.0), (f[2], 1, 0.0), (f[2], 2, 0.0)]);
        let blue = scene(&mut s, 2.0, false, &[(f[2], 3, 1.0), (f[2], 0, 0.0), (f[2], 1, 0.0), (f[2], 2, 1.0)]);
        let none = scene(&mut s, 2.0, false, &[(f[0], 0, 1.0)]);
        let mut l = Live::default();
        // Desde apagado, ya entra azul.
        l.press(&s, blue);
        assert_eq!(dmx(&mut l, &s, 1.0)[2..], [0, 0, 128]);
        l.press(&s, red);
        dmx(&mut l, &s, 0.1);
        l.press(&s, none);
        assert_eq!(dmx(&mut l, &s, 1.0), [128, 0, 128, 0, 0]);
        l.press(&s, red);
        dmx(&mut l, &s, 0.1);
        l.release_scenes(2.0);
        assert_eq!(dmx(&mut l, &s, 1.0)[2..], [128, 0, 0]);
    }

    #[test]
    fn overlays_and_manual() {
        let (mut s, f) = stage();
        let base = scene(&mut s, 0.0, false, &[(f[0], 0, 0.8)]);
        let more = scene(&mut s, 0.0, true, &[(f[0], 0, 0.4), (f[1], 0, 0.4)]);
        let mut l = Live::default();
        l.press(&s, base);
        l.press(&s, more);
        assert_eq!(dmx(&mut l, &s, 0.1)[..2], [204, 102]);
        l.manual.set(f[0], 0, 0.2);
        assert_eq!(dmx(&mut l, &s, 0.1)[..2], [51, 102]);
        let all = l.merged(&s);
        assert_eq!((all.get(f[0], 0), all.get(f[1], 0)), (Some(0.2), Some(0.4)));
        l.clear_manual(RELEASE);
        assert_eq!(dmx(&mut l, &s, 0.5)[0], 128);
        assert_eq!(dmx(&mut l, &s, 0.6)[0], 204);
        l.press(&s, more);
        assert_eq!(dmx(&mut l, &s, 0.1)[..2], [204, 0]);
    }

    #[test]
    fn masters() {
        let (mut s, f) = stage();
        let id = scene(&mut s, 0.0, false, &[(f[0], 0, 1.0), (f[2], 3, 1.0)]);
        let g = s.next_id();
        s.groups.push(Group { id: g, name: String::new(), fixtures: vec![f[2]] });
        let mut l = Live { master: 0.5, ..Default::default() };
        l.groups.insert(g, 0.5);
        l.press(&s, id);
        assert_eq!(dmx(&mut l, &s, 0.1), [128, 0, 64, 64, 64]);
        l.blackout = true;
        l.raw.insert((1, 2), 7);
        assert_eq!(dmx(&mut l, &s, 1.0), [0, 7, 0, 0, 0]);
        l.identify = Some(f[2]);
        assert_eq!(dmx(&mut l, &s, 1.0), [0, 7, 255, 255, 255]);
    }

    #[test]
    fn fine_and_ranges() {
        let mut s = Show::default();
        let head = s.add(profile("Cabeza móvil wash"), "M", 1, 1, 1)[0];
        let backwards = Profile { model: "X".into(), channels: vec![Channel { range: Some((134, 8)), ..Channel::new(Attr::Dimmer) }], ..Default::default() };
        let odd = s.add(Arc::new(backwards), "X", 1, 1, 20)[0];
        s.fixtures[0].invert_tilt = true;
        let mut l = Live::default();
        l.manual.set(head, 0, 0.25);
        l.manual.set(head, 2, 1.0);
        let u = l.tick(&s, 0.1).universes[&1];
        assert_eq!((u[..4].to_vec(), u[19]), (vec![64, 0, 0, 0], 134));
        l.manual.set(odd, 0, 1.0);
        assert_eq!(l.tick(&s, 0.1).universes[&1][19], 8);
    }

    #[test]
    fn only_a_shutter() {
        let (all, _) = crate::ofl::read(include_str!("../tests/ofl/mh-x25.json"), "").unwrap();
        let p = all.into_iter().find(|p| p.mode == "6ch").unwrap();
        let (shutter, level) = (p.find(Attr::Shutter).unwrap(), p.level().unwrap());
        let mut s = Show::default();
        let id = s.add(Arc::new(p), "M", 1, 1, 1)[0];
        let mut l = Live::default();
        let mut now = |on: f32, black| {
            l.manual.set(id, level, on);
            l.blackout = black;
            l.tick(&s, 1.0).universes[&1][shutter]
        };
        assert!(now(0.0, false) <= 3 && (4..=7).contains(&now(1.0, false)) && now(1.0, true) <= 3);
    }

    #[test]
    fn cues() {
        let (mut s, f) = stage();
        let a = scene(&mut s, 0.0, false, &[(f[0], 0, 1.0)]);
        let b = scene(&mut s, 0.0, true, &[(f[1], 0, 1.0)]);
        let cue = |scene, follow| Cue { scene, fade: None, follow, note: String::new() };
        s.cues = vec![cue(a, None), cue(b, Some(1.0)), cue(a, None)];
        let mut l = Live::default();
        l.go(&s);
        l.go(&s);
        assert_eq!(dmx(&mut l, &s, 0.1)[..2], [255, 255]);
        dmx(&mut l, &s, 1.0);
        assert_eq!((l.cue, dmx(&mut l, &s, 0.1)[..2].to_vec()), (Some(2), vec![255, 0]));
        l.go(&s);
        assert_eq!(l.cue, Some(2));
        s.cycle = true;
        l.go(&s);
        assert_eq!(l.cue, Some(0));
        l.back(&s);
        assert_eq!(l.cue, Some(0));
    }

    #[test]
    fn editing_is_seamless() {
        let s = demo();
        let mut l = Live::default();
        let party = s.scenes.iter().find(|s| s.name == "Fiesta").unwrap().id;
        l.press(&s, party);
        let before = l.tick(&s, 5.0).universes;
        l.edit(&s, party);
        assert_eq!(l.tick(&s, 0.0).universes, before);
        assert_eq!(l.merged(&s), s.scene(party).unwrap().look);
        l.settle(&s, party);
        assert_eq!(l.tick(&s, 0.0).universes, before);
    }

    #[test]
    fn effects() {
        let (mut s, _) = stage();
        let ids = s.add(profile("Dimmer"), "E", 4, 1, 10);
        let mut l = Live { bpm: 60.0, ..Default::default() };
        ids.iter().for_each(|i| l.manual.set(*i, 0, 1.0));
        l.manual.put_effect(Effect::new(Kind::Chase, ids.clone()));
        let on = |l: &mut Live, dt| l.tick(&s, dt).universes[&1][9..13].iter().position(|v| *v == 255);
        assert_eq!([on(&mut l, 0.5), on(&mut l, 1.0), on(&mut l, 1.0), on(&mut l, 1.0), on(&mut l, 1.0)], [Some(0), Some(1), Some(2), Some(3), Some(0)]);
        // Uno de la misma clase quita al otro.
        l.manual.put_effect(Effect::new(Kind::Wave, ids));
        assert_eq!(l.manual.effects.len(), 1);
        assert_eq!((hue(0.0, 1.0), hue(1.0 / 3.0, 1.0)), ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
    }

    #[test]
    fn restoring() {
        let s = demo();
        let mut l = Live::default();
        l.go(&s);
        l.press(&s, s.scenes[6].id);
        l.master = 0.7;
        l.tick(&s, 1.0);
        let saved = l.saved();
        let mut other = Live::default();
        other.restore(&s, saved.clone());
        assert_eq!(other.saved(), saved);
    }

    #[test]
    fn patch_changes_in_the_middle_of_a_fade() {
        let mut s = demo();
        let mut l = Live::default();
        l.press(&s, s.scenes[0].id);
        l.tick(&s, 0.5);
        l.press(&s, s.scenes[3].id);
        l.tick(&s, 0.5);
        s.remove_fixture(s.fixtures[2].id);
        l.tick(&s, 0.1);
        s.add(profile("Cabeza móvil spot"), "N", 3, 2, 1);
        assert_eq!(l.tick(&s, 0.1).seen.len(), s.fixtures.len());
    }
}
