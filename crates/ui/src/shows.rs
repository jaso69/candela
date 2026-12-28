//! Los espectáculos guardados. El que está abierto se guarda solo.

use std::path::Path;

use candela_nucleo::{Show, show, store};
use eframe::egui::{self, FontId, RichText, ScrollArea, TextEdit, Ui, Vec2};

use crate::{App, Wanted, theme, widgets};

#[derive(Default)]
pub struct Editor {
    name: Option<String>,
}

fn switch(app: &mut App, name: &str, show: Show) {
    let r = app.keeper.switch(name, show);
    if app.told("No se ha abierto", r).is_some() {
        app.say(format!("Abierto «{name}»"), false);
        app.selection.clear();
        app.shows.name = None;
        (app.live, app.program, app.channels, app.outputs) = Default::default();
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let current = app.keeper.name();
    let demo = app.keeper.demo;
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.set_max_width(820.0);
        widgets::card(ui, if demo { "Abierto (la demostración no se guarda)" } else { "Abierto. Se guarda solo" }, |ui| {
            ui.horizontal(|ui| {
                let mut name = app.shows.name.clone().unwrap_or_else(|| current.clone());
                let r = ui.add_enabled(!demo, TextEdit::singleline(&mut name).desired_width(400.0).font(FontId::proportional(20.0)));
                if r.changed() {
                    app.shows.name = Some(name);
                } else if r.lost_focus()
                    && let Some(n) = app.shows.name.take()
                {
                    let r = app.keeper.rename(n.trim());
                    app.told("No se ha cambiado el nombre", r);
                }
                if ui.button("Llevarse una copia…").on_hover_text("En un fichero, para un USB u otro equipo").clicked() {
                    app.choose(Wanted::SaveShow, ui.ctx());
                }
            });
        });
        ui.horizontal(|ui| {
            let store = app.keeper.store.clone();
            let size = Vec2::new(150.0, 40.0);
            if ui.add(egui::Button::new("Nuevo, vacío").min_size(size)).clicked() {
                switch(app, &store.fresh("Mi espectáculo"), Show::default());
            }
            let copy = egui::Button::new("Nuevo con estos focos").min_size(size);
            if ui.add(copy).on_hover_text("Mismo patch, grupos y salidas; sin escenas ni cuelist").clicked() {
                let mut show = (*app.view.show).clone();
                (show.scenes, show.cues) = Default::default();
                show.outputs.iter_mut().for_each(|o| o.on = false);
                switch(app, &store.fresh("Mi espectáculo"), show);
            }
            if ui.add(egui::Button::new("Traer de un fichero…").min_size(size)).clicked() {
                app.choose(Wanted::OpenShow, ui.ctx());
            }
            if ui.add(egui::Button::new("Demostración").min_size(size)).on_hover_text("Un escenario con focos y escenas, para probar").clicked() {
                switch(app, &store.fresh("Demostración"), show::demo());
            }
        });
        ui.add_space(6.0);
        for name in app.keeper.store.shows().into_iter().filter(|n| demo || *n != current) {
            widgets::card(ui, "", |ui| {
                ui.horizontal(|ui| {
                    if ui.add_sized([90.0, 36.0], egui::Button::new("Abrir")).clicked() {
                        let r = app.keeper.store.load(&name);
                        if let Some(show) = app.told("No se puede abrir", r) {
                            switch(app, &name, show);
                        }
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
        ui.label(RichText::new("Al abrir otro, los focos cambian en el momento.").color(theme::MUTED));
    });
}

pub fn import(app: &mut App, path: &Path) {
    let Some(mut show) = app.told("No se puede traer", store::read_show(path)) else { return };
    // De otro equipo: sus salidas no tienen por qué valer aquí.
    show.outputs.iter_mut().for_each(|o| o.on = false);
    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Traído".into());
    let name = app.keeper.store.fresh(&name);
    switch(app, &name, show);
}
