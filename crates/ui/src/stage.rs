//! El plano: cada aparato en su sitio, con la luz que está dando.

use candela_nucleo::Id;
use candela_nucleo::idioma::tr;
use candela_nucleo::live::Seen;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

use crate::{App, theme, widgets};

#[derive(Default)]
pub struct Stage {
    /// Arrastrar mueve los aparatos, en vez de elegirlos.
    pub moving: bool,
    from: Option<Pos2>,
    held: bool,
}

/// La cuadrícula a la que se pegan, de 0 a 1.
const SNAP: f32 = 1.0 / 80.0;

pub fn glow(painter: &Painter, at: Pos2, radius: f32, s: &Seen) {
    let color = widgets::rgb(s.color);
    for (grow, strength) in [(3.0, 0.07), (2.2, 0.12), (1.6, 0.2)] {
        painter.circle_filled(at, radius * grow, color.gamma_multiply(strength * s.level));
    }
}

fn beam(painter: &Painter, at: Pos2, radius: f32, reach: f32, s: &Seen) {
    let Some([pan, tilt]) = s.aim else { return };
    // Visto desde arriba: hacia dónde cae el haz.
    let to = at + Vec2::new(pan * 2.2, tilt * 1.6) * reach;
    let color = widgets::rgb(s.color);
    let along = to - at;
    if along.length() > 1.0 {
        let side = along.normalized().rot90();
        let points = vec![at + side * radius * 0.4, to + side * radius * 1.5, to - side * radius * 1.5, at - side * radius * 0.4];
        painter.add(Shape::convex_polygon(points, color.gamma_multiply(0.16 * s.level), Stroke::NONE));
    }
    painter.circle_filled(to, radius * 1.5, color.gamma_multiply(0.32 * s.level));
    painter.circle_filled(to, radius * 0.9, color.gamma_multiply(0.35 * s.level));
}

/// `hands`: se pueden elegir y mover. En el directo, solo se mira.
pub fn show(app: &mut App, ui: &mut Ui, size: Vec2, hands: bool) {
    let (rect, r) = ui.allocate_exact_size(size, if hands { Sense::click_and_drag() } else { Sense::hover() });
    let painter = ui.painter_at(rect);
    painter.rect(rect, 8.0, Color32::from_rgb(6, 9, 14), Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
    let area = Rect::from_min_max(rect.min + Vec2::splat(30.0), rect.max - Vec2::new(30.0, 52.0));
    let show = app.view.show.clone();
    let radius = (area.width().min(area.height() * 1.8) / 48.0).clamp(9.0, 24.0);
    let place = |p: [f32; 2]| area.min + Vec2::new(p[0], p[1]) * area.size();
    let grid = Color32::from_rgb(14, 20, 30);
    for i in 0..=16 {
        painter.vline(egui::lerp(area.x_range(), i as f32 / 16.0), area.y_range(), Stroke::new(1.0, grid));
    }
    for i in 0..=8 {
        painter.hline(area.x_range(), egui::lerp(area.y_range(), i as f32 / 8.0), Stroke::new(1.0, grid));
    }
    painter.text(Pos2::new(rect.center().x, rect.bottom() - 13.0), Align2::CENTER_CENTER, tr("PÚBLICO", "AUDIENCE"), FontId::proportional(11.0), theme::MUTED.gamma_multiply(0.7));

    let seen: Vec<Seen> = show.fixtures.iter().map(|f| app.view.seen(f.id)).collect();
    for (f, s) in show.fixtures.iter().zip(&seen).filter(|(_, s)| s.level > 0.0) {
        beam(&painter, place(f.pos), radius, area.height() * 0.45, s);
        glow(&painter, place(f.pos), radius, s);
    }
    let hit = |p: Pos2| show.fixtures.iter().rev().find(|f| place(f.pos).distance(p) <= radius * 1.4).map(|f| f.id);
    let under = r.hover_pos().filter(|_| hands).and_then(hit);
    for (f, s) in show.fixtures.iter().zip(&seen) {
        let at = place(f.pos);
        let on = widgets::rgb(s.color.map(|c| c * s.level));
        let body = Color32::from_rgb(on.r().max(24), on.g().max(32), on.b().max(44));
        let nth = app.selection.iter().position(|i| *i == f.id).filter(|_| hands);
        let edge = match nth {
            Some(_) => Stroke::new(3.0, theme::ACCENT),
            None if under == Some(f.id) => Stroke::new(2.0, theme::TEXT),
            None => Stroke::new(1.5, theme::LINE.gamma_multiply(1.4)),
        };
        if s.aim.is_some() {
            painter.circle(at, radius, body, edge);
        } else {
            painter.rect(Rect::from_center_size(at, Vec2::splat(radius * 1.8)), radius * 0.35, body, edge, StrokeKind::Middle);
        }
        // El número que lleva en la selección: es el orden de los efectos.
        if let Some(n) = nth {
            let ink = if on.r() as u32 + on.g() as u32 + on.b() as u32 > 330 { Color32::BLACK } else { Color32::WHITE };
            painter.text(at, Align2::CENTER_CENTER, n + 1, FontId::proportional(radius * 0.95), ink);
        }
        if radius > 11.0 || nth.is_some() || under == Some(f.id) {
            painter.text(at + Vec2::new(0.0, radius + 9.0), Align2::CENTER_CENTER, &f.name, FontId::proportional(11.0), if nth.is_some() { theme::TEXT } else { theme::MUTED });
        }
    }

    if !hands {
        return;
    }
    let stage = &mut app.program.stage;
    if r.drag_started() {
        let start = ui.input(|i| i.pointer.press_origin()).unwrap_or_default();
        let on = hit(start);
        stage.held = stage.moving && on.is_some();
        stage.from = (!stage.held).then_some(start);
        if let Some(id) = on.filter(|id| stage.held && !app.selection.contains(id)) {
            app.selection = vec![id];
        }
    }
    if r.dragged() && stage.held {
        let d = r.drag_delta() / area.size();
        let ids = &app.selection;
        app.motor.edit("mover", |s| {
            for f in s.fixtures.iter_mut().filter(|f| ids.contains(&f.id)) {
                f.pos = [(f.pos[0] + d.x).clamp(0.0, 1.0), (f.pos[1] + d.y).clamp(0.0, 1.0)];
            }
        });
    }
    if let (Some(from), Some(to)) = (stage.from, r.interact_pointer_pos()) {
        let box_ = Rect::from_two_pos(from, to);
        if r.dragged() {
            painter.rect(box_, 2.0, theme::ACCENT.gamma_multiply(0.12), Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
        }
        if r.drag_stopped() {
            let mut inside: Vec<_> = show.fixtures.iter().filter(|f| box_.contains(place(f.pos))).collect();
            // De izquierda a derecha, que es como se espera que corra un efecto.
            inside.sort_by(|a, b| a.pos[0].total_cmp(&b.pos[0]).then(a.pos[1].total_cmp(&b.pos[1])));
            let new: Vec<Id> = inside.iter().map(|f| f.id).filter(|id| !app.selection.contains(id)).collect();
            app.selection.extend(new);
        }
    }
    if r.drag_stopped() {
        if stage.held {
            let ids = &app.selection;
            let snap = |v: f32| (v / SNAP).round() * SNAP;
            app.motor.edit("mover", |s| s.fixtures.iter_mut().filter(|f| ids.contains(&f.id)).for_each(|f| f.pos = f.pos.map(snap)));
        }
        (stage.from, stage.held) = (None, false);
    }
    if r.clicked() {
        match under {
            Some(id) => match app.selection.iter().position(|i| *i == id) {
                Some(n) => drop(app.selection.remove(n)),
                None => app.selection.push(id),
            },
            None => app.selection.clear(),
        }
    }
    if under.is_some() {
        ui.ctx().set_cursor_icon(if app.program.stage.moving { CursorIcon::Grab } else { CursorIcon::PointingHand });
    }
}
