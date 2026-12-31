//! Los aparatos que vienen de serie, por marca y modelo. Los hace `examples/biblioteca.rs`.
//!
//! Una línea por modelo: marca, modelo y sus modos en JSON. Se descomprime la primera vez que
//! se mira, y cada modelo se lee cuando se elige.

use std::io::Read;
use std::ops::Range;
use std::sync::OnceLock;

use crate::profile::{Channel, Profile};

pub struct Model {
    pub maker: String,
    pub model: String,
    modes: Range<usize>,
}

pub struct Library {
    text: String,
    /// Por marca y, dentro, por modelo.
    pub models: Vec<Model>,
}

pub fn get() -> &'static Library {
    static ONE: OnceLock<Library> = OnceLock::new();
    ONE.get_or_init(|| {
        let mut text = String::new();
        // Va dentro del programa: si estuviera mal, lo dirían las pruebas.
        let _ = flate2::read::GzDecoder::new(&include_bytes!("../datos/aparatos.gz")[..]).read_to_string(&mut text);
        Library::new(text)
    })
}

impl Library {
    fn new(text: String) -> Library {
        let mut models = Vec::new();
        let mut at = 0;
        for line in text.split_inclusive('\n') {
            let mut parts = line.trim_end().splitn(3, '\t');
            if let (Some(maker), Some(model), Some(modes)) = (parts.next(), parts.next(), parts.next()) {
                let from = at + maker.len() + model.len() + 2;
                models.push(Model { maker: maker.into(), model: model.into(), modes: from..from + modes.len() });
            }
            at += line.len();
        }
        Library { text, models }
    }

    pub fn modes(&self, m: &Model) -> Vec<Profile> {
        let modes: Vec<(String, Vec<Channel>)> = serde_json::from_str(&self.text[m.modes.clone()]).unwrap_or_default();
        modes.into_iter().map(|(mode, channels)| Profile { maker: m.maker.clone(), model: m.model.clone(), mode, channels }).collect()
    }
}

/// La línea de un modelo.
pub fn line(maker: &str, model: &str, modes: &[Profile]) -> serde_json::Result<String> {
    let modes: Vec<(&str, &[Channel])> = modes.iter().map(|p| (p.mode.as_str(), p.channels.as_slice())).collect();
    Ok(format!("{maker}\t{model}\t{}\n", serde_json::to_string(&modes)?))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::live::Live;
    use crate::profile::Attr;
    use crate::show::Show;

    #[test]
    fn all_of_them_are_sound() {
        let l = get();
        assert!(l.models.len() > 2000, "{}", l.models.len());
        for m in &l.models {
            let modes = l.modes(m);
            assert!(!modes.is_empty(), "{} {}", m.maker, m.model);
            for p in modes {
                assert_eq!(p.problem(), None, "{}", p.name());
            }
        }
    }

    /// Ninguno puede quedarse dando luz.
    #[test]
    fn blackout_turns_them_all_off() {
        let l = get();
        for p in l.models.iter().flat_map(|m| l.modes(m)) {
            let p = Arc::new(p);
            let mut show = Show::default();
            let id = show.add(p.clone(), "a", 1, 1, 1)[0];
            let mut live = Live::default();
            if let Some(at) = p.level() {
                live.manual.set(id, at, 1.0);
            }
            live.blackout = true;
            let frame = (0..3).map(|_| live.tick(&show, 1.0)).last().unwrap();
            let u = &frame.universes[&1];
            for (i, c) in p.channels.iter().enumerate() {
                let off = match c.attr {
                    Attr::Dimmer if c.fine_of.is_none() => c.range.map_or(0, |r| r.0),
                    a if a.emits() && !p.has(Attr::Dimmer) => 0,
                    Attr::Fog => 0,
                    _ => continue,
                };
                assert_eq!(u[i], off, "{}: {}", p.name(), c.name);
            }
        }
    }

    #[test]
    fn kl_fresnel() {
        let l = get();
        let m = l.models.iter().find(|m| m.maker == "Elation" && m.model == "KL Fresnel 6 FC").unwrap();
        let sizes: Vec<usize> = l.modes(m).iter().map(|p| p.channels.len()).collect();
        assert_eq!(sizes, [1, 6, 11, 18, 9, 14]);
    }
}
