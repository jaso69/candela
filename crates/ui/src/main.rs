//! `candela`: la ventana. No lleva la luz: eso lo hace el motor en su hilo, y aquí se pinta lo
//! que dice y se le pide lo que se pulsa.

mod channels;
mod header;
mod help;
mod keeper;
mod library;
mod live;
mod modal;
mod outputs;
mod patch;
mod program;
mod shows;
mod stage;
mod surface;
mod theme;
mod widgets;

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use candela_nucleo::idioma::{self, tr};
use candela_nucleo::live::Saved;
use candela_nucleo::store::Store;
use candela_nucleo::{Id, Live, Look, Motor, Show, View, t};
use clap::{CommandFactory, FromArgMatches};
use eframe::egui::{self, Key, Modifiers, RichText, Ui};
use keeper::Keeper;

/// Candela: mesa de luces DMX. Abre la ventana con el último espectáculo.
#[derive(clap::Parser)]
#[command(name = "candela", version)]
struct Cli {
    /// Abre el espectáculo de demostración, sin guardar nada
    #[arg(long)]
    demo: bool,
    /// Busca también el nodo de mentira de `candela-sim`, en este ordenador
    #[arg(long, alias = "simulated")]
    simulado: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Live,
    Program,
    Library,
    Patch,
    Channels,
    Outputs,
    Surface,
    Shows,
    Help,
}

/// Los apartados de la ayuda se llaman igual.
const PAGES: [Page; 9] = [Page::Live, Page::Program, Page::Library, Page::Patch, Page::Channels, Page::Outputs, Page::Surface, Page::Shows, Page::Help];

impl Page {
    /// En español y en inglés.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Page::Live => ("Directo", "Live"),
            Page::Program => ("Programar", "Program"),
            Page::Library => ("Biblioteca", "Library"),
            Page::Patch => ("Patch", "Patch"),
            Page::Channels => ("Canales", "Channels"),
            Page::Outputs => ("Salidas", "Outputs"),
            Page::Surface => ("Mandos", "Controllers"),
            Page::Shows => ("Espectáculos", "Shows"),
            Page::Help => ("Ayuda", "Help"),
        }
    }

    fn name(self) -> &'static str {
        let (es, en) = self.names();
        tr(es, en)
    }
}

/// Lo del directo que se pinta, copiado al empezar cada fotograma.
#[derive(Default)]
struct Now {
    manual: Look,
    editing: Option<Id>,
    base: Option<Id>,
    progress: f32,
    on: HashSet<Id>,
    any: bool,
    cue: Option<usize>,
    next: Option<usize>,
    waiting: Option<f32>,
    master: f32,
    blackout: bool,
    bpm: f32,
    beat: f64,
    groups: BTreeMap<Id, f32>,
    raw: BTreeMap<(u16, u16), u8>,
    identify: Option<Id>,
}

impl Now {
    fn new(l: &Live, show: &Show) -> Now {
        Now {
            manual: l.manual.clone(),
            editing: l.editing,
            base: l.base(),
            progress: l.progress(),
            on: show.scenes.iter().map(|s| s.id).filter(|s| l.is_on(*s)).collect(),
            any: l.any_scene(),
            cue: l.cue,
            next: l.next_cue(show),
            waiting: l.waiting(),
            master: l.master,
            blackout: l.blackout,
            bpm: l.bpm,
            beat: l.beat(),
            groups: l.groups.clone(),
            raw: l.raw.clone(),
            identify: l.identify,
        }
    }
}

/// Un fichero que se ha elegido, y para qué.
#[derive(Clone, Copy)]
enum Wanted {
    Profile,
    OpenShow,
    SaveShow,
}

pub struct App {
    motor: Motor,
    keeper: Arc<Keeper>,
    view: View,
    now: Now,
    page: Page,
    before: Page,
    /// En el orden en que se han ido eligiendo: así se reparten los efectos.
    selection: Vec<Id>,
    message: Option<(String, bool, Instant)>,
    files: (Sender<(Wanted, PathBuf)>, Receiver<(Wanted, PathBuf)>),
    live: live::Editor,
    program: program::Editor,
    patch: patch::Editor,
    channels: channels::Editor,
    outputs: outputs::Editor,
    surface: surface::Surface,
    library: library::Editor,
    shows: shows::Editor,
    help: help::Reader,
    closing: bool,
    #[cfg(debug_assertions)]
    shot: Option<(PathBuf, Instant)>,
}

/// Con la ayuda de `--help` en su idioma. En español ya está en `Cli`.
fn command() -> clap::Command {
    let cli = Cli::command();
    if !idioma::english() {
        return cli;
    }
    cli.about("Candela: DMX lighting console. Opens the window with the last show.")
        .mut_arg("demo", |a| a.help("Open the demo show, without saving anything"))
        .mut_arg("simulado", |a| a.long("simulated").alias("simulado").help("Also look for the fake node of `candela-sim`, on this computer"))
}

fn main() -> anyhow::Result<()> {
    idioma::set_english(match Store::open().ok().and_then(|s| s.language()).as_deref() {
        Some("en") => true,
        Some("es") => false,
        _ => idioma::system_is_english(),
    });
    let cli = Cli::from_arg_matches(&command().get_matches())?;
    let extra = if cli.simulado { vec![std::net::Ipv4Addr::new(127, 0, 0, 2)] } else { vec![] };
    let store = Store::open()?;
    // Dos a la vez mandarían dos luces distintas a los mismos focos, y se pisarían los ficheros.
    let _lock = if cli.demo { None } else { Some(keeper::lock(&store)?) };
    let (motor, running) = Motor::start(Show::default(), extra);
    let (keeper, trouble) = Keeper::start(motor.clone(), store, cli.demo);
    let keeper = Arc::new(keeper);
    keeper::every_second(&keeper);
    let mine = keeper.clone();
    #[cfg(not(debug_assertions))]
    let size = [1440.0, 900.0];
    #[cfg(debug_assertions)]
    let size = std::env::var("CANDELA_TAMANO").ok().and_then(|t| t.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))).unwrap_or([1440.0, 900.0]);
    let window = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Candela").with_app_id("candela").with_inner_size(size).with_min_inner_size([1080.0, 640.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "candela",
        window,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(App::new(motor, mine, trouble)))
        }),
    );
    let _ = keeper.keep();
    drop(running);
    result.map_err(|e| anyhow::anyhow!(t!("no se puede abrir la ventana: {e}", "cannot open the window: {e}")))
}

impl App {
    fn new(motor: Motor, keeper: Arc<Keeper>, trouble: Option<String>) -> App {
        let view = motor.view();
        App {
            surface: surface::Surface::start(motor.clone(), keeper.store.clone()),
            page: Page::Live,
            before: Page::Live,
            now: Now::default(),
            selection: vec![],
            message: trouble.map(|t| (t, true, Instant::now())),
            files: channel(),
            live: Default::default(),
            program: Default::default(),
            patch: Default::default(),
            channels: Default::default(),
            outputs: Default::default(),
            library: Default::default(),
            shows: Default::default(),
            help: Default::default(),
            closing: false,
            view,
            motor,
            keeper,
            #[cfg(debug_assertions)]
            shot: std::env::var_os("CANDELA_CAPTURA").map(|p| (p.into(), Instant::now())),
        }
    }

    fn say(&mut self, text: impl Into<String>, bad: bool) {
        self.message = Some((text.into(), bad, Instant::now()));
    }

    /// Si ha fallado, se dice.
    fn told<T>(&mut self, what: &str, r: anyhow::Result<T>) -> Option<T> {
        r.map_err(|e| self.say(format!("{what}: {e:#}"), true)).ok()
    }

    fn go(&mut self, page: Page) {
        if page == Page::Help && self.page != Page::Help {
            self.before = self.page;
            self.help.open(self.page.name());
        }
        if self.page == Page::Patch {
            self.motor.live(|l, _| l.identify = None);
        }
        self.page = page;
    }

    /// El diálogo de ficheros del escritorio, en otro hilo: la ventana no se queda esperando.
    fn choose(&self, wanted: Wanted, ctx: &egui::Context) {
        let (tx, ctx) = (self.files.0.clone(), ctx.clone());
        let name = format!("{}.json", self.keeper.title());
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new().add_filter("Candela", if matches!(wanted, Wanted::Profile) { &["json", "qxf"][..] } else { &["json"] });
            let path = match wanted {
                Wanted::Profile => dialog.set_title(tr("Equipo de la Open Fixture Library o de QLC+", "Open Fixture Library or QLC+ fixture")).pick_file(),
                Wanted::OpenShow => dialog.set_title(tr("Importar un espectáculo", "Import a show")).pick_file(),
                Wanted::SaveShow => dialog.set_title(tr("Exportar el espectáculo", "Export the show")).set_file_name(name).save_file(),
            };
            if let Some(p) = path {
                let _ = tx.send((wanted, p));
                ctx.request_repaint();
            }
        });
    }

    fn poll(&mut self) {
        self.view = self.motor.view();
        self.now = self.motor.live(|l, s| Now::new(l, s));
        let show = self.view.show.clone();
        self.selection.retain(|id| show.fixture(*id).is_some());
        if let Some(t) = self.motor.trouble().or(self.keeper.trouble()) {
            self.say(t, true);
        }
        if self.message.as_ref().is_some_and(|(_, bad, t)| t.elapsed() > Duration::from_secs(if *bad { 15 } else { 5 })) {
            self.message = None;
        }
        while let Ok((wanted, path)) = self.files.1.try_recv() {
            match wanted {
                Wanted::Profile => patch::import(self, &path),
                Wanted::OpenShow => shows::leave(self, shows::Next::Import(path)),
                Wanted::SaveShow => {
                    let r = candela_nucleo::store::write(&path, &*self.view.show);
                    if self.told(tr("No se ha guardado la copia", "The copy has not been saved"), r).is_some() {
                        self.say(t!("Copia guardada en {}", "Copy saved in {}", path.display()), false);
                    }
                }
            }
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.text_edit_focused() || modal::open(ctx) {
            return;
        }
        let pressed = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || pressed(Modifiers::COMMAND, Key::Y) {
            self.motor.redo();
        } else if pressed(Modifiers::COMMAND, Key::Z) {
            self.motor.undo();
        }
        if pressed(Modifiers::COMMAND | Modifiers::SHIFT, Key::S) {
            shows::save_as(self);
        } else if pressed(Modifiers::COMMAND, Key::S) {
            shows::save(self);
        }
        if pressed(Modifiers::NONE, Key::F1) {
            self.go(if self.page == Page::Help { self.before } else { Page::Help });
        }
        match self.page {
            Page::Live => {
                if pressed(Modifiers::NONE, Key::Space) {
                    self.motor.live(|l, s| l.go(s));
                }
                if pressed(Modifiers::NONE, Key::Backspace) {
                    self.motor.live(|l, s| l.back(s));
                }
                let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
                for (scene, key) in self.view.show.desk().zip(digits) {
                    if pressed(Modifiers::NONE, key) {
                        self.motor.live(|l, s| l.press(s, scene.id));
                    }
                }
            }
            Page::Program => {
                if pressed(Modifiers::COMMAND, Key::A) {
                    self.selection = self.view.show.fixtures.iter().map(|f| f.id).collect();
                }
                if pressed(Modifiers::NONE, Key::Escape) {
                    self.selection.clear();
                }
            }
            _ => {}
        }
    }

    /// Cerrar deja los focos sin señal: con salidas en marcha, se pregunta.
    fn close(&mut self, ctx: &egui::Context) {
        let sending = self.view.show.outputs.iter().any(|o| o.on);
        if ctx.input(|i| i.viewport().close_requested()) && sending && !self.closing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.closing = true;
        }
        if !self.closing {
            return;
        }
        let mut shut = false;
        let keep = modal::show(ctx, "cerrar", tr("¿Cerrar Candela?", "Close Candela?"), 440.0, |ui| {
            ui.label(tr("Los focos dejan de recibir señal. Según el equipo, se quedan como están o se apagan.", "The fixtures stop receiving signal. Depending on the model, they stay as they are or go dark."));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                shut = widgets::main_button(ui, tr("Cerrar", "Close")).clicked();
                !shut && !ui.button(tr("Seguir", "Keep going")).clicked()
            })
            .inner
        });
        if shut {
            let _ = self.keeper.keep();
            // `closing` sigue puesto: la próxima vez ya no pregunta.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            self.closing = keep;
        }
    }

    fn frame(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.poll();
        #[cfg(debug_assertions)]
        self.capture(&ctx);
        self.keys(&ctx);
        // La luz se mueve sola: el plano la sigue.
        ctx.request_repaint_after(Duration::from_millis(if matches!(self.page, Page::Help | Page::Shows) { 200 } else { 33 }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::BG).inner_margin(12.0)).show(ui, |ui| {
            self.header(ui);
            match self.page {
                Page::Live => live::page(self, ui),
                Page::Program => program::page(self, ui),
                Page::Library => library::page(self, ui),
                Page::Patch => patch::page(self, ui),
                Page::Channels => channels::page(self, ui),
                Page::Outputs => outputs::page(self, ui),
                Page::Surface => surface::page::show(self, ui),
                Page::Shows => shows::page(self, ui),
                Page::Help => self.help.page(ui),
            }
        });
        library::dialogs(self, &ctx);
        shows::dialogs(self, &ctx);
        self.close(&ctx);
    }

    /// Para ver la interfaz sin sentarse delante: CANDELA_CAPTURA=fichero.ppm CANDELA_PAGINA=n.
    #[cfg(debug_assertions)]
    fn capture(&mut self, ctx: &egui::Context) {
        let Some((path, since)) = self.shot.clone() else { return };
        let since = since.elapsed();
        if since < Duration::from_millis(400) {
            let n = std::env::var("CANDELA_PAGINA").ok().and_then(|p| p.parse::<usize>().ok()).unwrap_or(0);
            self.page = PAGES[n.min(PAGES.len() - 1)];
            let show = self.view.show.clone();
            if self.now.editing.is_none()
                && let Some(s) = show.scenes.iter().find(|s| Some(&s.name) == std::env::var("CANDELA_ESCENA").ok().as_ref())
            {
                self.motor.live(|l, show| l.settle(show, s.id));
            }
            if self.page != Page::Live
                && let Some(g) = show.groups.get(std::env::var("CANDELA_GRUPO").ok().and_then(|g| g.parse().ok()).unwrap_or(1))
            {
                self.selection = g.fixtures.clone();
            }
            match std::env::var("CANDELA_MODAL").as_deref() {
                Ok("anadir") => self.patch.demo(&show),
                Ok("guardar") => self.program.ask_save(&show),
                Ok("retocar") if self.now.editing.is_none() => self.motor.live(|l, s| l.base().into_iter().for_each(|b| l.edit(s, b))),
                Ok("retocar") => {}
                Ok("cargar") => self.library.picking = Some(library::Pick::Program),
                Ok("guardar-como") => shows::save_as(self),
                Ok("escena") => self.live.scene = show.scenes.first().map(|s| s.id),
                Ok("aparato") => self.patch.writing = candela_nucleo::profile::generic().pop().map(patch::readable),
                _ => {}
            }
        }
        if since > Duration::from_millis(2500) {
            self.shot = None;
            let done = egui::ScreenshotCallback::new(move |image| {
                let mut out = format!("P6 {} {} 255\n", image.width(), image.height()).into_bytes();
                out.extend(image.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]));
                let _ = std::fs::write(path, out);
                std::process::exit(0);
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(done));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.frame(ui);
    }
}

/// Lo que se ve donde todavía no hay nada, y por dónde seguir.
fn empty(ui: &mut Ui, title: &str, text: &str) {
    ui.add_space((ui.available_height() * 0.28).min(200.0));
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(title).size(22.0));
        ui.label(RichText::new(text).color(theme::MUTED));
        ui.add_space(8.0);
    });
}

/// Lo que se recuerda del directo, para el que guarda.
fn saved(l: &Live) -> Saved {
    l.saved()
}
