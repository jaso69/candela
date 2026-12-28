//! Por dónde sale la luz: Art-Net, sACN y cables USB.

use std::net::Ipv4Addr;

use candela_nucleo::out::{Card, Status, cards};
use candela_nucleo::{Output, Show, Way, usb};
use eframe::egui::{self, DragValue, RichText, ScrollArea, TextEdit, Ui, Vec2};

use crate::{App, theme, widgets};

#[derive(Default)]
pub struct Editor {
    cards: Vec<Card>,
    ports: Vec<(String, String)>,
    looked: Option<std::time::Instant>,
    /// Una dirección a medio escribir, y de qué salida es.
    typing: Option<(usize, String)>,
    searched: bool,
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let show = app.view.show.clone();
    if app.outputs.looked.is_none_or(|l| l.elapsed().as_secs() >= 2) {
        app.outputs.looked = Some(std::time::Instant::now());
        (app.outputs.cards, app.outputs.ports) = (cards(), usb::ports());
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.set_max_width(1100.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Añadir salida:").color(theme::MUTED));
            let port = || app.outputs.ports.first().map(|p| p.0.clone()).unwrap_or_default();
            let n = show.outputs.len() as u16;
            for (name, help, way) in [
                ("Art-Net", "Por la red, a nodos Art-Net", Way::ArtNet { to: None, universe: n }),
                ("sACN", "Por la red, E1.31", Way::Sacn { to: None, universe: n + 1, priority: 100 }),
                ("USB Pro", "Enttec DMX USB Pro y compatibles", Way::UsbPro { port: port() }),
                ("USB sencillo", "Enttec Open DMX y otros cables FTDI", Way::OpenDmx { port: port() }),
            ] {
                if ui.button(name).on_hover_text(help).clicked() {
                    let universe = next(&show);
                    // Apagada: que se revise antes de mandar nada a la red.
                    app.motor.edit("salida", |s| s.outputs.push(Output { on: false, universe, way }));
                }
            }
        });
        for (i, o) in show.outputs.iter().enumerate() {
            ui.push_id(i, |ui| one(app, ui, i, o));
        }
        if show.outputs.is_empty() {
            widgets::card(ui, "", |ui| {
                ui.label(RichText::new("Todavía no sale nada").size(18.0));
                ui.label(RichText::new("Se puede programar igual: el plano enseña cómo quedaría. Con un nodo en la red, lo más rápido es buscarlo aquí abajo.").color(theme::MUTED));
            });
        }
        network(app, ui, &show);
    });
}

/// El primer universo con aparatos que todavía no sale por ningún sitio.
fn next(show: &Show) -> u16 {
    let mut all: Vec<u16> = show.fixtures.iter().map(|f| f.universe).collect();
    all.sort();
    all.into_iter().find(|u| !show.outputs.iter().any(|o| o.universe == *u)).unwrap_or(1)
}

fn one(app: &mut App, ui: &mut Ui, i: usize, old: &Output) {
    let mut o = old.clone();
    let mut remove = false;
    widgets::card(ui, "", |ui| {
        ui.horizontal(|ui| {
            if widgets::toggle(ui, o.on, if o.on { "ENCENDIDA" } else { "APAGADA" }, [120.0, 44.0], theme::GREEN).clicked() {
                o.on = !o.on;
            }
            let name = match &o.way {
                Way::ArtNet { .. } => "Art-Net",
                Way::Sacn { .. } => "sACN",
                Way::UsbPro { .. } => "USB Pro",
                Way::OpenDmx { .. } => "USB sencillo",
            };
            ui.add_sized([110.0, 44.0], egui::Label::new(RichText::new(name).size(17.0).strong()));
            ui.label("Universo");
            ui.add(DragValue::new(&mut o.universe).range(1..=u16::MAX).speed(0.05));
            ui.label(RichText::new("sale por").color(theme::MUTED));
            match &mut o.way {
                Way::ArtNet { to, universe } => {
                    ui.label("universo Art-Net");
                    ui.add(DragValue::new(universe).range(0..=32767).speed(0.05)).on_hover_text(format!("Red {}, subred {}, universo {}", *universe >> 8, *universe >> 4 & 15, *universe & 15));
                    address(app, ui, i, to, "a todos");
                }
                Way::Sacn { to, universe, priority } => {
                    ui.label("universo sACN");
                    ui.add(DragValue::new(universe).range(1..=63999).speed(0.05));
                    address(app, ui, i, to, "multidifusión");
                    ui.label("prioridad");
                    ui.add(DragValue::new(priority).range(0..=200).speed(0.2));
                }
                Way::UsbPro { port } | Way::OpenDmx { port } => {
                    let name = |p: &str| app.outputs.ports.iter().find(|x| x.0 == p).map(|x| x.1.clone());
                    let text = name(port).unwrap_or_else(|| if port.is_empty() { "Elige el puerto".into() } else { format!("{} (sin enchufar)", port.rsplit('/').next().unwrap_or(port)) });
                    egui::ComboBox::from_id_salt("puerto").width(380.0).selected_text(text).show_ui(ui, |ui| {
                        if app.outputs.ports.is_empty() {
                            ui.label("No hay ninguna interfaz USB enchufada");
                        }
                        for (path, name) in &app.outputs.ports {
                            ui.selectable_value(port, path.clone(), name);
                        }
                    });
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| remove = widgets::delete(ui, ("salida", i), "Eliminar"));
        });
        if let Some(Status::Bad(e)) = app.view.status.get(i).filter(|_| old.on) {
            ui.label(RichText::new(format!("No sale: {e}")).color(theme::ERROR));
        }
    });
    if remove {
        app.outputs.typing = None;
        app.motor.edit("eliminar salida", |s| drop(s.outputs.remove(i)));
    } else if o != *old {
        app.motor.edit("salida", |s| s.outputs[i] = o);
    }
}

/// Una IP, o en blanco para lo de siempre.
fn address(app: &mut App, ui: &mut Ui, i: usize, to: &mut Option<Ipv4Addr>, blank: &str) {
    let mut text = match &app.outputs.typing {
        Some((n, t)) if *n == i => t.clone(),
        _ => to.map(|ip| ip.to_string()).unwrap_or_default(),
    };
    let wrong = !text.trim().is_empty() && text.trim().parse::<Ipv4Addr>().is_err();
    let edit = TextEdit::singleline(&mut text).hint_text(blank).desired_width(130.0).text_color(if wrong { theme::ERROR } else { theme::TEXT });
    let r = ui.add(edit).on_hover_text("La IP del nodo, o en blanco");
    if r.changed() {
        app.outputs.typing = Some((i, text));
    } else if r.lost_focus()
        && let Some((_, t)) = app.outputs.typing.take_if(|t| t.0 == i)
    {
        // Solo al acabar: a medio escribir ya sería otra dirección válida.
        match t.trim() {
            "" => *to = None,
            t => match t.parse() {
                Ok(ip) => *to = Some(ip),
                Err(_) => app.say(format!("«{t}» no es una dirección IP"), true),
            },
        }
    }
}

fn network(app: &mut App, ui: &mut Ui, show: &Show) {
    widgets::card(ui, "Red", |ui| {
        ui.horizontal(|ui| {
            ui.label("Tarjeta de red");
            let name = |c: &Card| format!("{} — {}", c.name, c.ip);
            let text = match show.interface {
                None => "Automática".into(),
                Some(ip) => app.outputs.cards.iter().find(|c| c.ip == ip).map(name).unwrap_or_else(|| format!("{ip} (no está)")),
            };
            let mut chosen = show.interface;
            egui::ComboBox::from_id_salt("tarjeta").width(300.0).selected_text(text).show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, None, "Automática");
                for c in &app.outputs.cards {
                    ui.selectable_value(&mut chosen, Some(c.ip), name(c));
                }
            });
            if chosen != show.interface {
                app.motor.edit("tarjeta", |s| s.interface = chosen);
            }
            if widgets::main_button(ui, "Buscar nodos Art-Net").clicked() {
                app.outputs.searched = true;
                app.motor.search();
            }
        });
        if app.outputs.searched && app.view.nodes.is_empty() {
            ui.label(RichText::new("No contesta ninguno. Comprueba que están en la misma red y que sus direcciones IP casan con las de esta tarjeta.").color(theme::MUTED));
        }
        for n in &app.view.nodes {
            ui.horizontal(|ui| {
                ui.add_sized(Vec2::new(200.0, 34.0), egui::Label::new(RichText::new(&n.name).strong()).truncate());
                ui.label(RichText::new(n.ip.to_string()).color(theme::MUTED));
                for u in &n.universes {
                    let way = Way::ArtNet { to: Some(n.ip), universe: *u };
                    let used = show.outputs.iter().any(|o| o.way == way);
                    if ui.add_enabled(!used, egui::Button::new(format!("Usar el universo {u}"))).clicked() {
                        let universe = next(show);
                        app.motor.edit("salida", |s| s.outputs.push(Output { on: false, universe, way }));
                    }
                }
            });
        }
    });
}
