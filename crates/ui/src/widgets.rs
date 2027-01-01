//! Los mandos de una mesa de luces: grandes, y que digan solos cuánto valen.

use candela_nucleo::idioma::tr;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Mesh, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

use crate::theme;

pub fn rgb([r, g, b]: [f32; 3]) -> Color32 {
    let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgb(c(r), c(g), c(b))
}

pub fn percent(v: f32) -> String {
    format!("{} %", (v * 100.0).round())
}

pub fn main_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(egui::Button::new(RichText::new(text).strong().color(Color32::WHITE)).fill(theme::BLUE).stroke(Stroke::new(1.0, theme::ACCENT)))
}

/// Uno encendido o apagado, de un tamaño fijo.
pub fn toggle(ui: &mut Ui, on: bool, text: &str, size: [f32; 2], fill: Color32) -> Response {
    let label = RichText::new(text).color(if on { Color32::WHITE } else { theme::TEXT });
    ui.add_sized(size, egui::Button::new(label).fill(if on { fill } else { theme::KEY }))
}

/// Pide dos pulsaciones: la primera solo cambia el texto.
pub fn delete(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, text: &str) -> bool {
    let id = egui::Id::unique(("borrar", id));
    let now = ui.input(|i| i.time);
    let sure = ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|t| now - t < 4.0);
    let label = if sure { RichText::new(tr("Sí, eliminar", "Yes, delete")).color(theme::ERROR) } else { RichText::new(text).color(theme::MUTED) };
    let clicked = ui.add(egui::Button::new(label).frame(sure)).clicked();
    if clicked {
        ui.data_mut(|d| {
            if sure {
                d.remove::<f64>(id);
            } else {
                d.insert_temp(id, now);
            }
        });
    }
    clicked && sure
}

pub fn card<R>(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(theme::CARD)
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(RichText::new(title).size(13.0).color(theme::MUTED));
            }
            content(ui)
        })
        .inner
}

/// Horizontal, con su nombre y su valor dentro. Va adonde se pulsa.
pub fn bar(ui: &mut Ui, name: &str, value: &mut f32, fill: Color32, height: f32) -> Response {
    bar_as(ui, name, value, fill, height, percent)
}

pub fn bar_as(ui: &mut Ui, name: &str, value: &mut f32, fill: Color32, height: f32, text: impl Fn(f32) -> String) -> Response {
    let (rect, mut r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click_and_drag());
    if let Some(p) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.clicked()) {
        let v = ((p.x - rect.left() - 4.0) / (rect.width() - 8.0)).clamp(0.0, 1.0);
        if v != *value {
            *value = v;
            r.mark_changed();
        }
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, theme::BG);
    let mut done = rect;
    done.set_width(4.0 + (rect.width() - 8.0) * *value);
    painter.rect_filled(done, 6.0, fill.gamma_multiply(0.55));
    painter.vline(done.right(), rect.y_range().shrink(3.0), Stroke::new(3.0, Color32::WHITE));
    painter.rect_stroke(rect, 6.0, Stroke::new(1.0, if r.hovered() || r.dragged() { theme::ACCENT } else { theme::LINE }), StrokeKind::Inside);
    let font = FontId::proportional(14.0);
    painter.text(rect.left_center() + Vec2::new(12.0, 0.0), Align2::LEFT_CENTER, name, font.clone(), theme::TEXT);
    painter.text(rect.right_center() - Vec2::new(12.0, 0.0), Align2::RIGHT_CENTER, text(*value), font, theme::TEXT);
    r.on_hover_cursor(CursorIcon::ResizeHorizontal)
}

/// Vertical, como los de una mesa. Se mueve desde donde está, sin saltar al dedo; dos clics, a
/// tope o a cero.
pub fn fader(ui: &mut Ui, size: Vec2, name: &str, value: &mut f32, color: Color32) -> Response {
    let (rect, mut r) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let track = Rect::from_min_max(Pos2::new(rect.center().x - 3.0, rect.top() + 36.0), Pos2::new(rect.center().x + 3.0, rect.bottom() - 40.0));
    let before = *value;
    if r.dragged() {
        // Con mayúsculas, fino.
        let fine = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
        *value = (*value - r.drag_delta().y / track.height() * fine).clamp(0.0, 1.0);
    }
    if r.double_clicked() {
        *value = if *value >= 0.999 { 0.0 } else { 1.0 };
    }
    if before != *value {
        r.mark_changed();
    }
    let hot = r.hovered() || r.dragged();
    let painter = ui.painter_at(rect);
    painter.rect(rect, 8.0, theme::CARD, Stroke::new(1.0, if hot { theme::ACCENT } else { theme::LINE }), StrokeKind::Inside);
    for i in 0..=10 {
        let y = egui::lerp(track.bottom()..=track.top(), i as f32 / 10.0);
        let w = if i % 5 == 0 { 15.0 } else { 10.0 };
        painter.hline(track.center().x - w..=track.center().x + w, y, Stroke::new(1.0, theme::LINE));
    }
    painter.rect_filled(track, 3.0, theme::BG);
    let y = egui::lerp(track.bottom()..=track.top(), *value);
    painter.rect_filled(Rect::from_min_max(Pos2::new(track.left(), y), track.max), 3.0, color);
    let cap = Rect::from_center_size(Pos2::new(track.center().x, y), Vec2::new((rect.width() - 24.0).min(46.0), 22.0));
    painter.rect(cap, 5.0, Color32::from_rgb(60, 80, 108), Stroke::new(1.0, if hot { theme::ACCENT } else { theme::MUTED }), StrokeKind::Inside);
    painter.hline(cap.x_range().shrink(5.0), y, Stroke::new(2.0, Color32::WHITE));
    painter.text(Pos2::new(rect.center().x, rect.top() + 16.0), Align2::CENTER_CENTER, percent(*value), FontId::proportional(15.0), theme::TEXT);
    let mut job = egui::text::LayoutJob::simple(name.into(), FontId::proportional(13.0), theme::TEXT, rect.width() - 8.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let text = ui.fonts_mut(|f| f.layout_job(job));
    painter.galley(Pos2::new(rect.center().x - text.size().x / 2.0, rect.bottom() - 26.0), text, theme::TEXT);
    r.on_hover_cursor(CursorIcon::ResizeVertical)
}

/// Dónde apuntan los que se mueven: de 0 a 1 en cada sentido.
pub fn pad(ui: &mut Ui, size: Vec2, value: &mut [f32; 2], all: &[[f32; 2]]) -> Response {
    let (rect, mut r) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let inner = rect.shrink(8.0);
    if r.double_clicked() {
        *value = [0.5; 2];
        r.mark_changed();
    } else if r.dragged() {
        let d = r.drag_delta() / inner.size() * if ui.input(|i| i.modifiers.shift) { 0.15 } else { 0.6 };
        *value = [(value[0] + d.x).clamp(0.0, 1.0), (value[1] - d.y).clamp(0.0, 1.0)];
        r.mark_changed();
    }
    let at = |v: [f32; 2]| Pos2::new(egui::lerp(inner.x_range(), v[0]), egui::lerp(inner.bottom()..=inner.top(), v[1]));
    let painter = ui.painter_at(rect);
    painter.rect(rect, 6.0, theme::BG, Stroke::new(1.0, if r.hovered() { theme::ACCENT } else { theme::LINE }), StrokeKind::Inside);
    for i in 1..4 {
        let line = Stroke::new(1.0, if i == 2 { theme::KEY } else { theme::CARD });
        painter.vline(egui::lerp(inner.x_range(), i as f32 / 4.0), inner.y_range(), line);
        painter.hline(inner.x_range(), egui::lerp(inner.y_range(), i as f32 / 4.0), line);
    }
    for v in all {
        painter.circle_filled(at(*v), 4.0, theme::ACCENT.gamma_multiply(0.7));
    }
    painter.circle(at(*value), 9.0, theme::ACCENT.gamma_multiply(0.3), Stroke::new(2.0, Color32::WHITE));
    r.on_hover_cursor(CursorIcon::Move)
}

fn hue(h: f32) -> [f32; 3] {
    [0.0, 2.0 / 3.0, 1.0 / 3.0].map(|o| (((h + o).rem_euclid(1.0) * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0))
}

fn tint(h: f32, s: f32) -> [f32; 3] {
    hue(h).map(|c| 1.0 - s * (1.0 - c))
}

/// De izquierda a derecha el tono; de arriba abajo, del color puro al blanco.
pub fn colors(ui: &mut Ui, height: f32, current: [f32; 3]) -> Option<[f32; 3]> {
    const N: u32 = 24;
    let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click_and_drag());
    let mut mesh = Mesh::default();
    for i in 0..=N {
        let h = i as f32 / N as f32;
        let x = egui::lerp(rect.x_range(), h);
        mesh.colored_vertex(Pos2::new(x, rect.top()), rgb(hue(h)));
        mesh.colored_vertex(Pos2::new(x, rect.bottom()), Color32::WHITE);
        if i < N {
            let a = i * 2;
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 2, a + 3);
        }
    }
    let painter = ui.painter_at(rect);
    painter.add(Shape::mesh(mesh));
    let hsva = egui::ecolor::Hsva::from_srgb(rgb(current).to_array()[..3].try_into().unwrap_or_default());
    let mark = Pos2::new(egui::lerp(rect.x_range(), hsva.h), egui::lerp(rect.bottom()..=rect.top(), saturation(current)));
    painter.circle(mark, 8.0, rgb(current), Stroke::new(2.5, Color32::BLACK));
    painter.circle_stroke(mark, 9.5, Stroke::new(1.5, Color32::WHITE));
    let p = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.clicked())?;
    let (h, s) = ((p.x - rect.left()) / rect.width(), (rect.bottom() - p.y) / rect.height());
    Some(tint(h.clamp(0.0, 0.9999), s.clamp(0.0, 1.0)))
}

fn saturation(c: [f32; 3]) -> f32 {
    let (low, high) = c.iter().fold((1.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    if high > 0.0 { 1.0 - low / high } else { 0.0 }
}

pub fn swatch(ui: &mut Ui, color: Color32, size: Vec2, selected: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    let edge = if selected { Stroke::new(2.5, Color32::WHITE) } else { Stroke::new(1.0, if r.hovered() { theme::ACCENT } else { theme::LINE }) };
    ui.painter().rect(rect, 5.0, color, edge, StrokeKind::Inside);
    r
}

pub fn number(ui: &mut Ui, value: &mut f32, range: std::ops::RangeInclusive<f32>, unit: &str) -> Response {
    ui.add(egui::DragValue::new(value).range(range).speed(0.1).max_decimals(1).suffix(unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_field() {
        assert_eq!((tint(0.0, 1.0), tint(0.3, 0.0)), ([1.0, 0.0, 0.0], [1.0; 3]));
        assert_eq!((saturation([1.0; 3]), saturation([1.0, 0.0, 0.5]), saturation([0.0; 3])), (0.0, 1.0, 0.0));
    }
}
