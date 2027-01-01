//! Qué hace cada botón y cada fader del controlador.

use candela_nucleo::idioma::tr;
use candela_nucleo::{Show, t};
use eframe::egui::{self, RichText, ScrollArea, Ui};

use super::{Action, locked};
use crate::{App, theme, widgets};

fn rows(show: &Show) -> Vec<(&'static str, Vec<(Action, String)>)> {
    let fixed = |a, n: &str| (a, n.to_owned());
    vec![
        (
            tr("La mesa", "The console"),
            vec![
                fixed(Action::Go, tr("GO (cuelist)", "GO (cue list)")),
                fixed(Action::Back, tr("BACK (cuelist)", "BACK (cue list)")),
                fixed(Action::Blackout, "Blackout"),
                fixed(Action::Release, tr("Quitar escenas", "Release scenes")),
                fixed(Action::Tap, "Tempo"),
                fixed(Action::Master, "MASTER (fader)"),
            ],
        ),
        (tr("Faders de los grupos", "Group faders"), show.groups.iter().enumerate().map(|(i, g)| (Action::Group(i), format!("{}. {}", i + 1, g.name))).collect()),
        (tr("Escenas de Directo", "Live scenes"), show.desk().enumerate().map(|(i, s)| (Action::Scene(i), format!("{}. {}", i + 1, s.name))).collect()),
    ]
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let show = app.view.show.clone();
    let state = app.surface.state.clone();
    let mut s = locked(&state);
    let before = s.binds.clone();
    ui.horizontal(|ui| {
        let text = if s.ports.is_empty() { tr("No hay ningún controlador MIDI enchufado", "There is no MIDI controller plugged in").into() } else { t!("Enchufado: {}", "Connected: {}", s.ports.join(", ")) };
        ui.label(RichText::new(text).size(16.0));
        if let Some(t) = &s.trouble {
            ui.label(RichText::new(t).color(theme::WARN));
        }
    });
    ui.label(RichText::new(tr("Pulsa «Aprender» y toca el botón o el fader. Escenas y grupos van por su puesto en la lista, así que valen para todos los espectáculos.", "Press “Learn” and touch the button or fader. Scenes and groups go by their place in the list, so they work for every show.")).color(theme::MUTED));
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.columns(3, |columns| {
            for (ui, (title, rows)) in columns.iter_mut().zip(rows(&show)) {
                widgets::card(ui, title, |ui| {
                    if rows.is_empty() {
                        ui.label(RichText::new(tr("No hay ninguno en este espectáculo", "None in this show")).color(theme::MUTED));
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
        s.trouble = Some(t!("no se puede guardar: {e:#}", "cannot save: {e:#}"));
    }
}

fn row(ui: &mut Ui, s: &mut super::State, action: Action, name: &str) {
    ui.separator();
    ui.label(name);
    ui.horizontal(|ui| {
        let learning = s.learning == Some(action);
        if widgets::toggle(ui, learning, if learning { tr("Toca ahora…", "Touch it now…") } else { tr("Aprender", "Learn") }, [120.0, 34.0], theme::RED).clicked() {
            s.learning = (!learning).then_some(action);
        }
        let Some(b) = s.binds.iter().find(|b| b.action == action) else { return };
        ui.add(egui::Label::new(RichText::new(b.key.label()).color(theme::ACCENT)).truncate()).on_hover_text(&b.port);
        if ui.add(egui::Button::new(RichText::new(tr("Quitar", "Remove")).color(theme::MUTED)).frame(false)).clicked() {
            s.binds.retain(|b| b.action != action);
        }
    });
}
