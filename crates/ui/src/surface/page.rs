//! Qué hace cada botón y cada fader del controlador.

use candela_nucleo::Show;
use eframe::egui::{self, RichText, ScrollArea, Ui};

use super::{Action, locked};
use crate::{App, theme, widgets};

fn rows(show: &Show) -> Vec<(&'static str, Vec<(Action, String)>)> {
    let fixed = |a, n: &str| (a, n.to_owned());
    vec![
        (
            "La mesa",
            vec![
                fixed(Action::Go, "GO (cuelist)"),
                fixed(Action::Back, "BACK (cuelist)"),
                fixed(Action::Blackout, "Blackout"),
                fixed(Action::Release, "Quitar escenas"),
                fixed(Action::Tap, "Tempo"),
                fixed(Action::Master, "MASTER (fader)"),
            ],
        ),
        ("Faders de los grupos", show.groups.iter().enumerate().map(|(i, g)| (Action::Group(i), format!("{}. {}", i + 1, g.name))).collect()),
        ("Escenas de Directo", show.desk().enumerate().map(|(i, s)| (Action::Scene(i), format!("{}. {}", i + 1, s.name))).collect()),
    ]
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let show = app.view.show.clone();
    let state = app.surface.state.clone();
    let mut s = locked(&state);
    let before = s.binds.clone();
    ui.horizontal(|ui| {
        let text = if s.ports.is_empty() { "No hay ningún controlador MIDI enchufado".into() } else { format!("Enchufado: {}", s.ports.join(", ")) };
        ui.label(RichText::new(text).size(16.0));
        if let Some(t) = &s.trouble {
            ui.label(RichText::new(t).color(theme::WARN));
        }
    });
    ui.label(RichText::new("Pulsa «Aprender» y toca el botón o el fader. Escenas y grupos van por su puesto en la lista, así que valen para todos los espectáculos.").color(theme::MUTED));
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.columns(3, |columns| {
            for (ui, (title, rows)) in columns.iter_mut().zip(rows(&show)) {
                widgets::card(ui, title, |ui| {
                    if rows.is_empty() {
                        ui.label(RichText::new("No hay ninguno en este espectáculo").color(theme::MUTED));
                    }
                    for (action, name) in rows {
                        ui.push_id(action, |ui| row(ui, &mut s, action, &name));
                    }
                });
            }
        });
    });
    if s.binds != before
        && let Err(e) = app.surface.store.save_surface(&s.binds)
    {
        s.trouble = Some(format!("no se puede guardar: {e:#}"));
    }
}

fn row(ui: &mut Ui, s: &mut super::State, action: Action, name: &str) {
    ui.separator();
    ui.label(name);
    ui.horizontal(|ui| {
        let learning = s.learning == Some(action);
        if widgets::toggle(ui, learning, if learning { "Toca ahora…" } else { "Aprender" }, [120.0, 34.0], theme::RED).clicked() {
            s.learning = (!learning).then_some(action);
        }
        let Some(b) = s.binds.iter().find(|b| b.action == action) else { return };
        ui.add(egui::Label::new(RichText::new(b.key.label()).color(theme::ACCENT)).truncate()).on_hover_text(&b.port);
        if ui.add(egui::Button::new(RichText::new("Quitar").color(theme::MUTED)).frame(false)).clicked() {
            s.binds.retain(|b| b.action != action);
        }
    });
}
