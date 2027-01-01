//! Programar: elegir focos en el plano, darles luz, color, posición y efectos, y guardarlo.

use std::collections::BTreeSet;

use candela_nucleo::idioma::tr;
use candela_nucleo::profile::shown;
use candela_nucleo::show::Family;
use candela_nucleo::{Attr, Effect, Fixture, Group, Id, Kind, Scene, Show, t};
use eframe::egui::{self, Color32, FontId, Rect, RichText, ScrollArea, TextEdit, Ui, Vec2};

use crate::stage::{self, Stage};
use crate::{App, Page, empty, library, live, modal, theme, widgets};

#[derive(Default)]
pub struct Editor {
    pub stage: Stage,
    /// Cuánto se abren en abanico los que se mueven.
    fan: f32,
    save: Option<Draft>,
    group: Option<(Option<Id>, String)>,
}

struct Draft {
    name: String,
    color: [u8; 3],
    fade: f32,
    add: bool,
    desk: bool,
}

const SIDE: f32 = 400.0;
const GAP: f32 = 10.0;

impl Editor {
    pub fn ask_save(&mut self, show: &Show) {
        let n = show.scenes.len();
        self.save = Some(Draft { name: String::new(), color: live::COLORS[n % live::COLORS.len()], fade: 2.0, add: false, desk: true });
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let show = app.view.show.clone();
    if show.fixtures.is_empty() {
        empty(ui, tr("No hay focos que programar", "No fixtures to program"), tr("Primero hay que decir qué equipos hay.", "First you have to say which fixtures there are."));
        ui.vertical_centered(|ui| {
            if widgets::main_button(ui, tr("Ir a Patch", "Go to Patch")).clicked() {
                app.go(Page::Patch);
            }
        });
        return;
    }
    let full = ui.available_rect_before_wrap();
    let left = Rect::from_min_max(full.min, egui::pos2(full.right() - SIDE - GAP, full.bottom()));
    let right = Rect::from_min_max(egui::pos2(full.right() - SIDE, full.top()), full.max);
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(left));
    groups(app, &mut side, &show);
    let size = side.available_size() - Vec2::new(0.0, 60.0);
    stage::show(app, &mut side, size, true);
    footer(app, &mut side, &show);

    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(right));
    ScrollArea::vertical().id_salt("atributos").auto_shrink(false).show(&mut side, |ui| {
        ui.set_width(SIDE - 10.0);
        controls(app, ui, &show);
    });
    save(app, ui.ctx(), &show);
    name_group(app, ui.ctx(), &show);
}

fn groups(app: &mut App, ui: &mut Ui, show: &Show) {
    ui.horizontal_wrapped(|ui| {
        let all: Vec<Id> = show.fixtures.iter().map(|f| f.id).collect();
        if ui.button(tr("Todos", "All")).clicked() {
            app.selection = all;
        }
        if ui.add_enabled(!app.selection.is_empty(), egui::Button::new(tr("Ninguno", "None"))).clicked() {
            app.selection.clear();
        }
        ui.separator();
        for g in &show.groups {
            let on = !g.fixtures.is_empty() && g.fixtures.iter().all(|f| app.selection.contains(f));
            let r = ui.add(egui::Button::selectable(on, &g.name).min_size(Vec2::new(64.0, 32.0)).frame_when_inactive(true));
            if r.clicked() {
                if on {
                    app.selection.retain(|f| !g.fixtures.contains(f));
                } else {
                    let new: Vec<Id> = g.fixtures.iter().copied().filter(|f| !app.selection.contains(f)).collect();
                    app.selection.extend(new);
                }
            }
            if r.secondary_clicked() {
                app.program.group = Some((Some(g.id), g.name.clone()));
            }
            r.on_hover_text(tr("Con el botón derecho, sus ajustes", "Right-click for its settings"));
        }
        if ui.add_enabled(!app.selection.is_empty(), egui::Button::new(tr("Hacer grupo…", "Make group…"))).clicked() {
            app.program.group = Some((None, String::new()));
        }
        ui.separator();
        let moving = app.program.stage.moving;
        if ui.add(egui::Button::selectable(moving, tr("Colocar", "Arrange")).frame_when_inactive(true)).on_hover_text(tr("Arrastra los focos a su sitio en el plano", "Drag the fixtures into place on the plan")).clicked() {
            app.program.stage.moving = !moving;
        }
    });
}

fn footer(app: &mut App, ui: &mut Ui, show: &Show) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let touched = !app.now.manual.is_empty();
        let size = Vec2::new(90.0, 44.0);
        let editing = app.now.editing.and_then(|id| show.scene(id));
        let load = egui::Button::new(tr("Cargar escena…", "Load scene…")).min_size(size);
        if ui.add_enabled(!show.scenes.is_empty(), load).on_hover_text(tr("Trae una de la biblioteca para retocarla", "Brings one from the library to edit it")).clicked() {
            app.library.picking = Some(library::Pick::Program);
        }
        if let Some(s) = editing {
            let text = RichText::new(t!("Guardar en «{}»", "Save to “{}”", s.name)).strong().color(Color32::WHITE);
            if ui.add(egui::Button::new(text).fill(theme::GREEN).min_size(size)).clicked() {
                let (id, name) = (s.id, s.name.clone());
                let look = app.now.manual.clone();
                app.motor.edit("retocar escena", |show| {
                    if let Some(s) = show.scenes.iter_mut().find(|s| s.id == id) {
                        s.look = look;
                    }
                });
                app.motor.live(|l, show| l.settle(show, id));
                app.say(t!("Guardada «{name}»", "“{name}” saved"), false);
            }
        }
        let new = egui::Button::new(RichText::new(if editing.is_some() { tr("Guardar como nueva…", "Save as new…") } else { tr("Guardar escena nueva…", "Save new scene…") }).color(Color32::WHITE)).fill(if editing.is_some() { theme::KEY } else { theme::BLUE }).min_size(size);
        if ui.add_enabled(touched || app.now.any, new).clicked() {
            app.program.ask_save(show);
        }
        if ui.add_enabled(touched, egui::Button::new(if editing.is_some() { tr("Descartar", "Discard") } else { tr("Soltar lo manual", "Release manual") }).min_size(size)).clicked() {
            let editing = app.now.editing;
            app.motor.live(|l, show| {
                l.clear_manual(if editing.is_some() { 0.0 } else { candela_nucleo::live::RELEASE });
                if let Some(id) = editing {
                    l.settle(show, id);
                }
            });
        }
        for (on, text, back) in [(app.view.undo, tr("Deshacer", "Undo"), true), (app.view.redo, tr("Rehacer", "Redo"), false)] {
            if ui.add_enabled(on, egui::Button::new(text).min_size(Vec2::new(90.0, 44.0))).clicked() {
                if back { app.motor.undo() } else { app.motor.redo() }
            }
        }
    });
}

impl App {
    fn value(&self, f: &Fixture, channel: usize) -> f32 {
        self.now.manual.get(f.id, channel).unwrap_or_else(|| self.view.value(f, channel))
    }

    fn picked<'a>(&self, show: &'a Show) -> Vec<&'a Fixture> {
        self.selection.iter().filter_map(|id| show.fixture(*id)).collect()
    }

    /// Un valor para todos los elegidos que tengan ese canal.
    fn set(&self, picked: &[&Fixture], attr: Attr, v: f32) {
        self.motor.live(|l, _| {
            for f in picked {
                for (i, _) in f.profile.channels.iter().enumerate().filter(|(_, c)| c.attr == attr && c.fine_of.is_none()) {
                    l.manual.set(f.id, i, v);
                }
            }
        });
    }
}

fn controls(app: &mut App, ui: &mut Ui, show: &Show) {
    let picked = app.picked(show);
    let Some(first) = picked.first() else {
        widgets::card(ui, "", |ui| {
            ui.label(RichText::new(tr("Elige focos", "Select fixtures")).size(18.0));
            ui.label(RichText::new(tr("Pulsa en ellos, rodéalos arrastrando o usa los grupos. El número de cada uno es el orden en que le llegan los efectos.", "Click on them, drag around them or use the groups. The number on each one is the order in which effects reach it.")).color(theme::MUTED));
        });
        return effects(app, ui, show, &[]);
    };
    let title = if picked.len() == 1 { first.name.clone() } else { t!("{} focos", "{} fixtures", picked.len()) };
    ui.label(RichText::new(title).size(18.0).strong());

    let dimmed: Vec<&&Fixture> = picked.iter().filter(|f| f.profile.level().is_some()).collect();
    if let Some((f, l)) = dimmed.first().and_then(|f| Some((f, f.profile.level()?))) {
        widgets::card(ui, "", |ui| {
            let mut v = app.value(f, l);
            let mut changed = widgets::bar(ui, tr("Intensidad", "Intensity"), &mut v, theme::WARN, 46.0).changed();
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 4.0 * ui.spacing().item_spacing.x) / 5.0;
                for p in [0.0, 0.25, 0.5, 0.75, 1.0] {
                    if ui.add_sized([width, 34.0], egui::Button::new(widgets::percent(p))).clicked() {
                        (v, changed) = (p, true);
                    }
                }
            });
            if changed {
                app.motor.live(|live, _| {
                    for f in &dimmed {
                        if let Some(l) = f.profile.level() {
                            live.manual.set(f.id, l, v);
                        }
                    }
                });
            }
        });
    }
    color(app, ui, &picked);
    position(app, ui, &picked);
    rest(app, ui, &picked);
    effects(app, ui, show, &picked);
}

const TINTS: [[f32; 3]; 12] = [
    [1.0, 1.0, 1.0],
    [1.0, 0.75, 0.45],
    [1.0, 0.45, 0.05],
    [1.0, 0.0, 0.0],
    [1.0, 0.05, 0.4],
    [1.0, 0.0, 1.0],
    [0.45, 0.0, 1.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.5, 1.0],
    [0.0, 1.0, 0.8],
    [0.0, 1.0, 0.0],
    [1.0, 0.9, 0.0],
];

fn color(app: &mut App, ui: &mut Ui, picked: &[&Fixture]) {
    let mixing: Vec<&&Fixture> = picked.iter().filter(|f| f.profile.mixes_color()).collect();
    let present: BTreeSet<Attr> = picked.iter().flat_map(|f| f.profile.channels.iter()).map(|c| c.attr).filter(|a| a.is_color()).collect();
    if present.is_empty() {
        return;
    }
    widgets::card(ui, "Color", |ui| {
        if let Some(f) = mixing.first() {
            let get = |a: Attr| f.profile.find(a).map(|c| app.value(f, c));
            let now = match (get(Attr::Red), get(Attr::Green), get(Attr::Blue)) {
                (Some(r), Some(g), Some(b)) => [r, g, b],
                _ => [Attr::Cyan, Attr::Magenta, Attr::Yellow].map(|a| 1.0 - get(a).unwrap_or(0.0)),
            };
            let mut new = widgets::colors(ui, 130.0, now);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let side = (ui.available_width() - 11.0 * 4.0) / 12.0;
                for t in TINTS {
                    if widgets::swatch(ui, widgets::rgb(t), Vec2::new(side, 32.0), false).clicked() {
                        new = Some(t);
                    }
                }
            });
            if let Some(c) = new {
                app.motor.live(|l, _| mixing.iter().for_each(|f| l.manual.set_color(f, c)));
            }
        }
        // Los sueltos: blancos, ámbar, ultravioleta… y los de mezcla, plegados.
        let mix = |a: &Attr| matches!(a, Attr::Red | Attr::Green | Attr::Blue | Attr::Cyan | Attr::Magenta | Attr::Yellow);
        present.iter().filter(|a| !mix(a) || mixing.is_empty()).for_each(|a| single(app, ui, picked, *a));
        if !mixing.is_empty() {
            egui::CollapsingHeader::new(tr("Color a color", "Color by color")).show(ui, |ui| present.iter().filter(|a| mix(a)).for_each(|a| single(app, ui, picked, *a)));
        }
    });
}

fn single(app: &App, ui: &mut Ui, picked: &[&Fixture], attr: Attr) {
    let Some((f, c)) = picked.iter().find_map(|f| Some((f, f.profile.find(attr)?))) else { return };
    let tint = match attr {
        Attr::Red => Color32::from_rgb(230, 50, 50),
        Attr::Green => Color32::from_rgb(40, 190, 80),
        Attr::Blue => Color32::from_rgb(60, 90, 240),
        Attr::Amber | Attr::Warm => Color32::from_rgb(240, 160, 60),
        Attr::Uv => Color32::from_rgb(130, 60, 230),
        Attr::Cyan => Color32::from_rgb(40, 190, 210),
        Attr::Magenta => Color32::from_rgb(220, 50, 180),
        Attr::Yellow | Attr::Lime => Color32::from_rgb(210, 210, 50),
        _ => theme::ACCENT,
    };
    let mut v = app.value(f, c);
    if widgets::bar(ui, attr.name(), &mut v, tint, 34.0).changed() {
        app.set(picked, attr, v);
    }
}

fn position(app: &mut App, ui: &mut Ui, picked: &[&Fixture]) {
    let moving: Vec<(&Fixture, usize, usize)> = picked.iter().filter_map(|f| Some((*f, f.profile.find(Attr::Pan)?, f.profile.find(Attr::Tilt)?))).collect();
    if moving.is_empty() {
        return;
    }
    widgets::card(ui, tr("Posición", "Position"), |ui| {
        let all: Vec<[f32; 2]> = moving.iter().map(|(f, p, t)| [app.value(f, *p), app.value(f, *t)]).collect();
        let n = all.len() as f32;
        let middle = [all.iter().map(|a| a[0]).sum::<f32>() / n, all.iter().map(|a| a[1]).sum::<f32>() / n];
        let mut to = middle;
        let moved = widgets::pad(ui, Vec2::new(ui.available_width(), 170.0), &mut to, &all).on_hover_text(tr("Arrastra para apuntar; con mayúsculas, fino. Dos clics: al centro", "Drag to aim; with Shift, finer. Double-click: center")).changed();
        if moved {
            // Todos lo mismo: el abanico que tengan se conserva.
            app.motor.live(|l, _| {
                for ((f, p, t), was) in moving.iter().zip(&all) {
                    l.manual.set(f.id, *p, was[0] + to[0] - middle[0]);
                    l.manual.set(f.id, *t, was[1] + to[1] - middle[1]);
                }
            });
        }
        if moving.len() > 1 {
            // De -1 a 1, con el centro en medio de la barra.
            let mut fan = app.program.fan / 2.0 + 0.5;
            let r = widgets::bar_as(ui, "Fan", &mut fan, theme::ACCENT, 34.0, |v| widgets::percent(v * 2.0 - 1.0)).on_hover_text(tr("Dos clics: todos a la vez", "Double-click: all together"));
            if r.double_clicked() {
                fan = 0.5;
            }
            if r.changed() || r.double_clicked() {
                app.program.fan = fan * 2.0 - 1.0;
                app.motor.live(|l, _| {
                    for (i, (f, p, _)) in moving.iter().enumerate() {
                        l.manual.set(f.id, *p, middle[0] + app.program.fan * 0.3 * (i as f32 / (n - 1.0) - 0.5));
                    }
                });
            }
        }
    });
}

/// Obturador, gobos y lo demás. Lo que no tiene función conocida, solo si son todos iguales.
fn rest(app: &mut App, ui: &mut Ui, picked: &[&Fixture]) {
    let Some(first) = picked.first() else { return };
    let same = picked.iter().all(|f| f.profile == first.profile);
    let mut rows: Vec<(&Fixture, usize)> = Vec::new();
    for f in picked {
        for (i, c) in f.profile.channels.iter().enumerate() {
            let known = c.attr.is_color() || matches!(c.attr, Attr::Dimmer | Attr::Pan | Attr::Tilt) || c.fine_of.is_some();
            let new = if same { f.id == first.id } else { c.attr != Attr::Other && !rows.iter().any(|(f, i)| f.profile.channels[*i].attr == c.attr) };
            if !known && new {
                rows.push((f, i));
            }
        }
    }
    if rows.is_empty() {
        return;
    }
    widgets::card(ui, tr("Haz y otros", "Beam and others"), |ui| {
        for (f, i) in rows {
            let c = &f.profile.channels[i];
            let mut v = app.value(f, i);
            let mut changed = widgets::bar(ui, &shown(&c.name), &mut v, theme::ACCENT, 34.0).changed();
            if !c.caps.is_empty() {
                let dmx = (v * 255.0).round() as u8;
                let now = c.caps.iter().find(|c| (c.from..=c.to).contains(&dmx));
                ui.push_id(("tramos", i), |ui| {
                    egui::ComboBox::from_id_salt("tramo").width(ui.available_width() - 12.0).selected_text(now.map_or("—".into(), |c| shown(&c.name))).show_ui(ui, |ui| {
                        for cap in &c.caps {
                            ui.horizontal(|ui| {
                                if let Some([r, g, b]) = cap.color {
                                    changed |= widgets::swatch(ui, Color32::from_rgb(r, g, b), Vec2::new(28.0, 24.0), false).clicked().then(|| v = cap.middle()).is_some();
                                }
                                if ui.selectable_label(now == Some(cap), &cap.name).clicked() {
                                    (v, changed) = (cap.middle(), true);
                                }
                            });
                        }
                    });
                });
            }
            if changed && same {
                app.motor.live(|l, _| picked.iter().for_each(|f| l.manual.set(f.id, i, v)));
            } else if changed {
                app.set(picked, c.attr, v);
            }
        }
    });
}

fn effects(app: &mut App, ui: &mut Ui, show: &Show, picked: &[&Fixture]) {
    let ids: Vec<Id> = picked.iter().map(|f| f.id).collect();
    if picked.is_empty() && app.now.manual.effects.is_empty() {
        return;
    }
    widgets::card(ui, tr("Efectos", "Effects"), |ui| {
        if !ids.is_empty() {
            let can = |k: &Kind| match k.family() {
                Family::Level => picked.iter().any(|f| f.profile.level().is_some()),
                Family::Color => picked.iter().any(|f| f.profile.mixes_color()),
                Family::Position => picked.iter().any(|f| f.profile.has(Attr::Pan) || f.profile.has(Attr::Tilt)),
            };
            ui.horizontal_wrapped(|ui| {
                for k in Kind::ALL.into_iter().filter(can) {
                    let on = app.now.manual.effects.iter().any(|e| e.kind == k && ids.iter().any(|i| e.fixtures.contains(i)));
                    if ui.add(egui::Button::selectable(on, k.name()).frame_when_inactive(true)).clicked() {
                        app.motor.live(|l, _| {
                            if on {
                                l.manual.effects.iter_mut().filter(|e| e.kind == k).for_each(|e| e.fixtures.retain(|f| !ids.contains(f)));
                                l.manual.effects.retain(|e| !e.fixtures.is_empty());
                            } else {
                                l.manual.put_effect(Effect::new(k, ids.clone()));
                            }
                        });
                    }
                }
            });
        }
        for (n, e) in app.now.manual.effects.iter().enumerate() {
            // Los de otros focos no estorban, salvo que no haya ninguno elegido.
            if !ids.is_empty() && !e.fixtures.iter().any(|f| ids.contains(f)) {
                continue;
            }
            let mut new = e.clone();
            ui.separator();
            ui.push_id(("efecto", n), |ui| one_effect(ui, &mut new, show));
            if new != *e {
                app.motor.live(|l, _| {
                    // Puede haber cambiado desde que se pintó: solo si sigue siendo el mismo.
                    if let Some(old) = l.manual.effects.get_mut(n).filter(|o| *o == e) {
                        *old = new;
                    }
                });
            }
        }
    });
}

fn one_effect(ui: &mut Ui, e: &mut Effect, show: &Show) {
    let who = match e.fixtures.as_slice() {
        [one] => show.fixture(*one).map_or(String::new(), |f| f.name.clone()),
        many => t!("{} focos", "{} fixtures", many.len()),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(e.kind.name()).strong());
        ui.label(RichText::new(who).color(theme::MUTED));
        if e.kind == Kind::TwoColors {
            ui.color_edit_button_rgb(&mut e.color);
        }
    });
    widgets::bar(ui, tr("Tamaño", "Size"), &mut e.size, theme::ACCENT, 32.0);
    ui.horizontal(|ui| {
        ui.label(tr("Vuelta", "Cycle"));
        ui.spacing_mut().item_spacing.x = 4.0;
        for (beats, name) in [(0.25, "¼"), (0.5, "½"), (1.0, "1"), (2.0, "2"), (4.0, "4"), (8.0, "8"), (16.0, "16"), (32.0, "32")] {
            if widgets::toggle(ui, e.beats == beats, name, [34.0, 30.0], theme::BLUE).on_hover_text(tr("Golpes de tempo que dura", "How many beats it lasts")).clicked() {
                e.beats = beats;
            }
        }
    });
    if e.fixtures.len() > 1 && e.kind != Kind::Sparkle {
        ui.horizontal(|ui| {
            ui.label(tr("Reparto", "Spread"));
            ui.spacing_mut().item_spacing.x = 4.0;
            for (spread, name) in [(0.0, tr("A la vez", "Together")), (0.5, tr("Media", "Half")), (1.0, tr("Entera", "Full"))] {
                if widgets::toggle(ui, e.spread.abs() == spread, name, [66.0, 30.0], theme::BLUE).clicked() {
                    e.spread = if e.spread < 0.0 { -spread } else { spread };
                }
            }
            if e.spread != 0.0 && widgets::toggle(ui, e.spread < 0.0, tr("Al revés", "Reverse"), [66.0, 30.0], theme::BLUE).clicked() {
                e.spread = -e.spread;
            }
        });
    }
}

fn save(app: &mut App, ctx: &egui::Context, show: &Show) {
    let Some(mut d) = app.program.save.take() else { return };
    let mut go = false;
    let keep = modal::show(ctx, "guardar", tr("Guardar escena", "Save scene"), 480.0, |ui| {
        let r = ui.add(TextEdit::singleline(&mut d.name).hint_text(tr("Nombre", "Name")).desired_width(f32::INFINITY).font(FontId::proportional(18.0)));
        if d.name.is_empty() && ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        live::pick_color(ui, &mut d.color);
        ui.horizontal(|ui| {
            ui.label(tr("Entra en", "Fades in over"));
            widgets::number(ui, &mut d.fade, 0.0..=600.0, " s");
        });
        ui.radio_value(&mut d.add, false, tr("Todo lo que se ve ahora", "Everything you see now"));
        ui.add_enabled_ui(!app.now.manual.is_empty(), |ui| {
            ui.radio_value(&mut d.add, true, tr("Solo lo que he tocado, para sumarlo a otras escenas", "Only what I have touched, to add it to other scenes"));
        });
        ui.add_space(4.0);
        ui.checkbox(&mut d.desk, tr("Ponerla también en Directo", "Also add it to Live"));
        ui.add_space(8.0);
        let ok = !d.name.trim().is_empty();
        ui.horizontal(|ui| {
            let press = ui.add_enabled_ui(ok, |ui| widgets::main_button(ui, tr("Guardar", "Save"))).inner.clicked();
            go = ok && (press || enter);
            !ui.button(tr("Cancelar", "Cancel")).clicked()
        })
        .inner
    });
    if go {
        let look = if d.add { app.now.manual.clone() } else { app.motor.live(|l, s| l.merged(s)) };
        let id = show.next_id();
        let name = d.name.trim().to_owned();
        app.say(t!("«{name}» está en la biblioteca", "“{name}” is in the library"), false);
        app.motor.edit("guardar escena", |s| s.scenes.push(Scene { id, name, color: d.color, fade: d.fade, add: d.add, desk: d.desk, look }));
        app.motor.live(|l, s| l.settle(s, id));
    } else if keep {
        app.program.save = Some(d);
    }
}

fn name_group(app: &mut App, ctx: &egui::Context, show: &Show) {
    let Some((id, mut name)) = app.program.group.take() else { return };
    let mut done = false;
    let keep = modal::show(ctx, "grupo", if id.is_some() { tr("Grupo", "Group") } else { tr("Grupo nuevo", "New group") }, 420.0, |ui| {
        let r = ui.add(TextEdit::singleline(&mut name).hint_text(tr("Contras, frontales…", "Back, front…")).desired_width(f32::INFINITY).font(FontId::proportional(18.0)));
        if id.is_none() && ui.memory(|m| m.focused().is_none()) {
            r.request_focus();
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let mut keep = true;
        if let Some(id) = id {
            ui.horizontal(|ui| {
                if ui.add_enabled(!app.selection.is_empty(), egui::Button::new(tr("Que sean los elegidos ahora", "Use the current selection"))).clicked() {
                    let ids = app.selection.clone();
                    app.motor.edit("grupo", |s| s.groups.iter_mut().filter(|g| g.id == id).for_each(|g| g.fixtures.clone_from(&ids)));
                    keep = false;
                }
                if widgets::delete(ui, ("grupo", id), tr("Eliminar grupo", "Delete group")) {
                    app.motor.edit("eliminar grupo", |s| s.groups.retain(|g| g.id != id));
                    keep = false;
                }
            });
        }
        let ok = !name.trim().is_empty();
        ui.horizontal(|ui| {
            let press = ui.add_enabled_ui(ok, |ui| widgets::main_button(ui, tr("Guardar", "Save"))).inner.clicked();
            done = keep && ok && (press || enter);
            keep && !ui.button(tr("Cancelar", "Cancel")).clicked()
        })
        .inner
    });
    if done {
        let (name, fixtures, new) = (name.trim().to_owned(), app.selection.clone(), show.next_id());
        app.motor.edit("grupo", |s| match id {
            Some(id) => s.groups.iter_mut().filter(|g| g.id == id).for_each(|g| g.name.clone_from(&name)),
            None => s.groups.push(Group { id: new, name: name.clone(), fixtures }),
        });
    } else if keep {
        app.program.group = Some((id, name));
    }
}
