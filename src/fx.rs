// Small hand-painted widgets and effects.
use eframe::egui::{self, pos2, vec2, Color32 as C, FontFamily, Rect, Response, RichText, Sense, Stroke, Ui};

pub const ACCENTS: [C; 8] = [C::from_rgb(124, 108, 255), C::from_rgb(76, 141, 255), C::from_rgb(34, 198, 230),
    C::from_rgb(52, 211, 153), C::from_rgb(244, 114, 182), C::from_rgb(251, 146, 60), C::from_rgb(248, 113, 113), C::from_rgb(212, 212, 216)];

static PICK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(7);
pub fn pick(i: usize) { PICK.store(i % 8, std::sync::atomic::Ordering::Relaxed); }
/// Colour used wherever the interface was white. The last swatch keeps it white.
pub fn ink() -> C { match PICK.load(std::sync::atomic::Ordering::Relaxed) { 7 => C::WHITE, i => ACCENTS[i] } }

pub fn bold_font(ctx: &egui::Context) {
    // Falls back to the normal face if Segoe UI Bold is missing.
    let mut f = egui::FontDefinitions::default();
    let regular = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf").ok();
    let bold = std::fs::read("C:\\Windows\\Fonts\\segoeuib.ttf").ok();
    let mut family = f.families[&FontFamily::Proportional].clone();
    if let Some(b) = regular {
        f.font_data.insert("ui".into(), egui::FontData::from_owned(b));
        f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "ui".into());
    }
    if let Some(b) = bold {
        f.font_data.insert("uib".into(), egui::FontData::from_owned(b));
        family.insert(0, "uib".into());
    }
    f.families.insert(FontFamily::Name("bold".into()), family);
    ctx.set_fonts(f);
}

pub fn bold(text: &str, size: f32, color: C) -> RichText {
    RichText::new(text).size(size).color(color).family(FontFamily::Name("bold".into()))
}

fn hit(ui: &mut Ui, w: f32, h: f32) -> (Rect, Response) {
    let (r, x) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    (r, x.on_hover_cursor(egui::CursorIcon::PointingHand))
}

pub fn switch(ui: &mut Ui, on: bool, accent: C) -> Response {
    let (r, x) = hit(ui, 44.0, 24.0);
    ui.painter().rect_filled(r, 12.0, if on { accent } else { C::from_gray(50) });
    ui.painter().circle_filled(pos2(if on { r.right() - 12.0 } else { r.left() + 12.0 }, r.center().y), 9.0, if on { C::from_gray(15) } else { ink() });
    x
}

pub fn swatch(ui: &mut Ui, color: C, on: bool) -> Response {
    let (r, x) = hit(ui, 34.0, 34.0);
    ui.painter().circle_filled(r.center(), 12.0, color);
    if on { ui.painter().circle_stroke(r.center(), 16.0, Stroke::new(2.0, ink())); }
    x
}

pub fn eye(ui: &mut Ui, on: bool) -> Response {
    let (r, x) = hit(ui, 36.0, 32.0);
    let (p, c) = (ui.painter(), r.center());
    p.rect_filled(r, 10.0, if on { ink() } else { C::from_gray(20) });
    let s = Stroke::new(1.4, if on { C::BLACK } else { ink() });
    for side in [-1.0f32, 1.0] {
        let lid = (0..=12).map(|i| { let t = i as f32 / 12.0;
            c + vec2(-9.0 + 18.0 * t, side * 5.5 * (t * std::f32::consts::PI).sin()) }).collect();
        p.add(egui::Shape::line(lid, s));
    }
    p.circle_filled(c, 2.5, s.color);
    x
}

pub fn search(ui: &mut Ui, text: &mut String) {
    egui::Frame::none().fill(C::from_gray(18)).stroke(Stroke::new(1.0, C::from_gray(34))).rounding(16.0)
        .inner_margin(egui::Margin::symmetric(10.0, 4.0)).show(ui, |ui| {
            // The parent lays out right to left, so the clear button is added first.
            let (r, x) = hit(ui, 16.0, 20.0);
            if !text.is_empty() {
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "×", egui::FontId::proportional(18.0), C::GRAY);
                if x.clicked() { text.clear(); }
            }
            ui.add(egui::TextEdit::singleline(text).frame(false).hint_text("Search").desired_width(150.0));
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
            let s = Stroke::new(1.4, C::GRAY);
            let c = r.center() - vec2(1.5, 1.5);
            ui.painter().circle_stroke(c, 4.5, s);
            ui.painter().line_segment([c + vec2(3.3, 3.3), c + vec2(7.0, 7.0)], s);
        });
}

/// 1 = slow, 2 = fast. Redraws at about 20 fps, only while the window is in front.
pub fn snow(ui: &Ui, mode: u8) {
    if mode == 0 { return; }
    let (area, t) = (ui.clip_rect(), ui.input(|i| i.time) as f32);
    let speed = if mode == 1 { 22.0 } else { 70.0 };
    for i in 1..50 {
        let f = |k: f32| (i as f32 * k).fract();
        let y = (f(0.4142) * area.height() + t * speed * (0.6 + f(0.73))) % area.height();
        let x = f(0.618) * area.width() + (t * 0.6 + i as f32).sin() * 12.0;
        ui.painter().circle_filled(area.min + vec2(x, y), 1.0 + f(0.29) * 1.8, ink().gamma_multiply(0.3));
    }
    if ui.input(|i| i.focused && i.viewport().minimized != Some(true)) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
}

/// Logo fades out over the first 1.2 seconds.
pub fn splash(ctx: &egui::Context) {
    let t = ctx.input(|i| i.time) as f32;
    if t > 1.2 { return; }
    let a = ((1.2 - t) / 0.4).min(1.0);
    let screen = ctx.screen_rect();
    let size = 80.0 + 16.0 * (t / 1.2);
    egui::Area::new("splash".into()).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        ui.allocate_exact_size(screen.size(), Sense::hover());
        ui.painter().rect_filled(screen, 0.0, C::from_rgb(10, 10, 10).gamma_multiply(a));
        egui::Image::new(egui::include_image!("../assets/icon.png")).tint(ink().gamma_multiply(a * (t * 3.0).min(1.0)))
            .paint_at(ui, Rect::from_center_size(screen.center(), vec2(size, size)));
    });
    ctx.request_repaint();
}

pub fn graph(ui: &mut Ui, name: &str, data: &[f32], color: C) {
    ui.label(bold(name, 14.0, ink()));
    ui.label(format!("{:.1} MB/s", data.last().copied().unwrap_or(0.0)));
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
    let top = data.iter().copied().fold(1.0, f32::max);
    let line = data.iter().enumerate().map(|(i, v)| pos2(r.left() + r.width() * i as f32 / 89.0, r.bottom() - r.height() * v / top)).collect();
    ui.painter().add(egui::Shape::line(line, Stroke::new(1.5, color)));
}

pub fn strip(ui: &mut Ui, cover: &str, text: &str, progress: f32, accent: C) -> bool {
    let (r, x) = hit(ui, ui.available_width(), 44.0);
    let left = r.center().x - 210.0;
    let img = Rect::from_min_size(pos2(left, r.top() + 4.0), vec2(27.0, 36.0));
    if !cover.is_empty() { egui::Image::new(cover).rounding(4.0).paint_at(ui, img); }
    let p = ui.painter();
    let font = egui::FontId::proportional(14.0);
    p.text(pos2(left + 40.0, r.top() + 14.0), egui::Align2::LEFT_CENTER, text, font.clone(), ink());
    p.text(pos2(left + 420.0, r.top() + 14.0), egui::Align2::RIGHT_CENTER, format!("{:.0}%", progress * 100.0), font, C::GRAY);
    let mut bar = Rect::from_min_size(pos2(left + 40.0, r.top() + 29.0), vec2(380.0, 4.0));
    p.rect_filled(bar, 2.0, C::from_gray(50));
    bar.set_width(380.0 * progress);
    p.rect_filled(bar, 2.0, accent);
    x.clicked()
}

/// A short, quiet blip generated in memory and played without blocking.
pub fn click() {
    #[cfg(windows)]
    {
        static WAV: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        let wav = WAV.get_or_init(|| {
            let n = 400u32;
            let mut w = b"RIFF".to_vec();
            w.extend((36 + n).to_le_bytes()); w.extend(b"WAVEfmt ");
            for v in [16u32, 0x0001_0001, 8000, 8000, 0x0008_0001] { w.extend(v.to_le_bytes()); }
            w.extend(b"data"); w.extend(n.to_le_bytes());
            w.extend((0..n).map(|i| (128.0 + (i as f32 * 0.7).sin() * 9.0 * (1.0 - i as f32 / n as f32)) as u8));
            w
        });
        #[link(name = "winmm")]
        extern "system" { fn PlaySoundW(sound: *const u8, module: usize, flags: u32) -> i32; }
        // SND_ASYNC | SND_NODEFAULT | SND_MEMORY; the buffer is static, so it outlives playback.
        unsafe { PlaySoundW(wav.as_ptr(), 0, 0x0007); }
    }
}
