//! Las ventanas que hay que contestar antes de seguir.

use eframe::egui::{self, Context, Id, Margin, RichText, Stroke, Ui};

use crate::theme;

fn mark() -> Id {
    Id::unique("hay-modal")
}

/// Si hay alguna: las teclas del directo no van con ella delante.
pub fn open(ctx: &Context) -> bool {
    let frame = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(mark())).is_some_and(|f| f + 2 >= frame)
}

/// Lo de dentro dice si sigue abierta. Pulsar fuera o Escape la cierra.
pub fn show(ctx: &Context, id: &str, title: &str, width: f32, content: impl FnOnce(&mut Ui) -> bool) -> bool {
    let frame = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(mark(), frame));
    let look = egui::Frame::new().fill(theme::CARD).stroke(Stroke::new(1.0, theme::LINE)).corner_radius(12).inner_margin(Margin::same(20));
    let r = egui::Modal::new(Id::unique(("modal", id))).frame(look).show(ctx, |ui| {
        ui.set_width(width);
        ui.label(RichText::new(title).size(20.0).strong());
        ui.add_space(6.0);
        content(ui)
    });
    r.inner && !r.should_close()
}
