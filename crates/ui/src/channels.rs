//! Los 512 canales de un universo, tal como salen. Se puede fijar cualquiera, para probar.

use candela_nucleo::t;
use candela_nucleo::idioma::tr;
use eframe::egui::{self, Align2, Color32, CursorIcon, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::{App, patch, theme};

pub struct Editor {
    universe: u16,
    /// El que se está arrastrando, y su valor con decimales.
    held: Option<(u16, f32)>,
}

impl Default for Editor {
    fn default() -> Editor {
        Editor { universe: 1, held: None }
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let show = app.view.show.clone();
    patch::universes(ui, &show, &mut app.channels.universe);
    let u = app.channels.universe;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Arrastra un canal arriba o abajo para fijarlo: manda sobre las escenas y también sobre el blackout. Dos clics lo sueltan.", "Drag a channel up or down to hold it: it overrides the scenes and the blackout too. Double-click releases it.")).color(theme::MUTED));
        let n = app.now.raw.len();
        if n > 0 && ui.button(RichText::new(t!("Soltar los {n} fijados", "Release the {n} held")).color(theme::WARN)).clicked() {
            app.motor.live(|l, _| l.raw.clear());
        }
    });
    let frame = app.view.frame.clone();
    let data = frame.universes.get(&u).copied().unwrap_or([0; 512]);
    const COLUMNS: usize = 32;
    let full = ui.available_size();
    let cell = Vec2::new((full.x / COLUMNS as f32).floor(), ((full.y - 4.0) / 16.0).floor());
    let (rect, r) = ui.allocate_exact_size(Vec2::new(cell.x * COLUMNS as f32, cell.y * 16.0), Sense::click_and_drag());
    let find = |p: egui::Pos2| {
        let (x, y) = (((p.x - rect.left()) / cell.x) as usize, ((p.y - rect.top()) / cell.y) as usize);
        (rect.contains(p) && x < COLUMNS && y < 16).then_some((y * COLUMNS + x) as u16 + 1)
    };
    if r.drag_started() {
        let c = ui.input(|i| i.pointer.press_origin()).and_then(find);
        app.channels.held = c.map(|c| (c, data[c as usize - 1] as f32));
    }
    if let Some((c, v)) = app.channels.held.as_mut().filter(|_| r.dragged()) {
        *v = (*v - r.drag_delta().y * 1.5).clamp(0.0, 255.0);
        app.motor.live(|l, _| l.raw.insert((u, *c), *v as u8));
    }
    if r.drag_stopped() {
        app.channels.held = None;
    }
    let under = r.hover_pos().and_then(find);
    if let Some(c) = under.filter(|_| r.double_clicked()) {
        app.motor.live(|l, _| l.raw.remove(&(u, c)));
    }

    let mut used = [false; 513];
    for f in show.fixtures.iter().filter(|f| f.universe == u) {
        (f.address..=f.last().min(512)).for_each(|c| used[c as usize] = true);
    }
    let painter = ui.painter_at(rect);
    for (i, v) in data.iter().enumerate() {
        let c = i as u16 + 1;
        let one = Rect::from_min_size(rect.min + Vec2::new((i % COLUMNS) as f32 * cell.x, (i / COLUMNS) as f32 * cell.y), cell).shrink(1.0);
        let fixed = app.now.raw.contains_key(&(u, c));
        painter.rect_filled(one, 3.0, if used[i + 1] { theme::KEY } else { theme::CARD });
        let mut level = one;
        level.set_top(one.bottom() - one.height() * *v as f32 / 255.0);
        painter.rect_filled(level, 3.0, if fixed { theme::WARN.gamma_multiply(0.7) } else { theme::ACCENT.gamma_multiply(0.6) });
        if fixed || under == Some(c) {
            painter.rect_stroke(one, 3.0, Stroke::new(1.5, if fixed { theme::WARN } else { theme::ACCENT }), StrokeKind::Inside);
        }
        painter.text(one.center_top() + Vec2::new(0.0, 7.0), Align2::CENTER_CENTER, c, FontId::proportional(9.0), theme::MUTED);
        if *v > 0 || fixed {
            painter.text(one.center() + Vec2::new(0.0, 5.0), Align2::CENTER_CENTER, v, FontId::proportional(13.0), Color32::WHITE);
        }
    }
    if let Some(c) = under {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
        if !r.dragged() {
            r.on_hover_text_at_pointer(patch::at(&show, u, c).map_or(t!("Canal {c}, libre", "Channel {c}, free"), |(_, n)| t!("Canal {c}: {n}", "Channel {c}: {n}")));
        }
    }
}
