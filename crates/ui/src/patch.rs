//! El patch: qué aparatos hay y en qué canales. Y los aparatos que no vienen de serie.

use std::path::Path;
use std::sync::Arc;

use candela_nucleo::idioma::tr;
use candela_nucleo::profile::shown;
use candela_nucleo::{Attr, Channel, Fixture, Id, Profile, Show, library, ofl, profile, qxf, t};
use eframe::egui::{self, Align2, Color32, DragValue, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2};

use crate::{App, Wanted, empty, modal, theme, widgets};

pub struct Editor {
    universe: u16,
    pub adding: bool,
    /// None: hay que volver a leer los propios.
    catalog: Option<Arc<Catalog>>,
    /// None: todas las marcas.
    maker: Option<String>,
    query: String,
    /// Los modos del modelo elegido.
    modes: Vec<Profile>,
    chosen: Option<Profile>,
    name: String,
    count: u16,
    address: (u16, u16),
    pub writing: Option<Profile>,
}

/// Todos los modelos que se pueden añadir: los propios, los genéricos y los de serie.
struct Catalog {
    makers: Vec<String>,
    models: Vec<Entry>,
}

struct Entry {
    maker: String,
    model: String,
    /// En minúsculas, para buscar.
    key: String,
    from: From,
}

enum From {
    Own(Vec<Profile>),
    Generic(Profile),
    Library(usize),
}

/// Los importados y los escritos a mano, juntos.
const OWN: &str = "Propios";

impl Catalog {
    fn new(own: Vec<Profile>) -> Catalog {
        let mut models: Vec<Entry> = Vec::new();
        let entry = |maker: &str, model: &str, from| Entry { maker: maker.into(), model: model.into(), key: format!("{maker} {model} {} {}", shown(maker), shown(model)).to_lowercase(), from };
        for p in own {
            match models.last_mut() {
                Some(Entry { from: From::Own(modes), .. }) if modes[0].maker == p.maker && modes[0].model == p.model => modes.push(p),
                _ => models.push(entry(&p.maker.clone(), &p.model.clone(), From::Own(vec![p]))),
            }
        }
        let has_own = !models.is_empty();
        models.extend(profile::generic().into_iter().map(|p| entry(&p.maker.clone(), &p.model.clone(), From::Generic(p))));
        let l = library::get();
        models.extend(l.models.iter().enumerate().map(|(i, m)| entry(&m.maker, &m.model, From::Library(i))));
        let mut makers: Vec<String> = l.models.iter().map(|m| m.maker.clone()).collect();
        makers.sort_by_key(|m| m.to_lowercase());
        makers.dedup();
        makers.insert(0, "Genérico".into());
        if has_own {
            makers.insert(0, OWN.into());
        }
        Catalog { makers, models }
    }

    fn find(&self, maker: Option<&str>, query: &str) -> Vec<&Entry> {
        let query = query.to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let of = |e: &Entry| maker.is_none_or(|m| if m == OWN { matches!(e.from, From::Own(_)) } else { e.maker == m });
        self.models.iter().filter(|e| of(e) && words.iter().all(|w| e.key.contains(w))).collect()
    }
}

impl Entry {
    fn modes(&self) -> Vec<Profile> {
        match &self.from {
            From::Own(modes) => modes.clone(),
            From::Generic(p) => vec![p.clone()],
            From::Library(i) => library::get().modes(&library::get().models[*i]),
        }
    }
}

impl Editor {
    /// Para las capturas.
    #[cfg(debug_assertions)]
    pub fn demo(&mut self, show: &Show) {
        if !std::mem::replace(&mut self.adding, true) {
            self.maker = Some("Elation".into());
            self.modes = library::get().models.iter().find(|m| m.model == "KL Fresnel 6 FC").map(|m| library::get().modes(m)).unwrap_or_default();
            self.choose(show, self.modes[2].clone());
        }
    }

    fn choose(&mut self, show: &Show, p: Profile) {
        self.name = shown(&p.model).into_owned();
        self.address = show.free(self.address.0, p.channels.len() as u16);
        self.chosen = Some(p);
    }
}

impl Default for Editor {
    fn default() -> Editor {
        Editor { universe: 1, adding: false, catalog: None, maker: None, query: String::new(), modes: vec![], chosen: None, name: String::new(), count: 1, address: (1, 1), writing: None }
    }
}

const SIDE: f32 = 660.0;

/// Un color para cada uno, distinto del de al lado.
fn paint_of(n: usize) -> Color32 {
    let h = (n as f32 * 0.618_034).fract();
    egui::ecolor::Hsva::new(h, 0.72, 0.24, 1.0).into()
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let show = app.view.show.clone();
    let full = ui.available_rect_before_wrap();
    let side = SIDE.min(full.width() * 0.55);
    let mut left = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(full.min, Pos2::new(full.right() - side - 12.0, full.bottom()))));
    list(app, &mut left, &show);
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_max(Pos2::new(full.right() - side, full.top()), full.max)));
    ScrollArea::vertical().id_salt("patch-derecha").auto_shrink(false).show(&mut right, |ui| {
        map(app, ui, &show);
        if let Some(f) = app.selection.last().and_then(|id| show.fixture(*id)) {
            details(app, ui, &show, f);
        }
    });
    if app.patch.writing.is_some() {
        write(app, ui.ctx());
    } else if app.patch.adding {
        add(app, ui.ctx(), &show);
    }
}

fn open_adding(app: &mut App, show: &Show, at: Option<u16>) {
    let u = app.patch.universe;
    app.patch.address = at.map_or_else(|| show.free(u, 1), |a| (u, a));
    app.patch.adding = true;
}

fn list(app: &mut App, ui: &mut Ui, show: &Show) {
    ui.horizontal(|ui| {
        if widgets::main_button(ui, tr("Añadir equipo…", "Add fixture…")).clicked() {
            open_adding(app, show, None);
        }
        ui.label(RichText::new(match show.fixtures.len() {
            1 => tr("1 equipo", "1 fixture").to_owned(),
            n => t!("{n} equipos", "{n} fixtures"),
        }).color(theme::MUTED));
    });
    if show.fixtures.is_empty() {
        empty(ui, tr("Todavía no hay ninguno", "None yet"), tr("Añade los focos con la dirección que tienen puesta en su menú.", "Add the fixtures with the address set in their menu."));
        return;
    }
    ScrollArea::vertical().id_salt("aparatos").auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let mut order: Vec<(usize, &Fixture)> = show.fixtures.iter().enumerate().collect();
        order.sort_by_key(|(_, f)| (f.universe, f.address));
        for (n, f) in order {
            let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 6.0, 46.0), Sense::click());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let on = app.selection.contains(&f.id);
            let clash = show.clash(f);
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 6.0, if on { theme::BLUE.gamma_multiply(0.7) } else if r.hovered() { theme::KEY } else { theme::CARD });
            painter.rect_filled(Rect::from_min_size(rect.min + Vec2::new(8.0, 9.0), Vec2::new(5.0, 28.0)), 2.5, paint_of(n));
            let numbers = rect.right() - 12.0;
            let names = painter.with_clip_rect(rect.intersect(Rect::everything_left_of(numbers - 96.0)));
            names.text(rect.min + Vec2::new(24.0, 15.0), Align2::LEFT_CENTER, &f.name, FontId::proportional(15.0), theme::TEXT);
            names.text(rect.min + Vec2::new(24.0, 33.0), Align2::LEFT_CENTER, clash.clone().unwrap_or_else(|| f.profile.name()), FontId::proportional(12.0), if clash.is_some() { theme::ERROR } else { theme::MUTED });
            let color = if clash.is_some() { theme::ERROR } else { theme::TEXT };
            painter.text(Pos2::new(numbers, rect.top() + 15.0), Align2::RIGHT_CENTER, format!("{}.{:03}", f.universe, f.address), FontId::monospace(15.0), color);
            painter.text(Pos2::new(numbers, rect.top() + 33.0), Align2::RIGHT_CENTER, t!("hasta {}", "to {}", f.last()), FontId::proportional(12.0), theme::MUTED);
            if r.clicked() {
                app.patch.universe = f.universe;
                if ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                    if on { app.selection.retain(|i| *i != f.id) } else { app.selection.push(f.id) }
                } else {
                    app.selection = vec![f.id];
                }
            }
        }
    });
}

/// Los universos que se usan, y uno más.
pub fn universes(ui: &mut Ui, show: &Show, current: &mut u16) {
    let mut all: Vec<u16> = show.fixtures.iter().map(|f| f.universe).chain(show.outputs.iter().map(|o| o.universe)).chain([1, *current]).collect();
    all.sort();
    all.dedup();
    ui.horizontal_wrapped(|ui| {
        for u in &all {
            if ui.add(egui::Button::selectable(current == u, t!("Universo {u}", "Universe {u}")).frame_when_inactive(true)).clicked() {
                *current = *u;
            }
        }
        if ui.button("+").on_hover_text(tr("Otro universo", "Another universe")).clicked() {
            *current = all.last().copied().unwrap_or(0).saturating_add(1);
        }
    });
}

fn map(app: &mut App, ui: &mut Ui, show: &Show) {
    universes(ui, show, &mut app.patch.universe);
    let u = app.patch.universe;
    let mut owner: Vec<Vec<usize>> = vec![vec![]; 512];
    for (n, f) in show.fixtures.iter().enumerate().filter(|(_, f)| f.universe == u) {
        (f.address..=f.last().min(512)).for_each(|c| owner[c as usize - 1].push(n));
    }
    const COLUMNS: usize = 32;
    let cell = ((ui.available_width() - 6.0) / COLUMNS as f32).floor();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(cell * COLUMNS as f32, cell * 1.15 * 16.0), Sense::click());
    let high = cell * 1.15;
    let painter = ui.painter_at(rect);
    let at = r.hover_pos().map(|p| (((p.x - rect.left()) / cell) as usize).min(COLUMNS - 1) + ((p.y - rect.top()) / high) as usize * COLUMNS).filter(|c| *c < 512);
    for (c, who) in owner.iter().enumerate() {
        let one = Rect::from_min_size(rect.min + Vec2::new((c % COLUMNS) as f32 * cell, (c / COLUMNS) as f32 * high), Vec2::new(cell, high)).shrink(1.0);
        let color = match who.as_slice() {
            [] => theme::CARD,
            [n] => paint_of(*n),
            _ => theme::RED,
        };
        painter.rect_filled(one, 2.0, color);
        if who.iter().any(|n| app.selection.contains(&show.fixtures[*n].id)) {
            painter.rect_stroke(one, 2.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
        } else if at == Some(c) {
            painter.rect_stroke(one, 2.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
        }
        let first = who.first().is_some_and(|n| show.fixtures[*n].address as usize == c + 1);
        if first || c % 8 == 0 {
            painter.text(one.center(), Align2::CENTER_CENTER, c + 1, FontId::proportional((cell * 0.42).min(11.0)), if who.is_empty() { theme::MUTED.gamma_multiply(0.6) } else { Color32::WHITE });
        }
    }
    let Some(c) = at else { return };
    if r.clicked() {
        match owner[c].first() {
            Some(n) => app.selection = vec![show.fixtures[*n].id],
            None => open_adding(app, show, Some(c as u16 + 1)),
        }
    }
    let text = match owner[c].as_slice() {
        [] => t!("Canal {}, libre", "Channel {}, free", c + 1),
        some => some.iter().map(|n| &show.fixtures[*n]).map(|f| t!("Canal {}: {} — {}", "Channel {}: {} — {}", c + 1, f.name, shown(&f.profile.channels[c + 1 - f.address as usize].name))).collect::<Vec<_>>().join("\n"),
    };
    r.on_hover_text_at_pointer(text);
}

fn details(app: &mut App, ui: &mut Ui, show: &Show, old: &Fixture) {
    let mut f = old.clone();
    let many = app.selection.len();
    ui.add_space(4.0);
    widgets::card(ui, "", |ui| {
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut f.name).desired_width(240.0).font(FontId::proportional(17.0)));
            let on = app.now.identify == Some(f.id);
            if widgets::toggle(ui, on, tr("Encender para probar", "Light up to test"), [180.0, 34.0], theme::WARN.gamma_multiply(0.7)).on_hover_text(tr("Solo este, a tope, para saber cuál es", "Only this one, at full, to find out which it is")).clicked() {
                let id = f.id;
                app.motor.live(|l, _| l.identify = (!on).then_some(id));
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Universo", "Universe"));
            ui.add(DragValue::new(&mut f.universe).range(1..=u16::MAX).speed(0.05));
            ui.label(tr("Dirección", "Address"));
            ui.add(DragValue::new(&mut f.address).range(1..=(513 - f.profile.channels.len().min(512)) as u16).speed(0.2));
            if f.profile.has(Attr::Pan) || f.profile.has(Attr::Tilt) {
                ui.checkbox(&mut f.invert_pan, tr("Girar al revés", "Invert pan"));
                ui.checkbox(&mut f.invert_tilt, tr("Inclinar al revés", "Invert tilt"));
            }
        });
        if let Some(c) = show.clash(old) {
            ui.label(RichText::new(c).color(theme::ERROR));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} · {}", f.profile.name(), f.profile.size())).color(theme::MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = if many > 1 { t!("Eliminar los {many}", "Delete all {many}") } else { tr("Eliminar", "Delete").into() };
                if widgets::delete(ui, "aparato", &text) {
                    let ids = std::mem::take(&mut app.selection);
                    app.motor.edit("eliminar aparatos", |s| ids.iter().for_each(|id| s.remove_fixture(*id)));
                    app.motor.live(|l, _| ids.iter().for_each(|id| l.manual.remove_fixture(*id)));
                }
            });
        });
    });
    if f != *old {
        app.motor.edit("aparato", |s| {
            if let Some(o) = s.fixtures.iter_mut().find(|o| o.id == f.id) {
                *o = f;
            }
        });
    }
}

/// Una fila de una lista, de lado a lado.
fn pick(ui: &mut Ui, on: bool, text: &str, right: &str) -> bool {
    let size = Vec2::new(ui.available_width(), ROW);
    ui.add(egui::Button::selectable(on, text).right_text(RichText::new(right).color(theme::MUTED)).truncate().min_size(size)).clicked()
}

const ROW: f32 = 32.0;

fn add(app: &mut App, ctx: &egui::Context, show: &Show) {
    let store = &app.keeper.store;
    let catalog = app.patch.catalog.get_or_insert_with(|| Arc::new(Catalog::new(store.profiles()))).clone();
    let mut place = None;
    let height = (ctx.content_rect().height() - 120.0).clamp(400.0, 620.0);
    let keep = modal::show(ctx, "anadir", tr("Añadir equipo", "Add fixture"), 1000.0, |ui| {
        let mut keep = true;
        let (all, _) = ui.allocate_exact_size(Vec2::new(1000.0, height), Sense::hover());
        let mut zone = |x: f32, y: f32, width: f32| {
            let rect = Rect::from_min_max(all.min + Vec2::new(x, y), Pos2::new(all.left() + x + width, all.bottom()));
            let mut child = ui.new_child(egui::UiBuilder::new().id_salt(x as u32 + y as u32).max_rect(rect));
            child.shrink_clip_rect(rect.expand(3.0));
            child
        };
        let p = &mut app.patch;
        let r = zone(0.0, 0.0, 610.0).add(TextEdit::singleline(&mut p.query).hint_text(tr("Buscar marca o modelo", "Search brand or model")).desired_width(600.0));
        if r.changed() {
            p.maker = None;
        }
        let ui = &mut zone(0.0, 42.0, 195.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        ScrollArea::vertical().id_salt("marcas").auto_shrink(false).show_rows(ui, ROW, catalog.makers.len() + 1, |ui, rows| {
            for i in rows {
                let maker = i.checked_sub(1).map(|i| &catalog.makers[i]);
                if pick(ui, p.maker.as_ref() == maker, &maker.map_or(tr("Todas las marcas", "All brands").into(), |m| shown(m)), "") {
                    p.maker = maker.cloned();
                    p.query.clear();
                }
            }
        });
        let ui = &mut zone(205.0, 42.0, 405.0);
        ui.spacing_mut().item_spacing.y = 3.0;
        let found = catalog.find(p.maker.as_deref(), &p.query);
        if found.is_empty() {
            ui.label(RichText::new(tr("No hay ninguno que se llame así. Prueba solo con parte del modelo.", "Nothing with that name. Try just part of the model.")).color(theme::MUTED));
        }
        ScrollArea::vertical().id_salt(("modelos", &p.maker, &p.query)).auto_shrink(false).show_rows(ui, ROW, found.len(), |ui, rows| {
            for e in &found[rows] {
                let on = p.chosen.as_ref().is_some_and(|c| c.maker == e.maker && c.model == e.model);
                let own = if matches!(e.from, From::Own(_)) { tr("propio", "own") } else { "" };
                let name = if p.maker.as_deref().is_some_and(|m| m != OWN) || e.maker.is_empty() { shown(&e.model).into_owned() } else { format!("{} · {}", shown(&e.maker), shown(&e.model)) };
                if pick(ui, on, &name, own) {
                    p.modes = e.modes();
                    if let Some(first) = p.modes.first().cloned() {
                        p.choose(show, first);
                    }
                }
            }
        });
        let ui = &mut zone(630.0, 0.0, 370.0);
        ScrollArea::vertical().id_salt("elegido").auto_shrink(false).show(ui, |ui| {
            match app.patch.chosen.clone() {
                None => {
                    ui.label(RichText::new(tr("Elige la marca y el modelo, o búscalo arriba.", "Choose the brand and model, or search above.")).color(theme::MUTED));
                }
                Some(c) => place = chosen(app, ui, show, &c),
            }
            keep &= place.is_none();
            ui.add_space(10.0);
            ui.label(RichText::new(tr("¿No está?", "Not there?")).color(theme::MUTED));
            ui.horizontal(|ui| {
                if ui.button(tr("Importar…", "Import…")).on_hover_text(tr("Un fichero de la Open Fixture Library (.json) o de QLC+ (.qxf)", "A file from Open Fixture Library (.json) or QLC+ (.qxf)")).clicked() {
                    app.choose(Wanted::Profile, ui.ctx());
                }
                if ui.button(tr("Escribirlo a mano…", "Enter it by hand…")).clicked() {
                    app.patch.writing = Some(Profile { mode: "1".into(), channels: vec![Channel::named(Attr::Dimmer.name(), Attr::Dimmer, 0)], ..Default::default() });
                }
            });
            ui.add_space(10.0);
            keep &= !ui.button(tr("Cerrar", "Close")).clicked();
        });
        keep
    });
    if let Some((profile, name, count, (u, a))) = place {
        app.selection = app.motor.edit("añadir aparatos", |s| s.add(profile, &name, count, u, a));
        (app.patch.universe, app.patch.count) = (u, 1);
    }
    // Con otra ventana encima, el Escape es para ella.
    app.patch.adding = keep;
}

type Place = (Arc<Profile>, String, usize, (u16, u16));

/// El modelo elegido: su modo, cuántos y dónde. Devuelve lo que hay que añadir.
fn chosen(app: &mut App, ui: &mut Ui, show: &Show, c: &Profile) -> Option<Place> {
    let mut place = None;
    let p = &mut app.patch;
    ui.label(RichText::new([shown(&c.maker), shown(&c.model)].join(" ").trim()).size(17.0).strong());
    if p.modes.len() > 1 {
        let mut other = None;
        let label = |m: &Profile| format!("{} · {}", shown(&m.mode), m.size());
        ui.label(RichText::new(tr("Modo: el que tenga puesto el foco en su menú", "Mode: the one set in the fixture's menu")).color(theme::MUTED));
        egui::ComboBox::from_id_salt("modo").width(ui.available_width() - 8.0).height(400.0).selected_text(label(c)).show_ui(ui, |ui| {
            for m in &p.modes {
                if ui.selectable_label(m == c, label(m)).clicked() {
                    other = Some(m.clone());
                }
            }
        });
        if let Some(m) = other {
            p.address = show.free(p.address.0, m.channels.len() as u16);
            p.chosen = Some(m);
        }
    }
    egui::CollapsingHeader::new(t!("Ver sus {}", "See its {}", c.size())).id_salt("sus-canales").show(ui, |ui| {
        ScrollArea::vertical().id_salt("canales-del-modo").max_height(150.0).show(ui, |ui| {
            for (i, ch) in c.channels.iter().enumerate() {
                ui.label(RichText::new(format!("{}  {}", i + 1, ch.name)).size(13.0));
            }
        });
    });
    egui::Grid::new("datos").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
        ui.label(tr("Nombre", "Name"));
        ui.add(TextEdit::singleline(&mut p.name).desired_width(240.0));
        ui.end_row();
        ui.label(tr("Cuántos", "How many"));
        ui.add(DragValue::new(&mut p.count).range(1..=200).speed(0.1));
        ui.end_row();
        ui.label(tr("Universo", "Universe"));
        if ui.add(DragValue::new(&mut p.address.0).range(1..=u16::MAX).speed(0.05)).changed() {
            p.address = show.free(p.address.0, c.channels.len() as u16);
        }
        ui.end_row();
        ui.label(tr("Dirección", "Address"));
        ui.add(DragValue::new(&mut p.address.1).range(1..=(513 - c.channels.len().min(512)) as u16).speed(0.2));
        ui.end_row();
    });
    let mut after = show.clone();
    let ids = after.add(Arc::new(c.clone()), p.name.trim(), p.count as usize, p.address.0, p.address.1);
    let clash = ids.iter().filter_map(|id| after.fixture(*id)).find_map(|f| after.clash(f));
    if let Some(c) = &clash {
        ui.label(RichText::new(c).color(theme::ERROR));
    } else if let Some(last) = ids.last().and_then(|id| after.fixture(*id)) {
        ui.label(RichText::new(t!("Ocupan hasta el canal {}.{}", "They take up to channel {}.{}", last.universe, last.last())).color(theme::MUTED));
    }
    ui.add_space(6.0);
    let ok = clash.is_none() && !p.name.trim().is_empty();
    if ui.add_enabled_ui(ok, |ui| widgets::main_button(ui, tr("Añadir", "Add"))).inner.clicked() {
        place = Some((Arc::new(c.clone()), p.name.trim().to_owned(), p.count as usize, p.address));
    }
    let own = p.catalog.as_ref().is_some_and(|all| all.models.iter().any(|e| matches!(&e.from, From::Own(modes) if modes.contains(c))));
    ui.horizontal(|ui| {
        let (text, why) = if own { (tr("Editar…", "Edit…"), tr("Canal a canal", "Channel by channel")) } else { (tr("Copiar y cambiar…", "Copy and change…"), tr("Si no coincide con el manual: se guarda en los propios", "If it does not match the manual: it is saved as your own")) };
        if ui.button(text).on_hover_text(why).clicked() {
            app.patch.writing = Some(readable(c.clone()));
        }
        if own && widgets::delete(ui, "perfil", tr("Quitar de los propios", "Remove from own")) {
            let r = app.keeper.store.delete_profile(c);
            app.told(tr("No se ha quitado", "Not removed"), r);
            (app.patch.chosen, app.patch.catalog, app.patch.modes) = (None, None, vec![]);
        }
    });
    place
}

/// Para editarlo: con los nombres como se ven. Los de los tramos no se editan, y por ellos se sabe qué cierra la luz.
pub fn readable(mut p: Profile) -> Profile {
    for name in [&mut p.maker, &mut p.model, &mut p.mode].into_iter().chain(p.channels.iter_mut().map(|c| &mut c.name)) {
        *name = shown(name).into_owned();
    }
    p
}

/// Un aparato propio, canal a canal.
fn write(app: &mut App, ctx: &egui::Context) {
    let Some(mut p) = app.patch.writing.take() else { return };
    let mut done = false;
    let keep = modal::show(ctx, "escribir", tr("Equipo propio", "Own fixture"), 780.0, |ui| {
        ui.horizontal(|ui| {
            for (value, hint) in [(&mut p.maker, tr("Marca", "Brand")), (&mut p.model, tr("Modelo", "Model")), (&mut p.mode, tr("Modo", "Mode"))] {
                ui.add(TextEdit::singleline(value).hint_text(hint).desired_width(230.0));
            }
        });
        ui.label(RichText::new(tr("Los canales, en el orden de su manual. «Fino» es la segunda mitad de uno de 16 bits.", "The channels, in the order of its manual. “Fine” is the second half of a 16-bit one.")).color(theme::MUTED));
        let mut remove = None;
        ScrollArea::vertical().id_salt("canales-propios").auto_shrink([false, true]).max_height(400.0).show(ui, |ui| {
            for i in 0..p.channels.len() {
                let coarse = |attr: Attr| p.channels[..i].iter().rposition(|c| c.attr == attr && c.fine_of.is_none()).map(|c| c as u16);
                let could = coarse(p.channels[i].attr);
                let c = &mut p.channels[i];
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized([28.0, 30.0], egui::Label::new(RichText::new((i + 1).to_string()).color(theme::MUTED)));
                        let before = c.attr;
                        egui::ComboBox::from_id_salt("funcion").width(190.0).height(420.0).selected_text(c.attr.name()).show_ui(ui, |ui| {
                            Attr::ALL.iter().for_each(|a| drop(ui.selectable_value(&mut c.attr, *a, a.name())));
                        });
                        if before != c.attr {
                            *c = Channel::named(c.attr.name(), c.attr, Channel::new(c.attr).default);
                        }
                        ui.add(TextEdit::singleline(&mut c.name).desired_width(200.0));
                        let mut fine = c.fine_of.is_some();
                        if could.is_some() || fine {
                            ui.checkbox(&mut fine, tr("Fino", "Fine"));
                        }
                        c.fine_of = could.filter(|_| fine);
                        if !fine && !c.attr.is_color() && c.attr != Attr::Dimmer {
                            ui.label(tr("En reposo", "At rest"));
                            ui.add(DragValue::new(&mut c.default));
                        }
                        if ui.add(egui::Button::new(RichText::new("×").color(theme::MUTED)).frame(false)).clicked() {
                            remove = Some(i);
                        }
                    });
                });
            }
        });
        if let Some(i) = remove {
            p.channels.remove(i);
            // Los finos apuntan a otro canal por su número.
            for c in &mut p.channels {
                c.fine_of = c.fine_of.filter(|f| *f as usize != i).map(|f| if f as usize > i { f - 1 } else { f });
            }
        }
        if ui.add_enabled(p.channels.len() < 512, egui::Button::new(tr("Añadir canal", "Add channel"))).clicked() {
            p.channels.push(Channel::named(Attr::Other.name(), Attr::Other, 0));
        }
        ui.separator();
        let problem = p.problem();
        ui.horizontal(|ui| {
            done = ui.add_enabled_ui(problem.is_none(), |ui| widgets::main_button(ui, tr("Guardar", "Save"))).inner.clicked();
            let cancel = ui.button(tr("Cancelar", "Cancel")).clicked();
            ui.label(RichText::new(problem.unwrap_or_default()).color(theme::WARN));
            !cancel
        })
        .inner
    });
    if done {
        let r = app.keeper.store.save_profile(&p);
        if app.told(tr("No se ha guardado el equipo", "Fixture not saved"), r).is_some() {
            app.patch.catalog = None;
            (app.patch.name, app.patch.modes, app.patch.chosen) = (p.model.clone(), vec![p.clone()], Some(p));
            return;
        }
    }
    app.patch.writing = keep.then_some(p);
}

pub fn import(app: &mut App, path: &Path) {
    let maker = path.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).filter(|n| n.contains('-')).unwrap_or_default();
    let r = std::fs::read_to_string(path).map_err(Into::into).and_then(|t| if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("qxf")) { Ok((qxf::read(&t)?, vec![])) } else { ofl::read(&t, &maker) });
    let Some((all, bad)) = app.told(tr("No se puede importar", "Cannot import"), r) else { return };
    for p in &all {
        let r = app.keeper.store.save_profile(p);
        if app.told(tr("No se ha guardado el equipo", "Fixture not saved"), r).is_none() {
            return;
        }
    }
    let first = &all[0];
    match bad.is_empty() {
        true => app.say(t!("{}: {} modos", "{}: {} modes", first.model, all.len()), false),
        false => app.say(t!("{}: {} modos. No se han podido leer: {}", "{}: {} modes. Could not be read: {}", first.model, all.len(), bad.join("; ")), true),
    }
    app.patch.query = first.model.clone();
    app.patch.maker = None;
    app.patch.modes = all.clone();
    app.patch.name = first.model.clone();
    app.patch.chosen = Some(first.clone());
    app.patch.catalog = None;
}

/// Quién usa ese canal, para otras páginas.
pub fn at(show: &Show, universe: u16, channel: u16) -> Option<(Id, String)> {
    let f = show.fixtures.iter().find(|f| f.universe == universe && (f.address..=f.last()).contains(&channel))?;
    Some((f.id, format!("{} — {}", f.name, shown(&f.profile.channels[(channel - f.address) as usize].name))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searching() {
        let mine = Profile { maker: "Elation".into(), model: "Mío".into(), mode: "1".into(), channels: vec![Channel::new(Attr::Dimmer)] };
        let other = Profile { mode: "2".into(), ..mine.clone() };
        let c = Catalog::new(vec![mine, other]);
        assert_eq!(c.makers[..2], ["Propios", "Genérico"]);
        let own = c.find(Some(OWN), "");
        assert_eq!((own.len(), own[0].modes().len()), (1, 2));
        let found = c.find(None, "fresnel ELATION 6");
        assert_eq!((found.len(), found[0].model.as_str(), found[0].modes().len()), (1, "KL Fresnel 6 FC", 6));
        assert!(c.find(Some("Robe"), "").iter().all(|e| e.maker == "Robe") && c.find(None, "zzz").is_empty());
    }
}
