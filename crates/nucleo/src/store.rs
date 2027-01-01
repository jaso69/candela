//! Los ficheros, en ~/.config/candela: espectáculos, aparatos propios y cómo se quedó todo.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::idioma::tr;
use crate::live::Saved;
use crate::profile::Profile;
use crate::show::Show;

/// Lo que había al cerrar.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
pub struct Last {
    pub show: String,
    pub live: Option<Saved>,
}

/// Lo que hay sin guardar, por si se cierra o se va la luz.
#[derive(Serialize, Deserialize)]
pub struct Draft {
    /// De qué espectáculo es. Vacío: de uno que aún no tiene nombre.
    pub name: String,
    pub show: Show,
}

#[derive(Clone)]
pub struct Store {
    folder: PathBuf,
}

const SHOWS: &str = "espectaculos";
const PROFILES: &str = "aparatos";
const DRAFT: &str = "sin-guardar.json";

fn valid(name: &str) -> Result<()> {
    if name.trim().is_empty() || name.starts_with('.') || name.contains(['/', '\0']) || name.len() > 100 {
        bail!(tr("ese nombre no vale", "that name is not valid"));
    }
    Ok(())
}

pub fn write(path: &Path, what: &impl Serialize) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // Primero aparte: si se corta a medias, el que había sigue entero.
    let half = path.with_extension("tmp");
    let file = std::fs::File::create(&half)?;
    let mut out = std::io::BufWriter::new(&file);
    serde_json::to_writer_pretty(&mut out, what)?;
    std::io::Write::flush(&mut out)?;
    file.sync_all()?;
    Ok(std::fs::rename(half, path)?)
}

fn read<T: DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

pub fn read_show(path: &Path) -> Result<Show> {
    let show: Show = read(path)?;
    show.check()?;
    Ok(show)
}

impl Store {
    pub fn open() -> Result<Store> {
        let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
        let base = base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config"))).context(tr("no hay carpeta personal", "there is no home folder"))?;
        Ok(Store { folder: base.join("candela") })
    }

    /// El idioma elegido en la ventana, si se ha elegido: «es» o «en».
    pub fn language(&self) -> Option<String> {
        std::fs::read_to_string(self.folder.join("idioma")).ok().map(|t| t.trim().to_owned())
    }

    pub fn save_language(&self, code: &str) -> Result<()> {
        std::fs::create_dir_all(&self.folder)?;
        Ok(std::fs::write(self.folder.join("idioma"), format!("{code}\n"))?)
    }

    pub fn at(folder: PathBuf) -> Store {
        Store { folder }
    }

    pub fn show_path(&self, name: &str) -> PathBuf {
        self.folder.join(SHOWS).join(format!("{name}.json"))
    }

    pub fn shows(&self) -> Vec<String> {
        let entries = std::fs::read_dir(self.folder.join(SHOWS)).into_iter().flatten().flatten();
        let mut names: Vec<String> = entries.filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".json")?.to_owned())).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }

    pub fn save(&self, name: &str, show: &Show) -> Result<()> {
        valid(name)?;
        write(&self.show_path(name), show)
    }

    pub fn load(&self, name: &str) -> Result<Show> {
        read_show(&self.show_path(name))
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        valid(name)?;
        Ok(std::fs::remove_file(self.show_path(name))?)
    }

    pub fn rename(&self, old: &str, new: &str) -> Result<()> {
        valid(old)?;
        valid(new)?;
        if self.show_path(new).exists() {
            bail!(tr("ya hay otro que se llama así", "there is already another one with that name"));
        }
        Ok(std::fs::rename(self.show_path(old), self.show_path(new))?)
    }

    pub fn draft(&self) -> Result<Option<Draft>> {
        let path = self.folder.join(DRAFT);
        if !path.exists() {
            return Ok(None);
        }
        let draft: Draft = read(&path)?;
        draft.show.check()?;
        Ok(Some(draft))
    }

    /// None: no hay nada sin guardar.
    pub fn save_draft(&self, draft: Option<&Draft>) -> Result<()> {
        let path = self.folder.join(DRAFT);
        match draft {
            Some(d) => write(&path, d),
            None if path.exists() => Ok(std::fs::remove_file(path)?),
            None => Ok(()),
        }
    }

    /// Un nombre que no esté cogido.
    pub fn fresh(&self, name: &str) -> String {
        let all = self.shows();
        std::iter::once(name.to_owned()).chain((2..).map(|i| format!("{name} {i}"))).find(|n| !all.contains(n)).unwrap_or_default()
    }

    pub fn last(&self) -> Last {
        read(&self.folder.join("ultimo.json")).unwrap_or_default()
    }

    pub fn save_last(&self, last: &Last) -> Result<()> {
        write(&self.folder.join("ultimo.json"), last)
    }

    pub fn profiles(&self) -> Vec<Profile> {
        let entries = std::fs::read_dir(self.folder.join(PROFILES)).into_iter().flatten().flatten();
        let mut all: Vec<Profile> = entries.filter_map(|e| read(&e.path()).ok()).filter(|p: &Profile| p.problem().is_none()).collect();
        all.sort_by_key(|p| p.name().to_lowercase());
        all
    }

    fn profile_path(&self, p: &Profile) -> PathBuf {
        let name: String = p.name().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).take(80).collect();
        self.folder.join(PROFILES).join(format!("{name}.json"))
    }

    pub fn save_profile(&self, p: &Profile) -> Result<()> {
        if let Some(problem) = p.problem() {
            bail!(problem);
        }
        write(&self.profile_path(p), p)
    }

    pub fn delete_profile(&self, p: &Profile) -> Result<()> {
        Ok(std::fs::remove_file(self.profile_path(p))?)
    }

    /// Los mandos son del equipo, no del espectáculo.
    pub fn surface<T: DeserializeOwned + Default>(&self) -> T {
        read(&self.folder.join("mandos.json")).unwrap_or_default()
    }

    pub fn save_surface(&self, what: &impl Serialize) -> Result<()> {
        write(&self.folder.join("mandos.json"), what)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::show::demo;

    #[test]
    fn files() {
        let folder = std::env::temp_dir().join(format!("candela-prueba-{}", std::process::id()));
        let s = Store::at(folder.clone());
        assert!(s.shows().is_empty() && s.load("no").is_err() && s.save("../x", &demo()).is_err());
        s.save("Boda", &demo()).unwrap();
        assert_eq!((s.shows(), s.fresh("Boda"), s.load("Boda").unwrap()), (vec!["Boda".into()], "Boda 2".into(), demo()));
        let p = crate::profile::generic().remove(1);
        s.save_profile(&p).unwrap();
        assert_eq!(s.profiles(), vec![p.clone()]);
        s.delete_profile(&p).unwrap();
        s.delete("Boda").unwrap();
        assert!(s.profiles().is_empty() && s.shows().is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
