//! El directo: las escenas, la cuelist y los másteres. Todo de un toque.

use std::collections::HashMap;
use std::sync::Arc;

use candela_nucleo::idioma::tr;
use candela_nucleo::live::{Seen, preview};
use candela_nucleo::{Cue, Id, Scene, Show, t};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2};

use crate::{App, Page, empty, library, modal, theme, widgets};

#[derive(Default)]
pub struct Editor {
    /// La que tiene abiertos sus ajustes.
    pub scene: Option<Id>,
    cue: Option<usize>,
    /// Cómo se ve cada escena, y de qué espectáculo es.
    previews: Option<(Arc<Show>, HashMap<Id, Vec<Seen>>)>,
}

pub const COLORS: [[u8; 3]; 10] =
    [[76, 171, 223], [47, 160, 90], [240, 200, 60], [240, 130, 40], [215, 50, 50], [225, 40, 140], [150, 90, 230], [70, 90, 230], [230, 237, 245], [120, 135, 155]];

const FADERS: f32 = 226.0;
const SIDE: f32 = 370.0;
const GAP: f32 = 10.0;

pub fn page(app: &mut App, ui: &mut Ui) {
    let show = app.view.show.clone();
    let full = ui.available_rect_before_wrap();
    let area = |min: Pos2, max: Pos2| egui::UiBuilder::new().max_rect(Rect::from_min_max(min, max));
    let split = Pos2::new(full.right() - SIDE, full.bottom() - FADERS);
    let mut left = ui.new_child(area(full.min, split - Vec2::splat(GAP)));
    if show.scenes.is_empty() {
        first_steps(app, &mut left, &show);
    } else {
        scenes(app, &mut left, &show);
    }
    faders(app, &mut ui.new_child(area(Pos2::new(full.left(), split.y), Pos2::new(split.x - GAP, full.bottom()))), &show);
    script(app, &mut ui.new_child(area(Pos2::new(split.x, full.top()), full.max)), &show);
    scene_settings(app, ui.ctx(), &show);
    cue_settings(app, ui.ctx(), &show);
}

fn first_steps(app: &mut App, ui: &mut Ui, show: &Show) {
    let (title, text, button, page) = if show.fixtures.is_empty() {
        (tr("Todavía no hay focos", "No fixtures yet"), tr("Lo primero es decir qué equipos hay y en qué canal está cada uno.", "First, say which fixtures there are and what channel each one is on."), tr("Ir a Patch", "Go to Patch"), Page::Patch)
    } else {
        (tr("Todavía no hay escenas", "No scenes yet"), tr("En «Programar» se eligen focos, se les da luz y color, y se guarda.", "In “Program” you select fixtures, give them light and color, and save."), tr("Ir a Programar", "Go to Program"), Page::Program)
    };
    empty(ui, title, text);
    ui.vertical_centered(|ui| {
        if widgets::main_button(ui, button).clicked() {
            app.go(page);
        }
    });
}

fn scenes(app: &mut App, ui: &mut Ui, show: &Arc<Show>) {
    refresh(app, show);
    let desk: Vec<&Scene> = show.desk().collect();
    // Si sobra sitio, el plano en vivo.
    let full = ui.available_height();
    let columns = ((ui.available_width() - 6.0 + GAP) / (210.0 + GAP)).floor().max(1.0);
    let rows = ((desk.len() + 1) as f32 / columns).ceil() * (116.0 + GAP);
    let plan = Some(full - rows.min(full * 0.55) - 8.0).filter(|h| *h >= 170.0);
    ScrollArea::vertical().id_salt("escenas").auto_shrink(false).max_height(plan.map_or(full, |p| full - p - 8.0)).show(ui, |ui| {
        let width = ui.available_width() - 6.0;
        let size = Vec2::new((width + GAP) / columns - GAP, 116.0);
        // La última casilla es la de añadir.
        let cells: Vec<Option<&Scene>> = desk.iter().copied().map(Some).chain([None]).collect();
        for (row, some) in cells.chunks(columns as usize).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (i, s) in some.iter().enumerate() {
                    match s {
                        Some(s) => card(app, ui, size, s, row * columns as usize + i),
                        None => {
                            let text = RichText::new(tr("+ Añadir escena", "+ Add scene")).size(16.0).color(theme::MUTED);
                            let add = egui::Button::new(text).fill(theme::BG).stroke(Stroke::new(1.0, theme::LINE)).corner_radius(9);
                            if ui.add_sized(size, add).on_hover_text(tr("De la biblioteca", "From the library")).clicked() {
                                app.library.picking = Some(library::Pick::Live);
                            }
                        }
                    }
                }
            });
            ui.add_space(GAP - ui.spacing().item_spacing.y);
        }
    });
    if plan.is_some() {
        let size = ui.available_size();
        crate::stage::show(app, ui, size, false);
    }
}

/// Cómo se ve cada escena se calcula una vez por cambio.
pub fn refresh(app: &mut App, show: &Arc<Show>) {
    if app.live.previews.as_ref().is_none_or(|p| !Arc::ptr_eq(&p.0, show)) {
        app.live.previews = Some((show.clone(), show.scenes.iter().map(|s| (s.id, preview(show, &s.look))).collect()));
    }
}

/// Los focos que lleva la escena, con su color.
pub fn strip(app: &App, painter: &egui::Painter, strip: Rect, id: Id) {
    let Some(seen) = app.live.previews.as_ref().and_then(|p| p.1.get(&id)) else { return };
    let lit: Vec<&Seen> = seen.iter().filter(|s| s.level > 0.01).collect();
    let step = (strip.width() / lit.len().max(1) as f32).min(16.0);
    for (i, s) in lit.iter().enumerate() {
        let one = Rect::from_min_size(strip.min + Vec2::new(i as f32 * step, 0.0), Vec2::new((step - 2.0).max(1.0), strip.height()));
        painter.rect_filled(one, 2.0, widgets::rgb(s.color.map(|c| c * (0.25 + 0.75 * s.level))));
    }
}

fn card(app: &mut App, ui: &mut Ui, size: Vec2, s: &Scene, n: usize) {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let more = Rect::from_min_size(Pos2::new(rect.right() - 40.0, rect.top()), Vec2::new(40.0, 36.0));
    let settings = ui.interact(more, ui.scope_id().with(("ajustes", s.id)), Sense::click());
    let on = app.now.on.contains(&s.id);
    let [cr, cg, cb] = s.color;
    let color = Color32::from_rgb(cr, cg, cb);
    let painter = ui.painter_at(rect);
    let fill = if on { theme::CARD.lerp_to_gamma(color, 0.38) } else if r.hovered() { theme::KEY } else { theme::CARD };
    painter.rect_filled(rect, 9.0, fill);
    let edge = if on { Stroke::new(3.0, color) } else { Stroke::new(1.0, if r.hovered() { theme::ACCENT } else { theme::LINE }) };
    painter.rect_stroke(rect, 9.0, edge, StrokeKind::Inside);
    painter.rect_filled(Rect::from_min_size(rect.min + Vec2::new(12.0, 14.0), Vec2::new(5.0, 34.0)), 2.5, color);

    let mut job = egui::text::LayoutJob::simple(s.name.clone(), FontId::proportional(18.0), Color32::WHITE, rect.width() - 72.0);
    job.wrap.max_rows = 2;
    let name = ui.fonts_mut(|f| f.layout_job(job));
    painter.galley(rect.min + Vec2::new(26.0, 11.0), name, Color32::WHITE);
    let below = match (s.add, n < 9) {
        (true, _) => t!("se suma · {} s", "adds · {} s", s.fade),
        (_, true) => t!("{} s · tecla {}", "{} s · key {}", s.fade, n + 1),
        _ => format!("{} s", s.fade),
    };
    painter.text(rect.left_bottom() + Vec2::new(26.0, -42.0), Align2::LEFT_CENTER, below, FontId::proportional(12.0), if on { theme::TEXT } else { theme::MUTED });

    strip(app, &painter, Rect::from_min_max(Pos2::new(rect.left() + 12.0, rect.bottom() - 24.0), Pos2::new(rect.right() - 12.0, rect.bottom() - 12.0)), s.id);
    if app.now.base == Some(s.id) && app.now.progress < 1.0 {
        let done = Rect::from_min_size(rect.left_bottom() - Vec2::new(-4.0, 6.0), Vec2::new((rect.width() - 8.0) * app.now.progress, 3.0));
        painter.rect_filled(done, 1.5, Color32::WHITE);
    }
    for i in 0..3 {
        painter.circle_filled(more.center() + Vec2::new(i as f32 * 6.0 - 6.0, 0.0), 1.8, if settings.hovered() { Color32::WHITE } else { theme::MUTED });
    }
    if settings.clicked() || r.secondary_clicked() {
        app.live.scene = Some(s.id);
    } else if r.clicked() {
        app.motor.live(|l, show| l.press(show, s.id));
    }
}

fn faders(app: &mut App, ui: &mut Ui, show: &Show) {
    ui.horizontal_top(|ui| {
        let size = Vec2::new(84.0, FADERS - 4.0);
        let mut master = app.now.master;
        if widgets::fader(ui, size - Vec2::new(0.0, 10.0), "MASTER", &mut master, theme::WARN).changed() {
            app.motor.live(|l, _| l.master = master);
        }
        ScrollArea::horizontal().id_salt("generales").max_width(ui.available_width() - 150.0).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                for g in &show.groups {
                    let mut v = app.now.groups.get(&g.id).copied().unwrap_or(1.0);
                    if widgets::fader(ui, size - Vec2::new(0.0, 10.0), &g.name, &mut v, theme::ACCENT).changed() {
                        app.motor.live(|l, _| l.groups.insert(g.id, v));
                    }
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.vertical(|ui| {
                let button = |ui: &mut Ui, on: bool, text: &str| ui.add_enabled(on, egui::Button::new(text).min_size(Vec2::new(140.0, 48.0))).clicked();
                if button(ui, app.now.any, tr("Quitar escenas", "Release scenes")) {
                    app.motor.live(|l, _| l.release_scenes(2.0));
                }
                if button(ui, !app.now.manual.is_empty(), tr("Soltar lo manual", "Release manual")) {
                    app.motor.live(|l, _| l.clear_manual(candela_nucleo::live::RELEASE));
                }
            });
        });
    });
}

fn script(app: &mut App, ui: &mut Ui, show: &Show) {
    let full = ui.available_rect_before_wrap();
    ui.painter().rect_filled(full, 9.0, theme::CARD);
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(full.shrink(12.0)));
    let ui = &mut inside;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Cuelist", "Cue list")).size(18.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button(tr("Añadir cue", "Add cue"), |ui| {
                ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                    for s in &show.scenes {
                        if ui.button(&s.name).clicked() {
                            app.motor.edit("paso", |show| show.cues.push(Cue { scene: s.id, fade: None, follow: None, note: String::new() }));
                        }
                    }
                });
            });
            let mut cycle = show.cycle;
            if ui.checkbox(&mut cycle, tr("En bucle", "Loop")).changed() {
                app.motor.edit("bucle", |s| s.cycle = cycle);
            }
        });
    });
    let list = ui.available_height() - 92.0;
    ScrollArea::vertical().id_salt("guion").auto_shrink(false).max_height(list).show(ui, |ui| {
        if show.cues.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new(tr("Aquí van las escenas en el orden del acto. Después, con GO o la barra espaciadora se pasa de una a otra.", "Put the scenes here in show order. Then GO or the space bar moves from one to the next.")).color(theme::MUTED));
        }
        for (i, c) in show.cues.iter().enumerate() {
            let Some(s) = show.scene(c.scene) else { continue };
            row(app, ui, i, c, s);
        }
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let big = |text: &str, size: f32| egui::Button::new(RichText::new(text).size(size).strong().color(Color32::WHITE));
        if ui.add_enabled(app.now.cue.is_some_and(|c| c > 0), big("BACK", 16.0).min_size(Vec2::new(90.0, 74.0))).clicked() {
            app.motor.live(|l, s| l.back(s));
        }
        let go = big("GO", 24.0).fill(theme::GREEN).min_size(Vec2::new(ui.available_width(), 74.0));
        if ui.add_enabled(app.now.next.is_some(), go).clicked() {
            app.motor.live(|l, s| l.go(s));
        }
    });
}

fn row(app: &mut App, ui: &mut Ui, i: usize, c: &Cue, s: &Scene) {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 4.0, 52.0), Sense::click());
    let more = Rect::from_min_max(Pos2::new(rect.right() - 36.0, rect.top()), rect.max);
    let settings = ui.interact(more, ui.scope_id().with(("paso", i)), Sense::click());
    let (current, next) = (app.now.cue == Some(i), app.now.next == Some(i));
    let painter = ui.painter_at(rect);
    let fill = if current { theme::GREEN.gamma_multiply(0.45) } else if r.hovered() { theme::KEY } else { theme::BG };
    painter.rect_filled(rect, 6.0, fill);
    if next {
        painter.rect_stroke(rect, 6.0, Stroke::new(2.0, theme::GREEN), StrokeKind::Inside);
        if r.ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<usize>(egui::Id::unique("siguiente")), i + 1) != i + 1) {
            r.scroll_to_me(None);
        }
    }
    painter.text(rect.left_center() + Vec2::new(18.0, 0.0), Align2::CENTER_CENTER, i + 1, FontId::proportional(16.0), if current || next { Color32::WHITE } else { theme::MUTED });
    let [cr, cg, cb] = s.color;
    painter.rect_filled(Rect::from_min_size(rect.min + Vec2::new(36.0, 10.0), Vec2::new(4.0, 32.0)), 2.0, Color32::from_rgb(cr, cg, cb));
    let clipped = painter.with_clip_rect(rect.intersect(Rect::everything_left_of(more.left())));
    clipped.text(rect.min + Vec2::new(50.0, 17.0), Align2::LEFT_CENTER, &s.name, FontId::proportional(15.0), theme::TEXT);
    let mut below = format!("{} s", c.fade.unwrap_or(s.fade));
    if let Some(f) = c.follow {
        below += &match app.now.waiting.filter(|_| current) {
            Some(w) => t!(" · sigue en {:.0} s", " · follows in {:.0} s", w.max(0.0).ceil()),
            None => t!(" · sigue sola a los {f} s", " · follows after {f} s"),
        };
    }
    if !c.note.is_empty() {
        below = format!("{} · {below}", c.note);
    }
    clipped.text(rect.min + Vec2::new(50.0, 36.0), Align2::LEFT_CENTER, below, FontId::proportional(12.0), if current { theme::TEXT } else { theme::MUTED });
    for d in 0..3 {
        painter.circle_filled(more.center() + Vec2::new(0.0, d as f32 * 6.0 - 6.0), 1.8, if settings.hovered() { Color32::WHITE } else { theme::MUTED });
    }
    if settings.clicked() || r.secondary_clicked() {
        app.live.cue = Some(i);
    } else if r.clicked() {
        app.motor.live(|l, show| l.go_to(show, i));
    }
}

/// Las casillas de color, compartidas con «Guardar escena».
pub fn pick_color(ui: &mut Ui, color: &mut [u8; 3]) -> bool {
    let before = *color;
    ui.horizontal(|ui| {
        for c in COLORS {
            if widgets::swatch(ui, Color32::from_rgb(c[0], c[1], c[2]), Vec2::splat(32.0), *color == c).clicked() {
                *color = c;
            }
        }
    });
    before != *color
}

/// Aquí no se elimina: eso, en la biblioteca.
pub fn scene_settings(app: &mut App, ctx: &egui::Context, show: &Show) {
    let Some((n, scene)) = app.live.scene.and_then(|id| show.scenes.iter().enumerate().find(|s| s.1.id == id)) else { return };
    let id = scene.id;
    let desk: Vec<usize> = (0..show.scenes.len()).filter(|i| show.scenes[*i].desk).collect();
    let place = desk.iter().position(|i| *i == n);
    let mut s = scene.clone();
    let keep = modal::show(ctx, "escena", tr("Escena", "Scene"), 480.0, |ui| {
        let mut keep = true;
        ui.add(TextEdit::singleline(&mut s.name).desired_width(f32::INFINITY).font(FontId::proportional(18.0)));
        pick_color(ui, &mut s.color);
        ui.horizontal(|ui| {
            ui.label(tr("Entra en", "Fades in over"));
            widgets::number(ui, &mut s.fade, 0.0..=600.0, " s");
            ui.add_space(16.0);
            ui.checkbox(&mut s.add, tr("Se suma a lo que haya", "Adds to whatever is on"));
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if widgets::main_button(ui, tr("Retocar en Programar", "Edit in Program")).clicked() {
                library::load(app, id);
                keep = false;
            }
            if ui.button(tr("Duplicar", "Duplicate")).clicked() {
                app.motor.edit("duplicar", |show| {
                    let copy = Scene { id: show.next_id(), name: t!("{} (copia)", "{} (copy)", s.name), ..s.clone() };
                    show.scenes.insert(n + 1, copy);
                });
                keep = false;
            }
            let near = |by: isize| place.and_then(|p| desk.get(p.checked_add_signed(by)?).copied());
            for (text, to) in [(tr("Antes", "Earlier"), near(-1)), (tr("Después", "Later"), near(1))] {
                if ui.add_enabled(to.is_some(), egui::Button::new(text)).clicked()
                    && let Some(to) = to
                {
                    app.motor.edit("orden", |show| show.scenes.swap(n, to));
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            keep &= !ui.button(tr("Hecho", "Done")).clicked();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (text, why) = if scene.desk { (tr("Quitar de Directo", "Remove from Live"), tr("Sigue en la biblioteca", "It stays in the library")) } else { (tr("Poner en Directo", "Add to Live"), tr("Al final de las que hay", "At the end")) };
                if ui.button(text).on_hover_text(why).clicked() {
                    library::set_desk(app, id, !scene.desk);
                    keep = false;
                }
            });
        });
        keep
    });
    if s != *scene {
        app.motor.edit("ajustes de escena", |show| {
            if let Some(old) = show.scenes.iter_mut().find(|o| o.id == id) {
                *old = s;
            }
        });
    }
    if !keep {
        app.live.scene = None;
    }
}

fn cue_settings(app: &mut App, ctx: &egui::Context, show: &Show) {
    let Some((i, cue)) = app.live.cue.and_then(|i| Some((i, show.cues.get(i)?))) else {
        app.live.cue = None;
        return;
    };
    let own = show.scene(cue.scene).map_or(2.0, |s| s.fade);
    let mut c = cue.clone();
    let mut open = Some(i);
    let keep = modal::show(ctx, "paso", &format!("Cue {}", i + 1), 460.0, |ui| {
        let mut keep = true;
        egui::ComboBox::from_id_salt("escena-del-paso").width(300.0).selected_text(show.scene(c.scene).map_or("", |s| &s.name)).show_ui(ui, |ui| {
            for s in &show.scenes {
                ui.selectable_value(&mut c.scene, s.id, &s.name);
            }
        });
        ui.add(TextEdit::singleline(&mut c.note).hint_text(tr("Cuándo: «al subir el ponente»", "When: “as the speaker walks on”")).desired_width(f32::INFINITY));
        for (value, text, first, least) in [(&mut c.fade, tr("Con otro fundido", "With a different fade"), own, 0.0), (&mut c.follow, tr("Pasa sola a la siguiente después de", "Goes to the next one by itself after"), 5.0, 0.1)] {
            ui.horizontal(|ui| {
                let mut on = value.is_some();
                if ui.checkbox(&mut on, text).changed() {
                    *value = on.then_some(first);
                }
                if let Some(v) = value {
                    widgets::number(ui, v, least..=3600.0, " s");
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            keep &= !ui.button(tr("Hecho", "Done")).clicked();
            for (text, to) in [(tr("Subir", "Move up"), i.checked_sub(1)), (tr("Bajar", "Move down"), Some(i + 1).filter(|t| *t < show.cues.len()))] {
                if ui.add_enabled(to.is_some(), egui::Button::new(text)).clicked()
                    && let Some(to) = to
                {
                    app.motor.edit("orden del guion", |s| s.cues.swap(i, to));
                    open = Some(to);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::delete(ui, ("paso", i), tr("Quitar cue", "Remove cue")) {
                    app.motor.edit("quitar paso", |s| drop(s.cues.remove(i)));
                    // Que el siguiente siga siendo el mismo.
                    app.motor.live(|l, _| l.cue = l.cue.and_then(|c| if c >= i { c.checked_sub(1) } else { Some(c) }));
                    keep = false;
                }
            });
        });
        keep
    });
    if keep && open == Some(i) && c != *cue {
        app.motor.edit("ajustes del paso", |s| s.cues[i] = c);
    }
    app.live.cue = open.filter(|_| keep);
}
