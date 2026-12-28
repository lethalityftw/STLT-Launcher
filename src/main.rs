#![windows_subsystem = "windows"]
mod backend;
mod extras;
mod more;
mod tray;
mod fx;
use backend::{Game, Msg};
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke, ViewportCommand as Cmd};
use std::{fs, sync::mpsc};

const BG: Color32 = Color32::from_rgb(10, 10, 10);
const CARD: Color32 = Color32::from_rgb(20, 20, 21);
const LINE: Color32 = Color32::from_rgb(34, 34, 36);
const DIM: Color32 = Color32::from_rgb(140, 140, 145);
use fx::ink;

#[derive(PartialEq, Clone, Copy)]
enum Page { Library, Favorites, Downloads, Settings, Free }
#[derive(PartialEq, Clone, Copy)]
enum Sort { Recent, Az, Za }
enum Act { Play(String, bool), Ask(String), Update(String), Verify(String), Remove(String), Fav(String), Options(String), Sync(String), Shortcut(String), Dlc(String) }
#[derive(Default)]
struct Download { id: String, pid: Option<u32>, args: Vec<String>, input: String, progress: f32, eta: String,
    size: f32, install: f32, got: f32, written: f32, net: Vec<f32>, disk: Vec<f32> }

struct App {
    tx: mpsc::Sender<Msg>, rx: mpsc::Receiver<Msg>,
    games: Vec<Game>, favs: Vec<String>, recent: Vec<String>,
    page: Page, sort: Sort, only_installed: bool, menu: Option<String>, menu_at: egui::Pos2,
    search: String, code: String, folder: String, status: String,
    logged_in: bool, loading: bool, download: Option<Download>,
    snow: u8, accent: usize, sounds: bool, ignore: u32, toast: f64, shown: String,
    install: Option<String>, high: bool, epic: bool, remove: Option<String>,
    sync: bool, size: Option<(String, Result<(u64, u64), String>)>, pending: Option<String>,
    free: Option<Result<Vec<extras::Free>, String>>, checking: bool,
    covers: std::collections::VecDeque<String>,
    dlc: Option<String>, update_note: String, update_rx: Option<mpsc::Receiver<String>>,
    close: bool, workers: u8, busy: u32, opts: Option<(String, String, String)>,
}

fn read(f: &str) -> String { fs::read_to_string(backend::data_dir().join(f)).unwrap_or_default() }
fn save(f: &str, text: &str) { let _ = fs::write(backend::data_dir().join(f), text); }

fn pill(text: &str, on: bool) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).color(if on { BG } else { ink() }))
        .fill(if on { ink() } else { CARD }).stroke(Stroke::new(1.0, LINE))
        .rounding(10.0).min_size(vec2(36.0, 32.0))
}

fn quiet(r: egui::Response, current: bool) -> egui::Response {
    if current { r.on_hover_cursor(egui::CursorIcon::Default) } else { r }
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
        fx::bold_font(ctx);
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = CARD;
        v.selection.bg_fill = Color32::from_gray(90);
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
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
            page: Page::Library,
            sort: match read("view.txt").split(' ').next() { Some("az") => Sort::Az, Some("za") => Sort::Za, _ => Sort::Recent },
            only_installed: read("view.txt").ends_with("installed"), menu: None, menu_at: egui::Pos2::ZERO,
            folder: if folder.is_empty() { "C:\\Games".into() } else { folder },
            search: String::new(), code: String::new(), status: String::new(),
            logged_in: false, loading: true, download: None,
            snow: read("snow.txt").parse().unwrap_or(1), accent: read("accent.txt").parse().unwrap_or(7),
            sounds: read("sounds.txt") != "off", ignore: 0, toast: 0.0, shown: String::new(),
            install: None, high: false, epic: false, remove: None,
            sync: read("sync.txt") == "on", size: None, free: None, checking: false,
            pending: std::env::args().skip_while(|a| a != "--launch").nth(1)
                .filter(|a| !a.starts_with('-') && a.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')),
            covers: Default::default(),
            dlc: None, update_note: String::new(), update_rx: None,
            close: read("close.txt") != "off", workers: read("workers.txt").parse().unwrap_or(0), busy: 0, opts: None,
        }
    }

    fn run(&mut self, what: &str, args: &[&str], input: &str, ctx: &egui::Context) -> Option<u32> {
        if what != "Download" { self.busy += 1; }
        backend::run(what, args, input, self.tx.clone(), ctx.clone())
    }

    fn reload(&mut self, ctx: &egui::Context) {
        self.loading = true;
        backend::refresh(self.tx.clone(), ctx.clone());
    }

    fn receive(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Library(g) => { backend::prefetch(&g, ctx.clone()); self.logged_in = !g.is_empty(); self.games = g; self.loading = false; }
                Msg::Size(id, size) => self.size = Some((id, size)),
                Msg::Free(list) => { self.free = Some(list); self.checking = false; }
                Msg::Line(l) => if let Some(d) = &mut self.download {
                    let num = |k: &str| l.split(k).nth(1).and_then(|x| x.split_whitespace().next())
                        .and_then(|x| x.trim_end_matches('%').parse::<f32>().ok());
                    if let Some(p) = l.split("Progress:").nth(1).and_then(|x| x.split('%').next()?.trim().parse::<f32>().ok()) {
                        d.progress = p / 100.0;
                        d.eta = l.split("ETA:").nth(1).unwrap_or("").trim().into();
                    }
                    if let Some(x) = num("Download size:") { d.size = x; }
                    if let Some(x) = num("Install size:") { d.install = x; }
                    if let Some(x) = num("Downloaded:") { d.got = x; }
                    if let Some(x) = num("Written:") { d.written = x; }
                    if let Some(x) = num("+ Download\t-") { d.net.push(x * 1.048576); if d.net.len() > 90 { d.net.remove(0); } }
                    if let Some(x) = num("+ Disk\t-") { d.disk.push(x * 1.048576); if d.disk.len() > 90 { d.disk.remove(0); } }
                },
                Msg::Done { what, ok, log } => {
                    if what == "Download" && self.ignore > 0 { self.ignore -= 1; continue; }
                    if what != "Download" && what != "Launch" && what != "Loading library" { self.busy = self.busy.saturating_sub(1); }
                    if what == "Launch" {
                        if !ok { ctx.send_viewport_cmd(Cmd::Minimized(false)); }
                        // Never close over a download, uninstall or verify.
                        else if self.close && self.download.is_none() && self.busy == 0 { ctx.send_viewport_cmd(Cmd::Close); }
                        else { ctx.send_viewport_cmd(Cmd::Minimized(true)); ctx.forget_all_images(); }
                    }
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
        let title = self.games.iter().find(|g| g.id == id).map(|g| g.title.clone())
            .or_else(|| self.games.iter().flat_map(|g| &g.dlcs).find(|d| d.0 == id).map(|d| d.1.clone()));
        tray::set_job(title.as_deref().unwrap_or(&id));
        let mut args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        if self.workers > 0 { args.extend(["--max-workers".into(), self.workers.to_string()]); }
        self.download = Some(Download { id, args, input: input.into(), ..Default::default() });
        self.resume(ctx);
    }

    fn resume(&mut self, ctx: &egui::Context) {
        let Some(d) = &self.download else { return };
        let (owned, input) = (d.args.clone(), d.input.clone());
        let args: Vec<&str> = owned.iter().map(String::as_str).collect();
        let pid = self.run("Download", &args, &input, ctx);
        if let Some(d) = &mut self.download { d.pid = pid; }
    }

    fn stop(&mut self) {
        if let Some(pid) = self.download.as_mut().and_then(|d| d.pid.take()) {
            self.ignore += 1;
            backend::kill_tree(pid);
        }
    }

    fn act(&mut self, a: Act, ctx: &egui::Context) {
        match a {
            Act::Play(id, offline) => {
                let all: serde_json::Value = serde_json::from_str(&read("launch.json")).unwrap_or_default();
                let get = |k: &str| all[id.as_str()][k].as_str().unwrap_or("").to_string();
                let (extra, env) = (get("args"), get("env"));
                let sync = self.sync && !offline && self.games.iter().any(|g| g.id == id && g.cloud);
                if sync {
                    let (game, tx, ctx) = (id.clone(), self.tx.clone(), ctx.clone());
                    std::thread::spawn(move || match extras::sync(&game) {
                        Ok(()) => backend::launch(&game, false, &extra, &env, tx, ctx),
                        Err(e) => {
                            let log = format!("Cloud sync: {e} Use Play offline or turn sync off.");
                            let _ = tx.send(Msg::Done { what: "Launch".into(), ok: false, log });
                            ctx.request_repaint();
                        }
                    });
                } else {
                    backend::launch(&id, offline, &extra, &env, self.tx.clone(), ctx.clone());
                }
                self.status = "Starting game…".into();
                self.recent.retain(|x| x != &id);
                self.recent.insert(0, id);
                save("recent.txt", &self.recent.join("\n"));
            }
            Act::Options(id) => {
                let all: serde_json::Value = serde_json::from_str(&read("launch.json")).unwrap_or_default();
                let get = |k: &str| all[id.as_str()][k].as_str().unwrap_or("").to_string();
                let (a, e) = (get("args"), get("env"));
                self.opts = Some((id, a, e));
            }
            Act::Dlc(id) => self.dlc = Some(id),
            Act::Sync(id) => {
                if !self.games.iter().any(|g| g.id == id && g.cloud) { self.status = "This game has no Epic cloud saves.".into(); return; }
                self.busy += 1;
                self.status = "Backing up and syncing saves…".into();
                let (tx, ctx) = (self.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let r = extras::sync(&id);
                    let _ = tx.send(Msg::Done { what: "Cloud sync".into(), ok: r.is_ok(), log: r.err().unwrap_or_default() });
                    ctx.request_repaint();
                });
            }
            Act::Shortcut(id) => {
                let title = self.games.iter().find(|g| g.id == id).map_or(id.clone(), |g| g.title.clone());
                self.busy += 1;
                self.status = "Creating shortcut…".into();
                let (tx, ctx) = (self.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let r = extras::shortcut(&id, &title);
                    let _ = tx.send(Msg::Done { what: "Desktop shortcut".into(), ok: r.is_ok(), log: r.err().unwrap_or_default() });
                    ctx.request_repaint();
                });
            }
            Act::Ask(id) => {
                self.size = None;
                let (game, tx, c) = (id.clone(), self.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let size = extras::size(&game);
                    let _ = tx.send(Msg::Size(game, size));
                    c.request_repaint();
                }); self.install = Some(id); self.high = false; self.epic = false; }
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
            ui.add(egui::Image::new(egui::include_image!("../assets/icon.png")).tint(ink()).fit_to_exact_size(vec2(24.0, 24.0)));
            let gap = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(fx::bold("STLT", 15.0, ink()));
            ui.label(fx::bold("LAUNCHER", 15.0, DIM));
            ui.spacing_mut().item_spacing.x = gap;
            ui.add_space(20.0);
            for (p, name) in [(Page::Library, "LIBRARY"), (Page::Favorites, "FAVORITES"),
                              (Page::Free, "FREE GAMES"), (Page::Settings, "SETTINGS")] {
                let color = if self.page == p { ink() } else { DIM };
                let r = ui.add(egui::Button::new(RichText::new(name).size(12.0).color(color)).frame(false));
                let r = if self.page == p { r.on_hover_cursor(egui::CursorIcon::Default) } else { r };
                if r.clicked() { self.page = p; self.menu = None; }
                if self.page == p {
                    ui.painter().hline(r.rect.x_range(), ui.max_rect().bottom() - 1.0, Stroke::new(2.0, ink()));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for kind in 0..3 {
                    let (r, hit) = ui.allocate_exact_size(vec2(36.0, 32.0), Sense::click());
                    let hit = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let (c, s, p) = (r.center(), Stroke::new(1.2, if hit.hovered() { ink() } else { DIM }), ui.painter());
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
                fx::search(ui, &mut self.search);
            });
        });
    }

    fn library(&mut self, ui: &mut egui::Ui) -> Option<Act> {
        let mut act = None;
        let held = self.menu.clone();
        let before = (self.sort, self.only_installed);
        ui.horizontal(|ui| {
            let title = if self.page == Page::Favorites { "FAVORITES" } else { "LIBRARY" };
            ui.label(fx::bold(title, 32.0, ink()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("☰ Filter and sort", |ui| {
                    ui.radio_value(&mut self.sort, Sort::Recent, "Recently played");
                    ui.radio_value(&mut self.sort, Sort::Az, "Alphabetical A-Z");
                    ui.radio_value(&mut self.sort, Sort::Za, "Alphabetical Z-A");
                });
                if fx::eye(ui, self.only_installed).on_hover_text("Installed only").clicked() {
                    self.only_installed = !self.only_installed;
                }
                if ui.add(pill("⟳", false)).on_hover_text("Refresh library").clicked() { self.reload(ui.ctx()); }
                if self.loading { ui.spinner(); }
            });
        });
        if before != (self.sort, self.only_installed) {
            let sort = match self.sort { Sort::Az => "az", Sort::Za => "za", Sort::Recent => "recent" };
            save("view.txt", &format!("{sort} {}", if self.only_installed { "installed" } else { "all" }));
        }
        let needle = self.search.to_lowercase();
        let mut list: Vec<&Game> = self.games.iter().filter(|g| g.title.to_lowercase().contains(&needle)
            && (!self.only_installed || g.installed)
            && (self.page != Page::Favorites || self.favs.contains(&g.id))).collect();
        match self.sort {
            Sort::Recent => list.sort_by_key(|g| self.recent.iter().position(|x| x == &g.id).unwrap_or(usize::MAX)),
            Sort::Az => {}
            Sort::Za => list.reverse(),
        }
        let installed = list.iter().filter(|g| g.installed).count();
        ui.label(RichText::new(format!("{} games · {installed} installed", list.len())).size(12.0).color(DIM));
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            // Covers stretch so that every row fills the full width.
            let room = ui.available_width() - 1.0;
            let columns = ((room + 16.0) / 196.0).round().max(1.0);
            let width = ((room - (columns - 1.0) * 16.0) / columns).floor();
            let height = (width * 4.0 / 3.0).round();
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(16.0, 16.0);
                for g in list {
                    let (r, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                    if !ui.is_rect_visible(r) { continue; }
                    ui.painter().rect_filled(r, 10.0, CARD);
                    let text = ui.painter().layout(g.title.clone(), egui::FontId::proportional(13.0), DIM, width - 20.0);
                    ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).galley(r.center() - text.size() / 2.0, text, DIM);
                    if !g.cover.is_empty() {
                        match backend::cover_uri(g) {
                            Some(uri) => {
                                egui::Image::new(uri.as_str()).rounding(10.0).show_loading_spinner(false).paint_at(ui, r);
                                if let Some(i) = self.covers.iter().position(|c| *c == uri) { self.covers.remove(i); }
                                self.covers.push_back(uri);
                                if self.covers.len() > 90 {
                                    if let Some(old) = self.covers.pop_front() { ui.ctx().forget_image(&old); }
                                }
                            }
                            None => backend::want(g),
                        }
                    }
                    if g.installed {
                        let tag = Rect::from_min_size(pos2(r.left() + 8.0, r.bottom() - 28.0), vec2(82.0, 20.0));
                        ui.painter().rect_filled(tag, 6.0, Color32::from_black_alpha(210));
                        ui.painter().text(tag.center(), egui::Align2::CENTER_CENTER, "✔ Installed", egui::FontId::proportional(11.0), Color32::from_rgb(110, 231, 160));
                    }
                    let show = match &held { Some(m) => m == &g.id, None => ui.rect_contains_pointer(r) };
                    if !show { continue; }
                    ui.painter().rect_filled(r, 10.0, Color32::from_black_alpha(120));
                    let fav = self.favs.contains(&g.id);
                    let ui = &mut ui.new_child(egui::UiBuilder::new().id_salt(&g.id).max_rect(r));
                    let at = |x: f32, y: f32, w: f32| Rect::from_min_size(pos2(r.left() + x, r.top() + y), vec2(w, 34.0));
                    if ui.put(at(10.0, 10.0, 36.0), pill("❤", fav)).clicked() { act = Some(Act::Fav(g.id.clone())); }
                    if g.installed {
                        if ui.put(at(width - 46.0, 10.0, 36.0), pill("…", false)).clicked() {
                            self.menu = Some(g.id.clone());
                            self.menu_at = pos2(r.left() + 40.0, r.top() + 48.0);
                        }
                        if ui.put(at(10.0, height - 44.0, width - 20.0), pill("▶ Play", true)).clicked() { act = Some(Act::Play(g.id.clone(), false)); }
                    } else if ui.put(at(10.0, height - 44.0, width - 20.0), pill("⬇ Install", false)).clicked() {
                        act = Some(Act::Ask(g.id.clone()));
                    }
                }
            });
        });
        if let Some(id) = self.menu.clone() {
            let area = egui::Area::new("card_menu".into()).order(egui::Order::Foreground).fixed_pos(self.menu_at)
                .show(ui.ctx(), |ui| egui::Frame::popup(ui.style()).show(ui, |ui| {
                    for (text, a) in [("Play offline", Act::Play(id.clone(), true)), ("Launch options", Act::Options(id.clone())),
                        ("DLC", Act::Dlc(id.clone())), ("Sync cloud saves", Act::Sync(id.clone())), ("Desktop shortcut", Act::Shortcut(id.clone())), ("Update", Act::Update(id.clone())), ("Verify files", Act::Verify(id.clone())), ("Uninstall", Act::Remove(id.clone()))] {
                        if ui.add_sized([130.0, 24.0], egui::Button::new(text).frame(false)).clicked() { act = Some(a); self.menu = None; }
                    }
                }));
            let rect = area.response.rect;
            // Closes on a click elsewhere or on scrolling, never just because the pointer moved.
            if held.is_some() && ui.input(|i| i.raw_scroll_delta.y != 0.0
                || (i.pointer.any_pressed() && !i.pointer.interact_pos().map_or(false, |p| rect.contains(p)))) { self.menu = None; }
        }
        act
    }

    fn downloads(&mut self, ui: &mut egui::Ui) {
        ui.label(fx::bold("DOWNLOADS", 32.0, ink()));
        let accent = fx::ACCENTS[self.accent % 8];
        let (mut toggle, mut cancel) = (false, false);
        let Some(d) = &self.download else { card().show(ui, |ui| { ui.set_width(ui.available_width()); ui.label("Nothing downloading."); }); return; };
        let game = self.games.iter().find(|g| g.id == d.id);
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(uri) = game.and_then(|g| backend::cover_uri(g)) { ui.add(egui::Image::new(uri).rounding(8.0).fit_to_exact_size(vec2(96.0, 128.0))); }
                ui.vertical(|ui| {
                    ui.label(fx::bold(game.map_or(&d.id, |g| &g.title), 18.0, ink()));
                    ui.add(egui::ProgressBar::new(d.progress).fill(accent));
                    let state = if d.pid.is_some() { "Downloading" } else { "Paused" };
                    ui.label(format!("{state}  {:.0}%   time left {}", d.progress * 100.0, d.eta));
                    ui.label(format!("Downloaded {:.1} / {:.1} GB     Written {:.1} / {:.1} GB",
                        d.got / 953.7, d.size / 953.7, d.written / 953.7, d.install / 953.7));
                    ui.horizontal(|ui| {
                        toggle = ui.add(pill(if d.pid.is_some() { "Pause" } else { "Resume" }, false)).clicked();
                        cancel = ui.add(pill("Cancel", false)).clicked();
                    });
                });
            });
        });
        card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            fx::graph(ui, "Download", &d.net, accent);
            fx::graph(ui, "Write", &d.disk, fx::ACCENTS[4]);
        });
        if cancel { self.stop(); self.download = None; }
        if toggle { if self.download.as_ref().is_some_and(|d| d.pid.is_some()) { self.stop(); } else { self.resume(ui.ctx()); } }
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.label(fx::bold("SETTINGS", 32.0, ink()));
        let accent = fx::ACCENTS[self.accent % 8];
        let section = |ui: &mut egui::Ui, name: &str, body: &mut dyn FnMut(&mut egui::Ui)| {
            ui.label(RichText::new(name).size(11.0).color(DIM));
            card().show(ui, |ui| { ui.set_width(ui.available_width()); body(ui); });
        };
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let tip = format!("How many download processes run at once. More can be faster, but uses more CPU and RAM.\nYour PC has {threads} CPU threads. Recommended: Auto (uses up to {}).\nPick 4 if you play while downloading.", (threads * 2).min(16));
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.columns(2, |c| {
            section(&mut c[0], "ACCENT COLOUR", &mut |ui| { ui.horizontal(|ui| {
                for (i, c) in fx::ACCENTS.iter().enumerate() {
                    if fx::swatch(ui, *c, self.accent == i).clicked() { self.accent = i; save("accent.txt", &i.to_string()); }
                }
            }); });
            section(&mut c[0], "SOUNDS", &mut |ui| { ui.horizontal(|ui| {
                if fx::switch(ui, self.sounds, accent).clicked() {
                    self.sounds = !self.sounds;
                    save("sounds.txt", if self.sounds { "on" } else { "off" });
                }
                ui.label("Click sounds for tabs and buttons");
            }); });
            section(&mut c[0], "SNOWFALL", &mut |ui| { ui.horizontal(|ui| {
                for (i, name) in ["Off", "Slow", "Fast"].iter().enumerate() {
                    if quiet(ui.add(pill(name, self.snow == i as u8)), self.snow == i as u8).clicked() { self.snow = i as u8; save("snow.txt", &i.to_string()); }
                }
            }); });
            section(&mut c[0], "WHEN A GAME STARTS", &mut |ui| { ui.horizontal(|ui| {
                if fx::switch(ui, self.close, accent).clicked() {
                    self.close = !self.close;
                    save("close.txt", if self.close { "on" } else { "off" });
                }
                ui.label("Close the launcher completely");
            }); });
            section(&mut c[1], "CLOUD SAVES", &mut |ui| { ui.horizontal(|ui| {
                if fx::switch(ui, self.sync, accent).clicked() {
                    self.sync = !self.sync;
                    save("sync.txt", if self.sync { "on" } else { "off" });
                }
                ui.label("Back up and sync before playing");
            }); });
            section(&mut c[1], "DOWNLOAD WORKERS", &mut |ui| { ui.horizontal(|ui| {
                for n in [0u8, 4, 8, 16, 32] {
                    let name = if n == 0 { "Auto".to_string() } else { n.to_string() };
                    if quiet(ui.add(pill(&name, self.workers == n)), self.workers == n).on_hover_text(&tip).clicked() { self.workers = n; save("workers.txt", &n.to_string()); }
                }
            }); });
            section(&mut c[1], "INSTALL FOLDER", &mut |ui| { ui.horizontal(|ui| {
                if ui.add(pill("Browse", false)).clicked() { self.browse(); }
                ui.label(&self.folder);
            }); });
            section(&mut c[0], "LAUNCHER UPDATES", &mut |ui| {
                ui.label(format!("Build {}", more::BUILD.unwrap_or("local")));
                ui.horizontal(|ui| {
                    if ui.add(pill("Check for updates", false)).clicked() && self.update_rx.is_none() {
                        let (tx, rx) = mpsc::channel();
                        let ctx = ui.ctx().clone();
                        std::thread::spawn(move || { let _ = tx.send(more::check_update()); ctx.request_repaint(); });
                        self.update_rx = Some(rx);
                        self.update_note = "Checking…".into();
                    }
                    if self.update_note.starts_with("Update available") && ui.add(pill("Update now", true)).clicked() {
                        if !more::installed_copy() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(more::RELEASES)); // portable copy
                        } else if self.download.is_some() || self.busy > 0 {
                            self.status = "Finish or cancel the current job first.".into();
                        } else {
                            let (tx, rx) = mpsc::channel();
                            let ctx = ui.ctx().clone();
                            std::thread::spawn(move || {
                                let note = match more::install_update() { Ok(()) => "restart".to_string(), Err(e) => format!("Update failed: {e}") };
                                let _ = tx.send(note);
                                ctx.request_repaint();
                            });
                            self.update_rx = Some(rx);
                            self.update_note = "Downloading update…".into();
                        }
                    }
                });
                ui.label(&self.update_note);
            });
            section(&mut c[1], "ACCOUNT", &mut |ui| {
                if let Some((name, _)) = more::current() { ui.label(format!("Signed in as {name}")); }
                for (name, id) in more::saved() {
                    if ui.add(pill(&format!("Switch to {name}"), false)).clicked() { self.switch_account(Some(&id), ui.ctx()); }
                }
                if ui.add(pill("Add another account", false)).clicked() { self.switch_account(None, ui.ctx()); }
                if ui.add(pill("Sign out", false)).clicked() {
                    more::forget_current();
                    self.stop();
                    self.download = None;
                    self.run("Sign out", &["auth", "--delete"], "", ui.ctx());
                    self.games.clear();
                    self.logged_in = false;
                }
            });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| ui.label(RichText::new("by tensu").color(DIM)));
        });
    }

    fn free_page(&mut self, ui: &mut egui::Ui) {
        ui.label(fx::bold("FREE GAMES", 32.0, ink()));
        if ui.add(pill("Check weekly free games", false)).clicked() && !self.checking {
            self.checking = true;
            let (tx, ctx) = (self.tx.clone(), ui.ctx().clone());
            std::thread::spawn(move || {
                let _ = tx.send(Msg::Free(extras::free_games()));
                ctx.request_repaint();
            });
        }
        if self.checking { ui.spinner(); }
        match &self.free {
            None => {}
            Some(Err(e)) => { ui.label(format!("Could not check: {e}")); }
            Some(Ok(list)) => {
                if list.is_empty() { ui.label("No free games right now."); }
                egui::ScrollArea::vertical().show(ui, |ui| for g in list {
                    card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(fx::bold(&g.title, 18.0, ink()));
                        ui.label(format!("Free until {}", g.ends));
                        if ui.add(pill("Claim in browser", true)).clicked() { ui.ctx().open_url(egui::OpenUrl::new_tab(&g.url)); }
                    });
                });
            }
        }
    }

    fn switch_account(&mut self, next: Option<&str>, ctx: &egui::Context) {
        if self.download.is_some() || self.busy > 0 { self.status = "Finish or cancel the current job first.".into(); return; }
        if let Err(e) = more::switch(next) { self.status = format!("Could not switch account: {e}"); return; }
        // Save folders are shared by everyone on this PC, so automatic sync goes off.
        self.sync = false;
        save("sync.txt", "off");
        self.games.clear();
        self.logged_in = false;
        self.page = Page::Library;
        self.status = "Account changed. Cloud sync was turned off to protect saves.".into();
        if next.is_some() { self.reload(ctx); }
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
                    ui.label(RichText::new(&self.folder).color(ink()));
                    if ui.add(pill("Browse", false)).clicked() { self.browse(); }
                });
                match self.size.as_ref().filter(|s| s.0 == id) {
                    None => { ui.label("Checking size…"); }
                    Some((_, Err(e))) => { ui.label(format!("Size unknown: {e}")); }
                    Some((_, Ok((download, disk)))) => {
                        let gb = |b: u64| b as f64 / 1_073_741_824.0;
                        ui.label(format!("Download up to {:.1} GB · needs up to {:.1} GB", gb(*download), gb(*disk)));
                        if let Some(free) = extras::free_space(&self.folder) {
                            ui.label(format!("Free on this drive: {:.1} GB", gb(free)));
                            if free < *disk { ui.label(RichText::new("This drive may not have enough space.").color(Color32::from_rgb(248, 113, 113))); }
                        }
                    }
                }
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
                        self.start(id.clone(), &["-y", "install", &id, "--base-path", &folder, "--skip-dlcs"], &tags.join(", "), ctx);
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
            ui.label(RichText::new("SIGN IN").size(32.0).color(ink()).strong());
            ui.label("Sign in on Epic’s website, then paste the authorizationCode value here.");
            for (name, id) in more::saved() {
                if ui.add(pill(&format!("Continue as {name}"), false)).clicked() { self.switch_account(Some(&id), ui.ctx()); }
            }
            if ui.add(pill("Open Epic sign-in", true)).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab("https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode"));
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
        if let Some(note) = self.update_rx.as_ref().and_then(|r| r.try_recv().ok()) {
            if note == "restart" { ctx.send_viewport_cmd(Cmd::Close); }
            self.update_note = note;
            self.update_rx = None;
        }
        if !self.loading && self.logged_in {
            if let Some(id) = self.pending.take() { self.act(Act::Play(id, false), ctx); }
        }
        fx::pick(self.accent);
        if ctx.style().visuals.override_text_color != Some(ink()) { ctx.style_mut(|s| s.visuals.override_text_color = Some(ink())); }
        let side = egui::Margin::symmetric(24.0, 0.0);
        egui::TopBottomPanel::top("nav").exact_height(48.0)
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 12.0, right: 24.0, top: 0.0, bottom: 0.0 })).show(ctx, |ui| self.top_bar(ui));
        let now = ctx.input(|i| i.time);
        if self.status != self.shown { self.shown = self.status.clone(); self.toast = now + 6.0; }
        if now < self.toast && !self.status.is_empty() {
            egui::Area::new("toast".into()).anchor(egui::Align2::RIGHT_BOTTOM, [-24.0, -70.0]).show(ctx, |ui| {
                card().show(ui, |ui| { ui.set_max_width(420.0); ui.label(&self.status); });
            });
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(self.toast - now));
        }
        if let Some(d) = self.download.as_ref().filter(|_| self.logged_in) {
            let cover = self.games.iter().find(|g| g.id == d.id).and_then(|g| backend::cover_uri(g)).unwrap_or_default();
            let text = if d.pid.is_some() { "Downloading" } else { "Paused" };
            if egui::TopBottomPanel::bottom("strip").exact_height(52.0)
                .show(ctx, |ui| fx::strip(ui, &cover, text, d.progress, fx::ACCENTS[self.accent % 8])).inner { self.page = Page::Downloads; }
        }
        egui::Area::new("grip".into()).anchor(egui::Align2::RIGHT_BOTTOM, [0.0, 0.0]).show(ctx, |ui| {
            // Invisible corner: only the cursor changes, so no font symbol is needed.
            let (_, grip) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::drag());
            if grip.on_hover_cursor(egui::CursorIcon::ResizeNwSe).drag_started() {
                ctx.send_viewport_cmd(Cmd::BeginResize(egui::ResizeDirection::SouthEast));
            }
        });
        let mut act = None;
        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(28.0)).show(ctx, |ui| {
            fx::snow(ui, self.snow);
            if self.install.is_some() || self.remove.is_some() { ui.disable(); }
            if !self.logged_in {
                if self.loading { ui.centered_and_justified(|ui| ui.spinner()); } else { self.login(ui); }
                return;
            }
            match self.page {
                Page::Downloads => self.downloads(ui),
                Page::Settings => self.settings(ui),
                Page::Free => self.free_page(ui),
                _ => act = self.library(ui),
            }
        });
        if let Some(a) = act { self.act(a, ctx); }
        self.dialogs(ctx);
        if let Some((id, mut args, mut env)) = self.opts.take() {
            let mut open = true;
            egui::Window::new("Launch options").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label("Game arguments, e.g. -dx11 -windowed");
                    ui.text_edit_singleline(&mut args);
                    ui.label("Variables, e.g. NAME=value;OTHER=value");
                    ui.text_edit_singleline(&mut env);
                    ui.horizontal(|ui| {
                        if ui.add(pill("Save", true)).clicked() {
                            let mut all: serde_json::Value = serde_json::from_str(&read("launch.json")).unwrap_or_default();
                            if !all.is_object() { all = serde_json::json!({}); }
                            all[id.as_str()] = serde_json::json!({ "args": args, "env": env });
                            save("launch.json", &all.to_string());
                            open = false;
                        }
                        if ui.add(pill("Cancel", false)).clicked() { open = false; }
                    });
                });
            if open { self.opts = Some((id, args, env)); }
        }
        if let Some(id) = self.dlc.clone() {
            let mut open = true;
            egui::Window::new("DLC").collapsible(false).open(&mut open).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                let list = self.games.iter().find(|g| g.id == id).map(|g| g.dlcs.clone()).unwrap_or_default();
                if list.is_empty() { ui.label("You own no DLC for this game."); }
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| for (app, title, have) in list {
                    ui.horizontal(|ui| {
                        if ui.add(pill(if have { "Remove" } else { "Install" }, !have)).clicked() {
                            if have {
                                self.run("Uninstall", &["-y", "uninstall", &app], "", ctx);
                            } else {
                                self.start(app.clone(), &["-y", "install", &app], "", ctx);
                            }
                        }
                        ui.label(title);
                    });
                });
            });
            if !open { self.dlc = None; }
        }
        fx::splash(ctx);
        let hand = ctx.output(|o| o.cursor_icon == egui::CursorIcon::PointingHand);
        if self.sounds && hand && ctx.input(|i| i.pointer.primary_clicked()) { fx::click(); }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.stop();
        backend::kill_helpers();
        tray::stop();
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1180.0, 700.0])
            .with_min_inner_size([900.0, 560.0]).with_decorations(false)
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default()),
        ..Default::default()
    };
    tray::start();
    eframe::run_native("STLT Launcher", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
