// Wegwerf-Code: S1 misst Shader, Acryl, Bildrate und RAM.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rect, pos2, vec2};
use eframe::egui::{epaint::text::VariationCoords, text::{LayoutJob, TextFormat}};
use egui_glow::glow::{self, HasContext as _};
use std::{sync::{Arc, Mutex}, time::Instant};

const FRAG: &str = include_str!("glass.frag");
const VERT: &str = "#version 330 core\nvoid main(){vec2 v=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(v*2.0-1.0,0.0,1.0);}";

fn lab(l: f32, c: f32, h: f32) -> [f32; 3] { let r = h.to_radians(); [l, c * r.cos(), c * r.sin()] }
fn linear(c: [f32; 3]) -> [f32; 3] {
    let t = [c[0] + 0.39633778 * c[1] + 0.21580376 * c[2], c[0] - 0.10556135 * c[1] - 0.06385417 * c[2], c[0] - 0.08948418 * c[1] - 1.2914855 * c[2]].map(|x| x * x * x);
    [4.0767417 * t[0] - 3.3077116 * t[1] + 0.23096993 * t[2], -1.268438 * t[0] + 2.6097574 * t[1] - 0.3413194 * t[2], -0.0041960863 * t[0] - 0.7034186 * t[1] + 1.7076147 * t[2]]
}
/// Größte Buntheit in sRGB, höchstens 0,12.
fn cmax(l: f32, h: f32) -> f32 {
    let (mut a, mut b) = (0.0, 0.12);
    let ok = |c| linear(lab(l, c, h)).iter().all(|v| (-1e-4..=1.0001).contains(v));
    if ok(b) { return b; }
    for _ in 0..20 { let m = (a + b) / 2.0; if ok(m) { a = m } else { b = m } }
    a
}
struct Gpu { prog: glow::Program, vao: glow::VertexArray }
#[derive(Clone)]
struct Frame { size: [f32; 2], time: f32, mouse: [f32; 2], mouse_on: f32, level: f32, pal: [f32; 12], accent: [f32; 3], panes: [f32; 12], player: [f32; 4], pos: f32, hist: Vec<f32>, thru: f32 }

impl Gpu {
    fn new(gl: &glow::Context) -> Self { unsafe {
        let src = FRAG.replace("color = vec4(v, 1.0);", "float g = 1.0; for (int i = 0; i < 3; i++) if (box(p, u_panes[i], 10.0) < 0.0) g = u_glass[i]; if (box(q, u_player, 10.0) < 0.0) g = 0.35; float o = 1.0 - u_thru*g; color = vec4(v*o, o);")
            .replace("out vec4 color;", "out vec4 color;\nuniform float u_thru;");
        assert!(src.contains("u_thru*g"));
        let prog = gl.create_program().unwrap();
        for (k, s) in [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, src.as_str())] {
            let sh = gl.create_shader(k).unwrap(); gl.shader_source(sh, s); gl.compile_shader(sh);
            assert!(gl.get_shader_compile_status(sh), "Shader: {}", gl.get_shader_info_log(sh));
            gl.attach_shader(prog, sh);
        }
        gl.link_program(prog);
        assert!(gl.get_program_link_status(prog), "Link: {}", gl.get_program_info_log(prog));
        println!("GL {} | {}", gl.get_parameter_string(glow::VERSION), gl.get_parameter_string(glow::RENDERER));
        Self { prog, vao: gl.create_vertex_array().unwrap() }
    } }
    fn paint(&self, gl: &glow::Context, f: &Frame, ppp: f32) { unsafe {
        gl.use_program(Some(self.prog)); gl.bind_vertex_array(Some(self.vao)); gl.disable(glow::BLEND);
        let l = |n: &str| gl.get_uniform_location(self.prog, n);
        gl.uniform_2_f32(l("u_size").as_ref(), f.size[0], f.size[1]);
        gl.uniform_1_f32(l("u_ppp").as_ref(), ppp); gl.uniform_1_f32(l("u_time").as_ref(), f.time);
        gl.uniform_2_f32(l("u_mouse").as_ref(), f.mouse[0], f.mouse[1]); gl.uniform_1_f32(l("u_mouse_on").as_ref(), f.mouse_on);
        gl.uniform_1_f32(l("u_level").as_ref(), f.level); gl.uniform_1_f32(l("u_change").as_ref(), 0.0);
        gl.uniform_3_f32_slice(l("u_old[0]").as_ref(), &f.pal); gl.uniform_3_f32_slice(l("u_new[0]").as_ref(), &f.pal);
        gl.uniform_3_f32_slice(l("u_accent").as_ref(), &f.accent);
        gl.uniform_4_f32_slice(l("u_panes[0]").as_ref(), &f.panes); gl.uniform_4_f32_slice(l("u_player").as_ref(), &f.player);
        gl.uniform_1_f32(l("u_pos").as_ref(), f.pos); gl.uniform_1_f32_slice(l("u_hist[0]").as_ref(), &f.hist);
        gl.uniform_1_f32_slice(l("u_glass[0]").as_ref(), &[0.35, 0.35, 0.35]); gl.uniform_1_f32(l("u_thru").as_ref(), f.thru);
        gl.draw_arrays(glow::TRIANGLES, 0, 3); gl.enable(glow::BLEND);
    } }
}

struct App { gpu: Arc<Gpu>, t0: Instant, last: Instant, dts: Vec<f32>, n: u64, hist: Vec<f32>, h: f32, v: f32, acc: f32, sim: f32, a: Args, done: Arc<Mutex<bool>>, home: Option<egui::Pos2>, reported: bool }
#[derive(Clone)]
struct Args { empty: bool, acrylic: bool, mv: bool, shot: Option<String>, secs: f32 }

impl App {
    fn step(&mut self, dt: f32) {
        self.acc += dt.min(0.1);
        while self.acc >= 1.0 / 60.0 {
            self.acc -= 1.0 / 60.0; self.sim += 1.0 / 60.0;
            let s = self.sim % 0.5; let ziel = 0.85 * (-s / 0.09).exp() - 0.25;
            for _ in 0..4 { let d = 1.0 / 240.0; self.v += (900.0 * (ziel - self.h) - 36.0 * self.v) * d; self.h += self.v * d; }
            self.hist.rotate_right(1); self.hist[0] = self.h;
        }
    }
}
fn txt(ui: &egui::Ui, at: egui::Pos2, s: &str, size: f32, lh: f32, w: f32, col: Color32) {
    let f = TextFormat { font_id: FontId::new(size, FontFamily::Proportional), line_height: Some(lh), color: col, coords: VariationCoords::new([(b"wght", w), (b"opsz", size)]), ..Default::default() };
    let g = ui.painter().layout_job(LayoutJob::single_section(s.into(), f)); ui.painter().galley(at, g, col);
}
impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] { [0.0; 4] }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone(); let r = ctx.content_rect(); let t = self.t0.elapsed().as_secs_f32();
        let dt = self.last.elapsed().as_secs_f32(); self.last = Instant::now(); self.n += 1;
        if t > 3.0 { self.dts.push(dt * 1000.0); }
        if self.a.empty { txt(ui, pos2(20.0, 20.0), "Leer", 14.0, 20.0, 400.0, Color32::WHITE); }
        else {
            if self.a.shot.is_some() { if self.n == 1 { for _ in 0..156 { self.step(1.0 / 60.0); } } } else { self.step(dt); }
            let mut v = self.hist.clone();
            for _ in 0..2 { let o = v.clone(); for i in 0..96 { v[i] = (o[i.saturating_sub(1)] + 2.0 * o[i] + o[(i + 1).min(95)]) / 4.0; } }
            let (w, h) = (r.width(), r.height()); let py = h - 92.0; let ph = py - 14.0 - 52.0;
            let g = lab(0.17, (0.3 * 0.95 * cmax(0.45, 212.0)).min(0.03), 212.0);
            let cols = [(0.45, 212.0, 0.95), (0.46, 64.0, 0.95), (0.37, 34.0, 0.85)].map(|(l, hu, s)| lab(l, s * cmax(l, hu), hu));
            let mut pal = [0.0; 12]; for (i, c) in std::iter::once(g).chain(cols).enumerate() { pal[i * 3..i * 3 + 3].copy_from_slice(&c); }
            let m = ctx.pointer_hover_pos();
            let f = Frame { size: [w, h], time: if self.a.shot.is_some() { 20.0 } else { t }, mouse: m.map_or([w * 0.5, h * 0.5], |p| [p.x, p.y]), mouse_on: m.is_some() as u8 as f32, level: 0.6, pal,
                accent: linear(lab(0.82, 0.95 * cmax(0.82, 70.0), 70.0)), panes: [8.0, 52.0, 256.0, ph, 272.0, 52.0, w - 592.0, ph, w - 312.0, 52.0, 304.0, ph], player: [8.0, py, w - 16.0, 84.0], pos: 0.35, hist: v, thru: if self.a.acrylic { 0.15 } else { 0.0 } };
            let gpu = self.gpu.clone();
            ui.painter().add(egui::PaintCallback { rect: r, callback: Arc::new(egui_glow::CallbackFn::new(move |i, p| gpu.paint(p.gl(), &f, i.pixels_per_point))) });
            let ink = Color32::from_rgb(0xF3, 0xF4, 0xF2); let dim = ink.gamma_multiply(0.72);
            txt(ui, pos2(24.0, 64.0), "Bibliothek", 16.0, 24.0, 600.0, ink); txt(ui, pos2(296.0, 76.0), "Lange Fahrt nach Norden", 40.0, 44.0, 600.0, ink);
            for i in 0..8 { let y = 156.0 + i as f32 * 52.0; if y + 40.0 > py - 20.0 { break; }
                txt(ui, pos2(296.0, y), &format!("{}", i + 1), 14.0, 20.0, 400.0, dim); txt(ui, pos2(336.0, y - 6.0), ["Küstennebel", "Zweiter Gang", "Leuchtfeuer", "Ölpapier", "Straßenbahn 11", "Kalter Tee", "Rücklicht", "Morgens um vier"][i], 14.0, 20.0, 400.0, ink);
                txt(ui, pos2(336.0, y + 14.0), "Beispielkünstler", 13.0, 18.0, 400.0, dim); }
            txt(ui, pos2(w - 296.0, 64.0), "Läuft gerade", 16.0, 24.0, 600.0, ink); txt(ui, pos2(84.0, py + 24.0), "Küstennebel", 14.0, 20.0, 600.0, ink); txt(ui, pos2(84.0, py + 44.0), "Beispielkünstler", 13.0, 18.0, 400.0, dim);
            ui.painter().rect_filled(Rect::from_min_size(pos2(20.0, py + 18.0), vec2(52.0, 52.0)), 4.0, Color32::from_rgb(150, 96, 40));
        }
        if self.a.mv && t > 3.0 { // Fenster im Kreis schieben: ruckelt Acryl dabei?
            let o = *self.home.get_or_insert_with(|| ctx.input(|i| i.viewport().outer_rect.map_or(pos2(100.0, 100.0), |r| r.min)));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(o + vec2((t * 3.0).sin() * 60.0, (t * 3.0).cos() * 40.0)));
        }
        if let Some(p) = self.a.shot.clone() && self.n == 5 {
            let d = self.done.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |img| {
                let b: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
                image::save_buffer(&p, &b, img.width() as u32, img.height() as u32, image::ColorType::Rgba8).unwrap(); *d.lock().unwrap() = true; })));
        }
        if *self.done.lock().unwrap() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
        if self.a.secs > 0.0 && t > self.a.secs && !self.reported { self.reported = true;
            let mut d = self.dts.clone(); d.sort_by(f32::total_cmp); let q = |x: f32| d[((d.len() - 1) as f32 * x) as usize];
            println!("Bilder {} | ms Mittel {:.2} p50 {:.2} p99 {:.2} max {:.2} | ppp {} | {}x{}", d.len(), d.iter().sum::<f32>() / d.len() as f32, q(0.5), q(0.99), q(1.0), ctx.pixels_per_point(), r.width(), r.height());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
        ctx.request_repaint();
    }
}
fn main() -> eframe::Result {
    let v: Vec<String> = std::env::args().collect(); let has = |s: &str| v.iter().any(|a| a == s); let val = |s: &str| v.iter().position(|a| a == s).and_then(|i| v.get(i + 1).cloned());
    let a = Args { empty: has("--empty"), acrylic: has("--acrylic"), mv: has("--move"), shot: val("--shot"), secs: val("--secs").and_then(|s| s.parse().ok()).unwrap_or(0.0) };
    let o = eframe::NativeOptions { renderer: eframe::Renderer::Glow, viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([940.0, 600.0]).with_decorations(false).with_transparent(a.acrylic), ..Default::default() };
    eframe::run_native("Spotify Lite S1", o, Box::new(move |cc| {
        let mut f = FontDefinitions::empty(); f.font_data.insert("s".into(), Arc::new(FontData::from_owned(std::fs::read("C:/Windows/Fonts/SegUIVar.ttf")?)));
        for k in [FontFamily::Proportional, FontFamily::Monospace] { f.families.insert(k, vec!["s".into()]); } cc.egui_ctx.set_fonts(f);
        if a.acrylic { println!("Acryl: {:?}", window_vibrancy::apply_acrylic(cc, None)); }
        let gpu = Arc::new(Gpu::new(cc.gl.as_ref().unwrap())); let n = Instant::now();
        Ok(Box::new(App { gpu, t0: n, last: n, dts: vec![], n: 0, hist: vec![0.0; 96], h: 0.0, v: 0.0, acc: 0.0, sim: 0.0, a, done: Default::default(), home: None, reported: false }))
    }))
}
