//! Los espectáculos: guardar, guardar como, abrir otro.

use std::path::{Path, PathBuf};

use candela_nucleo::{Show, show, store};
use eframe::egui::{self, Context, FontId, Key, RichText, ScrollArea, TextEdit, Ui, Vec2};

use crate::{App, Wanted, library, modal, theme, widgets};

/// Con qué se sigue después de dejar el que está abierto.
#[derive(Clone)]
pub enum Next {
    New,
    SameRig,
    Demo,
    Open(String),
    Import(PathBuf),
}

#[derive(Clone, Copy, PartialEq)]
enum Naming {
    SaveAs,
    Rename,
}

#[derive(Default)]
pub struct Editor {
    naming: Option<(Naming, String)>,
    /// Hay cambios sin guardar y falta decir qué se hace con ellos.
    leaving: Option<Next>,
    /// Lo que se abre en cuanto se guarde.
    after: Option<Next>,
}

/// Con nombre, a su fichero; sin él, lo pide.
pub fn save(app: &mut App) -> bool {
    if app.keeper.demo {
        app.say("La demostración no se guarda", true);
        return false;
    }
    let name = app.keeper.name();
    if name.is_empty() {
        save_as(app);
        return false;
    }
    let r = app.keeper.save_as(&name);
    let ok = app.told("No se ha guardado", r).is_some();
    if ok {
        said(app, &name);
    }
    ok
}

fn said(app: &mut App, name: &str) {
    if library::loose(app) {
        app.say(format!("Guardado «{name}», menos lo puesto a mano en Programar: eso se guarda en una escena"), true);
    } else {
        app.say(format!("Guardado «{name}»"), false);
    }
}

pub fn save_as(app: &mut App) {
    if app.keeper.demo {
        return app.say("La demostración no se guarda", true);
    }
    app.shows.naming = Some((Naming::SaveAs, app.keeper.name()));
}

/// Pasa a otro. Si hay cambios sin guardar, antes pregunta.
pub fn leave(app: &mut App, next: Next) {
    if app.keeper.dirty() {
        app.shows.leaving = Some(next);
    } else {
        follow(app, next);
    }
}

fn follow(app: &mut App, next: Next) {
    match next {
        Next::New => switch(app, "", Show::default(), false),
        Next::Demo => switch(app, "", show::demo(), false),
        Next::SameRig => {
            let mut show = (*app.view.show).clone();
            show.cues.clear();
            show.scenes.iter_mut().for_each(|s| s.desk = false);
            show.outputs.iter_mut().for_each(|o| o.on = false);
            switch(app, "", show, false);
        }
        Next::Open(name) => {
            let r = app.keeper.store.load(&name);
            if let Some(show) = app.told("No se puede abrir", r) {
                switch(app, &name, show, false);
            }
        }
        Next::Import(path) => import(app, &path),
    }
}

fn switch(app: &mut App, name: &str, show: Show, write: bool) {
    let r = app.keeper.switch(name, show, write);
    if app.told("No se ha abierto", r).is_some() {
        app.say(format!("Abierto «{}»", app.keeper.title()), false);
        app.selection.clear();
        (app.live, app.program, app.channels, app.outputs, app.library, app.shows) = Default::default();
    }
}

fn import(app: &mut App, path: &Path) {
    let Some(mut show) = app.told("No se puede importar", store::read_show(path)) else { return };
    // De otro equipo: sus salidas no tienen por qué valer aquí.
    show.outputs.iter_mut().for_each(|o| o.on = false);
    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Importado".into());
    let name = app.keeper.store.fresh(&name);
    switch(app, &name, show, true);
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let current = app.keeper.name();
    let demo = app.keeper.demo;
    let dirty = app.keeper.dirty();
    let size = Vec2::new(150.0, 40.0);
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.set_max_width(820.0);
        widgets::card(ui, "Abierto ahora", |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(app.keeper.title()).size(22.0).strong());
                let (text, color) = match (demo, dirty, current.is_empty()) {
                    (true, ..) => ("La demostración no se guarda", theme::MUTED),
                    (_, true, _) => ("Cambios sin guardar", theme::WARN),
                    (_, _, true) => ("Sin guardar todavía", theme::MUTED),
                    _ => ("Guardado", theme::MUTED),
                };
                ui.label(RichText::new(text).color(color));
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let main = egui::Button::new(RichText::new("Guardar").strong().color(egui::Color32::WHITE)).fill(theme::BLUE).min_size(size);
                if ui.add_enabled(!demo && (dirty || current.is_empty()), main).on_hover_text("Control+S").clicked() {
                    save(app);
                }
                if ui.add_enabled(!demo, egui::Button::new("Guardar como…").min_size(size)).on_hover_text("Control+mayúsculas+S").clicked() {
                    save_as(app);
                }
                let named = !demo && !current.is_empty();
                if ui.add_enabled(named, egui::Button::new("Cambiar nombre…").min_size(size)).clicked() {
                    app.shows.naming = Some((Naming::Rename, current.clone()));
                }
                let back = egui::Button::new("Volver a lo guardado").min_size(size);
                if ui.add_enabled(named && dirty, back).on_hover_text("Deja el espectáculo como la última vez que se guardó").clicked() {
                    let saved = app.keeper.saved();
                    app.motor.edit("volver a lo guardado", |s| s.clone_from(&saved));
                    app.say("Como estaba guardado. Control+Z lo deshace", false);
                }
            });
        });
        widgets::card(ui, "Empezar otro", |ui| {
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new("Nuevo, vacío").min_size(size)).clicked() {
                    leave(app, Next::New);
                }
                let same = egui::Button::new("Nuevo con estos focos").min_size(size);
                if ui.add(same).on_hover_text("Mismo patch, grupos, salidas y biblioteca de escenas; Directo y cuelist vacíos").clicked() {
                    leave(app, Next::SameRig);
                }
                if ui.add(egui::Button::new("Demostración").min_size(size)).on_hover_text("Un escenario con focos y escenas, para probar").clicked() {
                    leave(app, Next::Demo);
                }
            });
        });
        widgets::card(ui, "Llevarlo a otro ordenador", |ui| {
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new("Exportar…").min_size(size)).on_hover_text("El que está abierto, a un fichero").clicked() {
                    app.choose(Wanted::SaveShow, ui.ctx());
                }
                if ui.add(egui::Button::new("Importar…").min_size(size)).on_hover_text("De un fichero exportado").clicked() {
                    app.choose(Wanted::OpenShow, ui.ctx());
                }
            });
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Guardados").size(18.0).strong());
        ui.label(RichText::new("Al abrir otro, los focos cambian en el momento.").color(theme::MUTED));
        for name in app.keeper.store.shows().into_iter().filter(|n| demo || *n != current) {
            widgets::card(ui, "", |ui| {
                ui.horizontal(|ui| {
                    if ui.add_sized([90.0, 36.0], egui::Button::new("Abrir")).clicked() {
                        leave(app, Next::Open(name.clone()));
                    }
                    ui.label(RichText::new(&name).size(16.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::delete(ui, ("espectaculo", &name), "Eliminar") {
                            let r = app.keeper.store.delete(&name);
                            app.told("No se ha eliminado", r);
                        }
                    });
                });
            });
        }
    });
}

/// Salen en cualquier página: Control+S vale en todas.
pub fn dialogs(app: &mut App, ctx: &Context) {
    if let Some(next) = app.shows.leaving.take() {
        let (mut keep_it, mut drop_it) = (false, false);
        let open = modal::show(ctx, "sin-guardar", &format!("«{}» tiene cambios sin guardar", app.keeper.title()), 480.0, |ui| {
            ui.horizontal(|ui| {
                keep_it = widgets::main_button(ui, "Guardar").clicked();
                drop_it = ui.button("No guardar").clicked();
                !ui.button("Cancelar").clicked()
            })
            .inner
        });
        if keep_it {
            if save(app) {
                follow(app, next);
            } else if app.shows.naming.is_some() {
                app.shows.after = Some(next);
            }
        } else if drop_it {
            follow(app, next);
        } else if open {
            app.shows.leaving = Some(next);
        }
        return;
    }
    let Some((what, mut name)) = app.shows.naming.take() else { return };
    let current = app.keeper.name();
    let mut go = false;
    let title = if what == Naming::SaveAs { "Guardar como" } else { "Cambiar nombre" };
    let keep = modal::show(ctx, "nombre", title, 480.0, |ui| {
        let r = ui.add(TextEdit::singleline(&mut name).hint_text("Nombre del espectáculo").desired_width(f32::INFINITY).font(FontId::proportional(18.0)));
        let first = ui.memory(|m| m.focused().is_none()) && !r.lost_focus();
        if first {
            r.request_focus();
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let new = name.trim();
        let taken = new != current && app.keeper.store.show_path(new).exists();
        if taken {
            ui.label(RichText::new("Ya hay otro que se llama así.").color(theme::WARN));
        }
        ui.add_space(8.0);
        let ok = !new.is_empty() && !(taken && what == Naming::Rename);
        ui.horizontal(|ui| {
            let text = if taken && what == Naming::SaveAs { "Sustituir el que hay" } else { "Guardar" };
            let press = ui.add_enabled_ui(ok, |ui| widgets::main_button(ui, text)).inner.clicked();
            // Sustituir otro, solo pulsando el botón.
            go = ok && (press || enter && !taken);
            !ui.button("Cancelar").clicked()
        })
        .inner
    });
    if go {
        let new = name.trim().to_owned();
        let r = if what == Naming::SaveAs { app.keeper.save_as(&new) } else { app.keeper.rename(&new) };
        if app.told("No se ha guardado", r).is_some() {
            said(app, &new);
            if let Some(next) = app.shows.after.take() {
                follow(app, next);
            }
        } else {
            app.shows.naming = Some((what, name));
        }
    } else if keep {
        app.shows.naming = Some((what, name));
    } else {
        app.shows.after = None;
    }
}
