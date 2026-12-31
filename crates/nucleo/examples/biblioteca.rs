//! Hace `datos/aparatos.gz` con las copias de las dos bibliotecas libres y lo de `propios.json`:
//!
//!   git clone --depth 1 https://github.com/OpenLightingProject/open-fixture-library ofl
//!   git clone --depth 1 https://github.com/mcallegari/qlcplus qlc
//!   cargo run --release -p candela-nucleo --example biblioteca -- ofl qlc
//!
//! Después, poner en `datos/LICENCIAS` de qué versión es cada una.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use candela_nucleo::{Profile, library, ofl, qxf};
use serde_json::Value;

fn key(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn files(folder: &Path, ending: &str) -> Result<Vec<PathBuf>> {
    let mut all = Vec::new();
    for e in std::fs::read_dir(folder).with_context(|| folder.display().to_string())? {
        let p = e?.path();
        if p.is_dir() {
            all.extend(files(&p, ending)?);
        } else if p.extension().is_some_and(|e| e == ending) {
            all.push(p);
        }
    }
    all.sort();
    Ok(all)
}

#[derive(Default)]
struct All {
    makers: HashMap<String, String>,
    models: BTreeMap<(String, String), (String, String, Vec<Profile>)>,
}

impl All {
    /// Si ya estaba, se queda el primero.
    fn put(&mut self, maker: &str, model: &str, modes: Vec<Profile>) -> bool {
        let clean = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        // La misma, con dos nombres.
        let maker = match maker {
            "Ibiza light" => "Ibiza",
            "GLX Lighting" => "GLX",
            "Blizzard Lighting" => "Blizzard",
            "cameo" => "Cameo",
            m => m,
        };
        let maker = self.makers.entry(key(maker)).or_insert_with(|| clean(maker)).clone();
        let modes: Vec<Profile> = modes.into_iter().filter(|p| Profile { model: model.into(), ..p.clone() }.problem().is_none()).collect();
        let at = (key(&maker), key(model));
        if modes.is_empty() || self.models.contains_key(&at) {
            return false;
        }
        self.models.insert(at, (maker, clean(model), modes));
        true
    }
}

fn main() -> Result<()> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [ofl_folder, qlc_folder] = args.as_slice() else { anyhow::bail!("biblioteca CARPETA_OFL CARPETA_QLC") };
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("datos");
    let mut all = All::default();
    let own: Vec<Profile> = serde_json::from_str(&std::fs::read_to_string(data.join("propios.json"))?)?;
    for p in &own {
        all.put(&p.maker, &p.model, own.iter().filter(|o| (&o.maker, &o.model) == (&p.maker, &p.model)).cloned().collect());
    }

    let folder = ofl_folder.join("fixtures");
    let makers: Value = serde_json::from_str(&std::fs::read_to_string(folder.join("manufacturers.json"))?)?;
    let (mut half, mut count) = (Vec::new(), [0, 0]);
    for path in files(&folder, "json")?.into_iter().filter(|p| p.parent() != Some(&folder)) {
        let text = std::fs::read_to_string(&path)?;
        let v: Value = serde_json::from_str(&text)?;
        let maker_key = path.parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy();
        let maker = makers[&*maker_key]["name"].as_str().unwrap_or(&maker_key);
        let model = v["name"].as_str().unwrap_or_default();
        // Uno que cambió de nombre.
        let text = match v["redirectTo"].as_str() {
            Some(to) => std::fs::read_to_string(folder.join(format!("{to}.json")))?,
            None => text,
        };
        match ofl::read(&text, maker) {
            Ok((modes, bad)) if bad.is_empty() => count[0] += all.put(maker, model, modes) as usize,
            // Mejor el de la otra, si lo tiene entero.
            Ok((modes, _)) => half.push((maker.to_owned(), model.to_owned(), modes)),
            Err(e) => eprintln!("{}: {e:#}", path.display()),
        }
    }
    for path in files(&qlc_folder.join("resources/fixtures"), "qxf")? {
        match qxf::read(&std::fs::read_to_string(&path)?) {
            Ok(modes) => {
                let (maker, model) = (modes[0].maker.clone(), modes[0].model.clone());
                count[1] += all.put(&maker, &model, modes) as usize;
            }
            Err(e) => eprintln!("{}: {e:#}", path.display()),
        }
    }
    for (maker, model, modes) in half {
        all.put(&maker, &model, modes);
    }

    let mut out = flate2::write::GzEncoder::new(std::fs::File::create(data.join("aparatos.gz"))?, flate2::Compression::best());
    for (maker, model, modes) in all.models.values() {
        out.write_all(library::line(maker, model, modes)?.as_bytes())?;
    }
    out.finish()?;
    println!("{} modelos de {} marcas; {} de la OFL y {} de QLC+", all.models.len(), all.models.values().map(|m| &m.0).collect::<std::collections::HashSet<_>>().len(), count[0], count[1]);
    Ok(())
}
