//! La biblioteca: todas las escenas del espectáculo. Directo enseña las que se quieran, y solo
//! aquí se eliminan.

use candela_nucleo::idioma::tr;
use candela_nucleo::{Id, Scene, Show, t};
use eframe::egui::{self, Align2, Color32, Context, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::{App, Page, empty, live, modal, theme, widgets};

/// Para qué se está eligiendo una escena.
#[derive(Clone, Copy, PartialEq)]
pub enum Pick {
    Program,
    Live,
}

#[derive(Default)]
pub struct Editor {
    pub picking: Option<Pick>,
    /// La que espera a que se diga si se pierde lo puesto a mano.
    loading: Option<Id>,
}

fn sorted(show: &Show) -> Vec<&Scene> {
    let mut all: Vec<&Scene> = show.scenes.iter().collect();
    all.sort_by_key(|s| s.name.to_lowercase());
    all
}

/// Hay algo puesto a mano que no está en ninguna escena.
pub fn loose(app: &App) -> bool {
    let manual = &app.now.manual;
    !manual.is_empty() && !app.now.editing.and_then(|e| app.view.show.scene(e)).is_some_and(|s| s.look == *manual)
}

/// La trae a Programar. Si hay algo a mano sin guardar, antes pregunta.
pub fn load(app: &mut App, id: Id) {
    if loose(app) {
        app.library.loading = Some(id);
    } else {
        load_now(app, id);
    }
}

fn load_now(app: &mut App, id: Id) {
    app.motor.live(|l, show| l.edit(show, id));
    app.selection.clear();
    app.go(Page::Program);
}

pub fn set_desk(app: &mut App, id: Id, on: bool) {
    app.motor.edit(if on { "poner en directo" } else { "quitar de directo" }, |s| s.set_desk(id, on));
    if !on {
        // Una que se suma, sin su botón, no habría cómo quitarla sola.
        app.motor.live(|l, show| {
            if l.is_on(id) && show.scene(id).is_some_and(|s| s.add) {
                l.press(show, id);
            }
        });
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let show = app.view.show.clone();
    if show.scenes.is_empty() {
        empty(ui, tr("La biblioteca está vacía", "The library is empty"), tr("Las escenas que se guardan en «Programar» quedan aquí.", "Scenes saved in “Program” are kept here."));
        ui.vertical_centered(|ui| {
            if widgets::main_button(ui, tr("Ir a Programar", "Go to Program")).clicked() {
                app.go(Page::Program);
            }
        });
        return;
    }
    live::refresh(app, &show);
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.set_max_width(1100.0);
        for s in sorted(&show) {
            ui.push_id(s.id, |ui| row(app, ui, &show, s));
        }
    });
    live::scene_settings(app, ui.ctx(), &show);
}

/// La tarjeta con el nombre y los focos; devuelve si se ha pulsado.
fn tile(ui: &mut Ui, s: &Scene, below: &str) -> (Rect, bool) {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, if r.hovered() { theme::KEY } else { theme::CARD });
    painter.rect_stroke(rect, 8.0, Stroke::new(1.0, if r.hovered() { theme::ACCENT } else { theme::LINE }), StrokeKind::Inside);
    let [cr, cg, cb] = s.color;
    painter.rect_filled(Rect::from_min_size(rect.min + Vec2::new(12.0, 12.0), Vec2::new(5.0, 34.0)), 2.5, Color32::from_rgb(cr, cg, cb));
    let text = painter.with_clip_rect(rect.intersect(Rect::everything_left_of(rect.left() + 330.0)));
    text.text(rect.min + Vec2::new(28.0, 20.0), Align2::LEFT_CENTER, &s.name, FontId::proportional(17.0), Color32::WHITE);
    text.text(rect.min + Vec2::new(28.0, 41.0), Align2::LEFT_CENTER, below, FontId::proportional(12.0), theme::MUTED);
    (rect, r.clicked())
}

fn row(app: &mut App, ui: &mut Ui, show: &Show, s: &Scene) {
    const BUTTONS: f32 = 390.0;
    let mut below = format!("{} s", s.fade);
    if s.add {
        below += tr(" · se suma", " · adds");
    }
    match show.cues.iter().filter(|c| c.scene == s.id).count() {
        0 => {}
        1 => below += tr(" · en 1 cue", " · in 1 cue"),
        n => below += &t!(" · en {n} cues", " · in {n} cues"),
    }
    let (rect, clicked) = tile(ui, s, &below);
    let buttons = Rect::from_min_max(Pos2::new(rect.right() - BUTTONS, rect.top()), rect.max - Vec2::new(12.0, 0.0));
    let lights = Rect::from_min_max(Pos2::new(rect.left() + 340.0, rect.center().y - 6.0), Pos2::new(buttons.left() - 12.0, rect.center().y + 6.0));
    live::strip(app, ui.painter(), lights, s.id);
    if clicked {
        load(app, s.id);
    }
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(buttons).layout(egui::Layout::right_to_left(egui::Align::Center)));
    if widgets::delete(&mut side, ("escena", s.id), tr("Eliminar", "Delete")) {
        app.motor.edit("eliminar escena", |show| show.remove_scene(s.id));
        app.say(t!("Eliminada «{}». Control+Z la recupera", "“{}” deleted. Control+Z brings it back", s.name), false);
    }
    if side.button(tr("Ajustes…", "Settings…")).clicked() {
        app.live.scene = Some(s.id);
    }
    let text = if s.desk { tr("En Directo", "In Live") } else { tr("Poner en Directo", "Add to Live") };
    if widgets::toggle(&mut side, s.desk, text, [140.0, 36.0], theme::BLUE).clicked() {
        set_desk(app, s.id, !s.desk);
    }
}

/// Se piden desde Directo, Programar y la biblioteca.
pub fn dialogs(app: &mut App, ctx: &Context) {
    let show = app.view.show.clone();
    if let Some(what) = app.library.picking {
        live::refresh(app, &show);
        let title = if what == Pick::Program { tr("Cargar escena", "Load scene") } else { tr("Añadir a Directo", "Add to Live") };
        let some: Vec<&Scene> = sorted(&show).into_iter().filter(|s| what == Pick::Program || !s.desk).collect();
        let mut chosen = None;
        let mut program = false;
        let keep = modal::show(ctx, "elegir-escena", title, 620.0, |ui| {
            if some.is_empty() {
                ui.label(RichText::new(tr("Todas las de la biblioteca están ya en Directo.", "Every scene in the library is already in Live.")).color(theme::MUTED));
            }
            ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                for s in &some {
                    let (rect, clicked) = tile(ui, s, &format!("{} s{}", s.fade, if s.add { tr(" · se suma", " · adds") } else { "" }));
                    let lights = Rect::from_min_max(Pos2::new(rect.left() + 340.0, rect.center().y - 6.0), Pos2::new(rect.right() - 12.0, rect.center().y + 6.0));
                    live::strip(app, ui.painter(), lights, s.id);
                    if clicked {
                        chosen = Some(s.id);
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if what == Pick::Live {
                    program = ui.button(tr("Hacer una nueva en Programar", "Make a new one in Program")).clicked();
                }
                !ui.button(tr("Cerrar", "Close")).clicked()
            })
            .inner
        });
        match (chosen, what) {
            (Some(id), Pick::Program) => load(app, id),
            // Sigue abierta: se suelen añadir varias.
            (Some(id), Pick::Live) => set_desk(app, id, true),
            _ => {}
        }
        if program {
            app.go(Page::Program);
        }
        if !keep || program || chosen.is_some() && what == Pick::Program {
            app.library.picking = None;
        }
    }
    if let Some(id) = app.library.loading {
        let mut go = false;
        let keep = modal::show(ctx, "cargar-escena", tr("Hay algo puesto a mano sin guardar", "There are unsaved manual changes"), 460.0, |ui| {
            ui.label(tr("Al cargar otra escena se pierde.", "Loading another scene discards them."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                go = ui.button(tr("Cargar de todos modos", "Load anyway")).clicked();
                !widgets::main_button(ui, tr("Cancelar", "Cancel")).clicked()
            })
            .inner
        });
        if go {
            load_now(app, id);
        }
        if go || !keep {
            app.library.loading = None;
        }
    }
}
