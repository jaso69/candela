//! Guarda solo: lo que se cambia queda en el disco en un segundo, esté como esté la ventana.

use std::fs::File;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use candela_nucleo::store::{Last, Store};
use candela_nucleo::{Live, Motor, Show, show};

struct State {
    name: String,
    saved: Arc<Show>,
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
    let path = store.show_path("x").parent().and_then(|p| p.parent()).context("no hay carpeta")?.join("abierta.lock");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let f = File::create(&path)?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(std::fs::TryLockError::WouldBlock) => bail!("Candela ya está abierta"),
        Err(std::fs::TryLockError::Error(e)) => Err(e.into()),
    }
}

impl Keeper {
    pub fn start(motor: Motor, store: Store, demo: bool) -> (Keeper, Option<String>) {
        let (mut last, mut trouble) = (store.last(), None);
        if demo {
            last = Last { show: "Demostración".into(), live: None };
            motor.load(show::demo(), Live::default());
        } else if last.show.is_empty() {
            last.show = store.fresh("Mi espectáculo");
        } else if store.show_path(&last.show).exists() {
            match store.load(&last.show) {
                Ok(show) => {
                    let mut live = Live::default();
                    if let Some(s) = last.live.clone() {
                        live.restore(&show, s);
                    }
                    motor.load(show, live);
                }
                // El estropeado se deja como está, por si se puede salvar algo.
                Err(e) => {
                    trouble = Some(format!("No se puede leer «{}»: {e:#}. Se empieza otro.", last.show));
                    last.show = store.fresh(&last.show);
                }
            }
        }
        let state = State { name: last.show.clone(), saved: motor.view().show, last, trouble: None };
        (Keeper { store, motor, demo, state: Mutex::new(state) }, trouble)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn name(&self) -> String {
        self.state().name.clone()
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
        let show = self.motor.view().show;
        if !Arc::ptr_eq(&show, &s.saved) {
            self.store.save(&s.name, &show)?;
            s.saved = show;
        }
        let last = Last { show: s.name.clone(), live: Some(self.motor.live(|l, _| crate::saved(l))) };
        if last != s.last {
            self.store.save_last(&last)?;
            s.last = last;
        }
        Ok(())
    }

    /// Guarda el que hay y sigue con otro.
    pub fn switch(&self, name: &str, show: Show) -> Result<()> {
        let mut s = self.state();
        self.keep_in(&mut s)?;
        if !self.demo {
            self.store.save(name, &show)?;
        }
        self.motor.load(show, Live::default());
        s.name = name.into();
        s.saved = self.motor.view().show;
        Ok(())
    }

    pub fn rename(&self, name: &str) -> Result<()> {
        let mut s = self.state();
        if self.demo || name == s.name {
            return Ok(());
        }
        if self.store.shows().iter().any(|n| n == name) {
            bail!("ya hay otro que se llama así");
        }
        let show = self.motor.view().show;
        self.store.save(name, &show)?;
        let old = std::mem::replace(&mut s.name, name.into());
        s.saved = show;
        if self.store.show_path(&old).exists() {
            self.store.delete(&old)?;
        }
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
                k.state().trouble = Some(format!("No se puede guardar: {e:#}"));
            }
        }
    });
}
