#![windows_subsystem = "windows"]
mod backend;
use backend::{Game, Msg};
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke, ViewportCommand as Cmd};
use std::{fs, sync::mpsc};

const BG: Color32 = Color32::from_rgb(10, 10, 10);
const CARD: Color32 = Color32::from_rgb(20, 20, 21);
const LINE: Color32 = Color32::from_rgb(34, 34, 36);
const DIM: Color32 = Color32::from_rgb(140, 140, 145);
const W: Color32 = Color32::WHITE;

#[derive(PartialEq, Clone, Copy)]
enum Page { Library, Favorites, Downloads, Settings }
#[derive(PartialEq, Clone, Copy)]
enum Sort { Recent, Az, Za }
enum Act { Play(String, bool), Ask(String), Update(String), Verify(String), Remove(String), Fav(String) }
struct Download { id: String, pid: u32, progress: f32, speed: String, eta: String }

struct App {
    tx: mpsc::Sender<Msg>, rx: mpsc::Receiver<Msg>,
    games: Vec<Game>, favs: Vec<String>, recent: Vec<String>,
    page: Page, sort: Sort, only_installed: bool, menu: Option<String>,
    search: String, code: String, folder: String, status: String,
    logged_in: bool, loading: bool, download: Option<Download>,
    install: Option<String>, high: bool, epic: bool, remove: Option<String>,
}

fn read(f: &str) -> String { fs::read_to_string(backend::data_dir().join(f)).unwrap_or_default() }
fn save(f: &str, text: &str) { let _ = fs::write(backend::data_dir().join(f), text); }

fn pill(text: &str, on: bool) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(if on { BG } else { W }))
        .fill(if on { W } else { CARD }).stroke(Stroke::new(1.0, LINE))
        .rounding(10.0).min_size(vec2(36.0, 32.0))
}

fn card() -> egui::Frame {
    egui::Frame::none().fill(CARD).stroke(Stroke::new(1.0, LINE)).rounding(12.0).inner_margin(18.0)
}

impl App {
    fn new(cc: &eframe::CreationContext) -> Self {
        let ctx = &cc.egui_ctx;
        egui_extras::install_image_loaders(ctx);
        if let Ok(font) = fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
            let mut f = egui::FontDefinitions::default();
            f.font_data.insert("segoe".into(), egui::FontData::from_owned(font));
            f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".into());
            ctx.set_fonts(f);
        }
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = CARD;
        v.selection.bg_fill = Color32::from_gray(90);
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.button_padding = vec2(12.0, 6.0);
            s.spacing.item_spacing = vec2(10.0, 10.0);
        });
        let (tx, rx) = mpsc::channel();
        backend::refresh(tx.clone(), ctx.clone());
        let list = |f: &str| read(f).lines().map(String::from).collect::<Vec<_>>();
        let folder = read("folder.txt");
        App {
            tx, rx, games: vec![], favs: list("favorites.txt"), recent: list("recent.txt"),
            page: Page::Library, sort: Sort::Recent, only_installed: false, menu: None,
            folder: if folder.is_empty() { "C:\\Games".into() } else { folder },
            search: String::new(), code: String::new(), status: String::new(),
            logged_in: false, loading: true, download: None,
            install: None, high: false, epic: false, remove: None,
        }
    }

    fn run(&self, what: &str, args: &[&str], input: &str, ctx: &egui::Context) -> Option<u32> {
        backend::run(what, args, input, self.tx.clone(), ctx.clone())
    }

    fn reload(&mut self, ctx: &egui::Context) {
        self.loading = true;
        backend::refresh(self.tx.clone(), ctx.clone());
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Library(g) => { self.logged_in = !g.is_empty(); self.games = g; self.loading = false; }
                Msg::Line(l) => if let Some(d) = &mut self.download {
                    let after = |k: &str| l.split(k).nth(1).map(str::trim);
                    if let Some(p) = after("Progress:") {
                        d.progress = p.split('%').next().and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0) / 100.0;
                        d.eta = after("ETA:").unwrap_or("").into();
                    }
                    if let Some(s) = after("+ Download\t-").or_else(|| after("+ Download -")) {
                        d.speed = s.split("(raw)").next().unwrap_or("").trim().replace("MiB/s", "MB/s");
                    }
                },
                Msg::Done { what, ok, log } => {
                    self.status = if ok { format!("{what}: done") } else { format!("{what} failed. {log}") };
                    if what == "Download" { self.download = None; }
                    if what == "Loading library" { self.loading = false; }
                    else if what != "Launch" { self.reload(ctx); }
                }
            }
        }
    }

    fn start(&mut self, id: String, args: &[&str], input: &str, ctx: &egui::Context) {
        if self.download.is_some() { self.status = "Another download is running.".into(); return; }
        if let Some(pid) = self.run("Download", args, input, ctx) {
            self.download = Some(Download { id, pid, progress: 0.0, speed: "…".into(), eta: "calculating".into() });
            self.page = Page::Downloads;
        }
    }

    fn act(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::Play(id, offline) => {
                let mut args = vec!["launch", id.as_str()];
                if offline { args.push("--offline"); }
                self.run("Launch", &args, "", ctx);
                self.recent.retain(|x| x != &id);
                self.recent.insert(0, id);
                save("recent.txt", &self.recent.join("\n"));
                ctx.send_viewport_cmd(Cmd::Minimized(true));
            }
            Act::Ask(id) => { self.install = Some(id); self.high = false; self.epic = false; }
            Act::Update(id) => self.start(id.clone(), &["-y", "update", &id, "--skip-sdl"], "", ctx),
            Act::Verify(id) => { self.run("Verify", &["verify", &id], "", ctx); }
            Act::Remove(id) => self.remove = Some(id),
            Act::Fav(id) => {
                if self.favs.contains(&id) { self.favs.retain(|x| x != &id); } else { self.favs.push(id); }
                save("favorites.txt", &self.favs.join("\n"));
            }
        }
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let drag = ui.interact(ui.max_rect(), egui::Id::new("drag"), Sense::click_and_drag());
        if drag.drag_started() { ctx.send_viewport_cmd(Cmd::StartDrag); }
        if drag.double_clicked() { ctx.send_viewport_cmd(Cmd::Maximized(!max)); }
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("STLT LAUNCHER").size(14.0).color(W).strong());
            ui.add_space(20.0);
            for (p, name) in [(Page::Library, "LIBRARY"), (Page::Favorites, "FAVORITES"),
                              (Page::Downloads, "DOWNLOADS"), (Page::Settings, "SETTINGS")] {
                let color = if self.page == p { W } else { DIM };
                let r = ui.add(egui::Button::new(RichText::new(name).size(12.0).color(color)).frame(false));
                if r.clicked() { self.page = p; }
                if self.page == p {
                    ui.painter().hline(r.rect.x_range(), ui.max_rect().bottom() - 1.0, Stroke::new(2.0, W));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for kind in 0..3 {
                    let (r, hit) = ui.allocate_exact_size(vec2(36.0, 32.0), Sense::click());
                    let (c, s, p) = (r.center(), Stroke::new(1.2, if hit.hovered() { W } else { DIM }), ui.painter());
                    match kind {
                        0 => { p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
                               p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], s); }
                        1 => { p.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), 1.0, s); }
                        _ => { p.hline(c.x - 5.0..=c.x + 5.0, c.y, s); }
                    }
                    if hit.clicked() {
                        ctx.send_viewport_cmd(match kind { 0 => Cmd::Close, 1 => Cmd::Maximized(!max), _ => Cmd::Minimized(true) });
                    }
                }
                ui.label(RichText::new("by tensu").size(12.0).color(DIM));
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("🔍 Search library")
                    .desired_width(160.0).margin(vec2(12.0, 6.0)));
            });
        });
    }

    fn library(&mut self, ui: &mut egui::Ui) -> Option<Act> {
        let mut act = None;
        let mut open = None;
        ui.horizontal(|ui| {
            let title = if self.page == Page::Favorites { "FAVORITES" } else { "LIBRARY" };
            ui.label(RichText::new(title).size(32.0).color(W).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("☰ Filter and sort", |ui| {
                    ui.radio_value(&mut self.sort, Sort::Recent, "Recently played");
                    ui.radio_value(&mut self.sort, Sort::Az, "Alphabetical A-Z");
                    ui.radio_value(&mut self.sort, Sort::Za, "Alphabetical Z-A");
                });
                if ui.add(pill("✔", self.only_installed)).on_hover_text("Installed").clicked() {
                    self.only_installed = !self.only_installed;
                }
                if ui.add(pill("⟳", false)).on_hover_text("Refresh library").clicked() { self.reload(ui.ctx()); }
                if self.loading { ui.spinner(); }
            });
        });
        ui.add_space(8.0);
        let needle = self.search.to_lowercase();
        let mut list: Vec<&Game> = self.games.iter().filter(|g| g.title.to_lowercase().contains(&needle)
            && (!self.only_installed || g.installed)
            && (self.page != Page::Favorites || self.favs.contains(&g.id))).collect();
        match self.sort {
            Sort::Recent => list.sort_by_key(|g| self.recent.iter().position(|x| x == &g.id).unwrap_or(usize::MAX)),
            Sort::Az => {}
            Sort::Za => list.reverse(),
        }
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(16.0, 16.0);
                for g in list {
                    let (r, _) = ui.allocate_exact_size(vec2(180.0, 240.0), Sense::hover());
                    if !ui.is_rect_visible(r) { continue; }
                    ui.painter().rect_filled(r, 10.0, CARD);
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, &g.title, egui::FontId::proportional(13.0), DIM);
                    if !g.cover.is_empty() { egui::Image::new(g.cover.as_str()).rounding(10.0).paint_at(ui, r); }
                    if !(ui.rect_contains_pointer(r) || self.menu.as_ref() == Some(&g.id)) { continue; }
                    ui.painter().rect_filled(r, 10.0, Color32::from_black_alpha(120));
                    let fav = self.favs.contains(&g.id);
                    let at = |x: f32, y: f32, w: f32| Rect::from_min_size(pos2(r.left() + x, r.top() + y), vec2(w, 34.0));
                    if ui.put(at(10.0, 10.0, 36.0), pill("❤", fav)).clicked() { act = Some(Act::Fav(g.id.clone())); }
                    if g.installed {
                        ui.put(at(134.0, 10.0, 36.0), |ui: &mut egui::Ui| {
                            let m = ui.menu_button("…", |ui| {
                                for (text, a) in [("Play offline", Act::Play(g.id.clone(), true)),
                                    ("Update", Act::Update(g.id.clone())), ("Verify files", Act::Verify(g.id.clone())),
                                    ("Uninstall", Act::Remove(g.id.clone()))] {
                                    if ui.button(text).clicked() { act = Some(a); ui.close_menu(); }
                                }
                            });
                            if m.inner.is_some() { open = Some(g.id.clone()); }
                            m.response
                        });
                        if ui.put(at(10.0, 196.0, 160.0), pill("▶ Play", true)).clicked() { act = Some(Act::Play(g.id.clone(), false)); }
                    } else if ui.put(at(10.0, 196.0, 160.0), pill("⬇ Install", false)).clicked() {
                        act = Some(Act::Ask(g.id.clone()));
                    }
                }
            });
        });
        self.menu = open;
        act
    }

    fn downloads(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("DOWNLOADS").size(32.0).color(W).strong());
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(d) = &self.download else { ui.label("Nothing downloading."); return; };
            let title = self.games.iter().find(|g| g.id == d.id).map_or(&d.id, |g| &g.title);
            ui.label(RichText::new(title).size(18.0).color(W));
            ui.label(format!("{}   ·   time left {}   ·   {:.1}%", d.speed, d.eta, d.progress * 100.0));
            ui.add(egui::ProgressBar::new(d.progress).fill(W));
            if ui.add(pill("Pause", false)).clicked() { backend::kill_tree(d.pid); }
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("SETTINGS").size(32.0).color(W).strong());
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label("Default install folder");
            ui.label(RichText::new(&self.folder).color(W));
            if ui.add(pill("Browse", false)).clicked() { self.browse(); }
            ui.separator();
            if ui.add(pill("Sign out", false)).clicked() {
                self.run("Sign out", &["auth", "--delete"], "", ui.ctx());
                self.games.clear();
                self.logged_in = false;
            }
        });
    }

    fn browse(&mut self) {
        if let Some(p) = rfd::FileDialog::new().pick_folder() {
            self.folder = p.display().to_string();
            save("folder.txt", &self.folder);
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let window = |t: &str| egui::Window::new(t.to_string()).collapsible(false).resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]);
        if let Some(id) = self.install.clone() {
            let title = self.games.iter().find(|g| g.id == id).map_or(id.clone(), |g| g.title.clone());
            window(&format!("Install {title}")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label("Install location");
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&self.folder).color(W));
                    if ui.add(pill("Browse", false)).clicked() { self.browse(); }
                });
                if id == "Fortnite" {
                    ui.separator();
                    ui.checkbox(&mut self.high, "High quality textures (otherwise streamed)");
                    ui.checkbox(&mut self.epic, "Epic quality textures (otherwise streamed)");
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(pill("Install", true)).clicked() {
                        let mut tags = vec![];
                        if self.high { tags.push("high_assets"); }
                        if self.epic { tags.push("epic_assets"); }
                        let folder = self.folder.clone();
                        self.start(id.clone(), &["-y", "install", &id, "--base-path", &folder], &tags.join(", "), ctx);
                        self.install = None;
                    }
                    if ui.add(pill("Cancel", false)).clicked() { self.install = None; }
                });
            });
        }
        if let Some(id) = self.remove.clone() {
            window("Uninstall this game?").show(ctx, |ui| ui.horizontal(|ui| {
                if ui.add(pill("Uninstall", true)).clicked() {
                    self.run("Uninstall", &["-y", "uninstall", &id], "", ctx);
                    self.remove = None;
                }
                if ui.add(pill("Keep", false)).clicked() { self.remove = None; }
            }));
        }
    }

    fn login(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(120.0);
            ui.label(RichText::new("SIGN IN").size(32.0).color(W).strong());
            ui.label("Sign in on Epic’s website, then paste the authorizationCode value here.");
            if ui.add(pill("Open Epic sign-in", true)).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab("https://legendary.gl/epiclogin"));
            }
            ui.add(egui::TextEdit::singleline(&mut self.code).password(true).hint_text("Authorization code"));
            if ui.add(pill("Sign in", false)).clicked() {
                let code = self.code.trim().trim_matches('"').to_string();
                if !code.is_empty() {
                    self.run("Sign in", &["auth", "--code", &code], "", ui.ctx());
                    self.status = "Signing in…".into();
                    self.code.clear();
                }
            }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive(ctx);
        let side = egui::Margin::symmetric(24.0, 0.0);
        egui::TopBottomPanel::top("nav").exact_height(48.0)
            .frame(egui::Frame::none().fill(BG).inner_margin(side)).show(ctx, |ui| self.top_bar(ui));
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(&self.status).color(DIM)).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let grip = ui.add(egui::Label::new("◢").sense(Sense::drag()));
                    if grip.drag_started() { ctx.send_viewport_cmd(Cmd::BeginResize(egui::ResizeDirection::SouthEast)); }
                });
            });
        });
        let mut act = None;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(28.0)).show(ctx, |ui| {
            // Still dots, like STLT Utility: no animation, so an idle window costs nothing extra.
            let area = ui.clip_rect();
            for i in 1..60 {
                let f = |k: f32| (i as f32 * k).fract();
                let p = pos2(area.left() + f(0.618) * area.width(), area.top() + f(0.4142) * area.height());
                ui.painter().circle_filled(p, 1.0 + f(0.73) * 1.5, Color32::from_white_alpha(50));
            }
            if self.install.is_some() || self.remove.is_some() { ui.disable(); }
            if !self.logged_in {
                if self.loading { ui.centered_and_justified(|ui| ui.spinner()); } else { self.login(ui); }
                return;
            }
            match self.page {
                Page::Downloads => self.downloads(ui),
                Page::Settings => self.settings(ui),
                _ => act = self.library(ui),
            }
        });
        if let Some(a) = act { self.act(a, ctx); }
        self.dialogs(ctx);
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if let Some(d) = &self.download { backend::kill_tree(d.pid); }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 780.0])
            .with_min_inner_size([900.0, 560.0]).with_decorations(false),
        ..Default::default()
    };
    eframe::run_native("STLT Launcher", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
