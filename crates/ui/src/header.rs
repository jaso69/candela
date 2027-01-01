//! La banda de arriba: las páginas y lo que hace falta tener siempre a mano.

use std::time::Duration;

use candela_nucleo::idioma::{english, tr};
use candela_nucleo::out::Status;
use candela_nucleo::t;
use eframe::egui::{self, Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Response, Role, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo};

use crate::{App, PAGES, Page, theme, widgets};

const HEIGHT: f32 = 56.0;
const INNER: f32 = 40.0;
const TOP: Color32 = Color32::from_rgb(27, 39, 57);

fn shade(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    for (at, color) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bottom), (rect.left_bottom(), bottom)] {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// El icono del programa, como en `empaquetado/candela.svg`.
fn logo(painter: &Painter, rect: Rect) {
    let scale = rect.width() / 240.0;
    let at = |x: f32, y: f32| rect.min + Vec2::new(x - 8.0, y - 8.0) * scale;
    painter.rect(rect, 48.0 * scale, theme::BG, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
    let beam = |a: (f32, f32), b: (f32, f32), c: (f32, f32), color: Color32| {
        painter.add(Shape::convex_polygon(vec![at(a.0, a.1), at(b.0, b.1), at(c.0, c.1)], color, Stroke::NONE));
    };
    beam((74.0, 70.0), (96.0, 206.0), (196.0, 206.0), theme::ACCENT.gamma_multiply(0.75));
    beam((182.0, 70.0), (60.0, 206.0), (160.0, 206.0), theme::WARN.gamma_multiply(0.75));
    painter.circle_filled(at(74.0, 66.0), 20.0 * scale, theme::ACCENT);
    painter.circle_filled(at(182.0, 66.0), 20.0 * scale, theme::WARN);
}

/// Dibujado en un cuadro de 20 por 20.
fn icon(painter: &Painter, page: Page, center: Pos2, ink: Color32) {
    let at = |x: f32, y: f32| center + Vec2::new(x - 10.0, y - 10.0);
    let stroke = Stroke::new(1.6, ink);
    let line = |points: &[(f32, f32)]| {
        painter.add(Shape::line(points.iter().map(|p| at(p.0, p.1)).collect(), stroke));
    };
    let shape = |points: &[(f32, f32)]| {
        painter.add(Shape::closed_line(points.iter().map(|p| at(p.0, p.1)).collect(), stroke));
    };
    let block = |x: f32, y: f32, x2: f32, y2: f32| {
        painter.rect_filled(Rect::from_min_max(at(x, y), at(x2, y2)), 1.0, ink);
    };
    match page {
        Page::Live => shape(&[(5.0, 3.0), (17.0, 10.0), (5.0, 17.0)]),
        Page::Program => {
            shape(&[(7.0, 2.5), (13.0, 2.5), (14.0, 8.0), (6.0, 8.0)]);
            line(&[(6.0, 10.5), (2.5, 17.5)]);
            line(&[(10.0, 10.5), (10.0, 17.5)]);
            line(&[(14.0, 10.5), (17.5, 17.5)]);
        }
        Page::Library => {
            for (x, y) in [(2.5, 2.5), (11.0, 2.5), (2.5, 11.0), (11.0, 11.0)] {
                block(x, y, x + 6.5, y + 6.5);
            }
        }
        Page::Patch => {
            for y in [3.0, 8.3, 13.6] {
                block(2.0, y, 5.5, y + 3.4);
                line(&[(8.0, y + 1.7), (18.0, y + 1.7)]);
            }
        }
        Page::Channels => {
            for (x, y) in [(2.5, 9.0), (6.5, 4.0), (10.5, 12.0), (14.5, 6.5)] {
                block(x, y, x + 2.8, 17.5);
            }
        }
        Page::Outputs => {
            line(&[(9.0, 3.0), (2.5, 3.0), (2.5, 17.0), (9.0, 17.0)]);
            line(&[(7.0, 10.0), (17.5, 10.0)]);
            line(&[(14.0, 6.5), (17.5, 10.0), (14.0, 13.5)]);
        }
        Page::Surface => {
            for (x, y) in [(4.0, 12.5), (10.0, 6.5), (16.0, 10.5)] {
                line(&[(x, 2.5), (x, 17.5)]);
                painter.circle_filled(at(x, y), 2.9, ink);
            }
        }
        Page::Shows => shape(&[(2.0, 4.0), (8.0, 4.0), (10.0, 6.5), (18.0, 6.5), (18.0, 16.5), (2.0, 16.5)]),
        Page::Help => {
            painter.circle_stroke(center, 7.8, stroke);
            painter.text(center, Align2::CENTER_CENTER, "?", FontId::proportional(13.0), ink);
        }
    }
}

fn tab(ui: &mut Ui, name: &str, page: Page, open: bool, light: Option<(Color32, String)>) -> Response {
    let text = ui.painter().layout_no_wrap(name.into(), FontId::proportional(13.0), Color32::PLACEHOLDER);
    let (rect, response) = ui.allocate_exact_size(Vec2::new((text.size().x + 16.0).max(56.0), HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, open, name));
    let painter = ui.painter_at(rect);
    if open {
        shade(&painter, rect, theme::ACCENT.gamma_multiply(0.04), theme::ACCENT.gamma_multiply(0.28));
        painter.rect_filled(Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - 3.0), rect.max), 0.0, theme::ACCENT);
    } else if response.hovered() {
        painter.rect_filled(rect.shrink2(Vec2::new(1.0, 5.0)), 6.0, theme::KEY);
    }
    let bright = open || response.hovered();
    let middle = Pos2::new(rect.center().x, rect.top() + 20.0);
    icon(&painter, page, middle, if open { theme::ACCENT } else if bright { theme::TEXT } else { theme::MUTED });
    painter.galley(Pos2::new(rect.center().x - text.size().x / 2.0, rect.top() + 33.0), text, if open { Color32::WHITE } else { theme::TEXT });
    match light {
        Some((color, why)) => {
            painter.circle(middle + Vec2::new(13.0, -8.0), 4.5, color, Stroke::new(1.5, theme::CARD));
            response.on_hover_text(why)
        }
        None => response,
    }
}

impl App {
    /// Lo de esa página que hay que saber desde cualquier otra.
    fn light(&self, page: Page) -> Option<(Color32, String)> {
        match page {
            Page::Program if !self.now.manual.is_empty() => Some((theme::WARN, tr("Hay algo puesto a mano", "There are manual changes").into())),
            Page::Shows if self.keeper.dirty() => Some((theme::WARN, tr("Hay cambios sin guardar. Control+S los guarda", "There are unsaved changes. Control+S saves them").into())),
            Page::Channels if !self.now.raw.is_empty() => Some((theme::WARN, tr("Hay canales fijados a mano", "Some channels are held").into())),
            Page::Outputs => {
                let bad = self.view.status.iter().find_map(|s| if let Status::Bad(e) = s { Some(e) } else { None });
                let good = self.view.status.contains(&Status::Good);
                bad.map(|e| (theme::ERROR, t!("Una salida falla: {e}", "An output is failing: {e}"))).or(good.then(|| (theme::GREEN.gamma_multiply(1.4), tr("Se está mandando señal", "Sending signal").into())))
            }
            _ => None,
        }
    }

    pub fn header(&mut self, ui: &mut Ui) {
        // De borde a borde de la ventana, por encima del margen de la página.
        let window = ui.ctx().content_rect();
        let page = ui.max_rect();
        let band = Rect::from_min_size(window.min, Vec2::new(window.width(), HEIGHT));
        shade(ui.painter(), band, TOP, theme::CARD);
        ui.painter().hline(band.x_range(), band.bottom(), Stroke::new(1.0, theme::LINE));
        ui.allocate_space(Vec2::new(page.width(), band.bottom() - page.top() + 2.0));

        let inside = Rect::from_x_y_ranges(page.x_range(), band.y_range());
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(inside).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ui = &mut bar;
        ui.spacing_mut().item_spacing.x = 0.0;
        let (mark, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
        logo(ui.painter(), mark);
        if inside.width() > 1240.0 {
            ui.add_space(10.0);
            ui.label(RichText::new("Candela").size(18.0).color(Color32::WHITE));
        }
        ui.add_space(12.0);
        for page in PAGES {
            // El acto, lo que hay enchufado y lo demás.
            if matches!(page, Page::Patch | Page::Surface) {
                let (gap, _) = ui.allocate_exact_size(Vec2::new(9.0, HEIGHT), Sense::hover());
                ui.painter().vline(gap.center().x, gap.y_range().shrink(15.0), Stroke::new(1.0, theme::LINE));
            }
            if tab(ui, page.name(), page, self.page == page, self.light(page)).clicked() {
                self.go(page);
            }
        }
        // Corto, que aquí no sobra sitio; entero, al pasar por encima.
        ui.add_space(4.0);
        let other = egui::Button::new(RichText::new(tr("EN", "ES")).size(13.0).color(theme::MUTED)).frame(false);
        if ui.add(other).on_hover_text(tr("English", "Español")).clicked() {
            let now = !english();
            candela_nucleo::idioma::set_english(now);
            let r = self.keeper.store.save_language(if now { "en" } else { "es" });
            self.told(tr("No se ha guardado el idioma", "The language has not been saved"), r);
        }
        ui.add_space(8.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            self.blackout(ui);
            self.tempo(ui);
            let Some((text, bad, _)) = &self.message else { return };
            let color = if *bad { theme::WARN } else { theme::TEXT };
            if ui.available_width() > 220.0 {
                ui.add(egui::Label::new(RichText::new(text).size(13.0).color(color)).truncate()).on_hover_text(text);
            } else {
                egui::Area::new(egui::Id::unique("aviso")).order(egui::Order::Foreground).anchor(Align2::RIGHT_TOP, [-12.0, HEIGHT + 6.0]).show(ui.ctx(), |ui| {
                    egui::Frame::new().fill(theme::CARD).stroke(Stroke::new(1.0, color)).corner_radius(6).inner_margin(10).show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.label(RichText::new(text).size(13.0).color(color));
                    });
                });
            }
        });
    }

    fn blackout(&mut self, ui: &mut Ui) {
        let on = self.now.blackout;
        // Encendido, late: que no se olvide.
        let pulse = 0.75 + 0.25 * (ui.input(|i| i.time) * 4.0).sin() as f32;
        let fill = if on { theme::RED.gamma_multiply(pulse) } else { theme::KEY };
        let button = egui::Button::new(RichText::new("BLACKOUT").strong().color(Color32::WHITE)).fill(fill).stroke(Stroke::new(1.0, theme::RED));
        if ui.add_sized([116.0, INNER], button).on_hover_text(tr("Apaga todos los focos, y al volver a pulsar los deja como estaban", "Turns off every fixture, and pressing again leaves them as they were")).clicked() {
            self.motor.live(|l, _| l.blackout = !on);
        }
        if on {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }

    fn tempo(&mut self, ui: &mut Ui) {
        let (rect, r) = ui.allocate_exact_size(Vec2::new(84.0, INNER), Sense::click());
        let beat = (1.0 - self.now.beat.rem_euclid(1.0) as f32 * 2.5).max(0.0);
        let painter = ui.painter_at(rect);
        painter.rect(rect, 7.0, theme::BG, Stroke::new(1.0, if r.hovered() { theme::ACCENT } else { theme::LINE }), StrokeKind::Inside);
        painter.circle_filled(rect.left_center() + Vec2::new(14.0, 0.0), 5.0, theme::ACCENT.gamma_multiply(0.2 + 0.8 * beat));
        let x = rect.left() + 52.0;
        painter.text(Pos2::new(x, rect.top() + 14.0), Align2::CENTER_CENTER, format!("{:.0}", self.now.bpm), FontId::proportional(16.0), theme::TEXT);
        painter.text(Pos2::new(x, rect.top() + 29.0), Align2::CENTER_CENTER, "TEMPO", FontId::proportional(10.0), theme::MUTED);
        // Al apretar y no al soltar: es un ritmo.
        let down = r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed());
        if down {
            self.motor.tap();
        }
        r.context_menu(|ui| {
            let mut bpm = self.now.bpm;
            if widgets::number(ui, &mut bpm, 20.0..=300.0, tr(" golpes por minuto", " beats per minute")).changed() {
                self.motor.live(|l, _| l.bpm = bpm);
            }
        });
        r.on_hover_text(tr("Pulsa al ritmo de la música. Con el botón derecho se escribe", "Tap along with the music. Right-click to type it"));
    }
}
