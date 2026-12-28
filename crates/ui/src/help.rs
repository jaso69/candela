//! El manual, dentro del programa: `ayuda.md`, con su índice y un buscador.
//! De Markdown, solo lo que se usa ahí.

use std::sync::OnceLock;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, FontId, Label, RichText, ScrollArea, TextEdit, Ui, Vec2};

use crate::theme;

/// Más largas cuesta leerlas.
const WIDTH: f32 = 760.0;
const SIDE: f32 = 210.0;

struct Topic {
    title: &'static str,
    text: Vec<&'static str>,
    /// Todo, tal como se busca.
    plain: String,
}

struct Section {
    name: &'static str,
    topics: Vec<Topic>,
}

fn manual() -> &'static [Section] {
    static MANUAL: OnceLock<Vec<Section>> = OnceLock::new();
    MANUAL.get_or_init(|| parse(include_str!("ayuda.md")))
}

fn parse(text: &'static str) -> Vec<Section> {
    text.split("\n# ")
        .map(|section| {
            let mut parts = section.split("\n## ");
            let name = parts.next().unwrap_or_default().trim_start_matches("# ").trim();
            let topics = parts.map(|topic| {
                let (title, body) = topic.split_once('\n').unwrap_or((topic, ""));
                Topic { title, text: body.trim().lines().collect(), plain: plain(&format!("{name} {topic}")) }
            });
            Section { name, topics: topics.collect() }
        })
        .collect()
}

/// Para encontrar las cosas se escriban como se escriban.
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| *c != '*')
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

#[derive(Default)]
pub struct Reader {
    which: usize,
    query: String,
}

impl Reader {
    /// Por ese apartado, si lo hay.
    pub fn open(&mut self, name: &str) {
        self.which = manual().iter().position(|s| s.name == name).unwrap_or(0);
        self.query.clear();
    }

    pub fn page(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(SIDE, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(SIDE);
                ui.add(TextEdit::singleline(&mut self.query).hint_text("Buscar en la ayuda").desired_width(SIDE - 16.0));
                ui.add_space(4.0);
                ScrollArea::vertical().id_salt("ayuda-indice").show(ui, |ui| {
                    for (i, s) in manual().iter().enumerate() {
                        let open = self.which == i && self.query.trim().is_empty();
                        if ui.add_sized([SIDE - 16.0, 32.0], egui::Button::selectable(open, s.name)).clicked() {
                            self.which = i;
                            self.query.clear();
                        }
                    }
                });
            });
            let query = plain(&self.query);
            let words: Vec<&str> = query.split_whitespace().collect();
            // En su propia columna: dentro de una fila iría todo de lado.
            ui.vertical(|ui| {
                // Cada apartado y cada búsqueda, desde el principio.
                ScrollArea::vertical().id_salt(("ayuda", self.which, &query)).auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(WIDTH.min(ui.available_width() - 12.0));
                    self.text(ui, &words);
                });
            });
        });
    }

    fn text(&self, ui: &mut Ui, words: &[&str]) {
        if words.is_empty() {
            let s = &manual()[self.which];
            ui.label(RichText::new(s.name).size(26.0).strong());
            for t in &s.topics {
                topic(ui, t, None);
            }
            return;
        }
        let mut found = false;
        for (s, t) in manual().iter().flat_map(|s| s.topics.iter().map(move |t| (s, t))) {
            if words.iter().all(|w| t.plain.contains(w)) {
                topic(ui, t, Some(s.name));
                found = true;
            }
        }
        if !found {
            ui.colored_label(theme::MUTED, "No hay nada con esas palabras. Prueba con una sola.");
        }
    }
}

fn topic(ui: &mut Ui, t: &Topic, section: Option<&str>) {
    ui.add_space(10.0);
    egui::Frame::new().fill(theme::CARD).corner_radius(8).inner_margin(14).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(name) = section {
            ui.label(RichText::new(name).small().color(theme::MUTED));
        }
        ui.heading(t.title);
        let mut code = false;
        for line in &t.text {
            if line.starts_with("```") {
                code = !code;
            } else if code {
                command(ui, line);
            } else if line.is_empty() {
                ui.add_space(2.0);
            } else if let Some((mark, rest)) = item(line) {
                ui.horizontal_top(|ui| {
                    ui.add_sized([20.0, 18.0], Label::new(RichText::new(mark).color(theme::ACCENT)));
                    ui.add(Label::new(styled(rest)).wrap());
                });
            } else {
                ui.add(Label::new(styled(line)).wrap());
            }
        }
    });
}

/// De una lista: lo que va delante, y el texto.
fn item(line: &str) -> Option<(&str, &str)> {
    if let Some(rest) = line.strip_prefix("- ") {
        return Some(("•", rest));
    }
    let (n, rest) = line.split_once(". ")?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then_some((n, rest))
}

fn command(ui: &mut Ui, line: &str) {
    ui.horizontal_top(|ui| {
        if ui.button("Copiar").clicked() {
            ui.ctx().copy_text(line.into());
        }
        ui.add(Label::new(RichText::new(line).monospace()).wrap());
    });
}

/// Lo que va entre `**` destaca.
fn styled(text: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (i, part) in text.split("**").enumerate() {
        let color = if i % 2 == 1 { theme::ACCENT } else { theme::TEXT };
        job.append(part, 0.0, TextFormat { font_id: FontId::proportional(15.0), color, line_height: Some(21.0), ..Default::default() });
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn well_written() {
        assert_eq!(manual()[0].name, "Primeros pasos");
        for s in manual() {
            assert!(!s.topics.is_empty(), "{}", s.name);
            for t in &s.topics {
                assert!(!t.text.is_empty(), "{}", t.title);
                assert!(t.text.iter().filter(|l| l.starts_with("```")).count() % 2 == 0, "{}", t.title);
                assert!(t.text.iter().all(|l| l.matches("**").count() % 2 == 0), "{}", t.title);
            }
        }
    }

    #[test]
    fn every_page_has_its_section() {
        for (name, page) in crate::PAGES {
            assert!(page == crate::Page::Help || manual().iter().any(|s| s.name == name), "{name}");
        }
    }

    #[test]
    fn lists_and_search() {
        assert_eq!(item("- uno"), Some(("•", "uno")));
        assert_eq!(item("12. dos"), Some(("12", "dos")));
        assert_eq!(item("Vale. Y ya"), None);
        assert_eq!(plain("**Rótulos** Ñ"), "rotulos ñ");
    }
}
