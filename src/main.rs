#![windows_subsystem = "windows"]
mod backend;
use backend::{Game, Msg};
use eframe::egui::{self, Color32, RichText};
use std::{collections::HashSet, fs, sync::mpsc};

const BG: Color32 = Color32::from_rgb(18, 18, 20);
const SIDE: Color32 = Color32::from_rgb(24, 24, 27);
const BLUE: Color32 = Color32::from_rgb(0, 120, 242);

#[derive(PartialEq, Clone, Copy)]
enum Tab { All, Installed, Favorites }

enum Act { Play(String, bool), Install(String), Update(String), Verify(String), Remove(String), Fav(String) }

struct Download { id: String, pid: u32, progress: f32, speed: String, eta: String }

struct App {
    tx: mpsc::Sender<Msg>, rx: mpsc::Receiver<Msg>,
    games: Vec<Game>, favs: HashSet<String>, tab: Tab,
    search: String, code: String, folder: String, status: String,
    logged_in: bool, loading: bool, download: Option<Download>, confirm: Option<String>,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.selection.bg_fill = BLUE;
        cc.egui_ctx.set_visuals(v);
        cc.egui_ctx.style_mut(|s| {
            s.spacing.button_padding = egui::vec2(12.0, 6.0);
            s.spacing.item_spacing = egui::vec2(10.0, 10.0);
        });
        let (tx, rx) = mpsc::channel();
        backend::refresh(tx.clone(), cc.egui_ctx.clone());
        let read = |f: &str| fs::read_to_string(backend::data_dir().join(f)).unwrap_or_default();
        let folder = read("folder.txt");
        App {
            tx, rx, games: vec![], tab: Tab::All,
            favs: read("favorites.txt").lines().map(String::from).collect(),
            folder: if folder.is_empty() { "C:\\Games".into() } else { folder },
            search: String::new(), code: String::new(), status: String::new(),
            logged_in: false, loading: true, download: None, confirm: None,
        }
    }

    fn run(&self, what: &str, args: &[&str], ctx: &egui::Context) -> Option<u32> {
        backend::run(what, args, self.tx.clone(), ctx.clone())
    }

    fn reload(&mut self, ctx: &egui::Context) {
        self.loading = true;
        backend::refresh(self.tx.clone(), ctx.clone());
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Library(g) => {
                    self.logged_in = !g.is_empty();
                    self.games = g;
                    self.loading = false;
                }
                Msg::Line(l) => if let Some(d) = &mut self.download {
                    let after = |k: &str| l.split(k).nth(1).map(str::trim);
                    if let Some(p) = after("Progress:") {
                        d.progress = p.split('%').next().and_then(|x| x.parse::<f32>().ok())
                            .unwrap_or(0.0) / 100.0;
                        d.eta = after("ETA:").unwrap_or("").into();
                    }
                    if let Some(s) = after("+ Download\t-").or_else(|| after("+ Download -")) {
                        d.speed = s.split("(raw)").next().unwrap_or("")
                            .trim().replace("MiB/s", "MB/s");
                    }
                },
                Msg::Done { what, ok, log } => {
                    self.status = if ok { format!("{what}: done") }
                                  else { format!("{what} failed. {log}") };
                    if what == "Download" { self.download = None; }
                    if what == "Loading library" { self.loading = false; }
                    else if what != "Launch" { self.reload(ctx); }
                }
            }
        }
    }

    fn act(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::Play(id, offline) => {
                let mut args = vec!["launch", id.as_str()];
                if offline { args.push("--offline"); }
                self.run("Launch", &args, ctx);
                self.status = "Starting game…".into();
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            Act::Install(id) | Act::Update(id) if self.download.is_some() => {
                self.status = format!("Wait for the current download before starting {id}");
            }
            Act::Install(id) => {
                let _ = fs::write(backend::data_dir().join("folder.txt"), &self.folder);
                let args = ["-y", "install", id.as_str(), "--skip-sdl", "--base-path", self.folder.as_str()];
                self.start(id.clone(), &args.map(String::from), ctx);
            }
            Act::Update(id) => {
                let args = ["-y", "update", id.as_str(), "--skip-sdl"].map(String::from);
                self.start(id, &args, ctx);
            }
            Act::Verify(id) => { self.status = "Verifying files…".into();
                                 self.run("Verify", &["verify", &id], ctx); }
            Act::Remove(id) => self.confirm = Some(id),
            Act::Fav(id) => {
                if !self.favs.remove(&id) { self.favs.insert(id); }
                let text: Vec<&str> = self.favs.iter().map(String::as_str).collect();
                let _ = fs::write(backend::data_dir().join("favorites.txt"), text.join("\n"));
            }
        }
    }

    fn start(&mut self, id: String, args: &[String], ctx: &egui::Context) {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Some(pid) = self.run("Download", &args, ctx) {
            self.download = Some(Download { id, pid, progress: 0.0,
                speed: "…".into(), eta: "calculating".into() });
        }
    }

    fn login(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(120.0);
            ui.heading(RichText::new("STLT Launcher").size(34.0).strong());
            ui.label("Sign in on Epic’s website, then paste the authorizationCode value here.");
            if ui.button("Open Epic sign-in").clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab("https://legendary.gl/epiclogin"));
            }
            ui.add(egui::TextEdit::singleline(&mut self.code).password(true)
                .hint_text("Authorization code"));
            if ui.button("Sign in").clicked() {
                let code = self.code.trim().trim_matches('"').to_string();
                if !code.is_empty() {
                    self.run("Sign in", &["auth", "--code", &code], ui.ctx());
                    self.status = "Signing in…".into();
                    self.code.clear();
                }
            }
            ui.label(&self.status);
        });
    }

    fn library(&mut self, ui: &mut egui::Ui) -> Option<Act> {
        let mut act = None;
        ui.horizontal(|ui| {
            ui.heading(RichText::new("Library").size(32.0));
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search"));
        });
        let needle = self.search.to_lowercase();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for g in &self.games {
                    if !g.title.to_lowercase().contains(&needle)
                        || (self.tab == Tab::Installed && !g.installed)
                        || (self.tab == Tab::Favorites && !self.favs.contains(&g.id)) { continue; }
                    ui.allocate_ui(egui::vec2(160.0, 290.0), |ui| ui.vertical(|ui| {
                        ui.set_width(160.0);
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(160.0, 213.0),
                                                               egui::Sense::hover());
                        ui.painter().rect_filled(rect, 8.0, SIDE);
                        if ui.is_rect_visible(rect) && !g.cover.is_empty() {
                            egui::Image::new(g.cover.as_str()).rounding(8.0).paint_at(ui, rect);
                        }
                        ui.add(egui::Label::new(&g.title).truncate());
                        ui.horizontal(|ui| {
                            let id = || g.id.clone();
                            if g.installed {
                                if ui.add(egui::Button::new("▶ Play").fill(BLUE)).clicked() {
                                    act = Some(Act::Play(id(), false));
                                }
                            } else if ui.button("Install").clicked() {
                                act = Some(Act::Install(id()));
                            }
                            ui.menu_button("…", |ui| {
                                let fav = if self.favs.contains(&g.id) { "Remove favorite" }
                                          else { "Add to favorites" };
                                let mut item = |ui: &mut egui::Ui, text: &str, a: Act| {
                                    if ui.button(text).clicked() { act = Some(a); ui.close_menu(); }
                                };
                                item(ui, fav, Act::Fav(id()));
                                if g.installed {
                                    item(ui, "Play offline", Act::Play(id(), true));
                                    item(ui, "Update", Act::Update(id()));
                                    item(ui, "Verify files", Act::Verify(id()));
                                    item(ui, "Uninstall", Act::Remove(id()));
                                }
                            });
                        });
                    }));
                }
            });
        });
        act
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive(ctx);
        if !self.logged_in {
            egui::CentralPanel::default().show(ctx, |ui| {
                if self.loading { ui.centered_and_justified(|ui| ui.spinner()); }
                else { self.login(ui); }
            });
            return;
        }
        egui::SidePanel::left("nav").exact_width(200.0).resizable(false)
            .frame(egui::Frame::none().fill(SIDE).inner_margin(16.0))
            .show(ctx, |ui| {
                ui.heading(RichText::new("STLT").strong());
                ui.add_space(12.0);
                for (t, name) in [(Tab::All, "All games"), (Tab::Installed, "Installed"),
                                  (Tab::Favorites, "Favorites")] {
                    ui.selectable_value(&mut self.tab, t, name);
                }
                ui.separator();
                if ui.button("Refresh").clicked() { self.reload(ctx); }
                if ui.button("Import Epic installs").clicked() {
                    self.run("Import", &["-y", "egl-sync"], ctx);
                }
                if ui.button("Sign out").clicked() {
                    self.run("Sign out", &["auth", "--delete"], ctx);
                    self.games.clear();
                    self.logged_in = false;
                }
                ui.label("Install folder");
                ui.text_edit_singleline(&mut self.folder);
            });
        egui::TopBottomPanel::bottom("downloads").show(ctx, |ui| {
            ui.add_space(6.0);
            if let Some(d) = &self.download {
                let title = self.games.iter().find(|g| g.id == d.id).map_or(&d.id, |g| &g.title);
                ui.horizontal(|ui| {
                    ui.label(format!("{title}   {}   time left {}", d.speed, d.eta));
                    if ui.button("Pause").clicked() { backend::kill_tree(d.pid); }
                });
                ui.add(egui::ProgressBar::new(d.progress).fill(BLUE).show_percentage());
            }
            ui.label(&self.status);
        });
        let act = egui::CentralPanel::default().show(ctx, |ui| self.library(ui)).inner;
        if let Some(a) = act { self.act(a, ctx); }
        if let Some(id) = self.confirm.clone() {
            egui::Window::new("Uninstall this game?").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| ui.horizontal(|ui| {
                    if ui.button("Uninstall").clicked() {
                        self.run("Uninstall", &["-y", "uninstall", &id], ctx);
                        self.confirm = None;
                    }
                    if ui.button("Keep").clicked() { self.confirm = None; }
                }));
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Some(d) = &self.download { backend::kill_tree(d.pid); }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1180.0, 740.0])
            .with_min_inner_size([820.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native("STLT Launcher", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
