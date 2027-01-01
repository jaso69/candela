//! Qué espectáculo está abierto y si tiene cambios sin guardar. A su fichero solo va cuando se
//! pide; mientras, lo cambiado se deja aparte cada segundo, por si se cierra o se va la luz.

use std::fs::File;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use candela_nucleo::idioma::tr;
use candela_nucleo::store::{Draft, Last, Store};
use candela_nucleo::{Live, Motor, Show, show, t};

struct State {
    /// Vacío: todavía no se ha guardado nunca.
    name: String,
    /// Lo que hay en su fichero, o con lo que se empezó.
    saved: Arc<Show>,
    /// El último que se comparó con lo guardado, y si era distinto.
    compared: Option<(Arc<Show>, bool)>,
    /// El último que se dejó aparte.
    kept: Option<Arc<Show>>,
    last: Last,
    trouble: Option<String>,
}

pub struct Keeper {
    pub store: Store,
    motor: Motor,
    /// La demostración no se guarda.
    pub demo: bool,
    state: Mutex<State>,
}

/// Mientras viva lo que devuelve, no se puede abrir otra.
pub fn lock(store: &Store) -> Result<File> {
    let path = store.show_path("x").parent().and_then(|p| p.parent()).context(tr("no hay carpeta", "there is no folder"))?.join("abierta.lock");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let f = File::create(&path)?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(std::fs::TryLockError::WouldBlock) => bail!(tr("Candela ya está abierta", "Candela is already open")),
        Err(std::fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

impl State {
    fn dirty(&mut self, show: &Arc<Show>) -> bool {
        match &self.compared {
            Some((s, dirty)) if Arc::ptr_eq(s, show) => *dirty,
            _ => {
                let dirty = *self.saved != **show;
                self.compared = Some((show.clone(), dirty));
                dirty
            }
        }
    }

    fn is_now(&mut self, name: &str, saved: Arc<Show>) {
        (self.name, self.saved, self.compared, self.kept) = (name.into(), saved, None, None);
    }
}

impl Keeper {
    pub fn start(motor: Motor, store: Store, demo: bool) -> (Keeper, Option<String>) {
        let (mut last, mut trouble) = (store.last(), None);
        let mut saved = Show::default();
        if demo {
            last = Last { show: tr("Demostración", "Demo").into(), live: None };
            saved = show::demo();
            motor.load(saved.clone(), Live::default());
        } else {
            let draft = store.draft().unwrap_or_else(|e| {
                trouble = Some(t!("No se pueden leer los cambios sin guardar: {e:#}", "Cannot read the unsaved changes: {e:#}"));
                None
            });
            let show = draft.filter(|d| d.name == last.show).map(|d| d.show);
            // Uno vacío de la 0.1.0 podía tener nombre y no fichero.
            if !store.show_path(&last.show).exists() {
                last.show.clear();
            }
            if !last.show.is_empty() {
                match store.load(&last.show) {
                    Ok(s) => saved = s,
                    // El estropeado se deja como está, por si se puede salvar algo.
                    Err(e) => {
                        trouble = Some(t!("No se puede leer «{}»: {e:#}", "Cannot read “{}”: {e:#}", last.show));
                        last.show.clear();
                    }
                }
            }
            let show = show.unwrap_or_else(|| saved.clone());
            let mut live = Live::default();
            if let Some(s) = last.live.clone() {
                live.restore(&show, s);
            }
            motor.load(show, live);
        }
        let state = State { name: last.show.clone(), saved: Arc::new(saved), compared: None, kept: None, last, trouble: None };
        (Keeper { store, motor, demo, state: Mutex::new(state) }, trouble)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn name(&self) -> String {
        self.state().name.clone()
    }

    /// El nombre, para enseñarlo.
    pub fn title(&self) -> String {
        Some(self.name()).filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Sin título", "Untitled").into())
    }

    pub fn saved(&self) -> Arc<Show> {
        self.state().saved.clone()
    }

    pub fn dirty(&self) -> bool {
        let show = self.motor.view().show;
        !self.demo && self.state().dirty(&show)
    }

    pub fn trouble(&self) -> Option<String> {
        self.state().trouble.take()
    }

    pub fn keep(&self) -> Result<()> {
        self.keep_in(&mut self.state())
    }

    fn keep_in(&self, s: &mut State) -> Result<()> {
        if self.demo {
            return Ok(());
        }
        let last = Last { show: s.name.clone(), live: Some(self.motor.live(|l, _| crate::saved(l))) };
        if last != s.last {
            self.store.save_last(&last)?;
            s.last = last;
        }
        let show = self.motor.view().show;
        if !s.kept.as_ref().is_some_and(|k| Arc::ptr_eq(k, &show)) {
            // Uno sin nombre no está en ningún otro sitio.
            let loose = if s.name.is_empty() { *show != Show::default() } else { s.dirty(&show) };
            let draft = loose.then(|| Draft { name: s.name.clone(), show: (*show).clone() });
            self.store.save_draft(draft.as_ref())?;
            s.kept = Some(show);
        }
        Ok(())
    }

    /// Sigue con otro. Lo que hubiera sin guardar en el de antes se pierde.
    pub fn switch(&self, name: &str, show: Show, write: bool) -> Result<()> {
        let mut s = self.state();
        if write && !self.demo {
            self.store.save(name, &show)?;
        }
        self.motor.load(show, Live::default());
        s.is_now(name, self.motor.view().show);
        self.keep_in(&mut s)
    }

    /// Lo guarda con ese nombre, y sigue con él. Si ya hay otro que se llama así, lo sustituye.
    pub fn save_as(&self, name: &str) -> Result<()> {
        let mut s = self.state();
        if self.demo {
            bail!(tr("la demostración no se guarda", "the demo is not saved"));
        }
        let show = self.motor.view().show;
        self.store.save(name, &show)?;
        s.is_now(name, show);
        self.keep_in(&mut s)
    }

    /// Solo el nombre: lo que hay sin guardar sigue sin guardar.
    pub fn rename(&self, name: &str) -> Result<()> {
        let mut s = self.state();
        if self.demo || name == s.name {
            return Ok(());
        }
        self.store.rename(&s.name, name)?;
        let saved = s.saved.clone();
        s.is_now(name, saved);
        self.keep_in(&mut s)
    }
}

pub fn every_second(keeper: &Arc<Keeper>) {
    let keeper = Arc::downgrade(keeper);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let Some(k) = keeper.upgrade() else { return };
            if let Err(e) = k.keep() {
                k.state().trouble = Some(t!("No se puede guardar: {e:#}", "Cannot save: {e:#}"));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving() {
        let folder = std::env::temp_dir().join(format!("candela-guardar-{}", std::process::id()));
        let store = Store::at(folder.clone());
        let open = || {
            let (motor, running) = Motor::start(Show::default(), vec![]);
            let (k, trouble) = Keeper::start(motor, store.clone(), false);
            assert!(trouble.is_none());
            (k, running)
        };
        let scenes = |k: &Keeper| k.motor.view().show.scenes.len();
        let remove = |k: &Keeper| k.motor.edit("quitar", |s| s.remove_scene(s.scenes[0].id));

        let (k, running) = open();
        assert!(!k.dirty() && k.name().is_empty());
        k.switch("", show::demo(), false).unwrap();
        // Sin nombre no hay fichero, pero tampoco se pierde al cerrar.
        assert!(store.shows().is_empty());
        drop((k, running));
        let (k, running) = open();
        assert_eq!((scenes(&k), k.name().as_str()), (7, ""));
        k.save_as("Boda").unwrap();
        assert!(!k.dirty() && store.draft().unwrap().is_none());

        // Lo cambiado no toca el fichero hasta que se guarda, y sobrevive a un cierre.
        remove(&k);
        k.keep().unwrap();
        assert!(k.dirty() && store.load("Boda").unwrap().scenes.len() == 7);
        k.rename("Gala").unwrap();
        assert!(k.dirty() && store.shows() == ["Gala"]);
        drop((k, running));
        let (k, running) = open();
        assert!(k.dirty() && scenes(&k) == 6 && k.name() == "Gala");
        k.save_as("Gala 2").unwrap();
        assert_eq!((store.load("Gala").unwrap().scenes.len(), store.load("Gala 2").unwrap().scenes.len()), (7, 6));

        // Abrir otro sin guardar deja el fichero como estaba.
        remove(&k);
        k.keep().unwrap();
        k.switch("Gala", store.load("Gala").unwrap(), false).unwrap();
        assert!(!k.dirty() && store.draft().unwrap().is_none() && store.load("Gala 2").unwrap().scenes.len() == 6);
        drop((k, running));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
